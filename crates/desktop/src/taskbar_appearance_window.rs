//! Native taskbar appearance editor and a preview of the same effective metric snapshot.
#![allow(
    unsafe_code,
    reason = "UI-thread native controls and owned GPU preview child"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level, RunLog},
    display_settings::{DisplayContent, DisplaySettings, MonitorItem},
    localization as l10n,
    monitor::BaseSnapshot,
    taskbar::AppearancePreview,
    taskbar_appearance::{
        Appearance, AppearanceStore, GraphHistory, MemoryFormat, SpeedUnit, ThemeState,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, DeleteObject, HBRUSH, HFONT},
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL,
                CB_SETCURSEL, CBS_DROPDOWNLIST, CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW,
                DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, ES_MULTILINE, ES_READONLY,
                GWLP_USERDATA, GetDlgItem, GetWindowLongPtrW, GetWindowTextW, HMENU,
                IsDialogMessageW, IsWindow, IsWindowVisible, MINMAXINFO, MSG, MoveWindow,
                PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
                SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
                WM_DPICHANGED, WM_GETMINMAXINFO, WM_NCCREATE, WM_NCDESTROY, WM_SETFONT, WM_SIZE,
                WNDCLASSW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_TABSTOP,
                WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_APPEARANCE: u16 = 42700;
pub const APPEARANCE_CHANGED: u16 = 42701;
const APPLY: usize = 32090;
const CLOSE: usize = 32091;
const STATUS: i32 = 32092;
const PREVIEW: u16 = 32093;
const PREVIEW_BOUNDS_DIP: RECT = RECT {
    left: 12,
    top: 466,
    right: 970,
    bottom: 590,
};
const ITEM: usize = 32010;
const PRESET_APPLY: usize = 32021;
const PRESET_SAVE: usize = 32022;
const CHECKS: [(i32, &str); 18] = [
    (32002, "ui.bold"),
    (32003, "ui.italic"),
    (32004, "ui.underline"),
    (32005, "ui.strikeout"),
    (32011, "ui.custom_label"),
    (32023, "ui.per_item_colors"),
    (32024, "ui.follow_system_light_dark_theme"),
    (32027, "ui.save_colors_to_current_preset_on_apply"),
    (32028, "ui.use_system_accent_for_graphs"),
    (32042, "ui.compact_speed"),
    (32043, "ui.hide_fixed_speed_units_2"),
    (32044, "ui.hide_percent_sign"),
    (32045, "ui.space_before_units"),
    (32050, "ui.single_row"),
    (32051, "ui.align_values_to_the_right"),
    (32060, "ui.utilization_graphs"),
    (32061, "ui.network_speed_graphs"),
    (32062, "ui.scrolling_graphs_2"),
];
struct DpiContext(DPI_AWARENESS_CONTEXT);
impl DpiContext {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: only this UI thread changes awareness; the guard retains the previous context.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: restore the same UI thread's saved awareness context.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}

struct State {
    parent: HWND,
    root: PathBuf,
    saved: Rc<RefCell<Appearance>>,
    draft: RefCell<Appearance>,
    selected: Cell<usize>,
    updating: Cell<bool>,
    controls: RefCell<Vec<(HWND, RECT)>>,
    font: Cell<HFONT>,
    basis: RefCell<DisplayContent>,
    snapshot: RefCell<Option<BaseSnapshot>>,
    observation: Cell<u64>,
    theme: Cell<ThemeState>,
    history: RefCell<GraphHistory>,
    preview_window: RefCell<Option<Rc<AppearancePreview>>>,
    #[cfg(test)]
    preview_commits: Cell<u64>,
    log: RefCell<Option<Rc<RefCell<RunLog>>>>,
}
pub struct AppearanceWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl AppearanceWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "one native form keeps control IDs and logical layout together"
    )]
    pub fn create(
        parent: HWND,
        root: PathBuf,
        saved: Rc<RefCell<Appearance>>,
    ) -> windows::core::Result<Self> {
        let _context = DpiContext::enter()?;
        let initial = saved.borrow().clone();
        let state = Box::new(State {
            parent,
            root,
            saved,
            draft: RefCell::new(initial),
            selected: Cell::new(0),
            updating: Cell::new(false),
            controls: RefCell::new(Vec::new()),
            font: Cell::new(HFONT::default()),
            basis: RefCell::new(DisplaySettings::default().content(None)),
            snapshot: RefCell::new(None),
            observation: Cell::new(0),
            theme: Cell::new(ThemeState::default()),
            history: RefCell::new(GraphHistory::default()),
            preview_window: RefCell::new(None),
            #[cfg(test)]
            preview_commits: Cell::new(0),
            log: RefCell::new(None),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("TrafficMonitorRs.TaskbarAppearance.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: the boxed state remains stable until this wrapper destroys its owned HWND.
        let hwnd = unsafe {
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.taskbar_appearance_and_graphs")).as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1020,
                680,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let view = Self { hwnd, state };
        // SAFETY: the new UI-owned window receives physical dimensions in its own PMv2 context.
        unsafe {
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                1020 * dpi / 96,
                680 * dpi / 96,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
        }
        let s = &view.state;
        s.label(hwnd, l10n::text("ui.font"), 12, 12, 60)?;
        s.edit(hwnd, 32000, 80, 12, 260)?;
        s.label(hwnd, l10n::text("ui.size_pt"), 350, 12, 70)?;
        s.edit(hwnd, 32001, 420, 12, 45)?;
        for (id, x) in [(32002, 480), (32003, 590), (32004, 700), (32005, 810)] {
            s.check(hwnd, id, x, 12, 100)?;
        }
        s.combo(
            hwnd,
            32010,
            12,
            52,
            150,
            &MonitorItem::ALL
                .iter()
                .map(|item| item.label())
                .collect::<Vec<_>>(),
        )?;
        s.check(hwnd, 32011, 172, 52, 130)?;
        s.edit(hwnd, 32012, 304, 52, 360)?;
        s.label(hwnd, l10n::text("ui.label_rrggbb"), 674, 42, 140)?;
        s.edit(hwnd, 32013, 674, 65, 136)?;
        s.label(hwnd, l10n::text("ui.value_rrggbb"), 824, 42, 145)?;
        s.edit(hwnd, 32014, 824, 65, 145)?;
        s.combo(
            hwnd,
            32020,
            12,
            100,
            138,
            &[
                l10n::text("ui.preset_1_dark"),
                l10n::text("ui.preset_2_dark_colors"),
                l10n::text("ui.preset_3_light_colors"),
                l10n::text("ui.preset_4_light"),
            ],
        )?;
        s.button(
            hwnd,
            PRESET_APPLY,
            l10n::text("ui.apply_color_preset"),
            160,
            100,
            132,
        )?;
        s.button(
            hwnd,
            PRESET_SAVE,
            l10n::text("ui.save_this_color_preset"),
            302,
            100,
            148,
        )?;
        s.check(hwnd, 32023, 460, 100, 110)?;
        s.check(hwnd, 32024, 580, 100, 190)?;
        s.check(hwnd, 32028, 780, 100, 200)?;
        for (label, id, x, width) in [
            (l10n::text("ui.background"), 32029, 12, 150),
            (l10n::text("ui.transparent_color"), 32030, 180, 150),
            (l10n::text("ui.graph_color_2"), 32031, 348, 150),
        ] {
            s.label(hwnd, label, x, 140, 70)?;
            s.edit(hwnd, id, x + 70, 140, width - 70)?;
        }
        s.label(hwnd, l10n::text("ui.dark_preset"), 520, 140, 90)?;
        s.combo(hwnd, 32025, 610, 140, 54, &["1", "2", "3", "4"])?;
        s.label(hwnd, l10n::text("ui.light_preset"), 680, 140, 90)?;
        s.combo(hwnd, 32026, 770, 140, 54, &["1", "2", "3", "4"])?;
        s.check(hwnd, 32027, 12, 180, 292)?;
        s.combo(
            hwnd,
            32040,
            314,
            180,
            340,
            &[
                l10n::text("ui.use_basic_display_units"),
                l10n::text("ui.automatic_bytes_1024"),
                l10n::text("ui.kb_s_bytes_1024"),
                l10n::text("ui.mb_s_bytes_1024"),
                l10n::text("ui.automatic_bits_1024"),
                l10n::text("ui.kb_s_bits_1024"),
                l10n::text("ui.mb_s_bits_1024"),
                l10n::text("ui.automatic_bits_1000_existing_choice"),
            ],
        )?;
        s.combo(
            hwnd,
            32041,
            668,
            180,
            300,
            &[
                l10n::text("ui.memory_basic_display_choice"),
                l10n::text("ui.memory_percent"),
                l10n::text("ui.memory_used_1024"),
                l10n::text("ui.memory_available_1024"),
            ],
        )?;
        for (id, x, width) in [
            (32042, 12, 130),
            (32043, 152, 200),
            (32044, 362, 160),
            (32045, 532, 210),
        ] {
            s.check(hwnd, id, x, 220, width)?;
        }
        s.check(hwnd, 32050, 12, 260, 170)?;
        s.check(hwnd, 32051, 190, 260, 170)?;
        for (label, id, x) in [
            (l10n::text("ui.width_digits_3_7"), 32052, 372),
            (l10n::text("ui.item_spacing_0_32"), 32053, 568),
        ] {
            s.label(hwnd, label, x, 260, 146)?;
            s.edit(hwnd, id, x + 146, 260, 45)?;
        }
        for (label, id, x) in [
            (l10n::text("ui.vertical_margin_10_10"), 32054, 12),
            (l10n::text("ui.content_x_offset_32_32"), 32055, 310),
            (l10n::text("ui.content_y_offset_32_32"), 32056, 640),
        ] {
            s.label(hwnd, label, x, 300, 220)?;
            s.edit(hwnd, id, x + 220, 300, 54)?;
        }
        for (id, x, width) in [(32060, 12, 150), (32061, 172, 150), (32062, 332, 150)] {
            s.check(hwnd, id, x, 340, width)?;
        }
        s.raw_check(
            hwnd,
            32063,
            l10n::text("ui.dashed_graph_border"),
            492,
            340,
            176,
        )?;
        s.label(hwnd, l10n::text("ui.speed_range_1_1024"), 680, 340, 160)?;
        s.edit(hwnd, 32064, 840, 340, 60)?;
        s.combo(hwnd, 32065, 910, 340, 60, &["KiB/s", "MiB/s"])?;
        s.button(hwnd, APPLY, l10n::text("ui.apply_and_save"), 12, 382, 180)?;
        s.button(hwnd, CLOSE, l10n::text("ui.close"), 204, 382, 110)?;
        s.control(
            hwnd,
            "EDIT",
            "",
            STATUS,
            334,
            382,
            634,
            52,
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY) as u32),
        )?;
        s.label(
            hwnd,
            l10n::text("ui.preview_changes_first_apply_and_save_updates_the_taskbar"),
            12,
            432,
            958,
        )?;
        s.preview_window
            .replace(Some(Rc::new(AppearancePreview::create(hwnd, PREVIEW)?)));
        s.write_all(hwnd);
        s.layout(hwnd);
        s.refresh_preview(false);
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(view)
    }
    pub fn show(&self) {
        self.state.layout(self.hwnd);
        self.state.refresh_preview(true);
        // SAFETY: this wrapper still owns the live HWND on its UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: the message buffer and live owned dialog remain valid during navigation.
        unsafe {
            IsWindowVisible(self.hwnd).as_bool() && IsDialogMessageW(self.hwnd, message).as_bool()
        }
    }
    pub fn refresh(
        &self,
        display: &DisplaySettings,
        snapshot: Option<&BaseSnapshot>,
        today_bytes: Option<u64>,
        observation: u64,
        theme: ThemeState,
    ) {
        self.state
            .basis
            .replace(display.content(snapshot).with_today_traffic(today_bytes));
        self.state.snapshot.replace(snapshot.cloned());
        self.state.observation.set(observation);
        self.state.theme.set(theme);
        let frame = self.state.preview();
        if let Some(frame) = frame.taskbar_frame() {
            self.state.history.borrow_mut().observe(frame);
        }
        self.state.refresh_preview(false);
    }
    pub fn set_settings(&self) {
        self.state.draft.replace(self.state.saved.borrow().clone());
        self.state.write_all(self.hwnd);
        self.state.refresh_preview(false);
    }
    #[cfg(test)]
    #[allow(
        dead_code,
        reason = "focused native editor fixture checks committed preview updates"
    )]
    pub fn preview_commits_for_test(&self) -> u64 {
        self.state.preview_commits.get()
    }
    pub fn set_log(&self, log: Rc<RefCell<RunLog>>) {
        self.state.log.replace(Some(log));
    }
}
impl Drop for AppearanceWindow {
    fn drop(&mut self) {
        // SAFETY: destroy the owned window before releasing its boxed callback state.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        if !self.font.get().is_invalid() {
            // SAFETY: wrapper destruction has removed all child controls using this owned font.
            unsafe {
                let _ = DeleteObject(self.font.get().into());
            }
        }
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
impl State {
    #[allow(
        clippy::too_many_arguments,
        reason = "concrete native form control layout"
    )]
    fn control(
        &self,
        parent: HWND,
        class: &str,
        title: &str,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        style: WINDOW_STYLE,
    ) -> windows::core::Result<HWND> {
        // SAFETY: parent/IDs are UI-owned; class/title buffers survive synchronous creation.
        let control = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                PCWSTR(wide(class).as_ptr()),
                PCWSTR(wide(title).as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                Some(parent),
                Some(HMENU(usize::try_from(id).unwrap_or(0) as *mut _)),
                None,
                None,
            )?
        };
        self.controls.borrow_mut().push((
            control,
            RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
        ));
        Ok(control)
    }
    fn label(
        &self,
        parent: HWND,
        text: &'static str,
        x: i32,
        y: i32,
        width: i32,
    ) -> windows::core::Result<HWND> {
        self.control(
            parent,
            "STATIC",
            l10n::text(text),
            -1,
            x,
            y,
            width,
            25,
            WINDOW_STYLE::default(),
        )
    }
    fn edit(
        &self,
        parent: HWND,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
    ) -> windows::core::Result<HWND> {
        self.control(
            parent,
            "EDIT",
            "",
            id,
            x,
            y,
            width,
            26,
            WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        )
    }
    fn button(
        &self,
        parent: HWND,
        id: usize,
        text: &'static str,
        x: i32,
        y: i32,
        width: i32,
    ) -> windows::core::Result<HWND> {
        self.control(
            parent,
            "BUTTON",
            l10n::text(text),
            i32::try_from(id).unwrap_or(0),
            x,
            y,
            width,
            28,
            WS_TABSTOP,
        )
    }
    fn check(
        &self,
        parent: HWND,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
    ) -> windows::core::Result<HWND> {
        self.raw_check(
            parent,
            id,
            CHECKS
                .iter()
                .find(|(key, _)| *key == id)
                .map_or("", |(_, text)| text),
            x,
            y,
            width,
        )
    }
    fn raw_check(
        &self,
        parent: HWND,
        id: i32,
        text: &'static str,
        x: i32,
        y: i32,
        width: i32,
    ) -> windows::core::Result<HWND> {
        self.control(
            parent,
            "BUTTON",
            l10n::text(text),
            id,
            x,
            y,
            width,
            26,
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )
    }
    fn combo(
        &self,
        parent: HWND,
        id: i32,
        x: i32,
        y: i32,
        width: i32,
        labels: &[&'static str],
    ) -> windows::core::Result<HWND> {
        let control = self.control(
            parent,
            "COMBOBOX",
            "",
            id,
            x,
            y,
            width,
            240,
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        )?;
        for label in labels {
            // SAFETY: this owned combo copies the live localized UTF-16 label synchronously.
            unsafe {
                SendMessageW(
                    control,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(
                        wide(if label.is_ascii() {
                            label
                        } else {
                            l10n::text(label)
                        })
                        .as_ptr() as isize,
                    )),
                );
            }
        }
        Ok(control)
    }
    fn text(hwnd: HWND, id: i32) -> String {
        let mut text = [0_u16; 2048];
        // SAFETY: GetWindowText writes only within the initialized buffer for this owned edit.
        let count = unsafe {
            GetDlgItem(Some(hwnd), id).map_or(0, |control| GetWindowTextW(control, &mut text))
        };
        String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)])
    }
    fn write(hwnd: HWND, id: i32, text: &str) {
        // SAFETY: owned controls copy text synchronously; no model borrow crosses dispatch.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(hwnd), id) {
                let _ = SetWindowTextW(control, PCWSTR(wide(text).as_ptr()));
            }
        }
    }
    fn checked(hwnd: HWND, id: i32) -> bool {
        // SAFETY: the UI-owned checkbox returns a scalar check state.
        unsafe {
            GetDlgItem(Some(hwnd), id)
                .is_ok_and(|control| SendMessageW(control, BM_GETCHECK, None, None).0 == 1)
        }
    }
    fn set_check(hwnd: HWND, id: i32, value: bool) {
        // SAFETY: only a scalar check state is sent to the owned checkbox.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(hwnd), id) {
                SendMessageW(control, BM_SETCHECK, Some(WPARAM(usize::from(value))), None);
            }
        }
    }
    fn selected(hwnd: HWND, id: i32) -> usize {
        // SAFETY: this UI-owned combo returns only a scalar selection index.
        unsafe {
            GetDlgItem(Some(hwnd), id).map_or(0, |control| {
                usize::try_from(SendMessageW(control, CB_GETCURSEL, None, None).0).unwrap_or(0)
            })
        }
    }
    fn select(hwnd: HWND, id: i32, index: usize) {
        // SAFETY: this scalar selection targets the UI-owned combo.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(hwnd), id) {
                SendMessageW(control, CB_SETCURSEL, Some(WPARAM(index)), None);
            }
        }
    }
    fn status(hwnd: HWND, text: &str) {
        Self::write(hwnd, STATUS, text);
    }
    fn preview(&self) -> DisplayContent {
        self.draft.borrow().content(
            self.basis.borrow().clone(),
            self.snapshot.borrow().as_ref(),
            self.observation.get(),
            self.theme.get(),
        )
    }
    fn refresh_preview(&self, prepare_hidden: bool) {
        let content = self.preview();
        let history = self.history.borrow().clone();
        let preview = self.preview_window.borrow().clone();
        let Some(preview) = preview else {
            return;
        };
        let result = preview.update(content, history).and_then(|presented| {
            if prepare_hidden && !presented {
                preview.prepare_frame().map(|()| true)
            } else {
                Ok(presented)
            }
        });
        #[cfg(test)]
        if result.as_ref().is_ok_and(|presented| *presented) {
            self.preview_commits.set(self.preview_commits.get() + 1);
        }
        if let Err(error) = result {
            tracing::warn!(%error, "native appearance preview update failed");
        }
    }
    fn write_item(&self, hwnd: HWND) {
        let value = self.draft.borrow().clone();
        let index = self.selected.get();
        let item = MonitorItem::ALL[index];
        Self::set_check(hwnd, 32011, value.items[index].label.is_some());
        Self::write(
            hwnd,
            32012,
            value.items[index]
                .label
                .as_deref()
                .unwrap_or(&value.label(item)),
        );
        Self::write(hwnd, 32013, &rgb(value.colors.items[index][0]));
        Self::write(hwnd, 32014, &rgb(value.colors.items[index][1]));
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one typed appearance writes the native form without holding model borrows across dispatch"
    )]
    fn write_all(&self, hwnd: HWND) {
        self.updating.set(true);
        let value = self.draft.borrow().clone();
        Self::write(hwnd, 32000, &value.font.face);
        Self::write(hwnd, 32001, &value.font.points.to_string());
        for (bit, id) in [32002, 32003, 32004, 32005].into_iter().enumerate() {
            Self::set_check(hwnd, id, value.font.style & (1 << bit) != 0);
        }
        Self::select(hwnd, 32010, self.selected.get());
        Self::select(hwnd, 32020, usize::from(value.selected_preset));
        Self::select(hwnd, 32025, usize::from(value.dark_preset));
        Self::select(hwnd, 32026, usize::from(value.light_preset));
        for (id, enabled) in [
            (32023, value.colors.per_item),
            (32024, value.follow_system),
            (32027, value.auto_save_preset),
            (32028, value.graph_follow_system),
            (32042, value.format.short),
            (32043, value.format.hide_unit),
            (32044, value.format.hide_percent),
            (32045, value.format.space),
            (32050, value.layout.horizontal),
            (32051, value.layout.right_align),
            (32060, value.graph.utilization),
            (32061, value.graph.network),
            (32062, value.graph.scrolling),
            (32063, value.graph.dashed_box),
        ] {
            Self::set_check(hwnd, id, enabled);
        }
        for (id, color) in [
            (32029, value.colors.background),
            (32030, value.colors.transparent),
            (32031, value.colors.graph),
        ] {
            Self::write(hwnd, id, &rgb(color));
        }
        Self::select(
            hwnd,
            32040,
            value
                .format
                .speed
                .and_then(|unit| SpeedUnit::ALL.iter().position(|choice| *choice == unit))
                .map_or(0, |index| index + 1),
        );
        Self::select(
            hwnd,
            32041,
            match value.format.memory {
                MemoryFormat::Inherit => 0,
                MemoryFormat::Percent => 1,
                MemoryFormat::Used => 2,
                MemoryFormat::Available => 3,
            },
        );
        for (id, number) in [
            (32052, i32::from(value.layout.digits)),
            (32053, i32::from(value.layout.item_space)),
            (32054, i32::from(value.layout.vertical_margin)),
            (32055, i32::from(value.layout.offset_left)),
            (32056, i32::from(value.layout.offset_top)),
            (32064, i32::from(value.graph.network_max)),
        ] {
            Self::write(hwnd, id, &number.to_string());
        }
        Self::select(hwnd, 32065, usize::from(value.graph.network_mib));
        self.write_item(hwnd);
        self.updating.set(false);
    }
    fn read(&self, hwnd: HWND) -> Result<Appearance, String> {
        let mut value = self.draft.borrow().clone();
        let invalid =
            || l10n::text("ui.check_the_font_size_colors_spacing_and_graph_range").to_owned();
        value.font.face = Self::text(hwnd, 32000);
        value.font.points = Self::text(hwnd, 32001).parse().map_err(|_| invalid())?;
        value.font.style = 0;
        for (bit, id) in [32002, 32003, 32004, 32005].into_iter().enumerate() {
            if Self::checked(hwnd, id) {
                value.font.style |= 1 << bit;
            }
        }
        let item = self.selected.get();
        value.items[item].label = Self::checked(hwnd, 32011).then(|| Self::text(hwnd, 32012));
        value.colors.items[item] = [
            parse_rgb(&Self::text(hwnd, 32013)).ok_or_else(invalid)?,
            parse_rgb(&Self::text(hwnd, 32014)).ok_or_else(invalid)?,
        ];
        value.colors.background = parse_rgb(&Self::text(hwnd, 32029)).ok_or_else(invalid)?;
        value.colors.transparent = parse_rgb(&Self::text(hwnd, 32030)).ok_or_else(invalid)?;
        value.colors.graph = parse_rgb(&Self::text(hwnd, 32031)).ok_or_else(invalid)?;
        value.colors.per_item = Self::checked(hwnd, 32023);
        value.follow_system = Self::checked(hwnd, 32024);
        value.auto_save_preset = Self::checked(hwnd, 32027);
        value.graph_follow_system = Self::checked(hwnd, 32028);
        value.selected_preset = u8::try_from(Self::selected(hwnd, 32020)).map_err(|_| invalid())?;
        value.dark_preset = u8::try_from(Self::selected(hwnd, 32025)).map_err(|_| invalid())?;
        value.light_preset = u8::try_from(Self::selected(hwnd, 32026)).map_err(|_| invalid())?;
        value.format.speed = Self::selected(hwnd, 32040)
            .checked_sub(1)
            .and_then(|index| SpeedUnit::ALL.get(index))
            .copied();
        value.format.memory = match Self::selected(hwnd, 32041) {
            1 => MemoryFormat::Percent,
            2 => MemoryFormat::Used,
            3 => MemoryFormat::Available,
            _ => MemoryFormat::Inherit,
        };
        value.format.short = Self::checked(hwnd, 32042);
        value.format.hide_unit = Self::checked(hwnd, 32043);
        value.format.hide_percent = Self::checked(hwnd, 32044);
        value.format.space = Self::checked(hwnd, 32045);
        value.layout.horizontal = Self::checked(hwnd, 32050);
        value.layout.right_align = Self::checked(hwnd, 32051);
        value.layout.digits = Self::text(hwnd, 32052).parse().map_err(|_| invalid())?;
        value.layout.item_space = Self::text(hwnd, 32053).parse().map_err(|_| invalid())?;
        value.layout.vertical_margin = Self::text(hwnd, 32054).parse().map_err(|_| invalid())?;
        value.layout.offset_left = Self::text(hwnd, 32055).parse().map_err(|_| invalid())?;
        value.layout.offset_top = Self::text(hwnd, 32056).parse().map_err(|_| invalid())?;
        value.graph.utilization = Self::checked(hwnd, 32060);
        value.graph.network = Self::checked(hwnd, 32061);
        value.graph.scrolling = Self::checked(hwnd, 32062);
        value.graph.dashed_box = Self::checked(hwnd, 32063);
        value.graph.network_max = Self::text(hwnd, 32064).parse().map_err(|_| invalid())?;
        value.graph.network_mib = Self::selected(hwnd, 32065) == 1;
        value.validate().map_err(|error| error.to_string())?;
        Ok(value)
    }
    fn command(&self, hwnd: HWND, wp: WPARAM) {
        if self.updating.get() {
            return;
        }
        let id = wp.0 & 0xffff;
        if id == usize::try_from(STATUS).unwrap_or(0) {
            return;
        }
        if id == CLOSE {
            // SAFETY: hiding the owned dialog does not release or invalidate its state.
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            return;
        }
        let mut windows_error = None;
        let result = (|| -> Result<(), String> {
            let mut value = self.read(hwnd)?;
            if id == ITEM {
                self.draft.replace(value);
                self.selected.set(Self::selected(hwnd, 32010).min(8));
                self.updating.set(true);
                self.write_item(hwnd);
                self.updating.set(false);
            } else {
                if id == PRESET_APPLY {
                    value
                        .apply_preset(usize::from(value.selected_preset))
                        .map_err(|error| error.to_string())?;
                }
                if id == PRESET_SAVE {
                    value.presets[usize::from(value.selected_preset)] = value.colors.clone();
                }
                if id == APPLY {
                    if value.auto_save_preset {
                        let index = if value.follow_system {
                            if self.theme.get().light {
                                value.light_preset
                            } else {
                                value.dark_preset
                            }
                        } else {
                            value.selected_preset
                        };
                        value.presets[usize::from(index)] = value.colors.clone();
                    }
                    AppearanceStore::new(&self.root)
                        .save(&value)
                        .map_err(|error| {
                            windows_error = traffic_monitor_rs::history::windows_error(&error);
                            error.to_string()
                        })?;
                    self.saved.replace(value.clone());
                    // SAFETY: the asynchronous parent action carries no borrowed pointers.
                    unsafe {
                        let _ = PostMessageW(
                            Some(self.parent),
                            WM_COMMAND,
                            WPARAM(usize::from(APPEARANCE_CHANGED)),
                            LPARAM(0),
                        );
                    }
                    Self::status(hwnd, l10n::text("ui.taskbar_appearance_applied_and_saved"));
                }
                self.draft.replace(value);
                if id == PRESET_APPLY || id == PRESET_SAVE {
                    self.write_all(hwnd);
                }
            }
            let preview = self.preview();
            if let Some(frame) = preview.taskbar_frame() {
                self.history.borrow_mut().observe(frame);
            }
            self.refresh_preview(false);
            Ok(())
        })();
        if let Err(error) = result {
            Self::status(hwnd, &error);
            if matches!(id, APPLY | PRESET_APPLY | PRESET_SAVE) {
                let log = self.log.borrow().clone();
                if let Some(log) = log {
                    let _ = log.borrow_mut().record(Event {
                        level: Level::Error,
                        module: "taskbar_appearance",
                        operation: if id == APPLY { "save" } else { "preset" },
                        result: "failed",
                        windows_error,
                        details: &error,
                    });
                }
            }
        }
    }
    fn layout(&self, hwnd: HWND) {
        let Ok(_context) = DpiContext::enter() else {
            return;
        };
        // SAFETY: this dialog is live and owned by the current UI thread.
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);
        let scale = |value: i32| value * i32::try_from(dpi).unwrap_or(96) / 96;
        let font = traffic_monitor_rs::native_ui_font::create_message_font(dpi).unwrap_or_default();
        let controls = self.controls.borrow().clone();
        for (control, bounds) in controls {
            // SAFETY: handles/layout are copied before dispatch; the replacement font stays live.
            unsafe {
                let _ = MoveWindow(
                    control,
                    scale(bounds.left),
                    scale(bounds.top),
                    scale(bounds.right - bounds.left),
                    scale(bounds.bottom - bounds.top),
                    true,
                );
                if !font.is_invalid() {
                    SendMessageW(
                        control,
                        WM_SETFONT,
                        Some(WPARAM(font.0 as usize)),
                        Some(LPARAM(1)),
                    );
                }
            }
        }
        let preview = self.preview_window.borrow().clone();
        if let Some(preview) = preview {
            let bounds = PREVIEW_BOUNDS_DIP;
            if let Err(error) = preview.set_bounds(
                RECT {
                    left: scale(bounds.left),
                    top: scale(bounds.top),
                    right: scale(bounds.right),
                    bottom: scale(bounds.bottom),
                },
                dpi,
            ) {
                tracing::warn!(%error, "native appearance preview layout failed");
            }
        }
        if !font.is_invalid() {
            let old = self.font.replace(font);
            if !old.is_invalid() {
                // SAFETY: every owned child now uses the replacement font, or the original stock font.
                unsafe {
                    let _ = DeleteObject(old.into());
                }
            }
        }
    }
}
fn rgb(color: u32) -> String {
    format!(
        "#{:02X}{:02X}{:02X}",
        color & 255,
        (color >> 8) & 255,
        (color >> 16) & 255
    )
}
fn parse_rgb(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 {
        return None;
    }
    let rgb = u32::from_str_radix(text, 16).ok()?;
    Some((rgb >> 16) & 255 | rgb & 0xff00 | (rgb & 255) << 16)
}
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: state is boxed by the wrapper before creation and cleared before handle reuse.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        if pointer.is_null() {
            return DefWindowProcW(hwnd, message, wp, lp);
        }
        let state = &*pointer;
        match message {
            WM_COMMAND => {
                state.command(hwnd, wp);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_SIZE => {
                state.layout(hwnd);
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let bounds = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
                bounds.ptMinTrackSize.x = 1000 * dpi / 96;
                bounds.ptMinTrackSize.y = 660 * dpi / 96;
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let rect = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    rect.left,
                    rect.top,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                state.layout(hwnd);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                state.preview_window.borrow_mut().take();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                DefWindowProcW(hwnd, message, wp, lp)
            }
            _ => DefWindowProcW(hwnd, message, wp, lp),
        }
    }
}
