//! Desktop-owned process-monitor lease and asynchronous service communication.
use super::{CaptureState, ProcessSnapshot};
use crate::monitor::NetworkSelection;
use crate::process_details::ProcessDetailsModel;
use crate::process_details::ProcessSort;
use crate::process_history::{HistoryRange, ProcessHistoryHandle, ProcessHistoryView};
use crate::process_ranking::ProcessRanking;
use crate::process_refresh::ProcessRefreshSettings;
use crate::service::{self, CollectionState, PIPE_NAME, PipeClient, ServiceAction, ServiceState};
use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::{Duration, Instant},
};

const FRESHNESS_LIMIT: Duration = Duration::from_secs(5);
const HISTORY_WAIT_TEXT: &str =
    "历史区间接纳正在等待；实时速率已暂停，已接纳累计保留。服务健康尚未重新确认。";
const HISTORY_STALE_TEXT: &str = "历史延迟区间已接纳；实时速率仍不可用，等待新的采集区间。";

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
struct Update {
    text: String,
    operation: &'static str,
    error: Option<i32>,
    tcp: Option<ProcessSnapshot>,
}

#[derive(Clone)]
pub struct ProcessMonitorView {
    pub revision: u64,
    pub text: String,
    pub operation: &'static str,
    pub windows_error: Option<i32>,
    pub tcp: Option<Arc<ProcessSnapshot>>,
    pub requested: bool,
    pub details: Arc<ProcessDetailsModel>,
    pub ranking: Arc<ProcessRanking>,
    pub refresh: ProcessRefreshStatus,
}
#[derive(Clone, Debug)]
pub struct ProcessRefreshStatus {
    pub settings: Option<ProcessRefreshSettings>,
    pub effective_ms: Option<u32>,
    pub error: Option<String>,
    /// Completed intervals that could not be delivered; totals cover admitted intervals only.
    pub lost_intervals: u64,
}
impl ProcessMonitorView {
    #[must_use]
    pub fn retained_activity(&self) -> crate::process_details::ProcessDetailsModel {
        (*self.details).clone()
    }
}
#[derive(Clone)]
pub struct ProcessMonitorHandle {
    root: Option<std::path::PathBuf>,
    commands: Sender<Command>,
    view: Arc<Mutex<Arc<ProcessMonitorView>>>,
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
        let refresh = match refresh {
            Ok(settings) => ProcessRefreshStatus {
                settings: Some(settings),
                effective_ms: None,
                error: None,
                lost_intervals: 0,
            },
            Err(error) => ProcessRefreshStatus {
                settings: None,
                effective_ms: None,
                error: Some(error.to_string()),
                lost_intervals: 0,
            },
        };
        let (commands, requests) = mpsc::channel();
        let (events, receiver) = mpsc::channel();
        let view = Arc::new(Mutex::new(Arc::new(ProcessMonitorView {
            revision: 0,
            text: crate::localization::text("ui.process_collection_is_disabled").into(),
            operation: "initial",
            windows_error: None,
            tcp: None,
            requested: false,
            details: Arc::new(ProcessDetailsModel::default()),
            ranking: Arc::new(ProcessRanking::default()),
            refresh,
        })));
        let stopped = Arc::new(AtomicBool::new(false));
        let publisher = Publisher {
            history_paused: Cell::new(false),
            history: history.clone(),
            activity: RefCell::new(ProcessDetailsModel::default()),
            ranking: RefCell::new(ProcessRanking::default()),
            view: Arc::clone(&view),
            events,
            stopped: Arc::clone(&stopped),
        };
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
struct Publisher {
    history_paused: Cell<bool>,
    history: Option<ProcessHistoryHandle>,
    activity: RefCell<ProcessDetailsModel>,
    ranking: RefCell<ProcessRanking>,
    view: Arc<Mutex<Arc<ProcessMonitorView>>>,
    events: Sender<ProcessMonitorView>,
    stopped: Arc<AtomicBool>,
}
struct AdmittedProjection {
    live: bool,
    waited: bool,
    text: String,
}
impl Publisher {
    fn refresh_settings(&self, settings: Result<ProcessRefreshSettings, String>) {
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut next = (**current).clone();
        match settings {
            Ok(settings) => {
                next.refresh.settings = Some(settings);
                next.refresh.error = None;
            }
            Err(error) => {
                next.refresh.error = Some(error);
            }
        }
        next.refresh.effective_ms = None;
        next.revision = next.revision.wrapping_add(1);
        *current = Arc::new(next);
    }
    fn cadence(&self, effective_ms: Option<u32>, lost: u64) {
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.refresh.effective_ms == effective_ms && lost == 0 {
            return;
        }
        let mut next = (**current).clone();
        next.refresh.effective_ms = effective_ms;
        next.refresh.lost_intervals = next.refresh.lost_intervals.saturating_add(lost);
        next.revision = next.revision.wrapping_add(1);
        *current = Arc::new(next);
    }
    fn ranked_activity(
        &self,
        snapshot: Option<&ProcessSnapshot>,
        requested: bool,
        live: bool,
    ) -> Arc<ProcessRanking> {
        let mut ranking = self.ranking.borrow_mut();
        if snapshot.is_none() && !requested {
            ranking.observe(Some(&ProcessSnapshot::idle()));
        } else {
            ranking.observe(snapshot);
        }
        if !live {
            ranking.observe(None);
        }
        Arc::new(ranking.clone())
    }
    fn send(&self, update: Update) {
        self.send_projection(update, true);
    }
    fn send_projection(&self, update: Update, live: bool) {
        // This worker is the sole publisher. Copy the scalar request state under a
        // short read lock, then perform bounded copy-on-write work outside the view lock.
        let requested = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .requested;
        let ranking = self.ranked_activity(update.tcp.as_ref(), requested, live);
        // Every accepted interval is consumed before latest-view coalescing. Copy-on-write
        // retained-state work stays on this worker, outside the UI's short view lock.
        let details = {
            let mut activity = self.activity.borrow_mut();
            activity.update(update.tcp.as_ref());
            if !live {
                activity.update(None);
            }
            Arc::new(activity.clone())
        };
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut text = update.text;
        if current.refresh.lost_intervals > 0 {
            text.push_str(&crate::localization::format(
                "ui.delivery_lost_intervals_totals_include_only_admitted_data_2",
                &[&current.refresh.lost_intervals.to_string()],
            ));
        }
        let next = ProcessMonitorView {
            revision: current.revision.wrapping_add(1),
            text,
            operation: update.operation,
            windows_error: update.error,
            tcp: update
                .tcp
                .filter(|snapshot| live && snapshot.state == CaptureState::Available)
                .map(Arc::new),
            requested: current.requested,
            details,
            ranking,
            refresh: current.refresh.clone(),
        };
        // Busy data admission is a coalescible projection update, not a recurring
        // control/error event. It must not create an unbounded per-interval log queue.
        if !matches!(next.operation, "tcp_sample" | "history_admission_paused") {
            let _ = self.events.send(next.clone());
        }
        *current = Arc::new(next);
    }
    fn send_admitted(
        &self,
        mut update: Update,
        admission: Option<&crate::process_history::ProcessHistoryAdmission>,
        received_at: Instant,
    ) -> std::io::Result<AdmittedProjection> {
        let waited = Cell::new(false);
        let available = update
            .tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.state.has_ranking_rates());
        if self.history.is_some() {
            if let Some(snapshot) = update.tcp.as_ref().filter(|snapshot| {
                snapshot.state == CaptureState::Available && snapshot.interval_ns > 0
            }) {
                admission
                    .ok_or_else(|| std::io::Error::other("history admission closed"))?
                    .observe(snapshot, || {
                        waited.set(true);
                        self.history_paused.set(true);
                        self.send(Update {
                            text: crate::localization::text(HISTORY_WAIT_TEXT).into(),
                            operation: "history_admission_paused",
                            error: None,
                            tcp: None,
                        });
                    })?;
            }
        }
        let capture_recent = !self.history_paused.get()
            || update.tcp.as_ref().is_some_and(|snapshot| {
                let now = u64::try_from(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis(),
                )
                .unwrap_or(u64::MAX);
                Duration::from_millis(now.saturating_sub(snapshot.sampled_at_unix_ms))
                    < FRESHNESS_LIMIT
            });
        let live = !available || (received_at.elapsed() < FRESHNESS_LIMIT && capture_recent);
        if available && !live {
            update.text = crate::localization::text(HISTORY_STALE_TEXT).into();
            update.operation = "history_admission_paused";
        } else if available {
            self.history_paused.set(false);
        }
        let result = AdmittedProjection {
            live: available && live,
            waited: waited.get(),
            text: update.text.clone(),
        };
        // Even delayed intervals update retained counters/score exactly once. Their
        // rates are invalidated before any view is made visible as live data.
        self.send_projection(update, live);
        Ok(result)
    }
    fn requested(&self, requested: bool) {
        let ranking = self.ranked_activity(None, requested, true);
        let details = {
            let mut activity = self.activity.borrow_mut();
            activity.update(None);
            Arc::new(activity.clone())
        };
        let mut current = self
            .view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut next = (**current).clone();
        next.requested = requested;
        next.refresh.effective_ms = None;
        next.tcp = None;
        next.details = details;
        next.ranking = ranking;
        next.revision = next.revision.wrapping_add(1);
        *current = Arc::new(next);
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "single service connection state loop"
)]
fn worker_with_service(
    requests: &Receiver<Command>,
    updates: &Publisher,
    pipe_name: &str,
    query: impl Fn() -> std::io::Result<ServiceState>,
    manage: impl Fn(ServiceAction) -> std::io::Result<()>,
    recover: impl Fn(ServiceAction) -> std::io::Result<()>,
) {
    let mut client = None;
    let mut requested = false;
    let mut waiting = None;
    let mut previous = String::new();
    let mut failed_operation = false;
    let mut awaiting_snapshot = false;
    let mut awaiting_selection = false;
    let mut awaiting_refresh = false;
    let mut refresh_dirty = false;
    let mut refresh_ms = updates
        .view
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .refresh
        .settings
        .as_ref()
        .map_or(500, |settings| settings.refresh_ms);
    let mut latest_sequence = None;
    let mut latest_capture_state = None;
    let mut active_requests = 0;
    let origin = Instant::now();
    let mut retry = crate::service::recovery::CaptureRetry::default();
    let mut network_selection = NetworkSelection::Automatic;
    let mut selection_epoch = 0_u64;
    let mut sent_selection_epoch = 0_u64;
    let mut acknowledged_selection_epoch = 0_u64;
    let mut completed_selection_epoch = 0_u64;
    let mut connected_pid = None;
    let mut progress_at = Instant::now();
    // Local history I/O can suspend observation, never native capture freshness.
    // Resume the existing progress-check window without marking delayed rates live.
    let mut resumed_observation_at = Instant::now();
    let mut retired_sessions = std::collections::VecDeque::new();
    let mut service_state: Option<Result<ServiceState, Arc<std::io::Error>>> = None;
    let mut checked_at = Instant::now();
    let mut status_at = Instant::now();
    loop {
        let poll_ms = if requested && client.is_some() {
            40
        } else {
            200
        };
        match requests.recv_timeout(Duration::from_millis(poll_ms)) {
            Ok(Command::Quit(reason)) => {
                updates.requested(false);
                updates.send(Update {
                    text: crate::localization::text(match reason {
                        CollectionStopReason::UserExit => {
                            "ui.application_exited_collection_request_released"
                        }
                        CollectionStopReason::SessionEnding => {
                            "ui.user_session_ended_collection_request_released"
                        }
                    })
                    .into(),
                    operation: match reason {
                        CollectionStopReason::UserExit => "user_exit",
                        CollectionStopReason::SessionEnding => "session_ending",
                    },
                    error: None,
                    tcp: None,
                });
                break;
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Request(value)) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                requested = value;
                updates.requested(value);
                waiting = None;
                client = None;
                awaiting_snapshot = false;
                latest_sequence = None;
                latest_capture_state = None;
                retry = crate::service::recovery::CaptureRetry::default();
                progress_at = Instant::now();
            }
            Ok(Command::SelectNetwork(selection)) => {
                if selection != network_selection {
                    network_selection = selection;
                    selection_epoch = selection_epoch.wrapping_add(1);
                    latest_capture_state = None;
                    // Clear visible rates before draining the outstanding old reply.
                    updates.requested(requested);
                    previous.clear();
                    progress_at = Instant::now();
                }
            }
            Ok(Command::DataRefresh(settings)) => {
                if let Ok(settings) = &settings {
                    refresh_ms = settings.refresh_ms;
                    refresh_dirty = true;
                }
                updates.refresh_settings(settings);
            }
            Ok(Command::Refresh) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                latest_capture_state = None;
            }
            Ok(Command::Manage(action)) => {
                service_state = None;
                failed_operation = false;
                previous.clear();
                client = None;
                waiting = None;
                latest_sequence = None;
                latest_capture_state = None;
                if matches!(action, ServiceAction::Stop | ServiceAction::Uninstall) {
                    requested = false;
                    updates.requested(false);
                }
                updates.send(Update {
                    text: crate::localization::text(
                        "ui.processing_the_service_operation_basic_monitoring_continues",
                    )
                    .into(),
                    operation: "manage",
                    error: None,
                    tcp: None,
                });
                let result = manage(action);
                match result {
                    Ok(()) => {
                        updates.send(Update {
                            text: crate::localization::text(
                                "ui.operation_completed_reading_the_actual_service_state",
                            )
                            .into(),
                            operation: "manage_ok",
                            error: None,
                            tcp: None,
                        });
                    }
                    Err(error) => {
                        let text = if error.raw_os_error() == Some(1223) {
                            crate::localization::text("ui.administrator_authorization_cancelled_basic_monitoring_continues")
                                .to_owned()
                        } else {
                            crate::localization::format(
                                "ui.service_operation_failed_actual_service_state_basic_monitoring_continues",
                                &[&error.to_string(), &format!("{:?}", query())],
                            )
                        };
                        updates.send(Update {
                            text,
                            operation: "manage_failed",
                            error: error.raw_os_error(),
                            tcp: None,
                        });
                        failed_operation = true;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if failed_operation {
            continue;
        }
        if client.is_none() {
            updates.cadence(None, 0);
            latest_capture_state = None;
        }
        // Fast pipe admission must not multiply SCM reads or the base-monitor cadence.
        let state = match &service_state {
            Some(state) if checked_at.elapsed() < Duration::from_millis(200) => state.clone(),
            _ => {
                let state = query().map_err(Arc::new);
                service_state = Some(state.clone());
                checked_at = Instant::now();
                state
            }
        };
        if updates.stopped.load(Ordering::Acquire) {
            continue;
        }
        let text = match state {
            Ok(ServiceState::Missing) => {
                client = None;
                crate::localization::text("ui.not_installed_basic_monitoring_remains_available_installation_requires_administrator_aut").into()
            }
            Ok(ServiceState::Stopped) => {
                client = None;
                if requested && retry.due(origin.elapsed()) {
                    let attempt = retry.attempt();
                    let result = recover(ServiceAction::Start);
                    let delay = retry.failed(origin.elapsed());
                    updates.send(Update {
                        text: crate::localization::format("ui.service_not_running_automatic_start_attempt_next_check_in_seconds_basic_monitoring_conti", &[&attempt.to_string(), &format!("{result:?}"), &delay.as_secs().to_string()]),
                        operation: "service_start", error: result.err().and_then(|error| error.raw_os_error()), tcp: None,
                    });
                    previous.clear();
                }
                crate::localization::text("ui.service_stopped_process_data_is_unavailable").into()
            }
            Ok(ServiceState::StoppedAfterFailure {
                windows_error,
                service_error,
            }) => {
                client = None;
                let text = crate::localization::format(
                    "ui.service_stopped_unexpectedly_windows_service_error_waiting_for_windows_service_recovery",
                    &[&windows_error.to_string(), &service_error.to_string()],
                );
                if previous != text {
                    updates.send(Update {
                        text: text.clone(),
                        operation: "service_recovery_pending",
                        error: i32::try_from(windows_error).ok(),
                        tcp: None,
                    });
                    previous.clone_from(&text);
                }
                continue;
            }
            Ok(ServiceState::Starting) => crate::localization::text("ui.service_starting").into(),
            Ok(ServiceState::Stopping) => crate::localization::text("ui.service_stopping").into(),
            Ok(ServiceState::Other(value)) => {
                crate::localization::format("ui.service_state", &[&value.to_string()])
            }
            Ok(ServiceState::Running { pid }) => {
                if connected_pid.is_some_and(|previous_pid| previous_pid != pid) {
                    client = None;
                    waiting = None;
                    awaiting_snapshot = false;
                    latest_capture_state = None;
                    updates.send(Update {
                        text: crate::localization::text(
                            "ui.service_process_changed_establishing_a_new_collection_session",
                        )
                        .into(),
                        operation: "service_restarted",
                        error: None,
                        tcp: None,
                    });
                }
                connected_pid = Some(pid);
                if client.is_none() {
                    if !retry.due(origin.elapsed()) {
                        continue;
                    }
                    match PipeClient::connect(pipe_name, pid) {
                        Ok(mut value) => {
                            let selection = if selection_epoch == completed_selection_epoch {
                                value.select_network(network_selection)
                            } else {
                                value.select_network_at_boundary(network_selection)
                            };
                            if selection.is_ok() {
                                sent_selection_epoch = selection_epoch;
                                client = Some(value);
                                awaiting_selection = true;
                                awaiting_snapshot = false;
                                waiting = Some(Instant::now());
                                progress_at = Instant::now();
                            } else {
                                retry.failed(origin.elapsed());
                            }
                        }
                        Err(error) => {
                            let delay = retry.failed(origin.elapsed());
                            let text = crate::localization::format(
                                "ui.service_running_communication_disconnected_retrying_in_seconds",
                                &[&error.to_string(), &delay.as_secs().to_string()],
                            );
                            if text != previous {
                                updates.send(Update {
                                    text: text.clone(),
                                    operation: "connect_failed",
                                    error: error.raw_os_error(),
                                    tcp: None,
                                });
                                previous = text;
                            }
                            continue;
                        }
                    }
                }
                if let Some(value) = client.as_mut() {
                    if !awaiting_snapshot
                        && !awaiting_selection
                        && !awaiting_refresh
                        && waiting.is_none()
                        && refresh_dirty
                    {
                        if value.set_refresh_ms(refresh_ms).is_err() {
                            client = None;
                            retry.failed(origin.elapsed());
                            continue;
                        }
                        refresh_dirty = false;
                        awaiting_refresh = true;
                        waiting = Some(Instant::now());
                    }
                    if !awaiting_snapshot
                        && !awaiting_selection
                        && waiting.is_none()
                        && selection_epoch != acknowledged_selection_epoch
                    {
                        if value.select_network_at_boundary(network_selection).is_err() {
                            client = None;
                            retry.failed(origin.elapsed());
                            continue;
                        }
                        sent_selection_epoch = selection_epoch;
                        awaiting_selection = true;
                        waiting = Some(Instant::now());
                    }
                    if awaiting_snapshot {
                        // The token is scoped to this nonblocking read/batch, never a later
                        // Manage callback. It clones under a short lock; any queue wait is
                        // exclusively on this background worker, outside UI/view locks.
                        let admission = updates
                            .history
                            .as_ref()
                            .and_then(ProcessHistoryHandle::begin_admission);
                        if updates.history.is_some() && admission.is_none() {
                            continue;
                        }
                        let received_at = Instant::now();
                        match value.receive_intervals() {
                            Ok(Some(batch)) => {
                                awaiting_snapshot = false;
                                waiting = None;
                                if selection_epoch != acknowledged_selection_epoch {
                                    // The reply belongs to the choice in effect before the command.
                                    // Drain its frame, but never publish or retain its interval.
                                    continue;
                                }
                                updates.cadence(
                                    (!refresh_dirty).then_some(batch.refresh_ms),
                                    batch.lost_intervals,
                                );
                                if batch.lost_intervals > 0 {
                                    let mut gap = ProcessSnapshot::idle();
                                    gap.state = CaptureState::Interrupted;
                                    gap.error = Some(super::CaptureError {
                                        operation: "interval delivery".into(),
                                        windows_error: None,
                                        message: format!(
                                            "{} completed intervals lost; retained totals are partial",
                                            batch.lost_intervals
                                        ),
                                    });
                                    updates.send(Update {
                                        text: gap.error.as_ref().unwrap().message.clone(),
                                        operation: "interval_loss",
                                        error: None,
                                        tcp: Some(gap),
                                    });
                                }
                                if batch.snapshots.is_empty()
                                    && requested
                                    && progress_at.max(resumed_observation_at).elapsed()
                                        >= FRESHNESS_LIMIT
                                {
                                    updates.send(Update {
                                        text: crate::localization::text(
                                            "ui.snapshot_progress_stalled_process_data_is_unavailable_reconnecting",
                                        )
                                        .into(),
                                        operation: "snapshot_stalled",
                                        error: None,
                                        tcp: None,
                                    });
                                    updates.cadence(None, 0);
                                    client = None;
                                    retry.failed(origin.elapsed());
                                    continue;
                                }
                                let mut stalled = false;
                                for snapshot in batch.snapshots {
                                    let sequence =
                                        (snapshot.session_id, snapshot.sequence, snapshot.state);
                                    let state = (
                                        snapshot.session_id,
                                        snapshot.state,
                                        snapshot.error.clone(),
                                    );
                                    let old_session =
                                        latest_sequence.as_ref().map(|(session, _, _)| *session);
                                    let valid = (snapshot.session_id != 0 || !requested)
                                        && !retired_sessions.contains(&snapshot.session_id)
                                        && latest_sequence.as_ref().is_none_or(
                                            |(session, seq, capture)| {
                                                *session != snapshot.session_id
                                                    || snapshot.sequence > *seq
                                                    || (snapshot.sequence == *seq
                                                        && snapshot.state != *capture)
                                            },
                                        );
                                    if valid {
                                        let available = snapshot.state.has_ranking_rates();
                                        let text = crate::localization::format(
                                            "ui.service_available_application_requests",
                                            &[
                                                &active_requests.to_string(),
                                                &capture_text(&snapshot),
                                            ],
                                        );
                                        let admission_result = updates.send_admitted(
                                            Update {
                                                text,
                                                operation: if latest_capture_state.as_ref()
                                                    == Some(&state)
                                                {
                                                    "tcp_sample"
                                                } else {
                                                    "capture_state"
                                                },
                                                error: snapshot
                                                    .error
                                                    .as_ref()
                                                    .and_then(|error| error.windows_error),
                                                // Preserve typed capture state for the worker summaries;
                                                // Publisher exposes raw rates only for Available snapshots.
                                                tcp: Some(snapshot),
                                            },
                                            admission.as_ref(),
                                            received_at,
                                        );
                                        let admitted = match admission_result {
                                            Ok(admitted) => admitted,
                                            Err(error) => {
                                                updates.send(Update {
                                                    text: format!(
                                                        "history interval admission failed: {error}"
                                                    ),
                                                    operation: "history_admission_failed",
                                                    error: error.raw_os_error(),
                                                    tcp: None,
                                                });
                                                stalled = true;
                                                break;
                                            }
                                        };
                                        stalled = false;
                                        if let Some(old) =
                                            old_session.filter(|old| *old != sequence.0)
                                        {
                                            retired_sessions.push_back(old);
                                            if retired_sessions.len() > 16 {
                                                retired_sessions.pop_front();
                                            }
                                        }
                                        progress_at = received_at;
                                        if admitted.waited {
                                            resumed_observation_at = Instant::now();
                                        }
                                        if available && admitted.live {
                                            completed_selection_epoch = selection_epoch;
                                            retry.healthy(origin.elapsed());
                                        }
                                        previous = admitted.text;
                                        latest_sequence = Some(sequence);
                                        latest_capture_state = Some(state);
                                    } else if requested
                                        && progress_at.max(resumed_observation_at).elapsed()
                                            >= FRESHNESS_LIMIT
                                        && snapshot.state.has_ranking_rates()
                                    {
                                        updates.send(Update {
                                            text: crate::localization::text(
                                                "ui.snapshot_progress_stalled_process_data_is_unavailable_reconnecting",
                                            )
                                            .into(),
                                            operation: "snapshot_stalled",
                                            error: None,
                                            tcp: None,
                                        });
                                        stalled = true;
                                        latest_capture_state = None;
                                        retry.failed(origin.elapsed());
                                    }
                                }
                                if stalled {
                                    client = None;
                                } else if !refresh_dirty
                                    && !updates.stopped.load(Ordering::Acquire)
                                    && selection_epoch == acknowledged_selection_epoch
                                    && status_at.elapsed() < Duration::from_secs(1)
                                {
                                    // Drain bounded frames promptly; UI readers still only see the
                                    // latest view after every included interval has been admitted.
                                    match value.request_intervals() {
                                        Ok(()) => {
                                            awaiting_snapshot = true;
                                            waiting = Some(Instant::now());
                                        }
                                        Err(error) => {
                                            updates.send(Update {
                                                text: crate::localization::format(
                                                    "ui.process_snapshot_connection_failed",
                                                    &[&error.to_string()],
                                                ),
                                                operation: "snapshot_failed",
                                                error: error.raw_os_error(),
                                                tcp: None,
                                            });
                                            client = None;
                                            previous.clear();
                                            retry.failed(origin.elapsed());
                                        }
                                    }
                                }
                                continue;
                            }
                            Ok(None)
                                if waiting.is_some_and(|start: Instant| {
                                    start.elapsed() < Duration::from_secs(2)
                                }) =>
                            {
                                continue;
                            }
                            result => {
                                let (text, error) = match result {
                                    Err(error) => (
                                        crate::localization::format(
                                            "ui.process_snapshot_connection_failed",
                                            &[&error.to_string()],
                                        ),
                                        error.raw_os_error(),
                                    ),
                                    _ => (
                                        crate::localization::text(
                                            "ui.process_snapshot_response_timed_out",
                                        )
                                        .into(),
                                        Some(1460),
                                    ),
                                };
                                updates.send(Update {
                                    text,
                                    operation: "snapshot_failed",
                                    error,
                                    tcp: None,
                                });
                                client = None;
                                retry.failed(origin.elapsed());
                                previous.clear();
                                latest_capture_state = None;
                                continue;
                            }
                        }
                    }
                    match value.receive() {
                        Ok(Some(status)) => {
                            if awaiting_selection {
                                awaiting_selection = false;
                                acknowledged_selection_epoch = sent_selection_epoch;
                                waiting = None;
                                if selection_epoch != acknowledged_selection_epoch {
                                    continue;
                                }
                                if value.set_refresh_ms(refresh_ms).is_err() {
                                    client = None;
                                    retry.failed(origin.elapsed());
                                }
                                refresh_dirty = false;
                                awaiting_refresh = true;
                                waiting = Some(Instant::now());
                                continue;
                            }
                            if awaiting_refresh {
                                awaiting_refresh = false;
                                if value.request_collection(requested).is_err() {
                                    client = None;
                                    retry.failed(origin.elapsed());
                                }
                                waiting = Some(Instant::now());
                                continue;
                            }
                            active_requests = status.requests;
                            status_at = Instant::now();
                            updates.cadence(
                                (requested && !refresh_dirty && status.refresh_ms != 0)
                                    .then_some(status.refresh_ms),
                                0,
                            );
                            waiting = None;
                            if selection_epoch != acknowledged_selection_epoch {
                                continue;
                            }
                            if requested && value.request_intervals().is_ok() {
                                awaiting_snapshot = true;
                                waiting = Some(Instant::now());
                            }
                            if requested && latest_capture_state.is_some() {
                                previous.clone()
                            } else {
                                crate::localization::format(
                                    "ui.service_available_application_requests_preparing_process_network_collection",
                                    &[
                                        crate::localization::text(
                                            if status.state == CollectionState::Idle {
                                                "ui.idle"
                                            } else {
                                                "ui.collection_request_received"
                                            },
                                        ),
                                        &status.requests.to_string(),
                                    ],
                                )
                            }
                        }
                        Ok(None) => {
                            if waiting.is_some_and(|start: Instant| {
                                start.elapsed() > Duration::from_secs(2)
                            }) {
                                client = None;
                                retry.failed(origin.elapsed());
                                crate::localization::text(
                                    "ui.service_response_timed_out_reconnecting",
                                )
                                .into()
                            } else {
                                if waiting.is_none() {
                                    if value.request_status().is_err() {
                                        client = None;
                                    }
                                    waiting = Some(Instant::now());
                                }
                                if previous.is_empty() {
                                    crate::localization::text("ui.connecting").into()
                                } else {
                                    previous.clone()
                                }
                            }
                        }
                        Err(error) => {
                            client = None;
                            retry.failed(origin.elapsed());
                            latest_capture_state = None;
                            crate::localization::format(
                                "ui.service_disconnected_basic_monitoring_continues",
                                &[&error.to_string()],
                            )
                        }
                    }
                } else {
                    crate::localization::text("ui.connecting").into()
                }
            }
            Err(error) => {
                client = None;
                crate::localization::format(
                    "ui.could_not_read_the_service_state",
                    &[&error.to_string()],
                )
            }
        };
        if text != previous {
            if client.is_none() {
                updates.cadence(None, 0);
            }
            updates.send(Update {
                text: text.clone(),
                operation: "state",
                error: None,
                tcp: None,
            });
            previous = text;
        }
    }
    // Only desktop-owner shutdown releases this application's request.
    drop(client);
}

fn capture_text(snapshot: &ProcessSnapshot) -> String {
    let state = crate::localization::text(match snapshot.state {
        CaptureState::Idle => "ui.idle",
        CaptureState::Starting => "ui.preparing_samples_no_valid_interval_yet",
        CaptureState::Available => "ui.available",
        CaptureState::Partial => "ui.partial_network_attribution",
        CaptureState::Interrupted => "ui.sampling_interrupted_rates_unavailable_2",
        CaptureState::Failed => "ui.collection_failed_rates_unavailable_2",
    });
    let error = snapshot.error.as_ref().map_or_else(String::new, |error| {
        let code = error
            .windows_error
            .map_or_else(String::new, |code| format!(" (Windows {code})"));
        format!(" {}: {}{code}", error.operation, error.message)
    });
    let mut text = crate::localization::format(
        "ui.process_network_session_snapshot",
        &[
            state,
            &snapshot.session_id.to_string(),
            &snapshot.sequence.to_string(),
            &error,
        ],
    );
    if let Some(source) = snapshot.capture_source.as_ref() {
        text.push(' ');
        text.push_str(&source.description());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic},
        service::PipeServer,
    };
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one gated production history query verifies the five-second live contract, exact drain and fresh recovery"
    )]
    fn long_history_backpressure_invalidates_live_rates_until_fresh_capture_recovers() {
        use crate::process_history::{HistoryTime, ProcessHistory};
        let root = std::env::temp_dir().join(format!("tm-history-health-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (entered, blocked_query) = mpsc::channel();
        let (release, resume_query) = mpsc::channel();
        let mut first_query = true;
        let history = ProcessHistoryHandle::start_with_query_hook(root.clone(), move || {
            if first_query {
                first_query = false;
                entered.send(()).unwrap();
                resume_query.recv().unwrap();
            }
        })
        .unwrap();
        let name = format!(r"\\.\pipe\tm-history-health-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn_with_history_handle(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("history waiting must not elevate or manage a healthy service"),
            |_| panic!("history waiting must not restart a healthy service"),
            Some(root.clone()),
            Some(history),
        );
        let handle = controller.handle();
        handle.set_refresh_ms(100).unwrap();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.refresh.effective_ms == Some(100)
        });
        handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
        blocked_query.recv_timeout(Duration::from_secs(2)).unwrap();
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        let mut sampler = TcpSampler::new(998);
        let identity = ProcessIdentity {
            pid: 89,
            started_at_100ns: Some(99),
            name: "history-health.exe".into(),
        };
        for sequence in 1..=32 {
            sampler.record(TcpTraffic {
                identity: identity.clone(),
                direction: Direction::Upload,
                bytes: 200,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
            );
            wait(&mut server, &handle, |view| {
                view.tcp
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.sequence == sequence)
            });
            std::thread::sleep(Duration::from_millis(100));
        }
        for sequence in 33..=40 {
            sampler.record(TcpTraffic {
                identity: identity.clone(),
                direction: Direction::Upload,
                bytes: 200,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        // Longer than the controller's unchanged five-second freshness window.
        std::thread::sleep(Duration::from_millis(5200));
        let paused = handle.snapshot();
        let paused_rows =
            paused
                .details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new());
        let ui_started = Instant::now();
        let _ = handle.history_snapshot();
        handle.query_history(HistoryRange::Today, ProcessSort::Name, false);
        let ui_elapsed = ui_started.elapsed();
        release.send(()).unwrap();
        wait(&mut server, &handle, |view| {
            view.details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())
                .first()
                .is_some_and(|row| row.upload_total == 8000)
        });
        handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
        wait(&mut server, &handle, |_| {
            handle.history_snapshot().is_some_and(|view| {
                view.rows
                    .first()
                    .is_some_and(|row| row.upload_total == 8000)
            })
        });
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let drained = handle.snapshot();
        let drained_rows =
            drained
                .details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new());
        let accepted_history = handle.history_snapshot().unwrap().rows[0].upload_total;
        sampler.record(TcpTraffic {
            identity,
            direction: Direction::Upload,
            bytes: 200,
        });
        let captured_now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        server.publish_snapshot(sampler.sample(Duration::from_millis(4100), captured_now));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 41)
        });
        let recovered = handle.snapshot();
        let unexpected_health_action = controller.events().any(|view| {
            matches!(
                view.operation,
                "snapshot_stalled" | "service_start" | "service_restarted" | "connect_failed"
            )
        });
        controller.finish_history().unwrap();
        let saved = ProcessHistory::open(&root).unwrap().rows(
            HistoryRange::Today,
            HistoryTime::now().unwrap(),
            ProcessSort::Name,
            false,
        )[0]
        .upload_total;
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
        println!(
            "controlled long history wait: paused_tcp={}; paused_operation={}; paused_total={}; drained_tcp={}; accepted_history={accepted_history}; fresh_sequence={}; final_bytes={saved}; ui={ui_elapsed:?}; unexpected_health_action={unexpected_health_action}",
            paused.tcp.is_some(),
            paused.operation,
            paused_rows[0].upload_total,
            drained.tcp.is_some(),
            recovered.tcp.as_ref().unwrap().sequence
        );
        assert!(
            paused.tcp.is_none(),
            "an indefinitely blocked local admission cannot expose old Available traffic"
        );
        assert_eq!(paused.operation, "history_admission_paused");
        assert!(paused.text.contains("历史") && paused.text.contains("实时速率"));
        assert_eq!(paused_rows[0].upload_total, 6400);
        assert_eq!(paused_rows[0].upload_rate, None);
        assert!(paused.ranking.top(Direction::Upload).is_empty());
        assert!(ui_elapsed < Duration::from_millis(250));
        assert_eq!(accepted_history, 8000);
        assert!(
            drained.tcp.is_none(),
            "old admitted data is not freshly captured when a long history wait ends"
        );
        assert_eq!(
            (drained_rows[0].upload_total, drained_rows[0].upload_rate),
            (8000, None)
        );
        assert!(drained.ranking.top(Direction::Upload).is_empty());
        assert_eq!(
            recovered.tcp.as_ref().unwrap().sampled_at_unix_ms,
            captured_now
        );
        assert_eq!(
            recovered
                .details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
                .upload_total,
            8200
        );
        assert_eq!(saved, 8200);
        assert!(
            !unexpected_health_action,
            "a local history pause is not evidence of a crashed healthy service"
        );
    }
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one real pipe and gated existing history query verify saturation, UI responsiveness and final drain"
    )]
    fn stalled_history_query_backpressures_ipc_admission_without_blocking_ui_or_losing_exit_bytes()
    {
        use crate::process_history::{HistoryTime, ProcessHistory};
        let root =
            std::env::temp_dir().join(format!("tm-history-backpressure-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (entered, blocked_query) = mpsc::channel();
        let (release, resume_query) = mpsc::channel();
        let mut first_query = true;
        let history = ProcessHistoryHandle::start_with_query_hook(root.clone(), move || {
            if first_query {
                first_query = false;
                entered.send(()).unwrap();
                resume_query.recv().unwrap();
            }
        })
        .unwrap();
        let name = format!(r"\\.\pipe\tm-history-backpressure-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn_with_history_handle(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("fixture must not elevate"),
            |_| panic!("fixture must not manage SCM"),
            Some(root.clone()),
            Some(history),
        );
        let handle = controller.handle();
        handle.set_refresh_ms(100).unwrap();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.refresh.effective_ms == Some(100)
        });
        handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
        blocked_query.recv_timeout(Duration::from_secs(2)).unwrap();
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        let mut sampler = TcpSampler::new(997);
        let identity = ProcessIdentity {
            pid: 88,
            started_at_100ns: Some(99),
            name: "backpressure.exe".into(),
        };
        for sequence in 1..=32 {
            sampler.record(TcpTraffic {
                identity: identity.clone(),
                direction: Direction::Upload,
                bytes: 200,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
            );
            wait(&mut server, &handle, |view| {
                view.tcp
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.sequence == sequence)
            });
            std::thread::sleep(Duration::from_millis(100));
        }
        // Keep the real pipe server paused so the next reply contains all eight
        // completed intervals. They become IPC-accepted together before shutdown.
        for sequence in 33..=40 {
            sampler.record(TcpTraffic {
                identity: identity.clone(),
                direction: Direction::Upload,
                bytes: 200,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100),
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let stalled = handle.snapshot();
        let stalled_sequence = stalled.tcp.as_ref().map(|snapshot| snapshot.sequence);
        let stalled_total =
            stalled
                .details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
                .upload_total;
        let (ui_done, ui_reply) = mpsc::channel();
        let ui = handle.clone();
        let ui_thread = std::thread::spawn(move || {
            let started = Instant::now();
            let _ = ui.snapshot();
            let _ = ui.history_snapshot();
            ui.query_history(HistoryRange::Today, ProcessSort::Name, false);
            ui.shutdown(CollectionStopReason::UserExit);
            ui_done.send(started.elapsed()).unwrap();
        });
        let ui_elapsed = ui_reply.recv_timeout(Duration::from_millis(500));
        // Always release and join before asserting, including on the red run.
        release.send(()).unwrap();
        ui_thread.join().unwrap();
        let finished = controller.finish_history();
        let saved = ProcessHistory::open(&root).unwrap().rows(
            HistoryRange::Today,
            HistoryTime::now().unwrap(),
            ProcessSort::Name,
            false,
        );
        let saved_total = saved[0].upload_total;
        let history_error = handle.history_snapshot().unwrap().error.clone();
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
        println!(
            "controlled history saturation: stalled_sequence={stalled_sequence:?}; stalled_total={stalled_total}; drained_total={saved_total}; ui_elapsed={ui_elapsed:?}; finish={finished:?}; history_error={history_error:?}"
        );
        assert_eq!(
            stalled_sequence, None,
            "live data is paused while the next history interval awaits admission"
        );
        assert_eq!(stalled.operation, "history_admission_paused");
        assert!(stalled.ranking.top(Direction::Upload).is_empty());
        assert_eq!(
            stalled
                .details
                .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
                .upload_rate,
            None
        );
        assert_eq!(
            stalled_total, 6400,
            "retained details cannot pass history admission"
        );
        assert!(
            ui_elapsed.is_ok(),
            "public UI operations must not wait for history queue capacity"
        );
        assert!(ui_elapsed.unwrap() < Duration::from_millis(250));
        assert_eq!(
            saved_total, 8000,
            "all 40 IPC-accepted intervals, including the blocked batch, drain exactly once at exit"
        );
        assert!(finished.is_ok(), "{finished:?}");
        assert!(history_error.is_none(), "{history_error:?}");
    }
    #[test]
    fn native_choices_save_without_service_and_save_failures_do_not_claim_application() {
        let root =
            std::env::temp_dir().join(format!("tm-refresh-unavailable-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let controller = ProcessMonitorController::spawn_with_history(
            "unused-controlled-pipe".into(),
            || Ok(ServiceState::Missing),
            |_| panic!("settings must not elevate"),
            |_| panic!("settings must not install/start"),
            Some(root.clone()),
        )
        .unwrap();
        let handle = controller.handle();
        handle.request_collection(true);
        for period in crate::process_refresh::CHOICES {
            handle.set_refresh_ms(period).unwrap();
            let deadline = Instant::now() + Duration::from_secs(2);
            while handle
                .snapshot()
                .refresh
                .settings
                .as_ref()
                .is_none_or(|settings| settings.refresh_ms != period)
                && Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(5));
            }
            let view = handle.snapshot();
            assert_eq!(view.refresh.settings.as_ref().unwrap().refresh_ms, period);
            assert_eq!(view.refresh.effective_ms, None);
            assert_eq!(
                ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
                period
            );
        }
        assert!(handle.set_refresh_ms(50).is_err());
        assert!(
            handle
                .snapshot()
                .refresh
                .error
                .as_deref()
                .unwrap()
                .contains("save failed")
        );
        let temporary = root
            .join(crate::process_refresh::FILE)
            .with_extension(format!("{}.tmp", std::process::id()));
        std::fs::create_dir(&temporary).unwrap();
        assert!(handle.set_refresh_ms(250).is_err());
        assert_eq!(
            ProcessRefreshSettings::load(&root).unwrap().refresh_ms,
            1000
        );
        assert_eq!(handle.snapshot().refresh.effective_ms, None);
        std::fs::remove_dir(temporary).unwrap();
        controller.finish_history().unwrap();
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one private pipe/owned history lifetime verifies slow consumers, source epochs and final drain"
    )]
    fn fastest_batches_feed_shared_history_details_and_ranking_before_slow_ui_reads() {
        use crate::process_details::ProcessSort;
        use crate::process_history::{HistoryRange, HistoryTime, ProcessHistory};
        let root =
            std::env::temp_dir().join(format!("tm-fastest-admission-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let name = format!(r"\\.\pipe\tm-fastest-admission-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn_with_history(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("fixture must not elevate"),
            |_| panic!("fixture must not manage SCM"),
            Some(root.clone()),
        )
        .unwrap();
        let first_window = controller.handle();
        let second_window = first_window.clone();
        first_window.set_refresh_ms(100).unwrap();
        first_window.request_collection(true);
        wait(&mut server, &first_window, |view| {
            view.refresh.effective_ms == Some(100)
        });
        // Ten completed 100ms intervals wait for a deliberately slow pipe consumer.
        // No UI reads or event draining occur between publications.
        let identity = ProcessIdentity {
            pid: 44,
            started_at_100ns: Some(100),
            name: "fastest.exe".into(),
        };
        let mut sampler = TcpSampler::new(991);
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        let mut last = ProcessSnapshot::idle();
        for sequence in 1..=10 {
            sampler.record(TcpTraffic {
                identity: identity.clone(),
                direction: Direction::Upload,
                bytes: 200,
            });
            last = sampler.sample(Duration::from_millis(sequence * 100), now + sequence * 100);
            server.publish_snapshot(last.clone());
        }
        // Duplicate publication and retired source epoch must not re-accumulate.
        server.publish_snapshot(last.clone());
        // Hold the owned pipe server beyond the old 200ms poll period. The faster
        // production IPC tick must not be the reason complete intervals survive.
        std::thread::sleep(Duration::from_millis(250));
        wait(&mut server, &first_window, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 10)
        });
        for window in [&first_window, &second_window] {
            for _ in 0..10 {
                let view = window.snapshot();
                assert_eq!(
                    view.details
                        .rows(ProcessSort::Name, false, &std::collections::BTreeSet::new())[0]
                        .upload_total,
                    2000
                );
                assert!(
                    (view.ranking.top(Direction::Upload)[0].upload_bytes_per_second - 2000.0).abs()
                        < f64::EPSILON
                );
            }
        }
        let mut next = TcpSampler::new(992);
        next.record(TcpTraffic {
            identity,
            direction: Direction::Upload,
            bytes: 350,
        });
        // Scheduling delay is measured: 350 bytes / 175ms = 2000 B/s.
        server.publish_snapshot(next.sample(Duration::from_millis(175), now + 1175));
        server.publish_snapshot(last);
        wait(&mut server, &first_window, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.session_id == 992)
        });
        assert_eq!(
            first_window.snapshot().details.rows(
                ProcessSort::Name,
                false,
                &std::collections::BTreeSet::new()
            )[0]
            .upload_total,
            2350
        );
        assert_eq!(
            second_window.snapshot().tcp.as_ref().unwrap().processes[0]
                .upload_bytes_per_second(175_000_000),
            Some(2000.0)
        );
        first_window.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
        wait(&mut server, &first_window, |_| {
            first_window.history_snapshot().is_some_and(|view| {
                view.rows
                    .first()
                    .is_some_and(|row| row.upload_total == 2350)
            })
        });
        controller.finish_history().unwrap();
        assert_eq!(
            ProcessHistory::open(&root).unwrap().rows(
                HistoryRange::Today,
                HistoryTime::now().unwrap(),
                ProcessSort::Name,
                false
            )[0]
            .upload_total,
            2350
        );
        assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 100);
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn foreign_capture_status_explains_mode_unknown_owner_and_missing_health_without_zero_rates() {
        use crate::process_monitor::{AttachmentReason, CaptureMode, CaptureSource};
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.session_id = 41;
        snapshot.sequence = 1;
        snapshot.state = CaptureState::Interrupted;
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::AttachedReadOnly,
            session_name: Some("controlled foreign".into()),
            session_guid: Some("fixture-guid".into()),
            owner: None,
            configured_network: true,
            network_schemas: vec!["TCP IPv4".into()],
            heartbeat_verified: false,
            unavailable: Some(AttachmentReason::HeartbeatUnverified),
            tcp: None,
        });
        let text = capture_text(&snapshot);
        assert!(text.contains("只读附加"));
        assert!(text.contains("占用者未知"));
        assert!(text.contains("未验证同路径心跳"));
        assert!(text.contains("controlled foreign"));
        assert!(!text.contains("0 B/s"));
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-foreign-capability-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("the fixture does not manage a real service"),
            |_| panic!("the fixture does not recover a real service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        server.publish_snapshot(snapshot);
        wait(&mut server, &handle, |view| {
            view.text.contains("未验证同路径心跳")
        });
        let view = handle.snapshot();
        assert!(
            view.tcp.is_none(),
            "unavailable traffic never becomes a raw live interval"
        );
        assert!(
            view.text.contains("只读附加") && view.text.contains("占用者未知"),
            "source information survives independently of the live traffic projection"
        );
    }
    fn wait(
        server: &mut PipeServer,
        handle: &ProcessMonitorHandle,
        condition: impl Fn(&ProcessMonitorView) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            server.poll().unwrap();
            if condition(&handle.snapshot()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "expected shared controller state, got {}",
            handle.snapshot().text
        );
    }
    #[test]
    fn process_import_stays_available_after_injected_first_service_authorization_refusal() {
        let root = std::env::temp_dir().join(format!(
            "tm-import-refused-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut bytes = Vec::new();
        for number in [0x504e_4d48_u32, 4, 0] {
            bytes.extend(number.to_le_bytes());
        }
        std::fs::write(root.join("history.dat"), bytes).unwrap();
        std::fs::write(root.join("settings.json"), br#"{"popup_enabled":false}"#).unwrap();
        let controller = ProcessMonitorController::spawn_with_history(
            format!(r"\\.\pipe\tm-import-refused-{}", std::process::id()),
            || Ok(ServiceState::Missing),
            |_| Err(std::io::Error::from_raw_os_error(1223)),
            |_| panic!("fixture must never manage an actual service"),
            Some(root.clone()),
        )
        .unwrap();
        let handle = controller.handle();
        handle.manage(ServiceAction::Install);
        let deadline = Instant::now() + Duration::from_secs(3);
        while handle.snapshot().operation != "manage_failed" && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(handle.snapshot().windows_error, Some(1223));
        let import = crate::process_import::ProcessImport::read(
            &root,
            crate::process_import::LegacyClock {
                wall_unix_ms: 1_792_800_000_000,
                uptime_ms: 90_000,
            },
        );
        import
            .settings
            .unwrap()
            .commit(&root, crate::process_import::SettingsPolicy::PreserveNative)
            .unwrap();
        handle.import_history(import.history.unwrap());
        let deadline = Instant::now() + Duration::from_secs(3);
        let result = loop {
            if let Some(result) = handle.take_history_import_result() {
                break result;
            }
            assert!(Instant::now() < deadline, "import worker result");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(result.is_ok(), "{result:?}");
        controller.finish_history().unwrap();
        assert!(
            !crate::process_ranking::ProcessRankingSettings::load(&root)
                .unwrap()
                .popup_enabled
        );
        assert!(root.join(crate::process_history::HISTORY_FILE).is_file());
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn desktop_lease_survives_view_close_refresh_and_cancelled_management() {
        let name = format!(r"\\.\pipe\TrafficMonitor-controller-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| Err(std::io::Error::from_raw_os_error(1223)),
            |_| panic!("running fixture must not start a real service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let detail_view = handle.clone();
        drop(detail_view);
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        assert_eq!(server.status().requests, 1);
        handle.manage(ServiceAction::Install);
        wait(&mut server, &handle, |view| {
            view.operation == "manage_failed" && view.windows_error == Some(1223)
        });
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        handle.request_collection(false);
        wait(&mut server, &handle, |view| view.text.contains("空闲"));
        assert_eq!(server.status().requests, 0);
    }
    #[test]
    fn shared_snapshot_and_desktop_shutdown_remain_responsive_with_pending_pipe() {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-tcp-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let mut sampler = TcpSampler::new(678);
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(12),
                name: "controlled.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 8192,
        });
        let mut expected = sampler.sample(Duration::from_secs(2), 5678);
        expected.selection = NetworkSelection::Automatic;
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| Ok(()),
            |_| panic!("running fixture must not start a real service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        server.publish_snapshot(expected.clone());
        wait(&mut server, &handle, |view| {
            view.tcp.as_deref() == Some(&expected)
        });
        // No server polling now: reading the immutable view and closing consumers never waits for IPC.
        let started = Instant::now();
        for _ in 0..10_000 {
            let _ = handle.snapshot();
        }
        drop(controller);
        assert!(started.elapsed() < Duration::from_secs(1));
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.status().requests != 0 && Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.status().requests, 0);
    }

    #[test]
    fn disconnect_clears_rates_and_reconnection_never_replays_a_consumed_interval() {
        let name = format!(r"\\.\pipe\TrafficMonitor-reconnect-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name.clone(),
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("automatic recovery must not elevate"),
            |_| Ok(()),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let mut sampler = TcpSampler::new(900);
        let first = sampler.sample(Duration::from_secs(1), 1000);
        server.publish_snapshot(first);
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 1)
        });
        drop(server);
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline && handle.snapshot().tcp.is_some() {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            handle.snapshot().tcp.is_none(),
            "disconnected rates must disappear"
        );
        let mut server = PipeServer::bind(&name).unwrap();
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(2), 2000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 2)
        });
        handle.refresh();
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            handle.snapshot().tcp.is_none(),
            "refresh cannot republish an already consumed interval"
        );
        server.publish_snapshot(sampler.sample(Duration::from_secs(3), 3000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 3)
        });
        assert_eq!(
            controller
                .events()
                .filter(|view| view
                    .tcp
                    .as_ref()
                    .is_some_and(|snapshot| snapshot.session_id == 900 && snapshot.sequence == 1))
                .count(),
            1
        );
        handle.shutdown(CollectionStopReason::SessionEnding);
        handle.request_collection(true);
        handle.refresh();
        wait(&mut server, &handle, |view| {
            view.operation == "session_ending" && !view.requested
        });
        assert_eq!(handle.snapshot().ranking.state(), CaptureState::Idle);
        assert!(handle.snapshot().ranking.top(Direction::Upload).is_empty());
        let deadline = Instant::now() + Duration::from_secs(2);
        while server.status().requests != 0 && Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(server.status().requests, 0);
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one private pipe verifies unseen intervals, persistence and save-failure/query recovery"
    )]
    fn desktop_history_continues_without_views_and_queries_saved_rows() {
        use crate::{
            process_details::ProcessSort,
            process_history::{HistoryRange, HistoryTime, ProcessHistory},
        };
        let root =
            std::env::temp_dir().join(format!("tm-controller-history-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let name = format!(r"\\.\pipe\TrafficMonitor-history-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn_with_history(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("fixture must not elevate"),
            |_| panic!("fixture must not start a service"),
            Some(root.clone()),
        )
        .unwrap();
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.requested && view.text.contains("应用请求数 1")
        });
        let mut sampler = TcpSampler::new(19001);
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "hidden.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 4096,
        });
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        server.publish_snapshot(sampler.sample(Duration::from_secs(1), now));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 1)
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(2), now + 1000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 2)
        });
        handle.query_history(HistoryRange::Today, ProcessSort::UploadTotal, true);
        wait(&mut server, &handle, |_| {
            handle
                .history_snapshot()
                .is_some_and(|history| history.sort == ProcessSort::UploadTotal)
        });
        let history = handle.history_snapshot().unwrap();
        assert_eq!(
            (history.rows[0].name.as_str(), history.rows[0].upload_total),
            ("hidden.exe", 4096)
        );
        assert!(history.error.is_none());
        let saved = ProcessHistory::open(&root).unwrap();
        assert_eq!(
            saved.rows(
                HistoryRange::Today,
                HistoryTime::now().unwrap(),
                ProcessSort::Name,
                false
            )[0]
            .upload_total,
            4096
        );
        let destination = root.join(crate::process_history::HISTORY_FILE);
        std::fs::remove_file(&destination).unwrap();
        std::fs::create_dir(&destination).unwrap();
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "hidden.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 100,
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(3), now + 2000));
        wait(&mut server, &handle, |_| {
            handle
                .history_snapshot()
                .is_some_and(|history| history.error.is_some())
        });
        handle.query_history(HistoryRange::Today, ProcessSort::Name, false);
        wait(&mut server, &handle, |_| {
            handle
                .history_snapshot()
                .is_some_and(|history| history.sort == ProcessSort::Name)
        });
        assert!(
            handle.history_snapshot().unwrap().error.is_some(),
            "querying pending history must not falsely report save recovery"
        );
        std::fs::remove_dir(&destination).unwrap();
        wait(&mut server, &handle, |_| {
            handle
                .history_snapshot()
                .is_some_and(|history| history.error.is_none())
        });
        let diagnostics = handle.history_diagnostics();
        assert!(
            diagnostics
                .iter()
                .any(|event| event.result == "failed" && event.windows_error.is_some())
        );
        assert!(diagnostics.iter().any(|event| event.result == "recovered"));
        assert_eq!(
            ProcessHistory::open(&root).unwrap().rows(
                HistoryRange::Today,
                HistoryTime::now().unwrap(),
                ProcessSort::Name,
                false
            )[0]
            .upload_total,
            4196
        );
        handle.shutdown(CollectionStopReason::UserExit);
        wait(&mut server, &handle, |view| view.operation == "user_exit");
        controller.finish_history().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "private pipe and blocking backend must share one lifetime, including panic-safe release"
    )]
    fn desktop_exit_drains_history_before_unrelated_management_is_released() {
        use crate::{
            process_details::ProcessSort,
            process_history::{HistoryRange, HistoryTime, ProcessHistory},
        };
        let root =
            std::env::temp_dir().join(format!("tm-history-management-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let pipe = format!(
            r"\\.\pipe\TrafficMonitor-history-management-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&pipe).unwrap();
        let (entered, management_entered) = mpsc::channel();
        let (release, management_release) = mpsc::channel();
        let controller = ProcessMonitorController::spawn_with_history(
            pipe,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            move |_| {
                entered.send(()).unwrap();
                management_release.recv().unwrap();
                Ok(())
            },
            |_| panic!("fixture must not start a real service"),
            Some(root.clone()),
        )
        .unwrap();
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let mut sampler = TcpSampler::new(19002);
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "accepted.exe".into(),
        };
        sampler.record(TcpTraffic {
            identity: identity.clone(),
            direction: Direction::Upload,
            bytes: 4096,
        });
        let now = u64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis(),
        )
        .unwrap();
        server.publish_snapshot(sampler.sample(Duration::from_secs(1), now));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 1)
        });
        handle.manage(ServiceAction::Install);
        management_entered
            .recv_timeout(Duration::from_secs(2))
            .unwrap();
        handle.shutdown(CollectionStopReason::UserExit);
        let (finished, completion) = mpsc::channel();
        let closing = std::thread::spawn(move || {
            let _ = finished.send(controller.finish_history());
            controller
        });
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            completion.recv_timeout(Duration::from_secs(2)).expect("history shutdown must complete while unrelated service management remains blocked").unwrap();
            let saved = ProcessHistory::open(&root).unwrap();
            assert_eq!(
                saved.rows(
                    HistoryRange::Today,
                    HistoryTime::now().unwrap(),
                    ProcessSort::Name,
                    false
                )[0]
                .upload_total,
                4096
            );
            sampler.record(TcpTraffic {
                identity,
                direction: Direction::Upload,
                bytes: 8192,
            });
            server.publish_snapshot(sampler.sample(Duration::from_secs(2), now + 1000));
            handle.request_collection(true);
        }));
        // Always release and join the fixture, including the deliberately failing pre-fix run.
        release.send(()).unwrap();
        let controller = closing.join().unwrap();
        wait(&mut server, &handle, |view| view.operation == "user_exit");
        if outcome.is_ok() {
            let saved = ProcessHistory::open(&root).unwrap();
            assert_eq!(
                saved.rows(
                    HistoryRange::Today,
                    HistoryTime::now().unwrap(),
                    ProcessSort::Name,
                    false
                )[0]
                .upload_total,
                4096,
                "post-exit intervals must not enter durable history"
            );
        }
        drop(controller);
        std::fs::remove_dir_all(root).unwrap();
        if let Err(panic) = outcome {
            std::panic::resume_unwind(panic);
        }
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one real pipe exercises retained lifetimes across idle, outage and retired sessions"
    )]
    fn unpolled_ui_retains_each_completed_process_interval_without_replay() {
        use crate::process_details::ProcessSort;
        let name = format!(
            r"\\.\pipe\TrafficMonitor-unpolled-details-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("fixture must not elevate"),
            |_| panic!("fixture must not start a service"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let mut sampler = TcpSampler::new(1101);
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "short-lived.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 4096,
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(1), 1000));
        // Fixture receipt observation does not feed a desktop display model.
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 1)
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(2), 2000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 2)
        });
        // The desktop resumes only now, after the sole latest transport view is already empty.
        let resumed = handle.snapshot().retained_activity();
        let rows = resumed.rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default(),
        );
        assert_eq!(
            rows.len(),
            1,
            "the short-lived interval must survive an unpolled UI"
        );
        assert_eq!(rows[0].name, "short-lived.exe");
        assert_eq!(rows[0].upload_total, 4096);
        assert_eq!(rows[0].upload_rate, Some(0.0));
        let ranked = handle.snapshot().ranking.top(Direction::Upload);
        assert_eq!(
            ranked.len(),
            1,
            "recent ranking must observe the interval even when UI processing was paused"
        );
        assert_eq!(ranked[0].identity.name, "short-lived.exe");
        assert!(ranked[0].rate(Direction::Upload).abs() < f64::EPSILON);

        // PID reuse is a different retained lifetime, and incomplete identities remain current only.
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(200),
                name: "replacement.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 2048,
        });
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 77,
                started_at_100ns: None,
                name: "protected.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 8,
        });
        server.publish_snapshot(sampler.sample(Duration::from_secs(3), 3000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 3)
        });
        let held = handle.snapshot();
        assert_eq!(
            held.retained_activity()
                .rows(
                    ProcessSort::Name,
                    false,
                    &std::collections::BTreeSet::default()
                )
                .len(),
            3
        );
        server.publish_snapshot(sampler.sample(Duration::from_secs(4), 4000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 4)
        });
        let rows = handle.snapshot().retained_activity().rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default(),
        );
        assert_eq!(
            rows.len(),
            2,
            "unverified observations must not accumulate into retained lifetimes"
        );
        assert!(rows.iter().all(|row| row.upload_rate == Some(0.0)));
        assert_eq!(rows[0].upload_total, 2048);
        assert_eq!(rows[1].upload_total, 4096);
        let ranked = handle.snapshot().ranking.top(Direction::Upload);
        assert_eq!(
            ranked.len(),
            1,
            "ranking must retire reused PID history and interval-only unverified identities"
        );
        assert_eq!(ranked[0].identity.name, "replacement.exe");
        assert!(ranked[0].rate(Direction::Upload).abs() < f64::EPSILON);
        assert!(
            (held.ranking.top(Direction::Upload)[0].rate(Direction::Upload) - 2048.0).abs()
                < f64::EPSILON,
            "published ranking must remain immutable"
        );
        assert_eq!(
            held.retained_activity()
                .rows(
                    ProcessSort::Name,
                    false,
                    &std::collections::BTreeSet::default()
                )
                .len(),
            3,
            "published activity stays immutable"
        );

        let mut interrupted = sampler.sample(Duration::from_secs(5), 5000);
        interrupted.state = CaptureState::Interrupted;
        server.publish_snapshot(interrupted);
        wait(&mut server, &handle, |view| {
            view.tcp.is_none() && view.text.contains("采样中断")
        });
        let rows = handle.snapshot().retained_activity().rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default(),
        );
        assert_eq!(rows.iter().map(|row| row.upload_total).sum::<u64>(), 6144);
        assert!(rows.iter().all(|row| row.upload_rate.is_none()));
        assert_eq!(handle.snapshot().ranking.state(), CaptureState::Interrupted);
        assert!(handle.snapshot().ranking.top(Direction::Upload).is_empty());
        handle.refresh();
        let deadline = Instant::now() + Duration::from_millis(700);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            handle
                .snapshot()
                .retained_activity()
                .rows(
                    ProcessSort::Name,
                    false,
                    &std::collections::BTreeSet::default()
                )
                .iter()
                .map(|row| row.upload_total)
                .sum::<u64>(),
            6144
        );

        // A new service session can add new intervals for a confirmed lifetime; retired sessions cannot replay.
        let mut newer = TcpSampler::new(1102);
        newer.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(200),
                name: "replacement.exe".into(),
            },
            direction: Direction::Upload,
            bytes: 512,
        });
        server.publish_snapshot(newer.sample(Duration::from_secs(1), 6000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.session_id == 1102)
        });
        server.publish_snapshot(newer.sample(Duration::from_secs(2), 7000));
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.session_id == 1102 && snapshot.sequence == 2)
        });
        let mut retired = sampler.sample(Duration::from_secs(6), 8000);
        retired.sequence = 999;
        retired.processes.push(super::super::ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "short-lived.exe".into(),
            },
            upload_bytes: 999_999,
            download_bytes: 0,
        });
        server.publish_snapshot(retired);
        let deadline = Instant::now() + Duration::from_millis(700);
        while Instant::now() < deadline {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        let resumed = handle.snapshot();
        assert_eq!(resumed.tcp.as_ref().unwrap().session_id, 1102);
        let rows = resumed.retained_activity().rows(
            ProcessSort::Name,
            false,
            &std::collections::BTreeSet::default(),
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].upload_total, 2560);
        assert_eq!(rows[1].upload_total, 4096);
        assert!(rows.iter().all(|row| row.upload_rate == Some(0.0)));
    }

    #[test]
    fn unexpected_service_exit_leaves_restart_to_scm_with_two_active_clients() {
        assert_failure_waits_for_scm(1, true);
        assert_failure_waits_for_scm(2, true);
    }

    #[test]
    fn new_controller_during_failure_delay_waits_for_scm() {
        assert_failure_waits_for_scm(1, false);
    }

    fn assert_failure_waits_for_scm(client_count: usize, initially_running: bool) {
        use std::sync::atomic::AtomicUsize;

        let expected_leases = u32::try_from(client_count).unwrap();
        let name = format!(
            r"\\.\pipe\TrafficMonitor-scm-recovery-{}-{client_count}-{initially_running}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let running = Arc::new(AtomicBool::new(initially_running));
        let stopped_queries = Arc::new(AtomicUsize::new(0));
        let starts = Arc::new(AtomicUsize::new(0));
        let controllers: Vec<_> = (0..client_count)
            .map(|_| {
                let running = Arc::clone(&running);
                let stopped_queries = Arc::clone(&stopped_queries);
                let starts = Arc::clone(&starts);
                ProcessMonitorController::spawn(
                    name.clone(),
                    move || {
                        Ok(if running.load(Ordering::Acquire) {
                            ServiceState::Running {
                                pid: std::process::id(),
                            }
                        } else {
                            stopped_queries.fetch_add(1, Ordering::AcqRel);
                            ServiceState::StoppedAfterFailure {
                                windows_error: 1067,
                                service_error: 0,
                            }
                        })
                    },
                    |_| panic!("unexpected exit must not invoke elevation"),
                    move |action| {
                        assert_eq!(action, ServiceAction::Start);
                        starts.fetch_add(1, Ordering::AcqRel);
                        Ok(())
                    },
                )
            })
            .collect();
        for controller in &controllers {
            controller.handle().request_collection(true);
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while initially_running && server.status().requests != expected_leases {
            assert!(Instant::now() < deadline, "real-pipe leases must be active");
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        running.store(false, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(2);
        while stopped_queries.load(Ordering::Acquire) < client_count * 2 {
            assert!(
                Instant::now() < deadline,
                "workers must observe stopped repeatedly"
            );
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            starts.load(Ordering::Acquire),
            0,
            "ordinary clients must not bypass SCM failure-action delay after an observed running service exits"
        );
        for controller in &controllers {
            assert!(controller.handle().snapshot().requested);
            assert!(controller.handle().snapshot().tcp.is_none());
        }
        running.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(3);
        while server.status().requests != expected_leases {
            assert!(
                Instant::now() < deadline,
                "SCM restart must reconnect requested leases"
            );
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(starts.load(Ordering::Acquire), 0);
    }

    #[test]
    fn enabling_collection_after_observing_running_idle_can_start_a_clean_stopped_service() {
        use std::sync::atomic::AtomicUsize;

        let name = format!(
            r"\\.\pipe\TrafficMonitor-clean-activation-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let running = Arc::new(AtomicBool::new(true));
        let observed = Arc::clone(&running);
        let started = Arc::clone(&running);
        let starts = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&starts);
        let controller = ProcessMonitorController::spawn(
            name,
            move || {
                Ok(if observed.load(Ordering::Acquire) {
                    ServiceState::Running {
                        pid: std::process::id(),
                    }
                } else {
                    ServiceState::Stopped
                })
            },
            |_| panic!("ordinary activation must not invoke elevation"),
            move |action| {
                assert_eq!(action, ServiceAction::Start);
                counted.fetch_add(1, Ordering::AcqRel);
                started.store(true, Ordering::Release);
                Ok(())
            },
        );
        let handle = controller.handle();
        handle.request_collection(false);
        wait(&mut server, &handle, |view| view.text.contains("空闲"));
        running.store(false, Ordering::Release);
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        assert_eq!(starts.load(Ordering::Acquire), 1);
    }

    #[test]
    fn stopped_service_recovery_uses_the_noninteractive_start_boundary() {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-recovery-start-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let running = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&running);
        let started = Arc::clone(&running);
        let controller = ProcessMonitorController::spawn(
            name,
            move || {
                Ok(if observed.load(Ordering::Acquire) {
                    ServiceState::Running {
                        pid: std::process::id(),
                    }
                } else {
                    ServiceState::Stopped
                })
            },
            |_| panic!("automatic recovery must not invoke elevation"),
            move |action| {
                assert_eq!(action, ServiceAction::Start);
                started.store(true, Ordering::Release);
                Ok(())
            },
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        assert!(running.load(Ordering::Acquire));
        assert!(
            controller
                .events()
                .any(|view| view.operation == "service_start")
        );
    }

    fn network_interval(sequence: u64) -> (ProcessSnapshot, super::super::NetworkTopology) {
        use super::super::{NetworkEventBytes, NetworkInterface, NetworkTopology, Protocol};
        let mut sampler = TcpSampler::new(901);
        for (source, bytes) in [("192.0.2.1:5001", 1024), ("198.51.100.1:5002", 2048)] {
            sampler.record_network(
                ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "network.exe".into(),
                },
                NetworkEventBytes {
                    pid: 42,
                    bytes,
                    direction: Direction::Upload,
                    protocol: Protocol::Tcp,
                    source: source.parse().unwrap(),
                    destination: "203.0.113.1:443".parse().unwrap(),
                },
            );
        }
        let mut snapshot = sampler.sample(Duration::from_secs(1), 1000);
        snapshot.sequence = sequence;
        let topology = NetworkTopology {
            automatic_interface: Some(1),
            interfaces: vec![
                NetworkInterface {
                    id: 1,
                    connected: true,
                    loopback: false,
                    tunnel: false,
                    addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
                },
                NetworkInterface {
                    id: 2,
                    connected: true,
                    loopback: false,
                    tunnel: false,
                    addresses: vec![("198.51.100.1".parse().unwrap(), 24)],
                },
            ],
        };
        (snapshot, topology)
    }

    fn publish_network_interval(server: &mut PipeServer, sequence: u64) {
        let (snapshot, topology) = network_interval(sequence);
        server.publish_network_snapshot(snapshot, Ok(topology));
    }

    #[test]
    fn partial_multicast_ranking_crosses_pipe_and_expires_without_progress() {
        let name = format!(r"\\.\pipe\tm-partial-multicast-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("fixture must not manage services"),
            |_| panic!("fixture must not restart services"),
        );
        let handle = controller.handle();
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 1")
        });
        let (mut input, topology) = network_interval(1);
        let mut multicast = input.flows[0].clone();
        multicast.protocol = super::super::Protocol::Udp;
        multicast.source = "192.0.2.207:5353".parse().unwrap();
        multicast.destination = "224.0.0.251:5353".parse().unwrap();
        multicast.upload_bytes = 0;
        multicast.download_bytes = 77;
        input.flows.push(multicast);
        server.publish_network_snapshot(input, Ok(topology));
        wait(&mut server, &handle, |view| {
            view.ranking.state() == CaptureState::Partial
        });
        let view = handle.snapshot();
        assert!(
            view.text
                .contains(crate::localization::text("ui.partial_network_attribution"))
        );
        assert_eq!(
            view.ranking.top(Direction::Upload)[0].rate(Direction::Upload),
            1024.0
        );
        assert!(
            view.tcp.is_none(),
            "partial must not enter complete-rate views"
        );

        let deadline = Instant::now() + FRESHNESS_LIMIT + Duration::from_secs(2);
        while !handle.snapshot().ranking.top(Direction::Upload).is_empty()
            && Instant::now() < deadline
        {
            server.poll().unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            handle.snapshot().ranking.top(Direction::Upload).is_empty(),
            "duplicate partial intervals must expire"
        );
        assert!(
            controller
                .events()
                .any(|view| view.operation == "snapshot_stalled")
        );
    }

    fn wait_observing_requests(
        server: &mut PipeServer,
        handle: &ProcessMonitorHandle,
        condition: impl Fn(&ProcessMonitorView) -> bool,
    ) -> u32 {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut minimum = server.status().requests;
        while Instant::now() < deadline {
            server.poll().unwrap();
            minimum = minimum.min(server.status().requests);
            if condition(&handle.snapshot()) {
                return minimum;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!(
            "expected network transition, got {}",
            handle.snapshot().text
        );
    }

    fn select_while_server_is_paused(handle: &ProcessMonitorHandle, selection: NetworkSelection) {
        let previous = handle.snapshot().revision;
        handle.select_network(selection);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            let view = handle.snapshot();
            if view.revision > previous && view.tcp.is_none() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("selection must clear old rates before waiting for any pipe reply");
    }

    #[test]
    fn returning_to_automatic_preserves_the_lease_and_discards_the_crossing_interval() {
        use crate::service::PipeClient;
        for (case, selection) in [
            ("specific", NetworkSelection::Interface(2)),
            ("all", NetworkSelection::All),
        ] {
            let name = format!(
                r"\\.\pipe\TrafficMonitor-controller-return-auto-{case}-{}",
                std::process::id()
            );
            let mut server = PipeServer::bind(&name).unwrap();
            let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
            keeper.request_collection(true).unwrap();
            server.poll().unwrap();
            keeper.receive().unwrap().unwrap();
            publish_network_interval(&mut server, 10);
            let controller = ProcessMonitorController::spawn(
                name,
                || {
                    Ok(ServiceState::Running {
                        pid: std::process::id(),
                    })
                },
                |_| panic!("network selection must not elevate"),
                |_| panic!("running fixture must not change SCM"),
            );
            let handle = controller.handle();
            handle.select_network(selection);
            handle.request_collection(true);
            wait(&mut server, &handle, |view| {
                view.text.contains("应用请求数 2")
            });
            publish_network_interval(&mut server, 12);
            wait(&mut server, &handle, |view| {
                view.tcp.as_ref().is_some_and(|snapshot| {
                    snapshot.sequence == 12 && snapshot.selection == selection
                })
            });
            publish_network_interval(&mut server, 13);
            // Leave an old status/snapshot request in flight while the server is not polled.
            std::thread::sleep(Duration::from_millis(450));
            select_while_server_is_paused(&handle, NetworkSelection::Automatic);
            let minimum = wait_observing_requests(&mut server, &handle, |view| {
                view.text.contains("快照 13") && view.text.contains("采样准备中")
            });
            publish_network_interval(&mut server, 14);
            wait(&mut server, &handle, |view| view.text.contains("快照 14"));
            assert!(
                handle.snapshot().tcp.is_none(),
                "crossing interval cannot be published for {case}"
            );
            assert_eq!(
                minimum, 2,
                "changing {case} must preserve the existing controller lease"
            );
            publish_network_interval(&mut server, 15);
            wait(&mut server, &handle, |view| {
                view.tcp.as_ref().is_some_and(|snapshot| {
                    snapshot.sequence == 15 && snapshot.selection == NetworkSelection::Automatic
                })
            });
            assert_eq!(
                handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
                1024
            );
            assert!(
                !controller.events().any(|view| view
                    .tcp
                    .as_ref()
                    .is_some_and(|snapshot| matches!(snapshot.sequence, 13 | 14))),
                "old/crossing intervals cannot reach Publisher"
            );
            handle.shutdown(CollectionStopReason::UserExit);
            wait_observing_requests(&mut server, &handle, |view| view.operation == "user_exit");
        }
    }

    #[test]
    fn changed_automatic_choice_survives_pipe_failure_before_its_first_fresh_interval() {
        use crate::service::PipeClient;
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-auto-reconnect-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
        keeper.request_collection(true).unwrap();
        server.poll().unwrap();
        keeper.receive().unwrap().unwrap();
        publish_network_interval(&mut server, 10);
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("network reconnect must not elevate"),
            |_| panic!("running fixture must not change SCM"),
        );
        let handle = controller.handle();
        handle.select_network(NetworkSelection::Interface(2));
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 2")
        });
        publish_network_interval(&mut server, 12);
        wait(&mut server, &handle, |view| {
            view.tcp
                .as_ref()
                .is_some_and(|snapshot| snapshot.sequence == 12)
        });
        publish_network_interval(&mut server, 13);
        select_while_server_is_paused(&handle, NetworkSelection::Automatic);
        wait(&mut server, &handle, |view| {
            view.text.contains("快照 13") && view.text.contains("采样准备中")
        });

        // The public server boundary rejects an oversized reply by disconnecting only its requester.
        let (mut oversized, topology) = network_interval(15);
        oversized.flows = vec![oversized.flows[0].clone(); 8192];
        assert!(serde_json::to_vec(&oversized).unwrap().len() > 1024 * 1024);
        server.publish_network_snapshot(oversized, Ok(topology));
        wait(&mut server, &handle, |view| {
            view.operation == "snapshot_failed"
        });
        let native_error = handle.snapshot().windows_error;
        keeper.request_status().unwrap();
        server.poll().unwrap();
        assert_eq!(keeper.receive().unwrap().unwrap().requests, 1);

        publish_network_interval(&mut server, 15);
        let minimum = wait_observing_requests(&mut server, &handle, |view| {
            view.text.contains("快照 15") && view.text.contains("采样准备中")
        });
        assert!(
            minimum >= 1,
            "the keeper lease must survive the controller pipe failure"
        );
        publish_network_interval(&mut server, 16);
        wait(&mut server, &handle, |view| view.text.contains("快照 16"));
        assert!(
            handle.snapshot().tcp.is_none(),
            "a fresh connection must retain the pending Automatic boundary"
        );
        publish_network_interval(&mut server, 17);
        wait(&mut server, &handle, |view| {
            view.tcp.as_ref().is_some_and(|snapshot| {
                snapshot.sequence == 17 && snapshot.selection == NetworkSelection::Automatic
            })
        });
        assert_eq!(
            handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
            1024
        );
        assert!(
            matches!(native_error, Some(109 | 232 | 233)),
            "preserve the actual Windows pipe error, got {native_error:?}"
        );
        handle.shutdown(CollectionStopReason::UserExit);
    }

    #[test]
    fn initially_unchanged_automatic_does_not_add_a_crossing_interval_delay() {
        use crate::service::PipeClient;
        let name = format!(
            r"\\.\pipe\TrafficMonitor-controller-initial-auto-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
        keeper.request_collection(true).unwrap();
        server.poll().unwrap();
        keeper.receive().unwrap().unwrap();
        publish_network_interval(&mut server, 10);
        let controller = ProcessMonitorController::spawn(
            name,
            || {
                Ok(ServiceState::Running {
                    pid: std::process::id(),
                })
            },
            |_| panic!("initial selection must not elevate"),
            |_| panic!("running fixture must not change SCM"),
        );
        let handle = controller.handle();
        handle.select_network(NetworkSelection::Automatic);
        handle.request_collection(true);
        wait(&mut server, &handle, |view| {
            view.text.contains("应用请求数 2")
        });
        publish_network_interval(&mut server, 11);
        wait(&mut server, &handle, |view| {
            view.tcp.as_ref().is_some_and(|snapshot| {
                snapshot.sequence == 11 && snapshot.selection == NetworkSelection::Automatic
            })
        });
        assert_eq!(
            handle.snapshot().tcp.as_ref().unwrap().processes[0].upload_bytes,
            1024
        );
        handle.shutdown(CollectionStopReason::UserExit);
    }
}
