//! A desktop-owned worker consumes every interval before any view coalescing.
use super::{HistoryRange, HistoryTime, ProcessHistory};
use crate::{
    process_details::{ProcessDetailsRow, ProcessSort},
    process_monitor::ProcessSnapshot,
};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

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
    view: Arc<Mutex<Arc<ProcessHistoryView>>>,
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
        let view = Arc::new(Mutex::new(Arc::new(ProcessHistoryView {
            revision: 0,
            range: HistoryRange::Today,
            sort: ProcessSort::Download,
            descending: true,
            rows: Vec::new(),
            error: None,
            windows_error: None,
        })));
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
        Arc::clone(
            &self
                .view
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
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
        if let Some(commands) = commands.as_ref() {
            if let Err(error) = commands.try_send(command) {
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
#[allow(
    clippy::too_many_lines,
    reason = "one serial worker orders observations, imports, persistence and view publication"
)]
fn run(
    root: &std::path::Path,
    receiver: &mpsc::Receiver<Command>,
    output: &Mutex<Arc<ProcessHistoryView>>,
    diagnostics: &Mutex<VecDeque<HistoryDiagnostic>>,
    import_results: &Mutex<VecDeque<Result<String, String>>>,
    before_query: &mut impl FnMut(),
) {
    let mut recorder = ProcessHistory::open(root);
    let mut query = (HistoryRange::Today, ProcessSort::Download, true);
    let mut revision = 1_u64;
    let mut previous_error = None;
    let mut initial = true;
    loop {
        let command = if initial {
            initial = false;
            None
        } else {
            Some(receiver.recv_timeout(Duration::from_secs(1)))
        };
        let opening = command.is_none();
        let mut shutdown = false;
        let result = match command {
            Some(Ok(Command::Observe(snapshot))) => {
                if let Ok(recorder) = &mut recorder {
                    HistoryTime::from_unix_ms(snapshot.sampled_at_unix_ms)
                        .and_then(|time| recorder.observe(&snapshot, time))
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
        let error = recorder.as_ref().err().or(result.as_ref().err());
        let mut next = ProcessHistoryView {
            revision,
            range: query.0,
            sort: query.1,
            descending: query.2,
            rows: Vec::new(),
            error: error.map(ToString::to_string),
            windows_error: error.and_then(crate::history::windows_error),
        };
        if let Ok(recorder) = &recorder {
            match HistoryTime::now() {
                Ok(time) => next.rows = recorder.rows(query.0, time, query.1, query.2),
                Err(error) => next.error = Some(error.to_string()),
            }
        }
        if opening || next.error != previous_error {
            diagnostics
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push_back(HistoryDiagnostic {
                    operation: if opening { "open" } else { "record" },
                    result: if next.error.is_some() {
                        "failed"
                    } else if opening {
                        "loaded"
                    } else {
                        "recovered"
                    },
                    message: next.error.clone().unwrap_or_else(|| {
                        format!(
                            "{}: process history ready",
                            root.join(super::HISTORY_FILE).display()
                        )
                    }),
                    windows_error: next.windows_error,
                });
            previous_error.clone_from(&next.error);
        }
        revision = revision.wrapping_add(1);
        *output
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::new(next);
        if shutdown {
            break;
        }
    }
}
