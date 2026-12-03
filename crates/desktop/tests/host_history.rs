use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    history::{HistoryRecorder, LocalDate},
    monitor::{
        BaseMonitor, CounterSample, CpuCounters, InterfaceCounters, MemoryReading, NetworkSelection,
    },
};

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-history-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}
fn sample(second: u64, download: u64, upload: u64) -> CounterSample {
    CounterSample {
        elapsed: Duration::from_secs(second),
        interfaces: Ok(vec![InterfaceCounters {
            id: 1,
            name: "fixture".into(),
            connected: true,
            loopback: false,
            download_bytes: download,
            upload_bytes: upload,
        }]),
        automatic_interface: Some(1),
        cpu: Ok(CpuCounters {
            idle: 0,
            kernel: second,
            user: second,
        }),
        cpu_frequency_ghz: traffic_monitor_rs::monitor::Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
    }
}

#[test]
fn measured_intervals_survive_restart_without_recounting_reads_or_baselines() {
    let root = root();
    let day = LocalDate::new(2026, 10, 15).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    history
        .observe(&monitor.observe(sample(0, 5000, 8000)), day)
        .unwrap();
    let measured = monitor.observe(sample(1, 5100, 8020));
    history.observe(&measured, day).unwrap();
    history.observe(&measured, day).unwrap();
    history
        .observe(&monitor.observe(sample(2, 5400, 8070)), day)
        .unwrap();
    assert_eq!(
        (
            history.rows()[0].download_bytes,
            history.rows()[0].upload_bytes,
            history.rows()[0].total_bytes()
        ),
        (400, 70, 470)
    );
    drop(history);
    let mut history = HistoryRecorder::open(&root).unwrap();
    assert_eq!(
        (
            history.rows()[0].download_bytes,
            history.rows()[0].upload_bytes
        ),
        (400, 70)
    );
    let mut restarted = BaseMonitor::new(NetworkSelection::Automatic);
    history
        .observe(&restarted.observe(sample(0, 90_000, 80_000)), day)
        .unwrap();
    history
        .observe(&restarted.observe(sample(1, 90_020, 80_005)), day)
        .unwrap();
    assert_eq!(
        (
            history.rows()[0].download_bytes,
            history.rows()[0].upload_bytes
        ),
        (420, 75)
    );
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn reset_selection_resume_and_gaps_only_record_new_valid_intervals() {
    let root = root();
    let day = LocalDate::new(2026, 10, 15).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    for (second, download, upload) in [
        (0, 100, 50),
        (1, 200, 70),
        (2, 3, 2),
        (3, 13, 7),
        (20, 9000, 8000),
        (21, 9020, 8009),
    ] {
        history
            .observe(&monitor.observe(sample(second, download, upload)), day)
            .unwrap();
    }
    monitor.select(NetworkSelection::All);
    history
        .observe(&monitor.observe(sample(22, 9900, 8999)), day)
        .unwrap();
    history
        .observe(&monitor.observe(sample(23, 9930, 9010)), day)
        .unwrap();
    monitor.reset();
    history
        .observe(&monitor.observe(sample(24, 99999, 99999)), day)
        .unwrap();
    history
        .observe(&monitor.observe(sample(25, 100_039, 100_012)), day)
        .unwrap();
    assert_eq!(
        (
            history.rows()[0].download_bytes,
            history.rows()[0].upload_bytes
        ),
        (200, 58)
    );
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn local_midnight_and_clock_date_changes_use_the_observed_interval_end() {
    let root = root();
    let before = LocalDate::new(2026, 10, 15).unwrap();
    let after = LocalDate::new(2026, 10, 16).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    history
        .observe(&monitor.observe(sample(0, 1000, 1000)), before)
        .unwrap();
    history
        .observe(&monitor.observe(sample(1, 1100, 1020)), before)
        .unwrap();
    history
        .observe(&monitor.observe(sample(2, 1300, 1050)), after)
        .unwrap();
    history
        .observe(&monitor.observe(sample(3, 1307, 1052)), before)
        .unwrap();
    let rows = history.rows();
    assert_eq!(
        (rows[0].date, rows[0].download_bytes, rows[0].upload_bytes),
        (after, 200, 30)
    );
    assert_eq!(
        (rows[1].date, rows[1].download_bytes, rows[1].upload_bytes),
        (before, 107, 22)
    );
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unreadable_history_is_not_replaced_and_failed_save_is_retryable_once() {
    let root = root();
    let path = root.join("host-traffic.json");
    fs::write(&path, b"damaged-history").unwrap();
    let error = HistoryRecorder::open(&root).err().unwrap();
    assert!(error.to_string().contains("host-traffic.json"));
    assert_eq!(fs::read(&path).unwrap(), b"damaged-history");
    fs::remove_file(&path).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    fs::create_dir(&path).unwrap();
    let day = LocalDate::new(2026, 10, 15).unwrap();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let _ = monitor.observe(sample(0, 0, 0));
    let measured = monitor.observe(sample(1, 100, 50));
    assert!(history.observe(&measured, day).is_err());
    fs::remove_dir(&path).unwrap();
    history.observe(&measured, day).unwrap();
    drop(history);
    let history = HistoryRecorder::open(&root).unwrap();
    assert_eq!(history.rows()[0].total_bytes(), 150);
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn interface_session_bytes_survive_selection_changes_but_skip_resets_and_gaps() {
    let mut monitor = BaseMonitor::new(NetworkSelection::Interface(999));
    let _ = monitor.observe(sample(0, 1000, 500));
    let first = monitor.observe(sample(1, 1100, 520));
    assert_eq!(first.interface_session_traffic[0].download_bytes, 100);
    monitor.select(NetworkSelection::All);
    let changed = monitor.observe(sample(2, 1150, 530));
    assert_eq!(changed.interface_session_traffic[0].download_bytes, 150);
    assert!(changed.measured_traffic.is_none());
    monitor.reset();
    let _ = monitor.observe(sample(3, 9999, 9999));
    let _ = monitor.observe(sample(20, 20000, 20000));
    let latest = monitor.observe(sample(21, 20010, 20003));
    assert_eq!(
        (
            latest.interface_session_traffic[0].download_bytes,
            latest.interface_session_traffic[0].upload_bytes
        ),
        (160, 33)
    );
}

#[test]
fn desktop_sampling_worker_persists_history_without_any_display_polling() {
    let root = root();
    let worker =
        traffic_monitor_rs::monitor::MonitorWorker::start_with_history(root.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(8);
    loop {
        let history = HistoryRecorder::open(&root).unwrap();
        if !history.rows().is_empty() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "valid live intervals must reach durable history without UI polling"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(worker);
    let history = HistoryRecorder::open(&root).unwrap();
    assert!(
        !history.rows().is_empty(),
        "valid live intervals must persist without UI polling"
    );
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn worker_exposes_actionable_load_failure_for_ui_and_diagnostics() {
    let root = root();
    let path = root.join("host-traffic.json");
    fs::write(&path, b"keep damaged history for repair").unwrap();
    let worker =
        traffic_monitor_rs::monitor::MonitorWorker::start_with_history(root.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    let state = loop {
        if let Some(state) = worker.history_snapshot() {
            break state;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "history startup state was not published"
        );
        std::thread::sleep(Duration::from_millis(25));
    };
    assert!(
        state
            .error
            .as_deref()
            .unwrap()
            .contains("host-traffic.json")
    );
    assert!(state.status.contains("重启"));
    let events = worker.history_events();
    assert!(
        events
            .iter()
            .any(|event| event.operation == "load" && event.error.is_some())
    );
    drop(worker);
    assert_eq!(fs::read(&path).unwrap(), b"keep damaged history for repair");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn worker_history_events_preserve_real_windows_file_error_codes_and_paths() {
    use traffic_monitor_rs::monitor::{HistoryEvent, MonitorWorker};
    fn wait_for_failure(worker: &MonitorWorker, operation: &str) -> HistoryEvent {
        let deadline = std::time::Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(event) = worker
                .history_events()
                .into_iter()
                .find(|event| event.operation == operation && event.error.is_some())
            {
                return event;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "missing {operation} failure event"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    let load_root = root();
    let history_path = load_root.join("host-traffic.json");
    fs::create_dir(&history_path).unwrap();
    let expected_load_code = fs::read(&history_path).unwrap_err().raw_os_error();
    assert!(
        expected_load_code.is_some(),
        "fixture must exercise a real OS error"
    );
    let worker = MonitorWorker::start_with_history(load_root.clone()).unwrap();
    let event = wait_for_failure(&worker, "load");
    assert_eq!(event.windows_error, expected_load_code);
    assert!(
        event
            .error
            .unwrap()
            .contains(history_path.to_str().unwrap())
    );
    drop(worker);
    fs::remove_dir_all(load_root).unwrap();

    let save_root = root();
    let worker = MonitorWorker::start_with_history(save_root.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while worker.history_snapshot().is_none() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(25));
    }
    let temporary = save_root.join(format!("host-traffic.json.{}.tmp", std::process::id()));
    fs::create_dir(&temporary).unwrap();
    let expected_save_code = fs::File::create(&temporary).unwrap_err().raw_os_error();
    assert!(
        expected_save_code.is_some(),
        "fixture must exercise a real OS error"
    );
    let event = wait_for_failure(&worker, "save");
    assert_eq!(event.windows_error, expected_save_code);
    assert!(
        event
            .error
            .unwrap()
            .contains(save_root.join("host-traffic.json").to_str().unwrap())
    );
    assert!(
        worker
            .history_snapshot()
            .unwrap()
            .status
            .contains("保存失败")
    );
    drop(worker);
    fs::remove_dir_all(save_root).unwrap();
}
