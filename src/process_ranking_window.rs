//! Fixed-size Top 5 view. The desktop feeds one shared ranking; visibility owns no lease.
#![allow(unsafe_code, reason = "audited UI-thread Win32/GDI ownership boundary")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::{
    display_settings::NetworkUnit,
    process_icons::ProcessIconCache,
    process_monitor::{CaptureState, Direction},
    process_ranking::{ProcessRanking, ProcessRankingSettings, RankingColorMode},
    ranking_interactions::{
        HoverCardBridge, PopupAvoidance, RankingInteraction, popup_layout_dpi, popup_position,
    },
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW,
            COLOR_WINDOWTEXT, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
            CreateSolidBrush, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE,
            DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW,
            GetSysColor, GetSysColorBrush, GetTextExtentPoint32W, HBRUSH, HDC, HFONT,
            InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
            MonitorFromWindow, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkColor,
            SetBkMode, SetTextColor, TRANSPARENT,
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CREATESTRUCTW, CW_USEDEFAULT,
                CreateWindowExW, DI_NORMAL, DefWindowProcW, DestroyWindow, DrawIconEx,
                GWLP_USERDATA, GetClientRect, GetDlgItem, GetWindowLongPtrW, GetWindowRect, HICON,
                HMENU, HWND_TOPMOST, IDC_ARROW, IDI_APPLICATION, IsDialogMessageW, IsWindow,
                LoadCursorW, LoadIconW, MSG, PostMessageW, RegisterClassW, SW_HIDE,
                SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU,
                WM_CTLCOLORBTN, WM_DPICHANGED, WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY, WM_PAINT,
                WM_SETFONT, WM_SETTINGCHANGE, WM_THEMECHANGED, WNDCLASSW, WS_CHILD,
                WS_CLIPCHILDREN, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, WS_TABSTOP,
                WS_VISIBLE,
            },
        },
    },
    core::{PCWSTR, w},
};
#[path = "process_ranking_window/interactions.rs"]
mod interactions;
#[path = "process_ranking_window/options.rs"]
mod options;
pub use options::OPEN_RANKING_OPTIONS;
pub const APPLY_PROCESS_THEME: u16 = 42403;

pub const OPEN_PROCESS_RANKING: u16 = 41800;
const SHOW_NAMES: u16 = 41801;
const CLOSE: u16 = 41802;
const DETAILS: u16 = 41803;
const CLASS: PCWSTR = w!("TrafficMonitorRs.ProcessRanking.v1");

struct Font(HFONT);
#[cfg(test)]
thread_local! { static FAIL_THEME_BRUSH: Cell<bool> = const { Cell::new(false) }; }
/// Private native fixture seam: fail only this view's new theme-brush allocations.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "only the focused theme-failure native fixture uses this seam"
)]
pub fn with_theme_brush_failure_for_test<T>(operation: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            FAIL_THEME_BRUSH.set(self.0);
        }
    }
    let _reset = Reset(FAIL_THEME_BRUSH.replace(true));
    operation()
}
struct Brush(HBRUSH);
impl Brush {
    fn new(color: u32) -> windows::core::Result<Self> {
        #[cfg(test)]
        if FAIL_THEME_BRUSH.get() {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_OUTOFMEMORY,
                "private theme brush allocation failure",
            ));
        }
        // SAFETY: this owned brush outlives all HWND uses and is never left selected in a DC.
        let brush = unsafe { CreateSolidBrush(COLORREF(color)) };
        if brush.is_invalid() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(brush))
        }
    }
}
impl Drop for Brush {
    fn drop(&mut self) {
        // SAFETY: synchronous brush uses never retain a DC selection; fallback or final teardown
        // drops this owned brush only after those calls return.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}
struct DpiContext(DPI_AWARENESS_CONTEXT);
impl DpiContext {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: changes only this UI thread; Drop restores its exact previous context.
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
        // SAFETY: restores the context saved on this same thread.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: owned font is no longer selected in a DC or used by a live control.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}
struct State {
    parent: HWND,
    model: Rc<RefCell<ProcessRanking>>,
    preferences: Rc<RefCell<ProcessRankingSettings>>,
    root: PathBuf,
    unit: Cell<NetworkUnit>,
    status: RefCell<String>,
    preference_error: RefCell<String>,
    visible: Cell<bool>,
    icons: RefCell<Option<ProcessIconCache>>,
    default_icon: HICON,
    names: Cell<HWND>,
    dpi: Cell<u32>,
    monitor_dpi: Cell<u32>,
    font: RefCell<Font>,
    dark: Cell<bool>,
    theme_brushes: Option<[Brush; 2]>,
    theme_error: Option<String>,
    interaction: RefCell<traffic_monitor_rs::ranking_interactions::RankingInteraction>,
    anchor: Cell<Option<interactions::Anchor>>,
    avoidance: RefCell<traffic_monitor_rs::ranking_interactions::PopupAvoidance>,
    native_tip: RefCell<Option<interactions::NativeTip>>,
    options: RefCell<Option<options::RankingOptionsWindow>>,
    hover_card: RefCell<Option<HoverCardBridge>>,
}
pub struct ProcessRankingWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl ProcessRankingWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "allocate native view and controls in ownership order before exposing the window"
    )]
    pub fn create(
        parent: HWND,
        model: Rc<RefCell<ProcessRanking>>,
        preferences: Rc<RefCell<ProcessRankingSettings>>,
        root: PathBuf,
    ) -> windows::core::Result<Self> {
        let _dpi_context = DpiContext::enter()?;
        // SAFETY: reads this UI thread's owned parent; font and shared system resources are distinct.
        let dpi = unsafe { GetDpiForWindow(parent) }.max(96);
        let font = Font(unsafe {
            CreateFontW(
                -scale(13, dpi),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        });
        if font.0.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        let theme_brushes =
            Brush::new(0x00f9_f9f9).and_then(|light| Ok([light, Brush::new(0x0020_2020)?]));
        let theme_error = theme_brushes.as_ref().err().map(ToString::to_string);
        let state = Box::new(State {
            parent,
            model,
            preferences,
            root,
            unit: Cell::new(NetworkUnit::Kibibytes),
            status: RefCell::new(String::new()),
            preference_error: RefCell::new(String::new()),
            visible: Cell::new(false),
            icons: RefCell::new(ProcessIconCache::start().ok()),
            // SAFETY: system icon is borrowed and must not be destroyed by this view.
            default_icon: unsafe { LoadIconW(None, IDI_APPLICATION)? },
            names: Cell::new(HWND::default()),
            dpi: Cell::new(dpi),
            monitor_dpi: Cell::new(dpi),
            font: RefCell::new(font),
            dark: Cell::new(false),
            theme_brushes: theme_brushes.ok(),
            theme_error,
            interaction: RefCell::new(RankingInteraction::default()),
            anchor: Cell::new(None),
            avoidance: RefCell::new(PopupAvoidance::default()),
            native_tip: RefCell::new(None),
            options: RefCell::new(None),
            hover_card: RefCell::new(None),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: CLASS,
            // SAFETY: shared cursor has process lifetime.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: repeated registration may report class-already-exists; the same static procedure is used.
        unsafe { RegisterClassW(&raw const class) };
        // SAFETY: Box address remains stable until the owned HWND is destroyed.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                PCWSTR(
                    l10n::text("ui.trafficmonitor_rust_top_5_processes")
                        .encode_utf16()
                        .chain(Some(0))
                        .collect::<Vec<_>>()
                        .as_ptr(),
                ),
                WS_POPUP | WS_CLIPCHILDREN,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                scale(650, dpi),
                scale(620, dpi),
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let mut window = Self { hwnd, state };
        window.state.names.set(child(
            hwnd,
            l10n::text("ui.show_process_names_in_the_taskbar"),
            SHOW_NAMES,
            [18, 510, 260, 30],
            dpi,
            WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            window.state.font.borrow().0,
        )?);
        child(
            hwnd,
            l10n::text("ui.options_3"),
            OPEN_RANKING_OPTIONS,
            [280, 510, 75, 30],
            dpi,
            WINDOW_STYLE::default(),
            window.state.font.borrow().0,
        )?;
        child(
            hwnd,
            l10n::text("ui.details_3"),
            DETAILS,
            [365, 510, 115, 30],
            dpi,
            WINDOW_STYLE::default(),
            window.state.font.borrow().0,
        )?;
        child(
            hwnd,
            l10n::text("ui.close"),
            CLOSE,
            [495, 510, 115, 30],
            dpi,
            WINDOW_STYLE::default(),
            window.state.font.borrow().0,
        )?;
        // SAFETY: control belongs to this view; checked state is scalar.
        unsafe {
            SendMessageW(
                window.state.names.get(),
                BM_SETCHECK,
                Some(WPARAM(usize::from(
                    window.state.preferences.borrow().show_process_name,
                ))),
                None,
            )
        };
        window
            .state
            .layout(window.hwnd, unsafe { GetDpiForWindow(window.hwnd) }.max(96))?;
        window
            .state
            .native_tip
            .replace(Some(interactions::NativeTip::create(parent)?));
        // SAFETY: disable visual styles only on the owned checkbox so its native
        // CTLCOLOR text/background use this view's readable palette on Windows 10/11.
        unsafe {
            if let Err(error) = windows::Win32::UI::Controls::SetWindowTheme(
                window.state.names.get(),
                w!(""),
                w!(""),
            ) {
                window.state.theme_brushes = None;
                window.state.theme_error = Some(error.to_string());
            }
        }
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(window)
    }
    pub fn show(&self) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        self.state.visible.set(true);
        if !self.state.interaction.borrow().visible() {
            self.state.interaction.borrow_mut().click(true);
        }
        self.state.update_icons();
        // SAFETY: retained window belongs to this thread; no mutable borrow crosses these calls.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    /// Show beside an owned native anchor without activating an unrelated input window.
    pub fn show_anchored(&self, anchor: HWND) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let mut bounds = RECT::default();
        // SAFETY: native handle and writable output; work area belongs to the anchor monitor.
        unsafe {
            GetWindowRect(anchor, &raw mut bounds)?;
        }
        self.state.anchor.set(Some(interactions::Anchor {
            target: traffic_monitor_rs::ranking_interactions::RankingTarget::Floating,
            hwnd: anchor,
            bounds,
        }));
        self.show_at(bounds)
    }
    fn show_at(&self, bounds: RECT) -> windows::core::Result<()> {
        if let Some(card) = self.state.hover_card.borrow().as_ref() {
            if !self.state.interaction.borrow().visible() {
                self.state.interaction.borrow_mut().click(true);
            }
            self.state.visible.set(true);
            card.show(bounds, self.state.interaction.borrow().pinned());
            return Ok(());
        }
        let _dpi_context = DpiContext::enter()?;
        // The anchor may itself be DPI-unaware. Move to its monitor first and ask
        // this PMv2 popup for its actual DPI rather than inheriting the parent's 96.
        unsafe {
            if MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST)
                != MonitorFromRect(&raw const bounds, MONITOR_DEFAULTTONEAREST)
            {
                SetWindowPos(
                    self.hwnd,
                    None,
                    bounds.left,
                    bounds.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                )?;
            }
        }
        self.state
            .layout(self.hwnd, unsafe { GetDpiForWindow(self.hwnd) }.max(96))?;
        self.state.place(self.hwnd, bounds)?;
        self.show();
        Ok(())
    }
    pub fn show_direction(&self, direction: Direction) {
        let title = l10n::text(if direction == Direction::Upload {
            "ui.trafficmonitor_rust_top_5_process_uploads_downloads"
        } else {
            "ui.trafficmonitor_rust_top_5_process_downloads_uploads"
        })
        .encode_utf16()
        .chain(Some(0))
        .collect::<Vec<_>>();
        // SAFETY: static title copied synchronously into this owned window.
        let _ = unsafe { SetWindowTextW(self.hwnd, PCWSTR(title.as_ptr())) };
        self.show();
    }
    pub fn refresh(&self, unit: NetworkUnit, status: &str) {
        self.state.update_theme();
        self.state.unit.set(unit);
        self.state
            .status
            .replace(status.lines().next().unwrap_or(status).to_owned());
        if self.state.visible.get() && self.state.hover_card.borrow().is_none() {
            self.state.update_icons();
            // SAFETY: invalidation schedules a paint; it does not synchronously borrow state.
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
    }
    /// Switches the presentation backend while retaining the existing hover decisions.
    pub fn set_hover_card(&self, card: Option<HoverCardBridge>) {
        self.dismiss();
        self.state.hover_card.replace(card);
    }
    pub fn set_pinned(&self, pinned: bool) {
        self.state.interaction.borrow_mut().set_pinned(pinned);
        if let Some(card) = self.state.hover_card.borrow().as_ref() {
            let presentation = card.presentation();
            if presentation.visible {
                card.show(
                    presentation.anchor,
                    self.state.interaction.borrow().pinned(),
                );
            }
        }
    }
    pub fn translate_dialog(&self, message: &MSG) -> bool {
        if self
            .state
            .options
            .borrow()
            .as_ref()
            .is_some_and(|window| window.translate_dialog(message))
        {
            return true;
        }
        // SAFETY: same-thread live window and message obtained from its message queue.
        self.state.visible.get() && unsafe { IsDialogMessageW(self.hwnd, message) }.as_bool()
    }
    pub fn show_options(&self) -> windows::core::Result<()> {
        self.state.show_options()
    }
    /// Consume the shared saved preference immediately, independently of sampling/visibility.
    pub fn apply_theme(&self) -> windows::core::Result<()> {
        // SAFETY: retained HWND belongs to this UI thread; no state borrow crosses dispatch.
        if !unsafe { IsWindow(Some(self.hwnd)) }.as_bool() {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_HANDLE,
                l10n::text("ui.the_process_ranking_window_is_unavailable_for_theme_application"),
            ));
        }
        self.state.update_theme();
        unsafe {
            InvalidateRect(Some(self.state.names.get()), None, true).ok()?;
            InvalidateRect(Some(self.hwnd), None, true).ok()?;
        }
        if let Some(error) = &self.state.theme_error {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                error.clone(),
            ));
        }
        Ok(())
    }
}
impl Drop for ProcessRankingWindow {
    fn drop(&mut self) {
        // SAFETY: destroy before dropping Box, font, icons, and control storage.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn place(&self, hwnd: HWND, bounds: RECT) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: physical anchor/monitor metadata and this owned popup's geometry only.
        unsafe {
            GetMonitorInfoW(
                MonitorFromRect(&raw const bounds, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .ok()?;
        }
        let dpi = self.dpi.get();
        let placed = popup_position(
            bounds,
            monitor.rcWork,
            (scale(650, dpi), scale(620, dpi)),
            self.monitor_dpi.get(),
            &interactions::native_tooltips(),
        );
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                placed.left,
                placed.top,
                placed.right - placed.left,
                placed.bottom - placed.top,
                SWP_NOACTIVATE,
            )?;
        }
        Ok(())
    }
    fn show_options(&self) -> windows::core::Result<()> {
        if self.options.borrow().is_none() {
            let window = options::RankingOptionsWindow::create(
                self.parent,
                Rc::clone(&self.preferences),
                self.root.clone(),
            )?;
            self.options.replace(Some(window));
        }
        if let Some(window) = self.options.borrow().as_ref() {
            window.show();
        }
        Ok(())
    }
    fn layout(&self, hwnd: HWND, monitor_dpi: u32) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: read the work area of the owned popup's current anchor monitor.
        unsafe {
            let handle = self.anchor.get().map_or_else(
                || MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
                |anchor| MonitorFromRect(&raw const anchor.bounds, MONITOR_DEFAULTTONEAREST),
            );
            GetMonitorInfoW(handle, &raw mut monitor).ok()?;
        }
        let dpi = popup_layout_dpi(monitor.rcWork, monitor_dpi);
        // Complete fallible layout before publishing a font to any live control.
        let font = Font(unsafe {
            CreateFontW(
                -scale(13, dpi),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        });
        if font.0.is_invalid() {
            return Err(windows::core::Error::from_thread());
        }
        let mut controls = Vec::new();
        for (id, rect) in [
            (SHOW_NAMES, [18, 510, 260, 30]),
            (OPEN_RANKING_OPTIONS, [280, 510, 75, 30]),
            (DETAILS, [365, 510, 115, 30]),
            (CLOSE, [495, 510, 115, 30]),
        ] {
            let [x, y, width, height] = rect;
            let control = unsafe { GetDlgItem(Some(hwnd), i32::from(id))? };
            unsafe {
                SetWindowPos(
                    control,
                    None,
                    scale(x, dpi),
                    scale(y, dpi),
                    scale(width, dpi),
                    scale(height, dpi),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )?;
            }
            controls.push(control);
        }
        unsafe {
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                scale(650, dpi),
                scale(620, dpi),
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        let handle = font.0;
        let previous = self.font.replace(font);
        // SAFETY: the replacement is owned before publication; no fallible operation
        // can drop it while controls use it. The prior font lives until all switch.
        for control in controls {
            unsafe {
                SendMessageW(
                    control,
                    WM_SETFONT,
                    Some(WPARAM(handle.0 as usize)),
                    Some(LPARAM(1)),
                );
            }
        }
        drop(previous);
        self.dpi.set(dpi);
        self.monitor_dpi.set(monitor_dpi);
        self.update_theme();
        Ok(())
    }
    fn update_theme(&self) {
        let mode = self.preferences.borrow().color_mode;
        self.dark.set(mode.is_dark());
    }
    fn theme_colors(&self) -> (u32, u32) {
        if self.theme_brushes.is_none() {
            // SAFETY: reads current Windows colors without allocating or owning resources.
            unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
        } else if self.dark.get() {
            (0x0020_2020, 0x00f0_f0f0)
        } else {
            (0x00f9_f9f9, 0x001e_1e1e)
        }
    }
    fn theme_brush(&self) -> HBRUSH {
        self.theme_brushes.as_ref().map_or_else(
            // SAFETY: Windows owns this borrowed brush; it is never deleted by the view.
            || unsafe { GetSysColorBrush(COLOR_WINDOW) },
            |brushes| brushes[usize::from(self.dark.get())].0,
        )
    }
    fn update_icons(&self) {
        if let Some(cache) = self.icons.borrow_mut().as_mut() {
            cache.poll();
            let model = self.model.borrow();
            for direction in [Direction::Upload, Direction::Download] {
                for row in model.top(direction) {
                    cache.request(&row.identity);
                }
            }
        }
    }
    fn save_preference(&self) {
        let mut candidate = self.preferences.borrow().clone();
        // SAFETY: scalar query to this window's checkbox; no borrowed pointer crosses the call.
        candidate.show_process_name =
            unsafe { SendMessageW(self.names.get(), BM_GETCHECK, None, None) }.0 == 1;
        match candidate.save(&self.root) {
            Ok(()) => {
                self.preferences.replace(candidate);
                self.preference_error
                    .replace(l10n::text("ui.settings_saved").into());
            }
            Err(error) => {
                self.preference_error.replace(l10n::format(
                    "ui.could_not_save_process_ranking_settings",
                    &[&error.to_string()],
                ));
                // SAFETY: restore visible state to the preference actually in effect.
                unsafe {
                    SendMessageW(
                        self.names.get(),
                        BM_SETCHECK,
                        Some(WPARAM(usize::from(
                            self.preferences.borrow().show_process_name,
                        ))),
                        None,
                    )
                };
            }
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "draw both Top 5 sections under one model/cache borrow and matched font selection"
    )]
    fn paint(&self, dc: HDC, bounds: RECT) {
        // SAFETY: caller provides a paint DC/bitmap, and all object selections are restored.
        unsafe {
            let background = self.theme_brush();
            FillRect(dc, &raw const bounds, background);
            let previous = SelectObject(dc, self.font.borrow().0.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(self.theme_colors().1));
            let model = self.model.borrow();
            let state_text = match model.state() {
                CaptureState::Available => {
                    "ui.valid_current_sample_recently_idle_processes_show_zero_rates"
                }
                CaptureState::Interrupted => "ui.sampling_interrupted_current_rates_unavailable",
                CaptureState::Partial => "ui.partial_network_attribution",
                CaptureState::Starting => "ui.starting_process_sampling",
                CaptureState::Idle => {
                    "ui.process_monitoring_is_disabled_enable_it_in_the_collection_service"
                }
                CaptureState::Failed => {
                    "ui.collection_service_unavailable_current_rates_unavailable"
                }
            };
            text(
                dc,
                l10n::text(state_text),
                [18, 12, 612, 25],
                self.dpi.get(),
                DT_LEFT | DT_END_ELLIPSIS,
            );
            text(
                dc,
                &self.status.borrow(),
                [18, 40, 612, 24],
                self.dpi.get(),
                DT_LEFT | DT_END_ELLIPSIS,
            );
            let icons = self.icons.borrow();
            for (direction, y) in [(Direction::Upload, 76), (Direction::Download, 282)] {
                text(
                    dc,
                    l10n::text(if direction == Direction::Upload {
                        "ui.top_5_uploads_2"
                    } else {
                        "ui.top_5_downloads_2"
                    }),
                    [18, y, 612, 28],
                    self.dpi.get(),
                    DT_LEFT,
                );
                let rows = model.top(direction);
                if rows.is_empty() {
                    let empty = if model.state() == CaptureState::Available {
                        l10n::format(
                            "ui.no_recently_active_processes",
                            &[&self.unit.get().format(0.0)],
                        )
                    } else {
                        l10n::text("ui.no_current_valid_rate").to_owned()
                    };
                    text(dc, &empty, [45, y + 34, 565, 28], self.dpi.get(), DT_LEFT);
                }
                for (index, row) in rows.iter().enumerate() {
                    let row_y = y + 32 + i32::try_from(index).expect("Top 5 row") * 32;
                    let icon = icons
                        .as_ref()
                        .and_then(|cache| cache.icon(&row.identity))
                        .unwrap_or(self.default_icon);
                    let _ = DrawIconEx(
                        dc,
                        scale(18, self.dpi.get()),
                        scale(row_y + 6, self.dpi.get()),
                        icon,
                        scale(18, self.dpi.get()),
                        scale(18, self.dpi.get()),
                        0,
                        None,
                        DI_NORMAL,
                    );
                    let rate = self.unit.get().format(row.rate(direction));
                    let mut size = SIZE::default();
                    let _ = GetTextExtentPoint32W(
                        dc,
                        &rate.encode_utf16().collect::<Vec<_>>(),
                        &raw mut size,
                    );
                    let right = scale(610, self.dpi.get());
                    let name_right = (right - size.cx - scale(12, self.dpi.get()))
                        .max(scale(46, self.dpi.get()));
                    let mut name_bounds = RECT {
                        left: scale(46, self.dpi.get()),
                        top: scale(row_y, self.dpi.get()),
                        right: name_right,
                        bottom: scale(row_y + 30, self.dpi.get()),
                    };
                    let name = format!("[{}] {}", row.identity.pid, row.identity.name);
                    DrawTextW(
                        dc,
                        &mut name.encode_utf16().collect::<Vec<_>>(),
                        &raw mut name_bounds,
                        DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                    );
                    let mut rate_bounds = RECT {
                        left: (right - size.cx).max(scale(18, self.dpi.get())),
                        top: name_bounds.top,
                        right,
                        bottom: name_bounds.bottom,
                    };
                    DrawTextW(
                        dc,
                        &mut rate.encode_utf16().collect::<Vec<_>>(),
                        &raw mut rate_bounds,
                        DT_RIGHT | DT_SINGLELINE | DT_VCENTER,
                    );
                }
            }
            text(
                dc,
                &self.preference_error.borrow(),
                [18, 548, 595, 24],
                self.dpi.get(),
                DT_LEFT | DT_END_ELLIPSIS,
            );
            if let Some(error) = &self.theme_error {
                text(
                    dc,
                    &l10n::format(
                        "ui.process_theme_not_applied_using_native_colors_for_now",
                        &[error],
                    ),
                    [18, 576, 595, 24],
                    self.dpi.get(),
                    DT_LEFT | DT_END_ELLIPSIS,
                );
            }
            SelectObject(dc, previous);
        }
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}
fn text(
    dc: HDC,
    value: &str,
    rect: [i32; 4],
    dpi: u32,
    align: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
) {
    // DrawTextW's ellipsis path reads the buffer even for count zero. Rust's
    // empty Vec has a dangling non-null pointer, so omit an empty label.
    if value.is_empty() {
        return;
    }
    let [x, y, width, height] = rect;
    let mut bounds = RECT {
        left: scale(x, dpi),
        top: scale(y, dpi),
        right: scale(x + width, dpi),
        bottom: scale(y + height, dpi),
    };
    // SAFETY: writable text/rectangle buffers live for this synchronous paint call.
    unsafe {
        DrawTextW(
            dc,
            &mut value.encode_utf16().collect::<Vec<_>>(),
            &raw mut bounds,
            align | DT_SINGLELINE | DT_VCENTER,
        );
    }
}
fn child(
    parent: HWND,
    title: &str,
    id: u16,
    rect: [i32; 4],
    dpi: u32,
    style: WINDOW_STYLE,
    font: HFONT,
) -> windows::core::Result<HWND> {
    let title: Vec<_> = title.encode_utf16().chain(Some(0)).collect();
    let [x, y, width, height] = rect;
    // SAFETY: parent is live, text copied, and control ID is an integer.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            PCWSTR(title.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
            scale(x, dpi),
            scale(y, dpi),
            scale(width, dpi),
            scale(height, dpi),
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )?
    };
    // SAFETY: font is owned until after this control is destroyed.
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        )
    };
    Ok(hwnd)
}
#[allow(
    clippy::too_many_lines,
    reason = "keep callback state, native commands, DPI updates and matched paint resources together"
)]
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: OS supplies CREATESTRUCTW containing the stable boxed state.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: pointer is populated only during the live Box/window lifetime.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        // SAFETY: view owner keeps Box alive; handlers use short interior borrows.
        let state = unsafe { &*pointer };
        match message {
            WM_CTLCOLORBTN => {
                // SAFETY: the sending owned child supplies a valid paint DC for this callback.
                unsafe {
                    let dc = HDC(wp.0 as *mut _);
                    let (background, text) = state.theme_colors();
                    SetTextColor(dc, COLORREF(text));
                    SetBkColor(dc, COLORREF(background));
                }
                return LRESULT(state.theme_brush().0 as isize);
            }
            WM_CONTEXTMENU => {
                state.visible.set(false);
                state.interaction.borrow_mut().dismiss();
                if let Some(tip) = state.native_tip.borrow_mut().as_mut() {
                    tip.hide();
                }
                // SAFETY: context menu is owned by the desktop and scalar coordinates are copied.
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let _ = PostMessageW(
                        Some(state.parent),
                        traffic_monitor_rs::taskbar::TASKBAR_MENU_MESSAGE,
                        WPARAM(0),
                        lp,
                    );
                }
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let dpi = u32::try_from(wp.0 & 0xffff).unwrap_or(96).max(96);
                let _ = state.layout(hwnd, dpi);
                if let Some(anchor) = state.anchor.get() {
                    let _ = state.place(hwnd, anchor.bounds);
                }
                unsafe {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                return LRESULT(0);
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                state.update_theme();
                unsafe {
                    let _ = InvalidateRect(Some(state.names.get()), None, true);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            WM_CLOSE => {
                state.visible.set(false);
                state.interaction.borrow_mut().dismiss();
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_COMMAND => {
                match u16::try_from(wp.0 & 0xffff).unwrap_or(0) {
                    OPEN_RANKING_OPTIONS => {
                        if let Err(error) = state.show_options() {
                            state.preference_error.replace(l10n::format(
                                "ui.could_not_open_options",
                                &[&error.to_string()],
                            ));
                        }
                    }
                    SHOW_NAMES => {
                        state.save_preference();
                        unsafe {
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                    CLOSE => {
                        state.visible.set(false);
                        state.interaction.borrow_mut().dismiss();
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                    DETAILS => {
                        state.visible.set(false);
                        state.interaction.borrow_mut().dismiss();
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                        // SAFETY: scalar command to same-thread desktop owner; no lease changes.
                        let _ = unsafe {
                            PostMessageW(Some(state.parent), WM_COMMAND, WPARAM(41700), LPARAM(0))
                        };
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_PAINT => {
                // SAFETY: BeginPaint/EndPaint pair; bitmap/DC selections are restored before deletion.
                unsafe {
                    let mut paint = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &raw mut paint);
                    let mut bounds = RECT::default();
                    let _ = GetClientRect(hwnd, &raw mut bounds);
                    let memory = CreateCompatibleDC(Some(dc));
                    let bitmap =
                        CreateCompatibleBitmap(dc, bounds.right.max(1), bounds.bottom.max(1));
                    if !memory.is_invalid() && !bitmap.is_invalid() {
                        let previous = SelectObject(memory, bitmap.into());
                        state.paint(memory, bounds);
                        let _ = BitBlt(
                            dc,
                            0,
                            0,
                            bounds.right,
                            bounds.bottom,
                            Some(memory),
                            0,
                            0,
                            SRCCOPY,
                        );
                        SelectObject(memory, previous);
                    } else {
                        state.paint(dc, bounds);
                    }
                    if !bitmap.is_invalid() {
                        let _ = DeleteObject(bitmap.into());
                    }
                    if !memory.is_invalid() {
                        let _ = DeleteDC(memory);
                    }
                    let _ = EndPaint(hwnd, &raw const paint);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: unhandled OS message values are forwarded unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
