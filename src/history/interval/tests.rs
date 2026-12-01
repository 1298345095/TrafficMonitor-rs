use super::MeasuredTraffic;
use crate::history::{HISTORY_FILE, HistoryRecorder, LocalDate};
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-history-interval-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn interval_identity_survives_midnight_and_date_changes_without_recounting() {
    let root = root();
    let before = LocalDate::new(2026, 10, 15).unwrap();
    let after = LocalDate::new(2026, 10, 16).unwrap();
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    let first = MeasuredTraffic {
        sequence: 1,
        download_bytes: 100,
        upload_bytes: 20,
    };
    recorder.observe(first, before).unwrap();
    recorder.observe(first, after).unwrap();
    assert_eq!(recorder.rows().len(), 1);
    recorder
        .observe(
            MeasuredTraffic {
                sequence: 2,
                download_bytes: 200,
                upload_bytes: 30,
            },
            after,
        )
        .unwrap();
    recorder.observe(first, before).unwrap();
    recorder
        .observe(
            MeasuredTraffic {
                sequence: 3,
                download_bytes: 7,
                upload_bytes: 2,
            },
            before,
        )
        .unwrap();
    let rows = recorder.rows();
    assert_eq!((rows[0].date, rows[0].total_bytes()), (after, 230));
    assert_eq!((rows[1].date, rows[1].total_bytes()), (before, 129));
    assert_eq!(HistoryRecorder::open(&root).unwrap().rows(), rows);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_interval_retries_pending_bytes_without_assigning_them_to_a_new_date() {
    let root = root();
    let before = LocalDate::new(2026, 10, 15).unwrap();
    let after = LocalDate::new(2026, 10, 16).unwrap();
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    let interval = MeasuredTraffic {
        sequence: 1,
        download_bytes: 100,
        upload_bytes: 50,
    };
    let path = root.join(HISTORY_FILE);
    fs::create_dir(&path).unwrap();
    assert!(recorder.observe(interval, before).is_err());
    fs::remove_dir(&path).unwrap();

    recorder.observe(None::<MeasuredTraffic>, after).unwrap();
    recorder.observe(interval, after).unwrap();
    let rows = HistoryRecorder::open(&root).unwrap().rows();
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].date, rows[0].total_bytes()), (before, 150));
    fs::remove_dir_all(root).unwrap();
}
