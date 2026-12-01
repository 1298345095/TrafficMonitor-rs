//! Desktop-owned process-monitor lease, lifecycle and asynchronous service communication.
mod pending;
mod projection;
mod view;
mod worker;

use crate::{
    monitor::NetworkSelection,
    process_details::ProcessSort,
    process_history::{HistoryRange, ProcessHistoryHandle, ProcessHistoryView},
    process_refresh::ProcessRefreshSettings,
    service::{self, PIPE_NAME, ServiceAction, ServiceState},
};
use projection::Publisher;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};
use view::SharedView;
pub use view::{ProcessMonitorView, ProcessRefreshStatus};
use worker::worker_with_service;

const FRESHNESS_LIMIT: Duration = Duration::from_secs(5);

enum Command {
    Manage(ServiceAction),
    Request(bool),
    Refresh,
    SelectNetwork(NetworkSelection),
    DataRefresh(Result<ProcessRefreshSettings, String>),
    Quit(CollectionStopReason),
}

/// Terminal desktop lifecycle events are distinct from a capture-service failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionStopReason {
    UserExit,
    SessionEnding,
}
#[derive(Clone)]
pub struct ProcessMonitorHandle {
    root: Option<std::path::PathBuf>,
    commands: Sender<Command>,
    view: SharedView,
    stopped: Arc<AtomicBool>,
    history: Option<ProcessHistoryHandle>,
}
impl ProcessMonitorHandle {
    /// A private-desktop view test publishes snapshots without any worker, SCM or IPC backend.
    #[cfg(test)]
    pub(crate) fn in_memory_for_test(
        initial: ProcessMonitorView,
    ) -> (Self, impl Fn(ProcessMonitorView)) {
        let (commands, _requests) = mpsc::channel();
        let view = Arc::new(Mutex::new(Arc::new(initial)));
        let handle = Self {
            root: None,
            commands,
            view: Arc::clone(&view),
            stopped: Arc::new(AtomicBool::new(false)),
            history: None,
        };
        (handle, move |snapshot| {
            *view.lock().expect("private test view lock") = Arc::new(snapshot);
        })
    }

    /// Persists explicit native intent before requesting the shared collector cadence.
    /// # Errors
    /// Reports invalid choices, save failures or a stopped controller without false success.
    pub fn set_refresh_ms(&self, refresh_ms: u32) -> std::io::Result<()> {
        if self.stopped.load(Ordering::Acquire) {
            return Err(std::io::Error::other("process monitor stopped"));
        }
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| std::io::Error::other("process settings directory unavailable"))?;
        match ProcessRefreshSettings::save_native(root, refresh_ms) {
            Ok(settings) => self
                .commands
                .send(Command::DataRefresh(Ok(settings)))
                .map_err(|_| std::io::Error::other("process monitor worker closed")),
            Err(error) => {
                let mut current = self
                    .view
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let mut next = (**current).clone();
                next.refresh.error = Some(format!("process refresh save failed: {error}"));
                next.revision = next.revision.wrapping_add(1);
                *current = Arc::new(next);
                Err(error)
            }
        }
    }
    /// Re-reads completed import results; no window owns process-data admission.
    pub fn reload_refresh_settings(&self) {
        if let Some(root) = &self.root {
            let result = ProcessRefreshSettings::load(root).map_err(|error| error.to_string());
            let _ = self.commands.send(Command::DataRefresh(result));
        }
    }
    pub fn import_history(&self, import: crate::process_import::ProcessHistoryImport) {
        if let Some(history) = &self.history {
            history.import(import);
        }
    }
    #[must_use]
    pub fn take_history_import_result(&self) -> Option<Result<String, String>> {
        self.history
            .as_ref()
            .and_then(ProcessHistoryHandle::take_import_result)
    }
    #[must_use]
    pub fn history_snapshot(&self) -> Option<Arc<ProcessHistoryView>> {
        self.history.as_ref().map(ProcessHistoryHandle::snapshot)
    }
    pub fn query_history(&self, range: HistoryRange, sort: ProcessSort, descending: bool) {
        if let Some(history) = &self.history {
            history.query(range, sort, descending);
        }
    }
    #[must_use]
    pub fn history_diagnostics(&self) -> Vec<crate::process_history::HistoryDiagnostic> {
        self.history
            .as_ref()
            .map_or_else(Vec::new, ProcessHistoryHandle::diagnostics)
    }
    #[must_use]
    pub fn snapshot(&self) -> Arc<ProcessMonitorView> {
        Arc::clone(
            &self
                .view
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }
    pub fn request_collection(&self, enabled: bool) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Request(enabled));
    }
    pub fn refresh(&self) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Refresh);
    }
    pub fn select_network(&self, selection: NetworkSelection) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::SelectNetwork(selection));
    }
    pub fn manage(&self, action: ServiceAction) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _ = self.commands.send(Command::Manage(action));
    }
    /// Closes new history admission and queues collection release; an accepted IPC batch drains.
    pub fn shutdown(&self, reason: CollectionStopReason) {
        if !self.stopped.swap(true, Ordering::AcqRel) {
            if let Some(history) = &self.history {
                history.shutdown();
            }
            let _ = self.commands.send(Command::Quit(reason));
        }
    }
}
pub struct ProcessMonitorController {
    handle: ProcessMonitorHandle,
    events: Receiver<ProcessMonitorView>,
}
impl ProcessMonitorController {
    #[must_use]
    pub fn start() -> Self {
        Self::spawn(
            PIPE_NAME.to_owned(),
            service::query,
            service::request_elevation,
            service::manage,
        )
    }
    /// Binds desktop-owned history to an explicit current-user directory.
    /// # Errors
    /// Reports failure to start its background history worker.
    pub fn start_with_history(root: std::path::PathBuf) -> std::io::Result<Self> {
        Self::spawn_with_history(
            PIPE_NAME.to_owned(),
            service::query,
            service::request_elevation,
            service::manage,
            Some(root),
        )
    }
    fn spawn(
        pipe: String,
        query: impl Fn() -> std::io::Result<ServiceState> + Send + 'static,
        manage: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        recover: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
    ) -> Self {
        Self::spawn_with_history(pipe, query, manage, recover, None)
            .expect("no history worker requested")
    }
    fn spawn_with_history(
        pipe: String,
        query: impl Fn() -> std::io::Result<ServiceState> + Send + 'static,
        manage: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        recover: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        root: Option<std::path::PathBuf>,
    ) -> std::io::Result<Self> {
        let history = root.clone().map(ProcessHistoryHandle::start).transpose()?;
        Ok(Self::spawn_with_history_handle(
            pipe, query, manage, recover, root, history,
        ))
    }
    fn spawn_with_history_handle(
        pipe: String,
        query: impl Fn() -> std::io::Result<ServiceState> + Send + 'static,
        manage: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        recover: impl Fn(ServiceAction) -> std::io::Result<()> + Send + 'static,
        root: Option<std::path::PathBuf>,
        history: Option<ProcessHistoryHandle>,
    ) -> Self {
        let refresh = root.as_ref().map_or_else(
            || Ok(ProcessRefreshSettings::default()),
            |root| ProcessRefreshSettings::load(root),
        );
        let (commands, requests) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        let view = Arc::new(Mutex::new(Arc::new(ProcessMonitorView::initial(refresh))));
        let stopped = Arc::new(AtomicBool::new(false));
        let publisher = Publisher::new(
            history.clone(),
            Arc::clone(&view),
            events,
            Arc::clone(&stopped),
        );
        std::thread::spawn(move || {
            worker_with_service(&requests, &publisher, &pipe, query, manage, recover);
        });
        Self {
            handle: ProcessMonitorHandle {
                root,
                commands,
                view,
                stopped,
                history,
            },
            events: receiver,
        }
    }
    #[must_use]
    pub fn handle(&self) -> ProcessMonitorHandle {
        self.handle.clone()
    }
    pub fn events(&self) -> impl Iterator<Item = ProcessMonitorView> + '_ {
        self.events.try_iter()
    }
    /// Called after the desktop message loop has stopped; waits for queued accepted intervals.
    /// # Errors
    /// Reports worker failure or the final retained save error.
    pub fn finish_history(&self) -> std::io::Result<()> {
        self.handle.shutdown(CollectionStopReason::UserExit);
        if let Some(history) = &self.handle.history {
            history.finish()?;
            if let Some(error) = &history.snapshot().error {
                return Err(std::io::Error::other(error.clone()));
            }
        }
        Ok(())
    }
}
impl Drop for ProcessMonitorController {
    fn drop(&mut self) {
        self.handle.shutdown(CollectionStopReason::UserExit);
    }
}

#[cfg(test)]
mod tests;
