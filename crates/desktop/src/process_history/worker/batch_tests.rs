use super::{
    Arc, ArcSwap, Command, HistoryDiagnostic, HistoryRange, HistoryTime, Mutex, PathBuf,
    ProcessHistory, ProcessHistoryView, ProcessSnapshot, ProcessSort, VecDeque, mpsc, run_owner, tests,
};
use serde_json::Value;
use std::{path::Path, thread, time::Duration};

struct Saved {
    success: bool,
    data: Option<Value>,
    import_results: usize,
}

struct Worker {
    root: PathBuf,
    sender: Option<mpsc::SyncSender<Command>>,
    view: Arc<ArcSwap<ProcessHistoryView>>,
    diagnostics: Arc<Mutex<VecDeque<HistoryDiagnostic>>>,
    imports: Arc<Mutex<VecDeque<Result<String, String>>>>,
    saves: mpsc::Receiver<Saved>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Worker {
    fn start(
        build: impl FnOnce(&Path, &mut ProcessHistory) -> Vec<Command>,
        before_query: impl FnMut(&Path, &ArcSwap<ProcessHistoryView>) + Send + 'static,
        close_input: bool,
    ) -> Self {
        Self::start_with_save_hook(build, before_query, close_input, |_, _| {})
    }

    fn start_with_save_hook(
        build: impl FnOnce(&Path, &mut ProcessHistory) -> Vec<Command>,
        mut before_query: impl FnMut(&Path, &ArcSwap<ProcessHistoryView>) + Send + 'static,
        close_input: bool,
        mut after_save: impl FnMut(&Path, bool) + Send + 'static,
    ) -> Self {
        let (root, mut history) = tests::history();
        let initial = build(&root, &mut history);
        // A larger fixture queue makes the per-flush limit deterministic. The public
        // handle's 32-slot admission/backpressure is covered by controller tests.
        let (sender, receiver) = mpsc::sync_channel(initial.len().max(32));
        for command in initial {
            sender.send(command).unwrap();
        }
        let sender = if close_input {
            drop(sender);
            None
        } else {
            Some(sender)
        };
        let view = Arc::new(tests::output());
        let diagnostics = Arc::new(Mutex::new(VecDeque::new()));
        let imports = Arc::new(Mutex::new(VecDeque::new()));
        let (saved, saves) = mpsc::channel();
        let saved_path = root.join(super::super::HISTORY_FILE);
        let saved_root = root.clone();
        let saved_imports = Arc::clone(&imports);
        history.save_observer = Some(Box::new(move |success| {
            let data = std::fs::read(&saved_path)
                .ok()
                .map(|bytes| serde_json::from_slice(&bytes).unwrap());
            let _ = saved.send(Saved {
                success,
                data,
                import_results: saved_imports.lock().unwrap().len(),
            });
            after_save(&saved_root, success);
        }));
        let worker_root = root.clone();
        let worker_view = Arc::clone(&view);
        let worker_diagnostics = Arc::clone(&diagnostics);
        let worker_imports = Arc::clone(&imports);
        let thread = thread::spawn(move || {
            run_owner(
                &worker_root,
                Ok(history),
                &receiver,
                &worker_view,
                &worker_diagnostics,
                &worker_imports,
                &mut || before_query(&worker_root, &worker_view),
            );
        });
        Self {
            root,
            sender,
            view,
            diagnostics,
            imports,
            saves,
            thread: Some(thread),
        }
    }

    fn finish(&mut self) {
        self.sender.take();
        self.thread.take().unwrap().join().unwrap();
    }

    fn persisted(&self) -> Value {
        persisted(&self.root)
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn persisted(root: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(root.join(super::super::HISTORY_FILE)).unwrap()).unwrap()
}

fn temporary(root: &Path) -> PathBuf {
    root.join(super::super::HISTORY_FILE)
        .with_extension(format!("json.{}.tmp", std::process::id()))
}

fn snapshot(sequence: u64, bytes: u64, timestamp: u64) -> ProcessSnapshot {
    let mut value = tests::sample(sequence, bytes);
    value.sampled_at_unix_ms = timestamp;
    value
}

fn observe(sequence: u64, bytes: u64, timestamp: u64) -> Command {
    Command::Observe(Box::new(snapshot(sequence, bytes, timestamp)))
}

fn query() -> Command {
    Command::Query(HistoryRange::Today, ProcessSort::UploadTotal, true)
}

fn upload(days: &Value, name: &str) -> u64 {
    days.as_object()
        .unwrap()
        .values()
        .map(|day| day[name]["upload"].as_u64().unwrap_or(0))
        .sum()
}

#[test]
fn queued_observations_flush_in_bounded_batches_and_drain_after_disconnect() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let mut worker = Worker::start(
        |_, _| {
            (1..=40)
                .map(|sequence| observe(sequence, 10, timestamp))
                .collect()
        },
        |_, _| {},
        true,
    );
    worker.finish();
    let saves: Vec<_> = worker.saves.try_iter().collect();
    assert_eq!(saves.len(), 2);
    assert!(saves.iter().all(|save| save.success));
    assert_eq!(saves[0].data.as_ref().unwrap()["sessions"]["1"], 32);
    assert_eq!(saves[1].data.as_ref().unwrap()["sessions"]["1"], 40);
    assert_eq!(upload(&worker.persisted()["days"], "worker.exe"), 400);
    assert!(worker.view.load().error.is_none());
}

#[test]
fn one_batch_preserves_each_observations_local_date() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let previous = timestamp - 172_800_000;
    let previous_date = HistoryTime::date_from_unix_ms(previous).unwrap().to_string();
    let current_date = HistoryTime::date_from_unix_ms(timestamp).unwrap().to_string();
    assert_ne!(previous_date, current_date);
    let mut worker = Worker::start(
        |_, _| vec![observe(1, 10, previous), observe(2, 20, timestamp)],
        |_, _| {},
        true,
    );
    worker.finish();
    let saves: Vec<_> = worker.saves.try_iter().collect();
    assert_eq!(saves.len(), 1);
    assert!(saves[0].success);
    let saved = worker.persisted();
    assert_eq!(saved["days"][&previous_date]["worker.exe"]["upload"], 10);
    assert_eq!(saved["days"][&current_date]["worker.exe"]["upload"], 20);
    assert_eq!(saved["sessions"]["1"], 2);
}

#[test]
fn one_observation_is_saved_while_the_input_remains_open() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let mut worker = Worker::start(|_, _| vec![observe(1, 75, timestamp)], |_, _| {}, false);
    let saved = worker.saves.recv_timeout(Duration::from_secs(3));
    worker.finish();
    assert!(saved.unwrap().success);
    assert_eq!(upload(&worker.persisted()["days"], "worker.exe"), 75);
    assert_eq!(worker.saves.try_iter().count(), 0);
}

#[test]
fn query_and_import_boundaries_preserve_fifo_commits_and_import_acknowledgment() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let (queried, queries) = mpsc::channel();
    let mut worker = Worker::start(
        |root, _| {
            vec![
                observe(1, 10, timestamp),
                observe(2, 20, timestamp),
                query(),
                observe(3, 30, timestamp),
                Command::Import(Box::new(tests::import(root, "legacy.dat", timestamp, 100))),
                observe(4, 40, timestamp),
                query(),
            ]
        },
        move |root, _| queried.send(persisted(root)).unwrap(),
        true,
    );
    worker.finish();
    let saves: Vec<_> = worker.saves.try_iter().collect();
    assert_eq!(saves.len(), 4);
    assert!(saves.iter().all(|save| save.success));
    let sequences: Vec<_> = saves
        .iter()
        .map(|save| save.data.as_ref().unwrap()["sessions"]["1"].as_u64().unwrap())
        .collect();
    assert_eq!(sequences, [2, 3, 3, 4]);
    assert!(saves[1].data.as_ref().unwrap()["imported"].is_null());
    assert_eq!(
        upload(
            &saves[2].data.as_ref().unwrap()["imported"]["days"],
            "imported.exe",
        ),
        100
    );
    assert_eq!(
        saves[2].import_results, 0,
        "the receipt is committed before acknowledgment"
    );
    assert_eq!(saves[3].import_results, 1);
    let queries: Vec<_> = queries.try_iter().collect();
    assert_eq!(queries.len(), 2);
    assert_eq!(upload(&queries[0]["days"], "worker.exe"), 30);
    assert_eq!(upload(&queries[1]["days"], "worker.exe"), 100);
    assert!(worker.imports.lock().unwrap().front().unwrap().is_ok());
}

#[test]
fn record_error_stops_a_batch_commits_its_prefix_and_remains_observable() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let (queried, queries) = mpsc::channel();
    let mut worker = Worker::start(
        |_, history| {
            history
                .observe(
                    &snapshot(1, u64::MAX - 10, timestamp),
                    HistoryTime::from_unix_ms(timestamp).unwrap(),
                )
                .unwrap();
            let mut later = snapshot(4, 7, timestamp);
            later.processes[0].identity.name = "later.exe".into();
            vec![
                observe(2, 5, timestamp),
                observe(3, 10, timestamp),
                query(),
                Command::Observe(Box::new(later)),
            ]
        },
        move |_, view| queried.send(view.load_full()).unwrap(),
        true,
    );
    worker.finish();
    let failed = queries.try_recv().unwrap();
    assert!(
        failed
            .error
            .as_ref()
            .unwrap()
            .contains("upload byte total overflow")
    );
    let saves: Vec<_> = worker.saves.try_iter().collect();
    assert_eq!(saves.len(), 2);
    assert_eq!(saves[0].data.as_ref().unwrap()["sessions"]["1"], 2);
    assert_eq!(upload(&worker.persisted()["days"], "worker.exe"), u64::MAX - 5);
    assert_eq!(upload(&worker.persisted()["days"], "later.exe"), 7);
    let diagnostics = worker.diagnostics.lock().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|event| event.result == "failed" && event.message.contains("overflow"))
    );
    assert!(diagnostics.iter().any(|event| event.result == "recovered"));
}

#[test]
fn record_and_save_failures_keep_both_diagnostics_and_retry_without_recounting() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let (queried, queries) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let mut worker = Worker::start(
        |root, history| {
            history
                .observe(
                    &snapshot(1, u64::MAX - 10, timestamp),
                    HistoryTime::from_unix_ms(timestamp).unwrap(),
                )
                .unwrap();
            std::fs::create_dir(temporary(root)).unwrap();
            vec![
                observe(2, 5, timestamp),
                observe(3, 10, timestamp),
                query(),
                observe(2, 5, timestamp),
            ]
        },
        move |_, view| {
            queried.send(view.load_full()).unwrap();
            resume.recv_timeout(Duration::from_secs(3)).unwrap();
        },
        true,
    );
    let failed = queries.recv_timeout(Duration::from_secs(3));
    let diagnostics = worker.diagnostics.lock().unwrap().clone();
    let saved_before_retry = worker.persisted();
    std::fs::remove_dir(temporary(&worker.root)).unwrap();
    release.send(()).unwrap();
    worker.finish();
    let failed = failed.unwrap();
    assert!(failed.windows_error.is_some());
    assert!(
        diagnostics
            .iter()
            .any(|event| event.result == "failed" && event.message.contains("overflow"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|event| event.result == "failed" && event.windows_error.is_some())
    );
    assert_eq!(upload(&saved_before_retry["days"], "worker.exe"), u64::MAX - 10);
    assert_eq!(upload(&worker.persisted()["days"], "worker.exe"), u64::MAX - 5);
    let results: Vec<_> = worker.saves.try_iter().map(|save| save.success).collect();
    assert_eq!(results, [false, true]);
    assert!(worker.view.load().error.is_none());
    assert!(
        worker
            .diagnostics
            .lock()
            .unwrap()
            .iter()
            .any(|event| event.result == "recovered")
    );
}

#[test]
fn an_all_duplicate_batch_retries_dirty_data_without_recounting() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let mut worker = Worker::start_with_save_hook(
        |root, _| {
            std::fs::create_dir(temporary(root)).unwrap();
            (0..33).map(|_| observe(1, 10, timestamp)).collect()
        },
        |_, _| {},
        true,
        |root, success| {
            if !success {
                std::fs::remove_dir(temporary(root)).unwrap();
            }
        },
    );
    worker.finish();
    let saves: Vec<_> = worker.saves.try_iter().collect();
    let results: Vec<_> = saves.iter().map(|save| save.success).collect();
    assert_eq!(results, [false, true]);
    assert!(saves[0].data.is_none());
    assert_eq!(saves[1].data.as_ref().unwrap()["sessions"]["1"], 1);
    assert_eq!(upload(&worker.persisted()["days"], "worker.exe"), 10);
    assert!(worker.view.load().error.is_none());
}

#[test]
fn disconnect_retries_a_failed_last_batch_before_finishing() {
    let timestamp = super::super::now_unix_ms().unwrap();
    let mut worker = Worker::start(
        |root, _| {
            std::fs::create_dir(temporary(root)).unwrap();
            vec![observe(1, 10, timestamp)]
        },
        |_, _| {},
        true,
    );
    worker.finish();
    let attempts: Vec<_> = worker.saves.try_iter().map(|save| save.success).collect();
    assert_eq!(attempts, [false, false]);
    assert!(worker.view.load().windows_error.is_some());
}
