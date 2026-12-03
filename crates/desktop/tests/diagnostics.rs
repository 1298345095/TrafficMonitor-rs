use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use traffic_monitor_rs::{
    diagnostics::{BUILD_ID, Event, Level, LogContext, LogLimits},
    user_data::{RunLog, UserData},
};

struct TestData(PathBuf);
impl TestData {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "traffic-monitor-diagnostics-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn open(&self) -> UserData {
        UserData::open_at(&self.0).unwrap()
    }
}
impl Drop for TestData {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn existing_global_logger_is_reported_before_starting_a_run() {
    struct ExistingLogger;
    impl log::Log for ExistingLogger {
        fn enabled(&self, _: &log::Metadata<'_>) -> bool {
            false
        }
        fn log(&self, _: &log::Record<'_>) {}
        fn flush(&self) {}
    }
    const CHILD: &str = "TM_EXISTING_LOGGER_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "existing_global_logger_is_reported_before_starting_a_run",
                "--test-threads=1",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    log::set_logger(&ExistingLogger).unwrap();
    let directory = TestData::new();
    let data = directory.open();
    let Err(error) = RunLog::start(&data) else {
        panic!("must report the occupied global logger");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
    assert!(!data.root().join("last-desktop-run").exists());
}

#[test]
fn callers_record_correlated_failure_and_orderly_exit() {
    let directory = TestData::new();
    let mut log = RunLog::start(&directory.open()).unwrap();
    log.record(Event {
        level: Level::Error,
        module: "network",
        operation: "select_adapter",
        result: "failed",
        windows_error: Some(5),
        details: "access denied\nnext line",
    })
    .unwrap();
    log.normal_exit().unwrap();
    let text = fs::read_to_string(log.path()).unwrap();
    let failure = text
        .lines()
        .find(|line| line.contains("operation=select_adapter"))
        .unwrap();
    for field in [
        "level=ERROR",
        "module=network",
        "result=failed",
        "windows_error=5",
        "timestamp_unix_ms=",
        "tid=",
        "pid=",
    ] {
        assert!(failure.contains(field), "missing {field}: {failure}");
    }
    assert!(failure.contains(&format!("run_id={}", log.run_id())));
    assert!(failure.contains(&format!("build={BUILD_ID}")));
    assert!(failure.contains(r"access denied\nnext line"));
    assert!(text.lines().last().unwrap().contains("event=normal_exit"));
}

#[test]
fn ordinary_log_keeps_messages_errors_and_typed_fields_in_the_run_schema() {
    let directory = TestData::new();
    let mut log = RunLog::start(&directory.open()).unwrap();
    let _scope = log.enter();
    let error = std::io::Error::other("GPU unavailable\nretry");
    log::warn!(target: "rendering", error:% = error, dpi = 144_u32, hardware = false,
        state:? = [1, 2], windows_error = -2_147_024_891_i32,
        details = "previous frame retained"; "frame {} failed", 7);
    log::error!(module:% = "native status", operation:% = "resize", result = "failed",
        windows_error = 5_u32, error:% = &error as &dyn std::error::Error;
        "resize rejected");
    log.normal_exit().unwrap();

    let text = fs::read_to_string(log.path()).unwrap();
    let warning = text
        .lines()
        .find(|line| line.contains("module=rendering "))
        .unwrap();
    for expected in [
        "level=WARN",
        "operation=log event=log result=observed",
        "windows_error=-2147024891",
        "frame 7 failed",
        r"error=GPU unavailable\nretry",
        "dpi=144",
        "hardware=false",
        "state=[1, 2]",
        "previous frame retained",
        "truncated=false",
    ] {
        assert!(warning.contains(expected), "missing {expected}: {warning}");
    }
    let failure = text
        .lines()
        .find(|line| line.contains("module=native_status "))
        .unwrap();
    assert!(failure.contains("operation=resize event=resize result=failed windows_error=5"));
    assert!(failure.contains("resize rejected"));
    assert!(failure.contains(r"GPU unavailable\nretry"));
    for line in [warning, failure] {
        assert!(line.contains(&format!("run_id={}", log.run_id())));
        assert!(line.contains(&format!("build={BUILD_ID}")));
        assert!(line.contains("tid="));
    }
}

#[test]
fn ordinary_log_filters_live_debug_changes_and_bounds_unicode_details() {
    let directory = TestData::new();
    let mut log = RunLog::start(&directory.open()).unwrap();
    let _scope = log.enter();
    let debug = |message: &str| log::debug!("{message}");
    assert!(!log::log_enabled!(log::Level::Debug));
    debug("hidden before enable");
    log::trace!("trace hidden before enable");
    log.set_debug(true).unwrap();
    assert!(log::log_enabled!(log::Level::Debug));
    debug("visible while enabled");
    log::trace!("trace visible while enabled");
    log.set_debug(false).unwrap();
    assert!(!log::log_enabled!(log::Level::Debug));
    debug("hidden after disable");
    log::trace!("trace hidden after disable");
    log::warn!(target: "bounded", "{}END", "中\n".repeat(300));
    log.normal_exit().unwrap();

    let text = fs::read_to_string(log.path()).unwrap();
    assert!(text.contains("visible while enabled"));
    assert!(text.contains("trace visible while enabled"));
    assert!(!text.contains("hidden before enable"));
    assert!(!text.contains("hidden after disable"));
    let bounded = text
        .lines()
        .find(|line| line.contains("module=bounded "))
        .unwrap();
    assert!(bounded.ends_with("truncated=true"));
    assert!(bounded.contains(&"中\\n".repeat(128)));
    assert!(!bounded.contains("END"));
}

#[test]
fn log_scopes_restore_the_previous_run_and_can_be_propagated_to_a_worker() {
    let directory = TestData::new();
    let data = directory.open();
    let mut desktop = RunLog::start(&data).unwrap();
    let mut service = RunLog::start_service(data.root()).unwrap();
    {
        let _desktop_scope = desktop.enter();
        log::warn!("desktop before nesting");
        {
            let _service_scope = service.enter();
            log::error!("service nested event");
        }
        let context = LogContext::current().unwrap();
        let worker = std::thread::spawn(move || {
            let _scope = context.enter();
            for _ in 0..20 {
                log::warn!("desktop worker event");
            }
        });
        for _ in 0..20 {
            desktop
                .record(Event {
                    level: Level::Info,
                    module: "desktop",
                    operation: "concurrent_critical",
                    result: "ok",
                    windows_error: None,
                    details: "critical event alongside worker log",
                })
                .unwrap();
        }
        worker.join().unwrap();
        log::warn!("desktop after nesting");
    }
    log::warn!("outside all run scopes");
    desktop.normal_exit().unwrap();
    service.normal_exit().unwrap();
    let desktop_text = fs::read_to_string(desktop.path()).unwrap();
    let service_text = fs::read_to_string(service.path()).unwrap();
    assert_eq!(desktop_text.matches("desktop worker event").count(), 20);
    assert_eq!(
        desktop_text
            .matches("operation=concurrent_critical ")
            .count(),
        20
    );
    for expected in [
        "desktop before nesting",
        "desktop worker event",
        "desktop after nesting",
    ] {
        assert!(desktop_text.contains(expected));
        assert!(!service_text.contains(expected));
    }
    assert!(service_text.contains("service nested event"));
    assert!(!desktop_text.contains("service nested event"));
    assert!(!desktop_text.contains("outside all run scopes"));
    assert!(!service_text.contains("outside all run scopes"));
}

#[test]
fn detailed_logging_is_opt_in_persistent_and_never_hides_failures() {
    let directory = TestData::new();
    let data = directory.open();
    let mut log = RunLog::start(&data).unwrap();
    assert!(!log.debug_enabled());
    let event = |level, details| Event {
        level,
        module: "desktop",
        operation: "window_state",
        result: "observed",
        windows_error: None,
        details,
    };
    log.record(event(Level::Debug, "hidden-detail")).unwrap();
    log.record(event(Level::Error, "visible-failure")).unwrap();
    log.set_debug(true).unwrap();
    log.record(event(Level::Debug, "visible-detail")).unwrap();
    let text = fs::read_to_string(log.path()).unwrap();
    assert!(!text.contains("hidden-detail"));
    assert!(text.contains("visible-failure"));
    assert!(text.contains("visible-detail"));
    log.normal_exit().unwrap();
    let mut next = RunLog::start(&data).unwrap();
    assert!(next.debug_enabled());
    next.set_debug(false).unwrap();
    next.normal_exit().unwrap();
    assert!(!RunLog::start(&data).unwrap().debug_enabled());
}

#[test]
fn rotation_bounds_each_file_and_retention_across_runs() {
    let directory = TestData::new();
    let data = directory.open();
    fs::write(data.root().join("logs/keep.txt"), "unrelated").unwrap();
    for _ in 0..4 {
        let mut log = RunLog::start_with_limits(
            &data,
            LogLimits {
                max_bytes: 4096,
                max_files: 3,
            },
        )
        .unwrap();
        for _ in 0..40 {
            log.record(Event {
                level: Level::Error,
                module: "network",
                operation: "failure",
                result: "failed",
                windows_error: Some(5),
                details: &"large event\n".repeat(1000),
            })
            .unwrap();
        }
        log.normal_exit().unwrap();
        let logs: Vec<_> = fs::read_dir(data.root().join("logs"))
            .unwrap()
            .map(Result::unwrap)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "log"))
            .collect();
        assert_eq!(logs.len(), 3);
        assert!(
            logs.iter()
                .all(|entry| entry.metadata().unwrap().len() <= 4096)
        );
        for entry in logs {
            let text = fs::read_to_string(entry.path()).unwrap();
            assert!(text.ends_with('\n'));
            assert!(
                text.lines()
                    .all(|line| line.starts_with("timestamp_unix_ms="))
            );
        }
        let current = fs::read_to_string(log.path()).unwrap();
        assert!(current.contains(&format!("run_id={}", log.run_id())));
        assert!(current.contains("event=normal_exit"));
    }
    assert_eq!(
        fs::read_to_string(data.root().join("logs/keep.txt")).unwrap(),
        "unrelated"
    );
}

#[test]
fn missing_exit_is_reported_without_claiming_a_crash_and_survives_rotation() {
    let directory = TestData::new();
    let data = directory.open();
    let previous = {
        let run = RunLog::start(&data).unwrap();
        assert!(run.previous_unfinished_run().is_none());
        run.run_id().to_owned()
    };
    let mut next = RunLog::start_with_limits(
        &data,
        LogLimits {
            max_bytes: 4096,
            max_files: 1,
        },
    )
    .unwrap();
    assert_eq!(next.previous_unfinished_run(), Some(previous.as_str()));
    let text = fs::read_to_string(next.path()).unwrap();
    assert!(
        text.contains("operation=previous_exit result=not_recorded")
            || text.contains("event=previous_exit result=not_recorded")
    );
    assert!(!text.to_lowercase().contains("crash"));
    next.normal_exit().unwrap();
    let mut clean = RunLog::start(&data).unwrap();
    assert!(clean.previous_unfinished_run().is_none());
    clean.normal_exit().unwrap();
}

#[test]
fn failed_settings_save_keeps_debug_off_and_records_native_error() {
    let directory = TestData::new();
    let data = directory.open();
    let mut log = RunLog::start(&data).unwrap();
    fs::create_dir(data.root().join("diagnostics.conf")).unwrap();
    let error = log.set_debug(true).unwrap_err();
    assert!(!log.debug_enabled());
    let code = error
        .raw_os_error()
        .expect("Windows filesystem error has native code");
    let text = fs::read_to_string(log.path()).unwrap();
    let failure = text
        .lines()
        .find(|line| line.contains("module=configuration operation=save"))
        .unwrap();
    assert!(failure.contains("level=ERROR"));
    assert!(failure.contains("result=failed"));
    assert!(failure.contains(&format!("windows_error={code}")));
    log.normal_exit().unwrap();
}

#[test]
fn retention_only_removes_recognized_run_files() {
    let directory = TestData::new();
    let data = directory.open();
    let unrelated = data.root().join("logs/desktop-user-notes.log");
    let historical = data.root().join("logs/desktop-1-2-3.000001.log");
    fs::write(&historical, "historical segment").unwrap();
    fs::write(&unrelated, "keep this evidence").unwrap();
    let mut log = RunLog::start_with_limits(
        &data,
        LogLimits {
            max_bytes: 4096,
            max_files: 1,
        },
    )
    .unwrap();
    for _ in 0..20 {
        log.record(Event {
            level: Level::Error,
            module: "test",
            operation: "rotate",
            result: "failed",
            windows_error: Some(5),
            details: &"\n\0中文".repeat(100),
        })
        .unwrap();
    }
    log.normal_exit().unwrap();
    assert_eq!(fs::read_to_string(unrelated).unwrap(), "keep this evidence");
    assert!(!historical.exists());
}

#[test]
fn concurrent_contexts_keep_run_fields_roles_and_newest_marker() {
    let directory = TestData::new();
    let data = directory.open();
    let mut older = RunLog::start(&data).unwrap();
    let mut newer = RunLog::start(&data).unwrap();
    let mut service = RunLog::start_service(data.root()).unwrap();
    let older_id = older.run_id().to_owned();
    let newer_id = newer.run_id().to_owned();
    let service_id = service.run_id().to_owned();
    let record = |log: &mut RunLog, details: &str| {
        let _scope = log.enter();
        for _ in 0..20 {
            log::warn!(details; "ordinary concurrent event");
            log.record(Event {
                level: Level::Error,
                module: "isolation",
                operation: "concurrent",
                result: "failed",
                windows_error: Some(-2_147_024_891),
                details,
            })
            .unwrap();
        }
    };
    std::thread::scope(|scope| {
        scope.spawn(|| record(&mut older, "older-only"));
        scope.spawn(|| record(&mut newer, "newer-only"));
        scope.spawn(|| record(&mut service, "service-only"));
    });
    older.normal_exit().unwrap();
    assert_eq!(
        fs::read_to_string(data.root().join("last-desktop-run")).unwrap(),
        format!("running {newer_id}\n")
    );
    for (log, expected, unexpected, run_id) in [
        (&older, "older-only", "newer-only", older_id),
        (&newer, "newer-only", "service-only", newer_id),
        (&service, "service-only", "older-only", service_id),
    ] {
        let text = fs::read_to_string(log.path()).unwrap();
        assert!(text.contains(expected));
        assert!(!text.contains(unexpected));
        assert!(
            text.lines()
                .all(|line| line.contains(&format!("run_id={run_id}")))
        );
        assert!(text.contains("windows_error=-2147024891"));
    }
    newer.normal_exit().unwrap();
    service.normal_exit().unwrap();
}

#[test]
fn rotation_failure_returns_native_error_and_never_marks_orderly_exit() {
    let directory = TestData::new();
    let data = directory.open();
    let mut log = RunLog::start_with_limits(
        &data,
        LogLimits {
            max_bytes: 4096,
            max_files: 3,
        },
    )
    .unwrap();
    // A real directory prevents the backend's first archive rename.
    let blocked_archive = log
        .path()
        .with_file_name(format!("desktop-{}_r00000.log", log.run_id()));
    fs::create_dir(&blocked_archive).unwrap();
    let error = (0..50)
        .find_map(|_| {
            log.record(Event {
                level: Level::Error,
                module: "failure",
                operation: "rotate",
                result: "failed",
                windows_error: None,
                details: &"x".repeat(256),
            })
            .err()
        })
        .expect("rotation must fail");
    assert!(error.raw_os_error().is_some(), "{error}");
    assert!(log.normal_exit().is_err());
    assert_eq!(
        fs::read_to_string(data.root().join("last-desktop-run")).unwrap(),
        format!("running {}\n", log.run_id())
    );
    assert!(fs::metadata(log.path()).unwrap().len() <= 4096);
}

#[test]
fn rotation_preserves_another_live_current_log_within_role_budget() {
    let directory = TestData::new();
    let data = directory.open();
    let limits = LogLimits {
        max_bytes: 4096,
        max_files: 2,
    };
    let mut older = RunLog::start_with_limits(&data, limits).unwrap();
    let mut newer = RunLog::start_with_limits(&data, limits).unwrap();
    for _ in 0..40 {
        newer
            .record(Event {
                level: Level::Error,
                module: "retention",
                operation: "rotate",
                result: "failed",
                windows_error: None,
                details: &"x".repeat(256),
            })
            .unwrap();
    }
    assert!(
        older.path().is_file(),
        "another live run must remain locatable"
    );
    assert_eq!(fs::read_dir(data.root().join("logs")).unwrap().count(), 2);
    older.normal_exit().unwrap();
    newer.normal_exit().unwrap();
}

#[test]
fn exhausted_live_run_budget_fails_without_replacing_the_running_marker() {
    let directory = TestData::new();
    let data = directory.open();
    let limits = LogLimits {
        max_bytes: 4096,
        max_files: 1,
    };
    let mut log = RunLog::start_with_limits(&data, limits).unwrap();
    assert!(RunLog::start_with_limits(&data, limits).is_err());
    assert_eq!(fs::read_dir(data.root().join("logs")).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(data.root().join("last-desktop-run")).unwrap(),
        format!("running {}\n", log.run_id())
    );
    log.normal_exit().unwrap();
}
