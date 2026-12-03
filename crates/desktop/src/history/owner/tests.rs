use super::*;
use crate::history::HISTORY_BACKUP_FILE;
use std::{
    fs,
    path::PathBuf,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-history-owner-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn legacy(root: &Path) -> LegacyHistoryImport {
    let path = root.join("history_traffic.dat");
    fs::write(&path, b"lines: \"1\"\n2000/01/01 2/3\n").unwrap();
    LegacyHistoryImport::read(&path).unwrap()
}

#[test]
fn readers_share_one_publication_and_keep_it_after_replacement() {
    let (publisher, reader) = channel();
    assert!(reader.snapshot().is_none());
    publisher.publish(HistorySnapshot {
        rows: Vec::new(),
        status: "first publication".into(),
        error: None,
    });
    let first = reader.snapshot().unwrap();
    let repeated = reader.snapshot().unwrap();
    assert!(Arc::ptr_eq(&first, &repeated));

    publisher.publish(HistorySnapshot {
        rows: Vec::new(),
        status: "replacement".into(),
        error: Some("save failed".into()),
    });
    let replacement = reader.snapshot().unwrap();
    assert!(!Arc::ptr_eq(&first, &replacement));
    assert_eq!(first.status, "first publication");
    assert!(first.error.is_none());
    assert_eq!(replacement.error.as_deref(), Some("save failed"));
}

#[test]
fn committed_import_rows_are_visible_before_its_event_and_completion() {
    let root = root();
    let import = legacy(&root);
    let expected = import.rows();
    let (publisher, reader) = channel();
    let mut owner = HistoryOwner::open(Some(&root), publisher);
    assert_eq!(reader.events().len(), 1);
    assert_eq!(
        reader.snapshot().unwrap().rows,
        [] as [crate::history::DailyTraffic; 0]
    );

    thread::scope(|scope| {
        let task = scope.spawn(|| owner.import(&import));
        let completion = reader.import_result.recv_timeout(Duration::from_secs(3));
        let event = reader.events.recv_timeout(Duration::from_secs(3));
        let visible = reader.snapshot();
        let persisted = HistoryRecorder::open(&root).unwrap().rows();
        task.join().unwrap();

        let event = event.unwrap();
        assert_eq!(event.operation, "import");
        assert!(event.error.is_none());
        let visible = visible.unwrap();
        assert!(visible.error.is_none());
        assert_eq!(visible.rows, expected);
        assert_eq!(persisted, expected);
        assert!(completion.unwrap().unwrap().changed);
        assert!(reader.take_import_result().is_none());
        assert_eq!(reader.snapshot().unwrap().rows, expected);
    });
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn consecutive_import_completions_are_delivered_in_order_without_overwriting() {
    let root = root();
    let import = legacy(&root);
    let (publisher, reader) = channel();
    let mut owner = HistoryOwner::open(Some(&root), publisher);
    reader.events();

    owner.import(&import);
    owner.import(&import);
    let first = reader.take_import_result().unwrap().unwrap();
    let repeated = reader.take_import_result().unwrap().unwrap();
    assert!(first.changed);
    assert!(!repeated.changed);
    assert!(reader.take_import_result().is_none());
    assert_eq!(reader.snapshot().unwrap().rows, import.rows());
    let events = reader.events();
    assert_eq!(events.len(), 2);
    assert!(
        events
            .iter()
            .all(|event| event.operation == "import" && event.error.is_none())
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_import_retains_the_published_native_rows_and_can_be_retried() {
    let root = root();
    let date = LocalDate::new(2000, 1, 1).unwrap();
    let (publisher, reader) = channel();
    let mut owner = HistoryOwner::open(Some(&root), publisher);
    owner.observe(
        Some(MeasuredTraffic {
            sequence: 1,
            download_bytes: 11,
            upload_bytes: 7,
        }),
        date,
    );
    reader.events();
    let previous = reader.snapshot().unwrap();
    let committed = fs::read(root.join(HISTORY_FILE)).unwrap();
    let import = legacy(&root);
    let backup = root.join(HISTORY_BACKUP_FILE);
    fs::create_dir(&backup).unwrap();

    owner.import(&import);
    let failure = reader.take_import_result().unwrap().unwrap_err();
    assert!(failure.contains(HISTORY_BACKUP_FILE));
    let mut events = reader.events();
    assert_eq!(events.len(), 1);
    let event = events.pop().unwrap();
    assert_eq!(event.operation, "import");
    assert_eq!(event.error.as_deref(), Some(failure.as_str()));
    assert!(event.windows_error.is_some());
    let retained = reader.snapshot().unwrap();
    assert_eq!(retained.rows, previous.rows);
    assert_eq!(retained.status, previous.status);
    assert_eq!(retained.error, previous.error);
    assert_eq!(fs::read(root.join(HISTORY_FILE)).unwrap(), committed);

    fs::remove_dir(&backup).unwrap();
    owner.import(&import);
    assert!(reader.take_import_result().unwrap().unwrap().changed);
    let snapshot = reader.snapshot().unwrap();
    let rows = &snapshot.rows;
    assert_eq!((rows[0].date, rows[0].total_bytes()), (date, 5138));
    assert_eq!(&HistoryRecorder::open(&root).unwrap().rows(), rows);
    fs::remove_dir_all(root).unwrap();
}
