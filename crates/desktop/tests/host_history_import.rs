#[path = "../src/test_support.rs"]
mod test_support;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::history::{HistoryRecorder, LegacyHistoryImport};

fn root() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "tm-import-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn original_kib_dates_and_unknown_totals_survive_import_repeat_and_restart() {
    let root = root();
    let source = root.join("history_traffic.dat");
    let original = b"lines: \"3\"\r\n2026/10/14 1/2\r\n2026/10/13 3\r\n2026/10/12 0/4\r\n";
    fs::write(&source, original).unwrap();
    let import = LegacyHistoryImport::read(&source).unwrap();
    assert_eq!(import.rows().len(), 3);
    assert!(import.summary().contains("2026-10-12"));
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    assert!(recorder.import_legacy(&import).unwrap().changed);
    let rows = recorder.rows();
    assert_eq!(
        (
            rows[0].upload_bytes,
            rows[0].download_bytes,
            rows[0].total_bytes()
        ),
        (1024, 2048, 3072)
    );
    assert_eq!(
        (
            rows[1].upload_bytes,
            rows[1].download_bytes,
            rows[1].unknown_direction_bytes
        ),
        (0, 0, 3072)
    );
    assert!(!rows[1].directional_complete());
    assert!(!recorder.import_legacy(&import).unwrap().changed);
    let copied = root.join("copy.dat");
    fs::write(&copied, original).unwrap();
    assert!(
        !recorder
            .import_legacy(&LegacyHistoryImport::read(&copied).unwrap())
            .unwrap()
            .changed
    );
    drop(recorder);
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    assert_eq!(recorder.rows(), rows);
    assert!(
        recorder
            .import_summary()
            .unwrap()
            .contains("history_traffic.dat")
    );
    assert!(!recorder.import_legacy(&import).unwrap().changed);
    assert_eq!(fs::read(&source).unwrap(), original);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn replacing_a_snapshot_preserves_native_traffic_and_failed_import_is_not_committed() {
    let root = root();
    fs::write(root.join("host-traffic.json"), r#"{"version":1,"unit":"bytes","date_semantics":"interval-end-local-date","native_days":[{"date":"2026-10-14","upload_bytes":7,"download_bytes":11}]}"#).unwrap();
    let source = root.join("history_traffic.dat");
    fs::write(&source, b"lines: \"1\"\n2026/10/14 1/2\n").unwrap();
    let first = LegacyHistoryImport::read(&source).unwrap();
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    recorder.import_legacy(&first).unwrap();
    assert_eq!(recorder.rows()[0].total_bytes(), 3090);
    fs::write(&source, b"lines: \"2\"\n2026/10/14 2/3\n2026/10/14 1\n").unwrap();
    let replacement = LegacyHistoryImport::read(&source).unwrap();
    let temporary = root.join(format!("host-traffic.json.{}.tmp", std::process::id()));
    fs::create_dir(&temporary).unwrap();
    let lock = test_support::block_replace(&root.join("host-traffic.json"));
    let before = fs::read(root.join("host-traffic.json")).unwrap();
    assert!(
        recorder
            .import_legacy(&replacement)
            .unwrap_err()
            .to_string()
            .contains("host-traffic.json")
    );
    assert_eq!(recorder.rows()[0].total_bytes(), 3090);
    assert_eq!(fs::read(root.join("host-traffic.json")).unwrap(), before);
    drop(lock);
    fs::remove_dir(&temporary).unwrap();
    assert!(recorder.import_legacy(&replacement).unwrap().changed);
    drop(recorder);
    let row = &HistoryRecorder::open(&root).unwrap().rows()[0];
    assert_eq!(
        (
            row.upload_bytes,
            row.download_bytes,
            row.unknown_direction_bytes,
            row.total_bytes()
        ),
        (2055, 3083, 1024, 6162)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn malformed_or_missing_sources_report_the_source_and_leave_the_store_unchanged() {
    let root = root();
    let source = root.join("history_traffic.dat");
    assert!(
        LegacyHistoryImport::read(&source)
            .unwrap_err()
            .to_string()
            .contains("history_traffic.dat")
    );
    for text in [
        "",
        "lines: \"2\"\n2026/10/14 1/2\n",
        "lines: \"1\"\n2026/02/30 1/2\n",
        "lines: \"1\"\n2026/10/14 -1/2\n",
        "lines: \"1\"\n2026/10/14 18014398509481984\n",
        "lines: \"1\"\n2026/10/14 1/\n",
        "lines: \"1\"\n2026/10/14 9007199254740992/9007199254740992\n",
    ] {
        fs::write(&source, text).unwrap();
        let error = LegacyHistoryImport::read(&source).unwrap_err().to_string();
        assert!(
            error.contains("history_traffic.dat") && error.contains("line"),
            "{error}"
        );
        assert!(!root.join("host-traffic.json").exists());
        assert_eq!(fs::read_to_string(&source).unwrap(), text);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn leap_days_zero_records_and_future_dates_preserve_the_source_dates() {
    let root = root();
    let source = root.join("history_traffic.dat");
    fs::write(
        &source,
        b"lines: \"3\"\n2024/02/29 0/0\n3000/01/01 1\n2024/02/29 2/3\n",
    )
    .unwrap();
    let import = LegacyHistoryImport::read(&source).unwrap();
    assert!(import.summary().contains("未来日期"));
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    recorder.import_legacy(&import).unwrap();
    assert_eq!(recorder.rows()[0].date.to_string(), "3000-01-01");
    assert_eq!(recorder.rows()[1].total_bytes(), 5120);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn active_worker_serializes_import_with_sampling_and_reports_the_persisted_result() {
    use std::time::{Duration, Instant};
    use traffic_monitor_rs::monitor::MonitorWorker;
    let root = root();
    fs::write(root.join("host-traffic.json"), r#"{"version":1,"unit":"bytes","date_semantics":"interval-end-local-date","native_days":[{"date":"2000-01-01","upload_bytes":7,"download_bytes":11}]}"#).unwrap();
    let source = root.join("history_traffic.dat");
    fs::write(&source, b"lines: \"1\"\n2000/01/01 2/3\n").unwrap();
    let worker = MonitorWorker::start_with_history(root.clone()).unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    worker.import_history(LegacyHistoryImport::read(&source).unwrap());
    let deadline = Instant::now() + Duration::from_secs(4);
    let result = loop {
        if let Some(result) = worker.take_import_result() {
            break result.unwrap();
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(result.changed);
    std::thread::sleep(Duration::from_millis(1100));
    drop(worker);
    let rows = HistoryRecorder::open(&root).unwrap().rows();
    assert!(
        rows.iter()
            .any(|row| row.date.to_string() == "2000-01-01" && row.total_bytes() == 5138)
    );
    assert!(rows.iter().any(|row| row.date.to_string() != "2000-01-01"));
    fs::remove_dir_all(root).unwrap();
}
