//! Owned import jobs never hold HWNDs or share the history observation/shutdown queue.
use super::{LegacyClock, ProcessHistoryImport, ProcessImport, SettingsPolicy};
use crate::localization as l10n;
use crate::{process_details::ProcessDetailsSettings, process_ranking::ProcessRankingSettings};
use std::{
    fmt::Write as _,
    io,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

struct PreviewRequest {
    source: PathBuf,
    root: PathBuf,
    dpi: u32,
    policy: SettingsPolicy,
}
pub struct PreparedImport {
    pub summary: String,
    pub import: ProcessImport,
    root: PathBuf,
    policy: SettingsPolicy,
}
pub struct ImportCommit {
    pub summary: String,
    pub ranking: Option<ProcessRankingSettings>,
    pub details: Option<ProcessDetailsSettings>,
    pub history: io::Result<ProcessHistoryImport>,
}
pub enum ImportReply {
    Prepared(Box<PreparedImport>),
    Committed(Box<ImportCommit>),
    Failed(String),
}
enum Command {
    Prepare(PreviewRequest),
    Confirm(Box<PreparedImport>),
}
pub struct ProcessImportWorker {
    commands: mpsc::Sender<Command>,
    replies: mpsc::Receiver<ImportReply>,
    closed: Arc<AtomicBool>,
}
impl ProcessImportWorker {
    /// # Errors
    /// Reports inability to start the owned desktop-user import worker.
    pub fn start() -> io::Result<Self> {
        Self::spawn(prepare, commit)
    }
    fn spawn(
        mut prepare_job: impl FnMut(PreviewRequest) -> io::Result<PreparedImport> + Send + 'static,
        mut commit_job: impl FnMut(PreparedImport) -> ImportCommit + Send + 'static,
    ) -> io::Result<Self> {
        let (commands, requests) = mpsc::channel();
        let (replies, receiver) = mpsc::channel();
        let closed = Arc::new(AtomicBool::new(false));
        let canceled = Arc::clone(&closed);
        std::thread::Builder::new()
            .name("process-import".into())
            .spawn(move || {
                while let Ok(command) = requests.recv() {
                    if canceled.load(Ordering::Acquire) {
                        break;
                    }
                    let reply = match command {
                        Command::Prepare(request) => match prepare_job(request) {
                            Ok(prepared) => ImportReply::Prepared(Box::new(prepared)),
                            Err(error) => ImportReply::Failed(error.to_string()),
                        },
                        Command::Confirm(prepared) => {
                            ImportReply::Committed(Box::new(commit_job(*prepared)))
                        }
                    };
                    // Closing a preview drops its frozen result. A confirmed write already in progress
                    // may finish in its owned directory, but never accesses or posts to a destroyed UI.
                    if canceled.load(Ordering::Acquire) || replies.send(reply).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            commands,
            replies: receiver,
            closed,
        })
    }
    /// Queues source reading, parsing and settings preview preparation without touching the UI.
    /// # Errors
    /// Reports a closed worker; the source is never read by this caller.
    pub fn prepare(
        &self,
        source: PathBuf,
        root: PathBuf,
        dpi: u32,
        policy: SettingsPolicy,
    ) -> io::Result<()> {
        self.commands
            .send(Command::Prepare(PreviewRequest {
                source,
                root,
                dpi,
                policy,
            }))
            .map_err(|_| io::Error::other("import worker closed"))
    }
    /// Queues only a user-confirmed, already frozen source; no original file is reopened.
    /// # Errors
    /// Reports a closed worker before accepting the confirmed operation.
    pub fn confirm(&self, prepared: PreparedImport) -> io::Result<()> {
        self.commands
            .send(Command::Confirm(Box::new(prepared)))
            .map_err(|_| io::Error::other("import worker closed"))
    }
    /// Nonblocking reply ownership transfer; late replies never reference a window.
    /// # Errors
    /// Reports an unexpectedly disconnected worker.
    pub fn poll(&self) -> io::Result<Option<ImportReply>> {
        match self.replies.try_recv() {
            Ok(reply) => Ok(Some(reply)),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(io::Error::other("import worker disconnected"))
            }
        }
    }
}
impl Drop for ProcessImportWorker {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::Release);
    }
}
fn prepare(request: PreviewRequest) -> io::Result<PreparedImport> {
    let mut import = ProcessImport::read(&request.source, LegacyClock::now()?);
    import.settings = import
        .settings
        .map(|settings| settings.with_window_dpi(request.dpi));
    let mut summary = import.summary();
    if let Ok(settings) = &import.settings {
        let _ = write!(
            summary,
            "\n\n{}",
            settings
                .preview(&request.root, request.policy)
                .unwrap_or_else(|error| l10n::format(
                    "ui.settings_preview_failed_history_remains_independently_importable",
                    &[&error.to_string()]
                ))
        );
    }
    Ok(PreparedImport {
        summary,
        import,
        root: request.root,
        policy: request.policy,
    })
}
fn commit(prepared: PreparedImport) -> ImportCommit {
    let mut reports = Vec::new();
    let mut ranking = None;
    let mut details = None;
    match prepared.import.settings {
        Ok(settings) => {
            match settings.commit(&prepared.root, prepared.policy) {
                Ok(report) => reports.push(l10n::format("ui.settings_3", &[&report])),
                Err(error) => {
                    reports.push(l10n::format("ui.settings_failed", &[&error.to_string()]));
                }
            }
            match ProcessRankingSettings::load(&prepared.root) {
                Ok(settings) => ranking = Some(settings),
                Err(error) => {
                    reports.push(l10n::format(
                        "ui.ranking_reload_failed",
                        &[&error.to_string()],
                    ));
                }
            }
            match ProcessDetailsSettings::load(&prepared.root) {
                Ok(settings) => details = Some(settings),
                Err(error) => {
                    reports.push(l10n::format(
                        "ui.details_reload_failed",
                        &[&error.to_string()],
                    ));
                }
            }
        }
        Err(error) => reports.push(l10n::format(
            "ui.settings_not_imported",
            &[&error.to_string()],
        )),
    }
    ImportCommit {
        summary: reports.join("\n\n"),
        ranking,
        details,
        history: prepared.import.history,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    fn root() -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!(
            "tm-import-worker-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(
            p.join("settings.json"),
            br#"{"popup_enabled":false,"geo_enabled":false}"#,
        )
        .unwrap();
        p
    }
    #[test]
    fn blocked_preview_does_not_block_public_poll_or_close_and_never_commits() {
        let root = root();
        let (entered, observed) = std::sync::mpsc::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let (done, finished) = std::sync::mpsc::channel();
        let worker = ProcessImportWorker::spawn(
            move |request| {
                entered.send(()).unwrap();
                wait.recv().unwrap();
                let result = prepare(request);
                done.send(()).unwrap();
                result
            },
            commit,
        )
        .unwrap();
        worker
            .prepare(
                root.clone(),
                root.clone(),
                96,
                SettingsPolicy::PreserveNative,
            )
            .unwrap();
        observed.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(worker.poll().unwrap().is_none());
        let history = crate::process_history::ProcessHistoryHandle::start(root.clone()).unwrap();
        let clock = LegacyClock::now().unwrap();
        let sample = crate::process_monitor::ProcessSnapshot {
            session_id: 73,
            sequence: 1,
            interval_ns: 1_000_000_000,
            sampled_at_unix_ms: clock.wall_unix_ms,
            state: crate::process_monitor::CaptureState::Available,
            processes: vec![crate::process_monitor::ProcessTraffic {
                identity: crate::process_monitor::ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(1),
                    name: "fixture.exe".into(),
                },
                upload_bytes: 1,
                download_bytes: 2,
            }],
            ..crate::process_monitor::ProcessSnapshot::idle()
        };
        history
            .begin_admission()
            .unwrap()
            .observe(&sample, || {})
            .unwrap();
        history.shutdown();
        let (drained, drain) = mpsc::channel();
        std::thread::spawn(move || {
            drained.send(history.finish()).unwrap();
        });
        drain
            .recv_timeout(Duration::from_secs(2))
            .expect("accepted history must drain while import preview I/O is blocked")
            .unwrap();
        let saved = crate::process_history::ProcessHistory::open(&root).unwrap();
        let rows = saved.rows(
            crate::process_history::HistoryRange::Today,
            crate::process_history::HistoryTime::from_unix_ms(clock.wall_unix_ms).unwrap(),
            crate::process_details::ProcessSort::Name,
            false,
        );
        assert_eq!((rows[0].upload_total, rows[0].download_total), (1, 2));
        let (closed, close) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(worker);
            closed.send(()).unwrap();
        });
        close
            .recv_timeout(Duration::from_secs(2))
            .expect("close must not join a blocked import read");
        release.send(()).unwrap();
        finished.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(!root.join("process-import-settings.json").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn confirmed_blocked_write_keeps_public_poll_live_and_uses_frozen_source_after_close() {
        let root = root();
        let (entered, observed) = std::sync::mpsc::channel();
        let (release, wait) = std::sync::mpsc::channel();
        let (done, finished) = std::sync::mpsc::channel();
        let worker = ProcessImportWorker::spawn(prepare, move |prepared| {
            entered.send(()).unwrap();
            wait.recv().unwrap();
            let result = commit(prepared);
            done.send(()).unwrap();
            result
        })
        .unwrap();
        worker
            .prepare(
                root.clone(),
                root.clone(),
                96,
                SettingsPolicy::PreserveNative,
            )
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let prepared = loop {
            if let Some(ImportReply::Prepared(prepared)) = worker.poll().unwrap() {
                break prepared;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
        };
        std::fs::write(root.join("settings.json"), br#"{"popup_enabled":true}"#).unwrap();
        worker.confirm(*prepared).unwrap();
        observed.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(worker.poll().unwrap().is_none());
        drop(worker);
        release.send(()).unwrap();
        finished.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            !crate::process_ranking::ProcessRankingSettings::load(&root)
                .unwrap()
                .popup_enabled
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
