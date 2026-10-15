use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use traffic_monitor_rs::{
    diagnostics::{BUILD_ID, Event, Level, LogLimits},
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
