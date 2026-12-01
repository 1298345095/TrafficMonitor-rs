//! Modeless reminder preferences; owns its settings and threshold state on the UI thread.
#![allow(unsafe_code, reason = "audited native reminder window boundary")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    history::LocalDate,
    monitor::MemoryReading,
    notifications::{Notification, NotificationEngine, NotificationSettings, TrafficUnit},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::WindowsAndMessaging::{
            BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL,
            CBS_DROPDOWNLIST, CREATESTRUCTW, CW_USEDEFAULT, DefWindowProcW, DestroyWindow,
            ES_NUMBER, GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextW, HMENU, IsDialogMessageW,
            IsWindow, MSG, RegisterClassW, SW_HIDE, SW_RESTORE, SendMessageW, SetForegroundWindow,
            SetWindowLongPtrW, SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE,
            WM_COMMAND, WM_NCCREATE, WM_NCDESTROY, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
            WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_NOTIFICATIONS: u16 = 40900;
const SAVE: u16 = 40901;
const TRAFFIC_ENABLED: u16 = 2000;
const TRAFFIC_VALUE: u16 = 2001;
const TRAFFIC_UNIT: u16 = 2002;
const MEMORY_ENABLED: u16 = 2003;
const MEMORY_VALUE: u16 = 2004;
const STATUS: u16 = 2005;

pub struct SettingsEvent {
    pub operation: &'static str,
    pub error: Option<String>,
    pub windows_error: Option<i32>,
}
struct State {
    root: PathBuf,
    engine: RefCell<NotificationEngine>,
    controls: Cell<[HWND; 6]>,
    events: RefCell<Vec<SettingsEvent>>,
}
pub struct NotificationWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl NotificationWindow {
    pub fn create(parent: HWND, root: PathBuf) -> windows::core::Result<Self> {
        let (settings, event) = match NotificationSettings::load(&root) {
            Ok(settings) => (
                settings,
                SettingsEvent {
                    operation: "load_settings",
                    error: None,
                    windows_error: None,
                },
            ),
            Err(error) => (
                NotificationSettings::default(),
                SettingsEvent {
                    operation: "load_settings",
                    error: Some(error.to_string()),
                    windows_error: error.raw_os_error(),
                },
            ),
        };
        let status = event.error.as_ref().map_or_else(
            || l10n::text("ui.reminder_settings_loaded").into(),
            |e| {
                l10n::format(
                    "ui.read_failed_reminders_are_off_and_the_original_file_is_retained",
                    &[e],
                )
            },
        );
        let state = Box::new(State {
            root,
            engine: RefCell::new(
                NotificationEngine::new(settings).expect("loaded or default settings are valid"),
            ),
            controls: Cell::new([HWND::default(); 6]),
            events: RefCell::new(vec![event]),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.Notifications.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: class is registered once; the callback has process lifetime.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // SAFETY: the boxed state is stable until after this owned window is destroyed.
        let hwnd = unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(
                    wide(l10n::text(
                        "ui.trafficmonitor_rust_traffic_and_memory_alerts",
                    ))
                    .as_ptr(),
                ),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                640,
                365,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let owner = Self { hwnd, state };
        owner.create_controls(&status)?;
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(owner)
    }
    #[allow(
        clippy::too_many_lines,
        reason = "keep fixed native settings layout together"
    )]
    fn create_controls(&self, status: &str) -> windows::core::Result<()> {
        let settings = self.state.engine.borrow().settings().clone();
        let mut controls = [HWND::default(); 6];
        let checkbox = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32);
        let edit = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_NUMBER as u32);
        // SAFETY: every control has this live UI-thread parent; creation copies text.
        unsafe {
            controls[0] = control(
                self.hwnd,
                w!("BUTTON"),
                l10n::text("ui.notify_when_today_s_traffic_reaches_the_threshold"),
                checkbox,
                (20, 20, 310, 28),
                TRAFFIC_ENABLED,
            )?;
            controls[1] = control(
                self.hwnd,
                w!("EDIT"),
                &settings.traffic_tip_value.to_string(),
                edit,
                (335, 20, 110, 28),
                TRAFFIC_VALUE,
            )?;
            controls[2] = control(
                self.hwnd,
                w!("COMBOBOX"),
                "",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                (460, 20, 100, 120),
                TRAFFIC_UNIT,
            )?;
            for unit in [w!("MB"), w!("GB")] {
                SendMessageW(
                    controls[2],
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(unit.0 as isize)),
                );
            }
            SendMessageW(
                controls[2],
                CB_SETCURSEL,
                Some(WPARAM(usize::from(
                    settings.traffic_tip_unit == TrafficUnit::Gb,
                ))),
                None,
            );
            controls[3] = control(
                self.hwnd,
                w!("BUTTON"),
                l10n::text("ui.notify_when_memory_usage_reaches_the_threshold"),
                checkbox,
                (20, 65, 310, 28),
                MEMORY_ENABLED,
            )?;
            controls[4] = control(
                self.hwnd,
                w!("EDIT"),
                &settings.memory_tip_value.to_string(),
                edit,
                (335, 65, 110, 28),
                MEMORY_VALUE,
            )?;
            control(
                self.hwnd,
                w!("STATIC"),
                "%",
                WS_CHILD | WS_VISIBLE,
                (460, 65, 60, 28),
                0,
            )?;
            for (hwnd, enabled) in [
                (controls[0], settings.traffic_tip_enable),
                (controls[3], settings.memory_usage_tip_enable),
            ] {
                SendMessageW(hwnd, BM_SETCHECK, Some(WPARAM(usize::from(enabled))), None);
            }
            control(
                self.hwnd,
                w!("STATIC"),
                l10n::text(
                    "ui.traffic_1_32767_1_mb_1024_bytes_1_gb_1024_bytes_memory_1_100_one_reminder_per_crossing_r",
                ),
                WS_CHILD | WS_VISIBLE,
                (20, 110, 580, 80),
                0,
            )?;
            control(
                self.hwnd,
                w!("BUTTON"),
                l10n::text("ui.save_and_apply"),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                (20, 200, 150, 30),
                SAVE,
            )?;
            controls[5] = control(
                self.hwnd,
                w!("STATIC"),
                status,
                WS_CHILD | WS_VISIBLE,
                (20, 245, 580, 65),
                STATUS,
            )?;
        }
        self.state.controls.set(controls);
        Ok(())
    }
    pub fn reload(&self) -> std::io::Result<()> {
        let settings = NotificationSettings::load(&self.state.root)?;
        self.state
            .engine
            .borrow_mut()
            .apply_settings(settings.clone())?;
        let controls = self.state.controls.get();
        // SAFETY: the UI thread owns every live control; text and messages are copied synchronously.
        unsafe {
            for (control, enabled) in [
                (controls[0], settings.traffic_tip_enable),
                (controls[3], settings.memory_usage_tip_enable),
            ] {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(enabled))),
                    None,
                );
            }
            for (control, text) in [
                (controls[1], settings.traffic_tip_value.to_string()),
                (controls[4], settings.memory_tip_value.to_string()),
                (
                    controls[5],
                    l10n::text("ui.imported_settings_loaded_and_applied").into(),
                ),
            ] {
                let text = wide(&text);
                SetWindowTextW(control, PCWSTR(text.as_ptr())).map_err(std::io::Error::other)?;
            }
            SendMessageW(
                controls[2],
                CB_SETCURSEL,
                Some(WPARAM(usize::from(
                    settings.traffic_tip_unit == TrafficUnit::Gb,
                ))),
                None,
            );
        }
        Ok(())
    }
    pub fn show(&self) {
        // SAFETY: this wrapper owns the live UI-thread window.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: a live modeless dialog consumes only its own navigation messages.
        unsafe { IsDialogMessageW(self.hwnd, &raw const *message).as_bool() }
    }
    pub fn evaluate(
        &self,
        date: LocalDate,
        total: Option<u64>,
        memory: MemoryReading,
    ) -> Vec<Notification> {
        self.state.engine.borrow_mut().evaluate(date, total, memory)
    }
    pub fn events(&self) -> Vec<SettingsEvent> {
        self.state.events.borrow_mut().drain(..).collect()
    }
}
impl Drop for NotificationWindow {
    fn drop(&mut self) {
        // SAFETY: the Box outlives destruction; the wrapper owns the window.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn save(&self) {
        let controls = self.controls.get();
        let result = (|| {
            let invalid = || {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    l10n::text("ui.enter_valid_thresholds_traffic_1_32767_memory_1_100"),
                )
            };
            // SAFETY: messages access live controls on this UI thread and contain no borrowed buffers.
            let (traffic_enable, memory_enable, unit) = unsafe {
                (
                    SendMessageW(controls[0], BM_GETCHECK, None, None).0 == 1,
                    SendMessageW(controls[3], BM_GETCHECK, None, None).0 == 1,
                    SendMessageW(controls[2], CB_GETCURSEL, None, None).0,
                )
            };
            let settings = NotificationSettings {
                traffic_tip_enable: traffic_enable,
                traffic_tip_value: read_text(controls[1])
                    .trim()
                    .parse()
                    .map_err(|_| invalid())?,
                traffic_tip_unit: match unit {
                    0 => TrafficUnit::Mb,
                    1 => TrafficUnit::Gb,
                    _ => return Err(invalid()),
                },
                memory_usage_tip_enable: memory_enable,
                memory_tip_value: read_text(controls[4])
                    .trim()
                    .parse()
                    .map_err(|_| invalid())?,
            };
            settings.save(&self.root)?;
            self.engine.borrow_mut().apply_settings(settings)
        })();
        let text = match &result {
            Ok(()) => {
                l10n::text("ui.saved_and_applied_disabled_reminders_stop_immediately").to_owned()
            }
            Err(e) => l10n::format("ui.save_failed", &[&e.to_string()]),
        };
        let text = wide(&text);
        // SAFETY: live label and synchronous owned UTF-16 buffer.
        let _ = unsafe { SetWindowTextW(controls[5], PCWSTR(text.as_ptr())) };
        self.events.borrow_mut().push(SettingsEvent {
            operation: "save_settings",
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            error: result.err().map(|e| e.to_string()),
        });
    }
}
fn read_text(hwnd: HWND) -> String {
    let mut text = [0; 64]; // SAFETY: buffer is writable and bounded by the binding.
    let len = unsafe { GetWindowTextW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(len).unwrap_or(0)])
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
unsafe fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    style: WINDOW_STYLE,
    position: (i32, i32, i32, i32),
    id: u16,
) -> windows::core::Result<HWND> {
    let text = wide(text);
    // SAFETY: caller supplies a live parent; creation synchronously copies the local buffer.
    unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(text.as_ptr()),
            style,
            position.0,
            position.1,
            position.2,
            position.3,
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: WM_NCCREATE supplies the synchronous creation structure.
        let create = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        // SAFETY: stable boxed State supplied by create(); cleared before the Box is dropped.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize) };
    }
    // SAFETY: this slot is either null or the stable State supplied at creation.
    let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !state.is_null() {
        // SAFETY: the owning wrapper retains the Box through window destruction.
        let state = unsafe { &*state };
        match message {
            WM_COMMAND if wp.0 & 0xffff == usize::from(SAVE) => {
                state.save();
                return LRESULT(0);
            }
            WM_CLOSE => {
                // SAFETY: hide this window, retaining its live controls and owner.
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: no later message may access the borrowed State.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            _ => {}
        }
    }
    // SAFETY: forwards unhandled messages with their original native parameters.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
