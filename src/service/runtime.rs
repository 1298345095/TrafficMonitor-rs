use super::{PIPE_NAME, PipeServer, ServiceLocation, installation::NAME, win};
use super::{recovery::CaptureRetry, watchdog::Watchdog};
use crate::{
    crashes::{self, CrashConfig},
    diagnostics::{Event, Level, RunLog},
    process_monitor::{
        CaptureError, CaptureState, ConnectionMonitor, NetworkTopology, ProcessSnapshot,
        TcpCollector,
    },
};
use std::{
    io,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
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
#[allow(
    clippy::too_many_lines,
    reason = "SCM lifecycle and collection lease transitions share one owner"
)]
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
        let watchdog = Watchdog::start(&location.diagnostics, log.run_id())?;
        let origin = Instant::now();
        let mut retry = CaptureRetry::default();
        let mut collector = None;
        let mut connections = None;
        let mut connection_status = None;
        let mut target_budget_reported = false;
        let mut active = false;
        let mut session_id = 0;
        let mut sampled = Instant::now();
        let mut capture_status = None;
        let mut source_status = None;
        let mut requested_networks = Vec::new();
        while !STOP.load(Ordering::Acquire) {
            watchdog.tick(active || collector.is_some());
            pipe.poll()?;
            let current = pipe.status();
            let networks = pipe.requested_networks();
            if requested_networks != networks {
                log.record(Event {level:Level::Info,module:"process_monitor",operation:"network_selection",result:"updated",windows_error:None,details:&format!("desktop_networks={networks:?}; automatic uses base-monitor route/LUID; All excludes loopback; socket transport bytes")})?;
                requested_networks = networks;
            }
            if (current.requests > 0) != active {
                active = current.requests > 0;
                if active {
                    retry = CaptureRetry::default();
                } else {
                    // Keep the watchdog armed until native cleanup has completed.
                    collector = None;
                    connections = None;
                    connection_status = None;
                    target_budget_reported = false;
                    watchdog.tick(false);
                    pipe.publish_snapshot(ProcessSnapshot::idle());
                    capture_status = None;
                    source_status = None;
                    log.record(Event {
                        level: Level::Info,
                        module: "process_monitor",
                        operation: "session_end",
                        result: "released",
                        windows_error: None,
                        details: &format!("session_id={session_id}; all desktop leases released"),
                    })?;
                }
            }
            if active && collector.is_none() && retry.due(origin.elapsed()) {
                watchdog.tick(true);
                let attempt = retry.attempt();
                session_id = u64::try_from(
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos(),
                )
                .unwrap_or(session_id + 1);
                log.record(Event {
                    level: Level::Info,
                    module: "process_monitor",
                    operation: "recovery_attempt",
                    result: "starting",
                    windows_error: None,
                    details: &format!(
                        "session_id={session_id}; attempt={attempt}; desktop_pids={:?}",
                        pipe.requesting_processes()
                    ),
                })?;
                match TcpCollector::start_owned(
                    session_id,
                    &location.diagnostics.join("collector-session.json"),
                    log,
                ) {
                    Ok(mut value) => {
                        value.set_fixture_provenance(pipe.fixture_provenance());
                        collector = Some(value);
                        connections = Some(ConnectionMonitor::start(session_id));
                        let mut snapshot = ProcessSnapshot::idle();
                        snapshot.session_id = session_id;
                        snapshot.state = CaptureState::Starting;
                        pipe.publish_snapshot(snapshot);
                    }
                    Err(failure) => {
                        let error = failure.error;
                        let delay = retry.failed(origin.elapsed());
                        let mut snapshot = ProcessSnapshot::idle();
                        snapshot.session_id = session_id;
                        snapshot.state = CaptureState::Failed;
                        snapshot.error = Some(error.clone());
                        snapshot.capture_source = failure.source.map(|source| *source);
                        log.record(Event {
                                level: Level::Error,
                                module: "process_monitor",
                                operation: "session_start",
                                result: "failed",
                                windows_error: error.windows_error,
                                details: &format!(
                                    "session_id={session_id}; attempt={attempt}; retry_ms={}; desktop_pids={:?}; {error:?}; source={:?}",
                                    delay.as_millis(),
                                    pipe.requesting_processes(), snapshot.capture_source,
                                ),
                            })?;
                        pipe.publish_snapshot(snapshot);
                    }
                }
                sampled = Instant::now();
            }
            if sampled.elapsed() >= Duration::from_secs(1) {
                if let Some(current_collector) = collector.as_mut() {
                    let mut snapshot = current_collector.snapshot();
                    if snapshot.capture_source != source_status {
                        log.record(Event {
                            level: Level::Info, module: "process_monitor", operation: "capture_source",
                            result: "changed", windows_error: None,
                            details: &format!("session_id={session_id}; source={:?}; configured capabilities and observed schemas are separate; unknown owner is not inferred from provider PID", snapshot.capture_source),
                        })?;
                        source_status.clone_from(&snapshot.capture_source);
                    }
                    if snapshot.state == CaptureState::Available {
                        if let Some(connections) = connections.as_ref() {
                            let identities: Vec<_> = snapshot
                                .processes
                                .iter()
                                .map(|process| process.identity.clone())
                                .collect();
                            if connections.observe(&identities) && !target_budget_reported {
                                log.record(Event {level: Level::Warning, module: "process_connections", operation: "target_budget", result: "degraded", windows_error: None, details: &format!("session_id={session_id}; at most 512 recently active lifetime targets; evicted members are unavailable, not zero; other verified targets remain exact")})?;
                                target_budget_reported = true;
                            }
                            snapshot.connections = connections.snapshot();
                            if let Some(tables) = snapshot.connections.as_ref() {
                                let unavailable = tables
                                    .processes
                                    .iter()
                                    .filter(|process| process.identity.started_at_100ns.is_none())
                                    .count();
                                let status = (tables.errors.clone(), tables.truncated, unavailable);
                                if connection_status.as_ref() != Some(&status) {
                                    log.record(Event {level: if status.0.is_empty() && !status.1 && unavailable == 0 {Level::Info} else {Level::Warning}, module: "process_connections", operation: "table_state", result: if status.0.is_empty() && !status.1 && unavailable == 0 {"available"} else {"partial"}, windows_error: status.0.iter().find_map(|error| error.windows_error), details: &format!("session_id={session_id}; table_sequence={}; targets={}; unavailable_identities={unavailable}; truncated={}; errors={:?}; four all-interface tables; no endpoints or paths logged", tables.sequence, tables.processes.len(), tables.truncated, tables.errors)})?;
                                    connection_status = Some(status);
                                }
                            }
                        }
                    }
                    let events_lost = snapshot.events_lost;
                    let failed = snapshot.state == CaptureState::Failed;
                    let fault = if snapshot
                        .error
                        .as_ref()
                        .is_some_and(|error| error.operation == "ETW consumer progress")
                    {
                        "capture_stalled"
                    } else {
                        "capture_failed"
                    };
                    let consumer_thread_id = snapshot.consumer_thread_id;
                    if snapshot.state == CaptureState::Available {
                        retry.healthy(origin.elapsed());
                    }
                    let topology = NetworkTopology::query().map_err(|error| CaptureError {
                        operation: "network topology".into(),
                        windows_error: error.raw_os_error(),
                        message: error.to_string(),
                    });
                    pipe.publish_network_snapshot(snapshot, topology);
                    let status = pipe.attribution_status();
                    if capture_status.as_ref() != Some(&status) {
                        log.record(Event {level:if status.1.is_some(){Level::Error}else{Level::Info},module:"process_monitor",operation:"capture_state",result:match status.0 {CaptureState::Available=>"available",CaptureState::Starting=>"starting",CaptureState::Interrupted=>"interrupted",CaptureState::Failed=>"failed",CaptureState::Idle=>"idle"},windows_error:status.1.as_ref().and_then(|error|error.windows_error),details:&format!("session_id={session_id}; consumer_thread_id={consumer_thread_id:?}; consumer_name=network-etw-consumer; state={:?}; events_lost={events_lost}; error={:?}; classic TCP/UDP IPv4/IPv6 Send/Recv; socket transport bytes; per-client network selection",status.0,status.1)})?;
                        capture_status = Some(status);
                    }
                    if failed {
                        let delay = retry.failed(origin.elapsed());
                        log.record(Event {
                            level: Level::Warning,
                            module: "process_monitor",
                            operation: "recovery_scheduled",
                            result: fault,
                            windows_error: None,
                            details: &format!(
                                "session_id={session_id}; retry_ms={}; next_attempt={}",
                                delay.as_millis(),
                                retry.attempt()
                            ),
                        })?;
                        collector = None;
                        connections = None;
                        connection_status = None;
                        target_budget_reported = false;
                    }
                }
                sampled = Instant::now();
            }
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
                        "active_requests={}; desktop_pids={:?}; session_id={session_id}",
                        current.requests,
                        pipe.requesting_processes()
                    ),
                })?;
                previous = current;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        report(handle, SERVICE_STOP_PENDING, 0)?;
        drop(collector);
        watchdog.tick(false);
        drop(pipe);
        log.normal_exit()
    })();
    finish(
        result,
        &mut log,
        |error| {
            let _ = report(handle, SERVICE_STOPPED, error);
        },
        || std::process::abort(),
    );
}
fn finish(
    result: io::Result<()>,
    log: &mut io::Result<RunLog>,
    report_stopped: impl FnOnce(u32),
    fatal_exit: impl FnOnce(),
) {
    if let Err(error) = result {
        if let Ok(log) = log {
            let _ = log.record(Event {
                level: Level::Error,
                module: "service",
                operation: "run",
                result: "failed",
                windows_error: error.raw_os_error(),
                details: &error.to_string(),
            });
        }
        // Reporting STOPPED with an error would require the non-crash failure flag,
        // whose changes take effect only after a system restart. Keep this fatal
        // lifetime eligible for the installed crash actions in the current boot.
        fatal_exit();
    } else {
        report_stopped(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, fs};

    #[test]
    fn failed_runtime_flushes_diagnostic_then_exits_without_reporting_stopped() {
        let root = std::env::temp_dir().join(format!(
            "TrafficMonitor-runtime-failure-{}",
            std::process::id()
        ));
        let mut log = RunLog::start_service(&root);
        let path = log.as_ref().unwrap().path().to_owned();
        let stopped = Cell::new(None);
        let fatal = Cell::new(false);
        finish(
            Err(io::Error::from_raw_os_error(109)),
            &mut log,
            |error| stopped.set(Some(error)),
            || {
                let contents = fs::read_to_string(&path).unwrap();
                assert!(contents.contains("operation=run"));
                assert!(contents.contains("result=failed windows_error=109"));
                assert!(!contents.contains("operation=normal_exit"));
                assert!(
                    fs::read_to_string(root.join("last-service-run"))
                        .unwrap()
                        .starts_with("running ")
                );
                fatal.set(true);
            },
        );
        assert_eq!(
            stopped.get(),
            None,
            "a failed loop must remain eligible for the current-boot crash recovery policy"
        );
        assert!(
            fatal.get(),
            "fatal process exit must follow the flushed diagnostic"
        );
        drop(log);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn successful_runtime_stop_reports_zero_without_fatal_exit() {
        let root = std::env::temp_dir().join(format!(
            "TrafficMonitor-runtime-stop-{}",
            std::process::id()
        ));
        let mut log = RunLog::start_service(&root);
        log.as_mut().unwrap().normal_exit().unwrap();
        let stopped = Cell::new(None);
        finish(
            Ok(()),
            &mut log,
            |error| stopped.set(Some(error)),
            || panic!("normal shutdown must not trigger recovery"),
        );
        assert_eq!(stopped.get(), Some(0));
        assert!(
            fs::read_to_string(root.join("last-service-run"))
                .unwrap()
                .starts_with("normal ")
        );
        drop(log);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unavailable_runtime_log_still_exits_without_reporting_stopped() {
        let mut log = Err(io::Error::from_raw_os_error(5));
        let fatal = Cell::new(false);
        finish(
            Err(io::Error::other("diagnostic initialization failed")),
            &mut log,
            |_| panic!("failed runtime must not report stopped"),
            || fatal.set(true),
        );
        assert!(fatal.get());
    }
}
