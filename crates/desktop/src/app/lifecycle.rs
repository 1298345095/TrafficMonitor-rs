//! Orders startup, the UI message loop and teardown of the desktop owners.

use super::{
    CLASS_NAME, EXIT_COMMAND,
    commands::post_command,
    dispatch::window_proc,
    native::{DesktopWindow, wide},
    startup::PreparedDesktop,
    state::WindowState,
};
use std::{cell::RefCell, rc::Rc};
use traffic_monitor_rs::{
    crashes::{self, CrashConfig},
    diagnostics::{Event, Level},
    localization,
    process_monitor::CollectionStopReason,
    user_data::{RunLog, UserData},
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW,
    WS_OVERLAPPEDWINDOW,
};
use windows_strings::PCWSTR;

#[allow(
    clippy::too_many_lines,
    reason = "keep native resource setup, message loop and teardown in lifetime order"
)]
pub fn run() -> anyhow::Result<()> {
    let data = UserData::open()?;
    run_with_data(&data)
}

/// Runs the desktop with an explicit independent data root.
pub fn run_with_data(data: &UserData) -> anyhow::Result<()> {
    let run_log = Rc::new(RefCell::new(RunLog::start(data)?));
    let _diagnostics = run_log.borrow().enter();
    {
        let mut log = run_log.borrow_mut();
        let result = crashes::install(CrashConfig::new(
            data.root().join("logs").join("crashes"),
            "desktop",
            log.run_id(),
            log.path().to_owned(),
        ));
        log.record(Event {
            level: if result.is_ok() {
                Level::Info
            } else {
                Level::Error
            },
            module: "crashes",
            operation: "install",
            result: if result.is_ok() { "ok" } else { "failed" },
            windows_error: result.as_ref().err().and_then(std::io::Error::raw_os_error),
            details: &result.map_or_else(
                |error| error.to_string(),
                |()| {
                    "panic/native handlers ready; artifacts=logs/crashes; retention=16 events"
                        .into()
                },
            ),
        })?;
    }
    let result = run_desktop(data, &run_log);
    if let Err(error) = &result {
        let windows_error = error
            .downcast_ref::<windows_result::Error>()
            .map(|error| error.code().0)
            .or_else(|| {
                error
                    .downcast_ref::<std::io::Error>()
                    .and_then(std::io::Error::raw_os_error)
            });
        run_log.borrow_mut().record(Event {
            level: Level::Error,
            module: "desktop",
            operation: "run",
            result: "failed",
            windows_error,
            details: &error.to_string(),
        })?;
    } else {
        run_log.borrow_mut().normal_exit()?;
    }
    result
}

fn run_desktop(data: &UserData, run_log: &Rc<RefCell<RunLog>>) -> anyhow::Result<()> {
    let prepared = super::startup::prepare(data, run_log)?;
    // `prepared` keeps the boxed state and popup menus alive until after DesktopWindow drops.
    let state = prepared.state.as_ref();
    let window = create_controller(&prepared)?;
    super::views::initialize(state, window.hwnd, &prepared)?;
    super::message_loop::run(state, window.hwnd)?;
    // Join WinUI before releasing the controller HWND and its collection/history owners.
    state.modern.ui.borrow_mut().take();
    if let Err(error) = state.process.monitor.finish_history() {
        state.record_event(Event {
            level: Level::Error,
            module: "process_history",
            operation: "shutdown_save",
            result: "failed",
            windows_error: traffic_monitor_rs::history::windows_error(&error),
            details: &error.to_string(),
        });
    }
    state.record_process_history_events();
    if let Some(error) = state.failure.borrow_mut().take() {
        anyhow::bail!(error);
    }
    Ok(())
}

pub(super) fn create_controller(
    prepared: &PreparedDesktop,
) -> windows_result::Result<DesktopWindow<'_>> {
    let state = prepared.state.as_ref();
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: prepared.instance,
        lpszClassName: CLASS_NAME,
        hIcon: prepared.icon,
        hCursor: prepared.cursor,
        ..Default::default()
    };
    // SAFETY: class and callback have static identifiers and remain valid throughout the loop.
    if unsafe { RegisterClassW(&raw const class) } == 0 {
        return Err(windows_result::Error::from_thread());
    }
    // SAFETY: Box keeps state at a stable address until after window destruction; WM_NCDESTROY clears it.
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            PCWSTR(wide(localization::text("ui.trafficmonitor_options")).as_ptr()),
            WS_OVERLAPPEDWINDOW | windows::Win32::UI::WindowsAndMessaging::WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            640,
            None,
            None,
            Some(prepared.instance),
            Some(std::ptr::from_ref::<WindowState>(state).cast()),
        )?
    };
    Ok(DesktopWindow { hwnd, state })
}

impl WindowState {
    pub(super) fn close_or_hide(&self, hwnd: HWND, hide: impl FnOnce()) {
        if self.has_recovery_entry() {
            hide();
        } else {
            post_command(hwnd, EXIT_COMMAND);
        }
    }

    pub(super) fn has_recovery_entry(&self) -> bool {
        if self.tray.registration.get().present() {
            return true;
        }
        let access = self.recovery_access();
        access.taskbar_operable || access.floating_operable
    }

    pub(super) fn request_user_exit(&self, hwnd: HWND) {
        if self.defer_import_exit() {
            return;
        }
        self.modern.exit_after_import.set(false);
        self.stop_collection(CollectionStopReason::UserExit);
        self.record_event(Event {
            level: Level::Info,
            module: "desktop",
            operation: "exit_requested",
            result: "ok",
            windows_error: None,
            details: "user command",
        });
        // SAFETY: this command destroys only its own top-level window.
        if let Err(error) = unsafe { DestroyWindow(hwnd) } {
            self.windows_failure("DestroyWindow", &error);
        }
    }

    pub(super) fn finish_deferred_import_exit(&self, hwnd: HWND) {
        if self.modern.exit_after_import.get() && !self.ending.get() {
            self.request_user_exit(hwnd);
        }
    }

    fn defer_import_exit(&self) -> bool {
        if self.modern.history_import.borrow().is_none()
            && self.modern.process_import.borrow().is_none()
        {
            return false;
        }
        if !self.modern.exit_after_import.replace(true) {
            // Release the lease promptly, keeping the history queue open for the confirmed import.
            self.process.monitor.handle().request_collection(false);
            self.record_event(Event {
                level: Level::Info,
                module: "settings",
                operation: "exit_after_import",
                result: "waiting",
                windows_error: None,
                details: "Finish the confirmed import before closing its history admission queue",
            });
        }
        true
    }
}
