use super::{PIPE_NAME, PipeServer, ServiceLocation, installation::NAME, win};
use crate::{
    crashes::{self, CrashConfig},
    diagnostics::{Event, Level, RunLog},
};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use windows::{
    Win32::System::Services::{
        RegisterServiceCtrlHandlerExW, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP,
        SERVICE_CONTROL_INTERROGATE, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP,
        SERVICE_RUNNING, SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE,
        SERVICE_STATUS_HANDLE, SERVICE_STOP_PENDING, SERVICE_STOPPED, SERVICE_TABLE_ENTRYW,
        SERVICE_WIN32_OWN_PROCESS, SetServiceStatus, StartServiceCtrlDispatcherW,
    },
    core::PWSTR,
};

static STOP: AtomicBool = AtomicBool::new(false);

/// Enters the SCM dispatcher. This creates no UI and never installs the service.
/// # Errors
/// Returns an error if this process was not launched by SCM.
pub fn dispatch() -> io::Result<()> {
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR(NAME.0.cast_mut()),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW::default(),
    ];
    // SAFETY: service table is terminated and remains live throughout the blocking dispatcher.
    unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) }.map_err(win)
}
unsafe extern "system" fn control(
    code: u32,
    _: u32,
    _: *mut core::ffi::c_void,
    _: *mut core::ffi::c_void,
) -> u32 {
    match code {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            STOP.store(true, Ordering::Release);
            0
        }
        SERVICE_CONTROL_INTERROGATE => 0,
        _ => 120,
    }
}
unsafe extern "system" fn service_main(_: u32, _: *mut PWSTR) {
    // No Rust unwind may cross SCM's FFI callback.
    if std::panic::catch_unwind(run).is_err() {
        std::process::abort();
    }
}
fn report(
    handle: SERVICE_STATUS_HANDLE,
    state: SERVICE_STATUS_CURRENT_STATE,
    error: u32,
) -> io::Result<()> {
    let value = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: if state == SERVICE_RUNNING {
            SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
        } else {
            0
        },
        dwWin32ExitCode: error,
        dwCheckPoint: u32::from(state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING),
        dwWaitHint: if state == SERVICE_START_PENDING || state == SERVICE_STOP_PENDING {
            5000
        } else {
            0
        },
        ..Default::default()
    };
    // SAFETY: handler registration owns this status handle until ServiceMain returns.
    unsafe { SetServiceStatus(handle, &raw const value) }.map_err(win)
}
fn run() {
    STOP.store(false, Ordering::Release);
    // SAFETY: callback has the SCM ABI; no context pointer is used.
    let Ok(handle) = (unsafe { RegisterServiceCtrlHandlerExW(NAME, Some(control), None) }) else {
        return;
    };
    let mut log = ServiceLocation::resolve()
        .and_then(|location| RunLog::start_service(&location.diagnostics));
    let result = (|| -> io::Result<()> {
        report(handle, SERVICE_START_PENDING, 0)?;
        let log = log
            .as_mut()
            .map_err(|error| io::Error::other(error.to_string()))?;
        let location = ServiceLocation::resolve()?;
        crashes::install(CrashConfig::new(
            location.diagnostics.join("crashes"),
            "service",
            log.run_id(),
            log.path().to_owned(),
        ))?;
        log.record(Event {
            level: Level::Info,
            module: "service",
            operation: "crash_handlers",
            result: "ready",
            windows_error: None,
            details: "machine crash directory; retention 16 events",
        })?;
        let mut pipe = PipeServer::bind(PIPE_NAME)?;
        report(handle, SERVICE_RUNNING, 0)?;
        log.record(Event {
            level: Level::Info,
            module: "service",
            operation: "ready",
            result: "idle",
            windows_error: None,
            details: "local pipe ready; no application collection request",
        })?;
        let mut previous = pipe.status();
        while !STOP.load(Ordering::Acquire) {
            pipe.poll()?;
            let current = pipe.status();
            if current != previous {
                log.record(Event {
                    level: Level::Info,
                    module: "service",
                    operation: "collection_request",
                    result: if current.requests == 0 {
                        "idle"
                    } else {
                        "requested"
                    },
                    windows_error: None,
                    details: &format!(
                        "active_requests={}; desktop_pids={:?}; capture_not_yet_available",
                        current.requests,
                        pipe.requesting_processes()
                    ),
                })?;
                previous = current;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        report(handle, SERVICE_STOP_PENDING, 0)?;
        drop(pipe);
        log.normal_exit()
    })();
    if let Err(error) = &result {
        if let Ok(log) = &mut log {
            let _ = log.record(Event {
                level: Level::Error,
                module: "service",
                operation: "run",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
    }
    let error = result.err().map_or(0, |error| {
        u32::try_from(error.raw_os_error().unwrap_or(1)).unwrap_or(1)
    });
    let _ = report(handle, SERVICE_STOPPED, error);
}
