#[path = "../src/test_support.rs"]
mod test_support;

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::history::{
    HISTORY_BACKUP_FILE, HISTORY_FILE, HistoryRecorder, LegacyHistoryImport,
};

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-history-recovery-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}
fn native(upload: u64) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"version":1,"unit":"bytes","date_semantics":"interval-end-local-date","native_days":[{"date":"2026-12-01","upload_bytes":upload,"download_bytes":8}]})).unwrap()
}
fn import(root: &Path, kib: u64) -> LegacyHistoryImport {
    let source = root.join("legacy.dat");
    fs::write(&source, format!("lines: \"1\"\n2026/12/01 {kib}/2\n")).unwrap();
    LegacyHistoryImport::read(&source).unwrap()
}

#[test]
fn backup_rotates_only_committed_data_and_restores_native_and_import_receipts_once() {
    let root = root();
    fs::write(root.join(HISTORY_FILE), native(7)).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let first = import(&root, 1);
    history.import_legacy(&first).unwrap();
    let first_commit = fs::read(root.join(HISTORY_FILE)).unwrap();
    let second = import(&root, 3);
    history.import_legacy(&second).unwrap();
    assert_eq!(
        fs::read(root.join(HISTORY_BACKUP_FILE)).unwrap(),
        first_commit
    );
    drop(history);
    let damaged = b"truncated history";
    fs::write(root.join(HISTORY_FILE), damaged).unwrap();
    let mut recovered = HistoryRecorder::open(&root).unwrap();
    assert_eq!(recovered.rows()[0].upload_bytes, 7 + 1024);
    assert_eq!(recovered.rows()[0].download_bytes, 8 + 2048);
    assert!(!recovered.import_legacy(&first).unwrap().changed);
    assert!(
        recovered
            .recovery_status()
            .unwrap()
            .contains(HISTORY_BACKUP_FILE)
    );
    assert_eq!(fs::read(root.join(HISTORY_FILE)).unwrap(), first_commit);
    assert_eq!(
        fs::read(root.join(HISTORY_BACKUP_FILE)).unwrap(),
        first_commit
    );
    let preserved: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(Result::unwrap)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("host-traffic.json.corrupt-")
        })
        .collect();
    assert_eq!(preserved.len(), 1);
    assert_eq!(fs::read(preserved[0].path()).unwrap(), damaged);
    drop(recovered);
    assert!(
        HistoryRecorder::open(&root)
            .unwrap()
            .recovery_status()
            .is_none()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_primary_recovers_but_valid_primary_is_never_merged_with_an_older_backup() {
    let root = root();
    fs::write(root.join(HISTORY_BACKUP_FILE), native(900)).unwrap();
    let history = HistoryRecorder::open(&root).unwrap();
    assert_eq!(history.rows()[0].upload_bytes, 900);
    assert!(history.recovery_status().is_some());
    drop(history);
    fs::write(root.join(HISTORY_FILE), native(1)).unwrap();
    let history = HistoryRecorder::open(&root).unwrap();
    assert_eq!(history.rows()[0].upload_bytes, 1);
    assert!(history.recovery_status().is_none());
    drop(history);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn damaged_backup_or_unsupported_primary_never_replace_either_source() {
    let root = root();
    let primary = root.join(HISTORY_FILE);
    let backup = root.join(HISTORY_BACKUP_FILE);
    fs::write(&primary, b"damaged primary").unwrap();
    fs::write(&backup, b"damaged backup").unwrap();
    assert!(HistoryRecorder::open(&root).is_err());
    assert_eq!(fs::read(&primary).unwrap(), b"damaged primary");
    assert_eq!(fs::read(&backup).unwrap(), b"damaged backup");
    let mut future: serde_json::Value = serde_json::from_slice(&native(42)).unwrap();
    future["version"] = 2.into();
    let future = serde_json::to_vec(&future).unwrap();
    fs::write(&primary, &future).unwrap();
    fs::write(&backup, native(3)).unwrap();
    assert_eq!(
        HistoryRecorder::open(&root).err().unwrap().kind(),
        std::io::ErrorKind::Unsupported
    );
    assert_eq!(fs::read(&primary).unwrap(), future);
    assert_eq!(fs::read(&backup).unwrap(), native(3));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_failed_backup_prevents_import_commit_and_can_be_retried() {
    let root = root();
    let primary = root.join(HISTORY_FILE);
    fs::write(&primary, native(7)).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let import = import(&root, 1);
    let backup = root.join(HISTORY_BACKUP_FILE);
    fs::create_dir(&backup).unwrap();
    assert!(history.import_legacy(&import).is_err());
    assert_eq!(history.rows()[0].upload_bytes, 7);
    assert_eq!(fs::read(&primary).unwrap(), native(7));
    assert!(history.import_summary().is_none());
    fs::remove_dir(&backup).unwrap();
    assert!(history.import_legacy(&import).unwrap().changed);
    assert_eq!(fs::read(&backup).unwrap(), native(7));
    assert_eq!(
        HistoryRecorder::open(&root).unwrap().rows()[0].upload_bytes,
        1031
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failure_to_replace_primary_does_not_put_an_uncommitted_import_in_the_backup() {
    let root = root();
    let primary = root.join(HISTORY_FILE);
    fs::write(&primary, native(7)).unwrap();
    let mut history = HistoryRecorder::open(&root).unwrap();
    let import = import(&root, 1);
    let temporary = root.join(format!("host-traffic.json.{}.tmp", std::process::id()));
    fs::create_dir(&temporary).unwrap();
    let lock = test_support::block_replace(&primary);
    assert!(history.import_legacy(&import).is_err());
    assert_eq!(fs::read(&primary).unwrap(), native(7));
    assert_eq!(fs::read(root.join(HISTORY_BACKUP_FILE)).unwrap(), native(7));
    drop(lock);
    fs::remove_dir(&temporary).unwrap();
    assert!(history.import_legacy(&import).unwrap().changed);
    fs::remove_dir_all(root).unwrap();
}
