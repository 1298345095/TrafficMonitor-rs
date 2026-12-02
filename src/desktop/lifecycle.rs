//! Orders startup, the UI message loop and teardown of the desktop owners.

use super::{
    CLASS_NAME,
    dispatch::window_proc,
    native::{DesktopWindow, wide},
    state::WindowState,
};
use std::{cell::RefCell, error::Error, rc::Rc};
use traffic_monitor_rs::{
    crashes::{self, CrashConfig},
    diagnostics::{Event, Level},
    localization,
    native_ui_dpi::create_window,
    user_data::{RunLog, UserData},
};
use windows::{
    Win32::{
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::WindowsAndMessaging::{
            CW_USEDEFAULT, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW, WS_OVERLAPPEDWINDOW,
        },
    },
    core::PCWSTR,
};

#[allow(
    clippy::too_many_lines,
    reason = "keep native resource setup, message loop and teardown in lifetime order"
)]
pub fn run() -> Result<(), Box<dyn Error>> {
    let data = UserData::open()?;
    run_with_data(&data)
}

/// Runs the desktop with an explicit independent data root.
pub fn run_with_data(data: &UserData) -> Result<(), Box<dyn Error>> {
    let run_log = Rc::new(RefCell::new(RunLog::start(data)?));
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
            .downcast_ref::<windows::core::Error>()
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

fn run_desktop(data: &UserData, run_log: &Rc<RefCell<RunLog>>) -> Result<(), Box<dyn Error>> {
    // Keep the thread apartment/device owner alive until native views and their targets are gone.
    let _graphics = traffic_monitor_rs::graphics::Runtime::new()
        .map_err(std::io::Error::other)?;
    let prepared = super::startup::prepare(data, run_log)?;
    // `prepared` keeps the boxed state and popup menus alive until after DesktopWindow drops.
    let state = prepared.state.as_ref();
    let instance = prepared.instance;
    let icon = prepared.icon;
    let cursor = prepared.cursor;

    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        hIcon: icon,
        hCursor: cursor,
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
        ..Default::default()
    };
    // SAFETY: class and callback have static identifiers and remain valid throughout the loop.
    if unsafe { RegisterClassW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: Box keeps state at a stable address until after window destruction; WM_NCDESTROY clears it.
    let window = DesktopWindow(unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            PCWSTR(wide(localization::text("ui.trafficmonitor_options")).as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            760,
            640,
            None,
            None,
            Some(instance),
            Some((state as *const WindowState).cast()),
        )?
    });
    super::views::initialize(state, window.0, &prepared, data)?;
    super::message_loop::run(state, window.0)?;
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
        return Err(error.into());
    }
    Ok(())
}
