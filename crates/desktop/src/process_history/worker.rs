//! A desktop-owned worker consumes every interval before any view coalescing.
use super::{HistoryRange, HistoryTime, HistoryTotal, ProcessHistory};
use crate::{
    history::LocalDate,
    process_details::{ProcessDetailsRow, ProcessSort},
    process_monitor::ProcessSnapshot,
};
use arc_swap::ArcSwap;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
mod batch;
#[cfg(test)]
mod batch_tests;

enum Command {
    Observe(Box<ProcessSnapshot>),
    Query(HistoryRange, ProcessSort, bool),
    Import(Box<crate::process_import::ProcessHistoryImport>),
}

/// Owns admission for one already accepted IPC read/batch, never a UI lifetime.
/// Blocking sends happen only on the background publisher and outside shared locks.
pub(crate) struct ProcessHistoryAdmission {
    commands: mpsc::SyncSender<Command>,
}
impl ProcessHistoryAdmission {
    pub(crate) fn observe(
        &self,
        snapshot: &ProcessSnapshot,
        on_backpressure: impl FnOnce(),
    ) -> std::io::Result<()> {
        let mut interval = snapshot.clone();
        interval.connections = None;
        interval.flows.clear();
        interval.attribution_diagnostics = None;
        let command = Command::Observe(Box::new(interval));
        match self.commands.try_send(command) {
            Ok(()) => Ok(()),
            Err(mpsc::TrySendError::Full(command)) => {
                on_backpressure();
                self.commands.send(command).map_err(|_| {
                    std::io::Error::other("history worker closed before interval admission")
                })
            }
            Err(mpsc::TrySendError::Disconnected(_)) => Err(std::io::Error::other(
                "history worker closed before interval admission",
            )),
        }
    }
}
#[derive(Clone, Debug)]
pub struct HistoryDiagnostic {
    pub operation: &'static str,
    pub result: &'static str,
    pub message: String,
    pub windows_error: Option<i32>,
}
#[derive(Clone, Debug)]
pub struct ProcessHistoryView {
    pub revision: u64,
    pub range: HistoryRange,
    pub sort: ProcessSort,
    pub descending: bool,
    pub rows: Vec<ProcessDetailsRow>,
    pub error: Option<String>,
    pub windows_error: Option<i32>,
}
#[derive(Clone)]
pub struct ProcessHistoryHandle {
    // UI/control admission closes promptly; current IPC-batch tokens finish independently.
    commands: Arc<Mutex<Option<mpsc::SyncSender<Command>>>>,
    view: Arc<ArcSwap<ProcessHistoryView>>,
    diagnostics: Arc<Mutex<VecDeque<HistoryDiagnostic>>>,
    thread: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
    import_results: Arc<Mutex<VecDeque<Result<String, String>>>>,
}
impl ProcessHistoryHandle {
    /// Only the desktop binds its explicit current-user directory. No service path is resolved.
    /// # Errors
    /// Reports inability to start the worker.
    pub fn start(root: PathBuf) -> std::io::Result<Self> {
        Self::spawn(root, || {})
    }
    #[cfg(test)]
    pub(crate) fn start_with_query_hook(
        root: PathBuf,
        before_query: impl FnMut() + Send + 'static,
    ) -> std::io::Result<Self> {
        Self::spawn(root, before_query)
    }
    fn spawn(
        root: PathBuf,
        mut before_query: impl FnMut() + Send + 'static,
    ) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::sync_channel(32);
        let view = Arc::new(ArcSwap::from_pointee(ProcessHistoryView {
            revision: 0,
            range: HistoryRange::Today,
            sort: ProcessSort::Download,
            descending: true,
            rows: Vec::new(),
            error: None,
            windows_error: None,
        }));
        let output = Arc::clone(&view);
        let diagnostics = Arc::new(Mutex::new(VecDeque::new()));
        let events = Arc::clone(&diagnostics);
        let import_results = Arc::new(Mutex::new(VecDeque::new()));
        let results = Arc::clone(&import_results);
        let thread = std::thread::Builder::new()
            .name("process-history".into())
            .spawn(move || {
                run(
                    &root,
                    &receiver,
                    &output,
                    &events,
                    &results,
                    &mut before_query,
                );
            })?;
        Ok(Self {
            commands: Arc::new(Mutex::new(Some(commands))),
            view,
            diagnostics,
            thread: Arc::new(Mutex::new(Some(thread))),
            import_results,
        })
    }
    #[must_use]
    pub fn snapshot(&self) -> Arc<ProcessHistoryView> {
        self.view.load_full()
    }
    pub fn query(&self, range: HistoryRange, sort: ProcessSort, descending: bool) {
        self.send(Command::Query(range, sort, descending));
    }
    pub fn import(&self, import: crate::process_import::ProcessHistoryImport) {
        self.send(Command::Import(Box::new(import)));
    }
    #[must_use]
    pub fn take_import_result(&self) -> Option<Result<String, String>> {
        self.import_results
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop_front()
    }
    /// Drains load/failure/recovery events independently of view coalescing.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<HistoryDiagnostic> {
        self.diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .drain(..)
            .collect()
    }
    /// Acquire before a nonblocking pipe read so shutdown cannot invalidate an accepted batch.
    pub(crate) fn begin_admission(&self) -> Option<ProcessHistoryAdmission> {
        self.commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .map(|commands| ProcessHistoryAdmission {
                commands: commands.clone(),
            })
    }
    fn send(&self, command: Command) {
        let commands = self
            .commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(commands) = commands.as_ref()
            && let Err(error) = commands.try_send(command)
        {
            let (mpsc::TrySendError::Full(command) | mpsc::TrySendError::Disconnected(command)) =
                error;
            if matches!(&command, Command::Import(_)) {
                self.import_results
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push_back(Err(
                        "history worker queue full or closed; import not admitted".into(),
                    ));
            }
            let mut diagnostics = self
                .diagnostics
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            diagnostics.push_back(HistoryDiagnostic {
                operation: "admission",
                result: "failed",
                message: "bounded history queue full or closed; operation not admitted".into(),
                windows_error: None,
            });
            while diagnostics.len() > 32 {
                diagnostics.pop_front();
            }
        }
    }
    pub(crate) fn shutdown(&self) {
        let mut commands = self
            .commands
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Close UI admission without waiting for queue space. An in-flight IPC batch
        // owns its sender until all accepted intervals are queued; only then can the
        // receiver reach its disconnected/final-save path after draining those bytes.
        commands.take();
    }
    /// Waits after closing history admission, independently of service management completion.
    pub(crate) fn finish(&self) -> std::io::Result<()> {
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        if let Some(thread) = thread {
            thread
                .join()
                .map_err(|_| std::io::Error::other("process history worker panicked"))?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Projection {
    totals_key: Option<(u64, HistoryRange, LocalDate)>,
    totals: Vec<HistoryTotal>,
    rows_key: Option<(u64, ProcessSort, bool)>,
    clock: Option<(u64, HistoryRange, HistoryTime)>,
}
impl Projection {
    fn time(&mut self, timestamp: u64, range: HistoryRange) -> std::io::Result<HistoryTime> {
        let second = timestamp / 1000;
        if let Some((previous, previous_range, time)) = self.clock
            && previous == second
            && previous_range == range
        {
            return Ok(time);
        }
        let time = HistoryTime::for_range(timestamp, range)?;
        self.clock = Some((second, range, time));
        Ok(time)
    }
    fn rows(
        &mut self,
        history: &ProcessHistory,
        time: HistoryTime,
        query: (HistoryRange, ProcessSort, bool),
    ) -> Option<Vec<ProcessDetailsRow>> {
        let totals_key = (history.revision, query.0, time.date);
        if self.totals_key != Some(totals_key) {
            self.totals = history.totals(query.0, time.date);
            self.totals_key = Some(totals_key);
            self.rows_key = None;
        }
        let rows_key = (time.seconds(query.0), query.1, query.2);
        if self.rows_key == Some(rows_key) {
            return None;
        }
        self.rows_key = Some(rows_key);
        Some(super::project_rows(
            &self.totals,
            rows_key.0,
            query.1,
            query.2,
        ))
    }
}

fn publish(
    output: &ArcSwap<ProcessHistoryView>,
    query: (HistoryRange, ProcessSort, bool),
    rows: Option<Vec<ProcessDetailsRow>>,
    error: Option<String>,
    windows_error: Option<i32>,
) {
    let previous = output.load();
    if previous.revision != 0
        && (previous.range, previous.sort, previous.descending) == query
        && rows.as_ref().is_none_or(|rows| *rows == previous.rows)
        && previous.error == error
        && previous.windows_error == windows_error
    {
        return;
    }
    output.store(Arc::new(ProcessHistoryView {
        revision: previous.revision.wrapping_add(1),
        range: query.0,
        sort: query.1,
        descending: query.2,
        rows: rows.unwrap_or_else(|| previous.rows.clone()),
        error,
        windows_error,
    }));
}

fn run(
    root: &std::path::Path,
    receiver: &mpsc::Receiver<Command>,
    output: &ArcSwap<ProcessHistoryView>,
    diagnostics: &Mutex<VecDeque<HistoryDiagnostic>>,
    import_results: &Mutex<VecDeque<Result<String, String>>>,
    before_query: &mut impl FnMut(),
) {
    run_owner(
        root,
        ProcessHistory::open(root),
        receiver,
        output,
        diagnostics,
        import_results,
        before_query,
    );
}

#[allow(
    clippy::too_many_lines,
    reason = "one serial worker orders observations, imports, persistence and view publication"
)]
fn run_owner(
    root: &std::path::Path,
    mut recorder: std::io::Result<ProcessHistory>,
    receiver: &mpsc::Receiver<Command>,
    output: &ArcSwap<ProcessHistoryView>,
    diagnostics: &Mutex<VecDeque<HistoryDiagnostic>>,
    import_results: &Mutex<VecDeque<Result<String, String>>>,
    before_query: &mut impl FnMut(),
) {
    let mut query = (HistoryRange::Today, ProcessSort::Download, true);
    let mut projection = Projection::default();
    let mut previous_error = None;
    let mut initial = true;
    let mut pending = None;
    loop {
        let command = if initial {
            initial = false;
            None
        } else if let Some(command) = pending.take() {
            Some(command)
        } else {
            Some(receiver.recv_timeout(Duration::from_secs(1)))
        };
        let opening = command.is_none();
        let mut shutdown = false;
        let result = match command {
            Some(Ok(Command::Observe(snapshot))) => {
                if let Ok(recorder) = &mut recorder {
                    let outcome = batch::observe(recorder, *snapshot, receiver);
                    pending = outcome.next;
                    if let Some(error) = outcome.record_error {
                        diagnostics
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .push_back(HistoryDiagnostic {
                                operation: "record",
                                result: "failed",
                                message: error.to_string(),
                                windows_error: crate::history::windows_error(&error),
                            });
                    }
                    outcome.result
                } else {
                    Ok(())
                }
            }
            Some(Ok(Command::Query(range, sort, descending))) => {
                before_query();
                query = (range, sort, descending);
                recorder.as_mut().map_or(Ok(()), ProcessHistory::save)
            }
            Some(Ok(Command::Import(import))) => {
                let result = match &mut recorder {
                    Ok(recorder) => recorder.import(&import),
                    Err(error) => Err(std::io::Error::other(error.to_string())),
                };
                import_results
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push_back(
                        result
                            .as_ref()
                            .map(|()| {
                                crate::localization::format(
                                    "ui.imported_snapshot_saved_native_observations_retained",
                                    &[&import.summary()],
                                )
                            })
                            .map_err(ToString::to_string),
                    );
                result
            }
            Some(Err(mpsc::RecvTimeoutError::Disconnected)) => {
                shutdown = true;
                recorder.as_mut().map_or(Ok(()), ProcessHistory::save)
            }
            _ => recorder.as_mut().map_or(Ok(()), ProcessHistory::save),
        };
        let failure = recorder.as_ref().err().or(result.as_ref().err());
        let mut error = failure.map(ToString::to_string);
        let mut windows_error = failure.and_then(crate::history::windows_error);
        let mut rows = Some(Vec::new());
        if let Ok(recorder) = &recorder {
            match super::now_unix_ms().and_then(|timestamp| projection.time(timestamp, query.0)) {
                Ok(time) => rows = projection.rows(recorder, time, query),
                Err(failure) => {
                    projection.rows_key = None;
                    error = Some(failure.to_string());
                    windows_error = crate::history::windows_error(&failure);
                }
            }
        }
        if opening || error != previous_error {
            diagnostics
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_back(HistoryDiagnostic {
                    operation: if opening { "open" } else { "record" },
                    result: if error.is_some() {
                        "failed"
                    } else if opening {
                        "loaded"
                    } else {
                        "recovered"
                    },
                    message: error.clone().unwrap_or_else(|| {
                        format!(
                            "{}: process history ready",
                            root.join(super::HISTORY_FILE).display()
                        )
                    }),
                    windows_error,
                });
            previous_error.clone_from(&error);
        }
        publish(output, query, rows, error, windows_error);
        if shutdown {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Arc, ArcSwap, HistoryRange, HistoryTime, LocalDate, PathBuf, ProcessHistory,
        ProcessHistoryView, ProcessSnapshot, ProcessSort, Projection, publish,
    };
    use crate::process_import::{LegacyClock, ProcessHistoryImport};
    use crate::process_monitor::{CaptureState, ProcessIdentity, ProcessTraffic};

    pub(super) fn history() -> (PathBuf, ProcessHistory) {
        let root = std::env::temp_dir().join(format!(
            "tm-history-projection-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let history = ProcessHistory::open(&root).unwrap();
        (root, history)
    }
    fn time(day: u16, elapsed_seconds: u64) -> HistoryTime {
        HistoryTime {
            date: LocalDate::new(2026, 10, day).unwrap(),
            elapsed_seconds,
            previous_day_seconds: [86_400; 29],
        }
    }
    pub(super) fn sample(sequence: u64, upload_bytes: u64) -> ProcessSnapshot {
        ProcessSnapshot {
            session_id: 1,
            sequence,
            interval_ns: 1_000_000_000,
            state: CaptureState::Available,
            processes: vec![ProcessTraffic {
                identity: ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "worker.exe".into(),
                },
                upload_bytes,
                download_bytes: 0,
            }],
            ..ProcessSnapshot::idle()
        }
    }
    pub(super) fn output() -> ArcSwap<ProcessHistoryView> {
        ArcSwap::from_pointee(ProcessHistoryView {
            revision: 0,
            range: HistoryRange::Today,
            sort: ProcessSort::Upload,
            descending: false,
            rows: Vec::new(),
            error: None,
            windows_error: None,
        })
    }
    pub(super) fn import(
        root: &std::path::Path,
        name: &str,
        timestamp: u64,
        upload: u64,
    ) -> ProcessHistoryImport {
        let mut bytes = Vec::new();
        for value in [0x504e_4d48_u32, 4, 1] {
            bytes.extend(value.to_le_bytes());
        }
        for value in ["imported.exe", "C:\\fixture\\imported.exe"] {
            let text: Vec<_> = value.encode_utf16().collect();
            bytes.extend(u32::try_from(text.len()).unwrap().to_le_bytes());
            for character in text {
                bytes.extend(character.to_le_bytes());
            }
        }
        bytes.extend(1_u32.to_le_bytes());
        for value in [timestamp, 0, upload] {
            bytes.extend(value.to_le_bytes());
        }
        for _ in 0..3 {
            bytes.extend(0_u32.to_le_bytes());
        }
        let path = root.join(name);
        std::fs::write(&path, bytes).unwrap();
        ProcessHistoryImport::read(
            &path,
            LegacyClock {
                wall_unix_ms: timestamp,
                uptime_ms: 0,
            },
        )
        .unwrap()
    }

    #[test]
    fn view_identity_changes_for_data_query_clock_and_errors_without_recounting_intervals() {
        let (root, mut history) = history();
        let interval = sample(1, 120);
        history.observe(&interval, time(24, 60)).unwrap();
        let mut projection = Projection::default();
        let output = output();
        let query = (HistoryRange::Today, ProcessSort::Upload, false);
        publish(
            &output,
            query,
            projection.rows(&history, time(24, 60), query),
            None,
            None,
        );
        let first = output.load_full();
        assert_eq!(first.rows[0].upload_rate, Some(2.0));

        history.observe(&interval, time(24, 60)).unwrap();
        let unchanged = projection.rows(&history, time(24, 60), query);
        assert!(unchanged.is_none());
        publish(&output, query, unchanged, None, None);
        assert!(Arc::ptr_eq(&first, &output.load_full()));

        publish(
            &output,
            query,
            projection.rows(&history, time(24, 120), query),
            None,
            None,
        );
        let later = output.load_full();
        assert_eq!(later.rows[0].upload_total, 120);
        assert_eq!(later.rows[0].upload_rate, Some(1.0));
        assert_eq!(later.revision, first.revision + 1);

        let sorted = (HistoryRange::Today, ProcessSort::Name, true);
        publish(
            &output,
            sorted,
            projection.rows(&history, time(24, 120), sorted),
            None,
            None,
        );
        assert_eq!(output.load().sort, ProcessSort::Name);
        publish(&output, sorted, None, Some("save failed".into()), Some(5));
        let failed = output.load_full();
        assert_eq!(failed.rows[0].upload_total, 120);
        publish(&output, sorted, None, Some("save failed".into()), Some(5));
        assert!(Arc::ptr_eq(&failed, &output.load_full()));
        publish(&output, sorted, None, None, None);
        assert!(output.load().error.is_none());

        publish(
            &output,
            sorted,
            projection.rows(&history, time(25, 1), sorted),
            None,
            None,
        );
        assert_eq!(
            output.load().rows,
            [] as [crate::process_details::ProcessDetailsRow; 0]
        );
        history.observe(&sample(2, 15), time(25, 1)).unwrap();
        publish(
            &output,
            sorted,
            projection.rows(&history, time(25, 1), sorted),
            None,
            None,
        );
        assert_eq!(output.load().rows[0].upload_total, 15);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn yesterday_ignores_today_elapsed_time_and_keeps_full_local_day_divisor() {
        let (root, mut history) = history();
        history.observe(&sample(1, 82_800), time(23, 10)).unwrap();
        let mut projection = Projection::default();
        let query = (HistoryRange::Yesterday, ProcessSort::Name, false);
        let mut clock = time(24, 60);
        clock.previous_day_seconds[0] = 82_800;
        let rows = projection.rows(&history, clock, query).unwrap();
        assert_eq!(rows[0].upload_rate, Some(1.0));
        clock.elapsed_seconds = 3600;
        assert!(projection.rows(&history, clock, query).is_none());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn same_second_import_invalidates_totals_while_receipt_only_changes_keep_the_view() {
        let (root, mut history) = history();
        let timestamp = 1_792_800_000_000;
        let clock = HistoryTime::from_unix_ms(timestamp).unwrap();
        let query = (HistoryRange::Today, ProcessSort::UploadTotal, false);
        let mut projection = Projection::default();
        let output = output();
        history
            .import(&import(&root, "first.dat", timestamp, 120))
            .unwrap();
        publish(
            &output,
            query,
            projection.rows(&history, clock, query),
            None,
            None,
        );
        let first = output.load_full();
        assert_eq!(first.rows[0].upload_total, 120);

        history
            .import(&import(&root, "moved.dat", timestamp, 120))
            .unwrap();
        let unchanged = projection.rows(&history, clock, query);
        assert!(unchanged.is_none());
        publish(&output, query, unchanged, None, None);
        assert!(Arc::ptr_eq(&first, &output.load_full()));
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join(super::super::HISTORY_FILE)).unwrap())
                .unwrap();
        // Receipts retain read_source's canonical path, including Windows' verbatim prefix.
        let moved_source = std::fs::canonicalize(root.join("moved.dat")).unwrap();
        assert_eq!(
            saved["imported"]["source"],
            serde_json::to_value(moved_source).unwrap()
        );

        history
            .import(&import(&root, "updated.dat", timestamp, 240))
            .unwrap();
        publish(
            &output,
            query,
            projection.rows(&history, clock, query),
            None,
            None,
        );
        let updated = output.load_full();
        assert_eq!(updated.rows[0].upload_total, 240);
        assert_eq!(updated.revision, first.revision + 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
