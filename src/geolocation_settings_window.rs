//! Modeless database controls. The desktop keeps the updater alive while this window is hidden.
#![allow(
    unsafe_code,
    reason = "owned native window, controls, DPI context and font"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    io,
    path::PathBuf,
    rc::Rc,
    time::SystemTime,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level, RunLog},
    geolocation::{
        GeoSettings,
        update::{FamilyUpdate, GeoUpdateManager, GeoUpdateSettings, GeoUpdateStatus, UpdatePhase},
    },
    localization::{format as localized, text as tr},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, CreateFontIndirectW, DeleteObject, HBRUSH, HFONT, LOGFONTW},
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CREATESTRUCTW, CW_USEDEFAULT,
                CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, ES_AUTOVSCROLL,
                ES_MULTILINE, ES_NUMBER, ES_READONLY, GWLP_USERDATA, GetClientRect, GetDlgItem,
                GetWindowLongPtrW, GetWindowTextW, HMENU, IDC_ARROW, IsDialogMessageW, IsWindow,
                LoadCursorW, MINMAXINFO, MSG, MoveWindow, RegisterClassW, SW_HIDE, SW_RESTORE,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
                SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DPICHANGED, WM_GETMINMAXINFO, WM_NCCREATE,
                WM_NCDESTROY, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_BORDER, WS_CHILD,
                WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_GEO_DATABASE: u16 = 42600;
const SAVE: usize = 42601;
const UPDATE: usize = 42602;
const ENABLED: i32 = 3600;
const DAYS: i32 = 3601;
const PROXY: i32 = 3602;
const STATUS: i32 = 3603;
const DAYS_LABEL: i32 = 3604;
const PROXY_LABEL: i32 = 3605;
const HELP: i32 = 3606;
type Owner = Rc<RefCell<Option<GeoUpdateManager>>>;
struct Dpi(DPI_AWARENESS_CONTEXT);
impl Dpi {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: captures and changes only this thread's awareness until the scoped guard is dropped.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for Dpi {
    fn drop(&mut self) {
        // SAFETY: restores the context captured on this UI thread.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
struct State {
    root: PathBuf,
    owner: Owner,
    log: RefCell<Option<Rc<RefCell<RunLog>>>>,
    feedback: RefCell<String>,
    rendered: RefCell<String>,
    observed: RefCell<Option<GeoUpdateSettings>>,
    dpi: Cell<u32>,
    font: Cell<HFONT>,
}
pub struct GeoDatabaseWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl GeoDatabaseWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "native resource creation is kept next to its stable state owner"
    )]
    pub fn create(parent: HWND, root: PathBuf, owner: Owner) -> windows::core::Result<Self> {
        let _dpi = Dpi::enter()?;
        let state = Box::new(State {
            root,
            owner,
            log: RefCell::new(None),
            feedback: RefCell::new(String::new()),
            rendered: RefCell::new(String::new()),
            observed: RefCell::new(None),
            dpi: Cell::new(96),
            font: Cell::new(HFONT::default()),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("TrafficMonitorRs.GeoDatabaseSettings.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: system cursor is shared and not destroyed by this owner.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: class/callback are static; the box remains stable until after HWND destruction.
        let title = wide(tr("ui.trafficmonitor_rust_geolocation_databases"));
        let hwnd = unsafe {
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                640,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        for (id, class, text, style) in [
            (
                ENABLED,
                "BUTTON",
                tr("ui.enable_geolocation_and_database_updates"),
                BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0,
            ),
            (DAYS_LABEL, "STATIC", tr("ui.update_interval_1_365_days"), 0),
            (
                DAYS,
                "EDIT",
                "7",
                ES_NUMBER as u32 | ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
            ),
            (
                PROXY_LABEL,
                "STATIC",
                tr("ui.download_proxy_leave_blank_for_a_direct_connection_http_socks5_socks5h"),
                0,
            ),
            (
                PROXY,
                "EDIT",
                "",
                ES_AUTOHSCROLL as u32 | WS_BORDER.0 | WS_TABSTOP.0,
            ),
            (
                i32::try_from(SAVE).expect("control id"),
                "BUTTON",
                tr("ui.save_settings"),
                WS_TABSTOP.0,
            ),
            (
                i32::try_from(UPDATE).expect("control id"),
                "BUTTON",
                tr("ui.save_and_update_now"),
                WS_TABSTOP.0,
            ),
            (
                HELP,
                "STATIC",
                tr(
                    "ui.updates_every_7_days_by_default_downloads_missing_databases_on_first_use_existing_readab",
                ),
                0,
            ),
            (
                STATUS,
                "EDIT",
                "",
                ES_MULTILINE as u32
                    | ES_READONLY as u32
                    | ES_AUTOVSCROLL as u32
                    | WS_VSCROLL.0
                    | WS_BORDER.0
                    | WS_TABSTOP.0,
            ),
        ] {
            let class = wide(class);
            let text = wide(tr(text));
            // SAFETY: strings are copied synchronously; all children are owned by this same-thread HWND.
            unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    PCWSTR(class.as_ptr()),
                    PCWSTR(text.as_ptr()),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                    0,
                    0,
                    1,
                    1,
                    Some(hwnd),
                    Some(HMENU(
                        usize::try_from(id).expect("positive control id") as *mut _
                    )),
                    None,
                    None,
                )?;
            }
        }
        // SAFETY: window is live and owned; only the input limit and initial physical size are changed.
        unsafe {
            SendMessageW(
                GetDlgItem(Some(hwnd), PROXY)?,
                windows::Win32::UI::Controls::EM_SETLIMITTEXT,
                Some(WPARAM(511)),
                None,
            );
            window.state.dpi.set(GetDpiForWindow(hwnd).max(96));
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                window.state.scale(760),
                window.state.scale(640),
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
            )?;
        }
        window.state.apply_font(hwnd);
        window.state.layout(hwnd);
        window.load_fields();
        window.refresh();
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(window)
    }
    #[allow(
        dead_code,
        reason = "desktop attaches the run log; standalone settings fixtures may omit it"
    )]
    pub fn set_log(&self, log: Rc<RefCell<RunLog>>) {
        self.state.log.replace(Some(log));
    }
    fn load_fields(&self) {
        let active = self
            .state
            .owner
            .borrow()
            .as_ref()
            .map(|manager| manager.settings().clone());
        let loaded = active.map_or_else(|| GeoUpdateSettings::load(&self.state.root), Ok);
        let settings = match loaded {
            Ok(settings) => settings,
            Err(error) => {
                self.state.feedback.replace(localized(
                    "ui.cannot_read_database_settings",
                    &[&error.to_string()],
                ));
                GeoUpdateSettings {
                    enabled: GeoSettings::load(&self.state.root).is_ok_and(|value| value.enabled),
                    ..GeoUpdateSettings::default()
                }
            }
        };
        self.state.observed.replace(Some(settings.clone()));
        // SAFETY: initialized UI controls copy the scalar state and terminated text synchronously.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), ENABLED) {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(settings.enabled))),
                    None,
                );
            }
        }
        set_child(self.hwnd, DAYS, &settings.update_days.to_string());
        set_child(self.hwnd, PROXY, &settings.proxy);
    }
    pub fn refresh(&self) {
        self.state.render(self.hwnd);
    }
    #[allow(
        dead_code,
        reason = "the desktop reports initialization failures; direct fixtures may omit it"
    )]
    pub fn result(&self, message: &str) {
        self.state.feedback.replace(message.into());
        self.refresh();
    }
    pub fn show(&self) {
        self.load_fields();
        self.refresh();
        // SAFETY: the window belongs to this UI thread and remains owned for the call.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    #[allow(
        dead_code,
        reason = "the desktop message loop uses keyboard navigation; direct fixtures may omit it"
    )]
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: live owned modeless window and a message from its UI loop.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for GeoDatabaseWindow {
    fn drop(&mut self) {
        // SAFETY: the boxed State outlives synchronous native destruction and font detachment.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
            if !self.state.font.get().is_invalid() {
                let _ = DeleteObject(self.state.font.get().into());
            }
        }
    }
}
impl State {
    fn scale(&self, value: i32) -> i32 {
        value * i32::try_from(self.dpi.get()).unwrap_or(96) / 96
    }
    fn layout(&self, hwnd: HWND) {
        let mut rect = RECT::default();
        // SAFETY: the UI owns all controls; no RefCell borrow crosses native layout/reentry.
        unsafe {
            if GetClientRect(hwnd, &raw mut rect).is_err() || rect.right == 0 || rect.bottom == 0 {
                return;
            }
            let margin = self.scale(16);
            let width = (rect.right - margin * 2).max(1);
            for (id, x, y, w, h) in [
                (ENABLED, margin, self.scale(16), width, self.scale(30)),
                (
                    DAYS_LABEL,
                    margin,
                    self.scale(58),
                    self.scale(264),
                    self.scale(28),
                ),
                (
                    DAYS,
                    self.scale(286),
                    self.scale(58),
                    self.scale(90),
                    self.scale(28),
                ),
                (PROXY_LABEL, margin, self.scale(102), width, self.scale(38)),
                (PROXY, margin, self.scale(144), width, self.scale(28)),
                (
                    i32::try_from(SAVE).expect("id"),
                    margin,
                    self.scale(190),
                    self.scale(145),
                    self.scale(32),
                ),
                (
                    i32::try_from(UPDATE).expect("id"),
                    self.scale(178),
                    self.scale(190),
                    self.scale(200),
                    self.scale(32),
                ),
                (HELP, margin, self.scale(236), width, self.scale(88)),
                (
                    STATUS,
                    margin,
                    self.scale(336),
                    width,
                    (rect.bottom - self.scale(352)).max(self.scale(40)),
                ),
            ] {
                if let Ok(control) = GetDlgItem(Some(hwnd), id) {
                    let _ = MoveWindow(control, x, y, w, h, true);
                }
            }
        }
    }
    fn apply_font(&self, hwnd: HWND) {
        let mut description = LOGFONTW {
            lfHeight: -self.scale(12),
            ..Default::default()
        };
        for (target, character) in description
            .lfFaceName
            .iter_mut()
            .zip("Segoe UI".encode_utf16())
        {
            *target = character;
        }
        // SAFETY: initialized LOGFONT and live controls; the prior owned font is deleted only after detachment.
        unsafe {
            let font = CreateFontIndirectW(&raw const description);
            if font.is_invalid() {
                return;
            }
            for id in [
                ENABLED,
                DAYS,
                PROXY,
                STATUS,
                DAYS_LABEL,
                PROXY_LABEL,
                HELP,
                i32::try_from(SAVE).expect("id"),
                i32::try_from(UPDATE).expect("id"),
            ] {
                if let Ok(control) = GetDlgItem(Some(hwnd), id) {
                    SendMessageW(
                        control,
                        WM_SETFONT,
                        Some(WPARAM(font.0 as usize)),
                        Some(LPARAM(1)),
                    );
                }
            }
            let previous = self.font.replace(font);
            if !previous.is_invalid() {
                let _ = DeleteObject(previous.into());
            }
        }
    }
    fn record(&self, result: &str, windows_error: Option<i32>, details: &str) {
        let log = self.log.borrow();
        if let Some(log) = log.as_ref() {
            if let Ok(mut log) = log.try_borrow_mut() {
                let _ = log.record(Event {
                    level: if result == "failed" {
                        Level::Warning
                    } else {
                        Level::Info
                    },
                    module: "geolocation-updates",
                    operation: "save_settings",
                    result,
                    windows_error,
                    details,
                });
            }
        }
    }
    fn apply(&self, hwnd: HWND, update: bool) {
        let result = (|| -> io::Result<String> {
            let days = read_child(hwnd, DAYS)?.parse::<u16>().map_err(|_| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    tr("ui.the_update_interval_must_be_1_365_days"),
                )
            })?;
            // SAFETY: synchronous scalar read of this window's checkbox.
            let enabled = unsafe {
                GetDlgItem(Some(hwnd), ENABLED)
                    .is_ok_and(|control| SendMessageW(control, BM_GETCHECK, None, None).0 == 1)
            };
            let settings = GeoUpdateSettings {
                enabled,
                update_days: days,
                proxy: read_child(hwnd, PROXY)?,
            };
            let queued = {
                let mut owner = self.owner.borrow_mut();
                if let Some(manager) = owner.as_mut() {
                    manager.save_settings(settings.clone())?;
                } else {
                    settings.save(&self.root)?;
                    *owner = Some(
                        GeoUpdateManager::start(self.root.clone(), settings.clone()).map_err(
                            |error| {
                                io::Error::other(localized(
                                    "ui.settings_were_saved_but_the_update_worker_could_not_start",
                                    &[&error.to_string()],
                                ))
                            },
                        )?,
                    );
                }
                update
                    && owner
                        .as_mut()
                        .is_some_and(|manager| manager.request_update(SystemTime::now()))
            };
            self.observed.replace(Some(settings.clone()));
            self.record(
                "saved",
                None,
                &format!(
                    "enabled={} update_days={}",
                    settings.enabled, settings.update_days
                ),
            );
            Ok(tr(if update && !enabled {
                "ui.settings_saved_geolocation_is_disabled_no_downloads_will_start"
            } else if queued {
                "ui.settings_saved_updating_databases"
            } else if update {
                "ui.settings_saved_an_update_is_running_or_finishing_try_again_shortly"
            } else {
                "ui.database_settings_saved"
            })
            .into())
        })();
        let feedback = match result {
            Ok(message) => message,
            Err(error) => {
                self.record("failed", error.raw_os_error(), &error.to_string());
                localized("ui.save_or_update_failed", &[&error.to_string()])
            }
        };
        self.feedback.replace(feedback);
        self.render(hwnd);
    }
    fn render(&self, hwnd: HWND) {
        let snapshot = self.owner.borrow().as_ref().map(|manager| {
            (
                manager.settings().clone(),
                manager.status().clone(),
                manager.is_cancelling(),
            )
        });
        let mut text = self.feedback.borrow().clone();
        if let Some((settings, status, cancelling)) = snapshot {
            let changed = self
                .observed
                .borrow()
                .as_ref()
                .is_some_and(|previous| previous.enabled != settings.enabled);
            self.observed.replace(Some(settings.clone()));
            if changed {
                // SAFETY: no model borrow is held while updating the same-thread checkbox.
                unsafe {
                    if let Ok(control) = GetDlgItem(Some(hwnd), ENABLED) {
                        SendMessageW(
                            control,
                            BM_SETCHECK,
                            Some(WPARAM(usize::from(settings.enabled))),
                            None,
                        );
                    }
                }
            }
            if !settings.enabled {
                text.push_str(tr(if cancelling {
                    "ui.geolocation_is_disabled_the_current_transfer_is_stopping_no_further_downloads_will_start"
                } else {
                    "ui.geolocation_is_disabled_downloads_and_geolocation_display_are_disabled"
                }));
            }
            text.push_str(&status_text(&status));
        } else {
            text.push_str(tr(
                "ui.the_updater_is_unavailable_check_and_save_settings_then_try_again_existing_readable_loca",
            ));
        }
        let changed = *self.rendered.borrow() != text;
        if changed {
            self.rendered.replace(text.clone());
            set_child(hwnd, STATUS, &text);
        }
    }
}
pub(crate) fn status_text(status: &GeoUpdateStatus) -> String {
    let mut text = String::new();
    for family in [&status.ipv4, &status.ipv6] {
        let availability = if family.available {
            tr("ui.current_database_is_available")
        } else if family.database_error.is_none()
            && matches!(
                family.phase,
                UpdatePhase::Idle | UpdatePhase::Checking | UpdatePhase::Disabled
            )
        {
            tr("ui.database_has_not_been_checked")
        } else {
            tr("ui.no_usable_database")
        };
        let phase = match family.phase {
            UpdatePhase::Idle => tr("ui.waiting_to_check"),
            UpdatePhase::Checking => tr("ui.checking"),
            UpdatePhase::Downloading => tr("ui.downloading_2"),
            UpdatePhase::Current => tr("ui.not_due_for_an_update"),
            UpdatePhase::Updated => tr("ui.update_succeeded"),
            UpdatePhase::Failed => tr("ui.update_failed"),
            UpdatePhase::Disabled => tr("ui.disabled_3"),
        };
        text.push_str(&localized(
            "ui.message_5",
            &[family.family.name(), tr(availability), tr(phase)],
        ));
        if let Some(source) = &family.source {
            text.push_str(&localized("ui.source", &[source]));
        }
        append_failure(&mut text, family);
    }
    text
}
fn append_failure(text: &mut String, family: &FamilyUpdate) {
    if let Some(error) = &family.update_error {
        text.push_str(&localized("ui.update_detail", &[&error.to_string()]));
    }
    if let Some(error) = &family.database_error {
        text.push_str(&localized("ui.local_database", &[&error.to_string()]));
    }
}
fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
fn set_child(hwnd: HWND, id: i32, value: &str) {
    let value = wide(value); // SAFETY: owned parent/control and terminated text copied synchronously.
    unsafe {
        if let Ok(control) = GetDlgItem(Some(hwnd), id) {
            let _ = SetWindowTextW(control, PCWSTR(value.as_ptr()));
        }
    }
}
fn read_child(hwnd: HWND, id: i32) -> io::Result<String> {
    let mut buffer = [0; 512];
    // SAFETY: the buffer is writable and bounded; the control is owned by this UI thread.
    let length = unsafe {
        GetWindowTextW(
            GetDlgItem(Some(hwnd), id).map_err(io::Error::other)?,
            &mut buffer,
        )
    };
    String::from_utf16(&buffer[..usize::try_from(length).unwrap_or(0)])
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))
}
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: NCCREATE receives this owner's stable boxed State; NCDESTROY clears it before release.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        if let Some(state) = pointer.as_ref() {
            match message {
                WM_COMMAND if wp.0 & 0xffff == SAVE || wp.0 & 0xffff == UPDATE => {
                    state.apply(hwnd, wp.0 & 0xffff == UPDATE);
                    return LRESULT(0);
                }
                WM_SIZE => {
                    state.layout(hwnd);
                    return LRESULT(0);
                }
                WM_GETMINMAXINFO => {
                    if let Some(info) = (lp.0 as *mut MINMAXINFO).as_mut() {
                        info.ptMinTrackSize.x = state.scale(640);
                        info.ptMinTrackSize.y = state.scale(560);
                    }
                    return LRESULT(0);
                }
                WM_DPICHANGED => {
                    state
                        .dpi
                        .set(u32::try_from(wp.0 & 0xffff).unwrap_or(96).max(96));
                    if let Some(rect) = (lp.0 as *const RECT).as_ref() {
                        let _ = SetWindowPos(
                            hwnd,
                            None,
                            rect.left,
                            rect.top,
                            rect.right - rect.left,
                            rect.bottom - rect.top,
                            SWP_NOACTIVATE | SWP_NOZORDER,
                        );
                    }
                    state.apply_font(hwnd);
                    state.layout(hwnd);
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return LRESULT(0);
                }
                WM_NCDESTROY => {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
