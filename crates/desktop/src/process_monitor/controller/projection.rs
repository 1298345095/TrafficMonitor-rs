//! Admits completed intervals before publishing retained activity and coalesced views.
use super::{
    FRESHNESS_LIMIT,
    view::{ProcessMonitorView, SharedView},
};
use crate::process_monitor::CaptureDescription;
use crate::{
    process_details::ProcessDetailsModel,
    process_history::{ProcessHistoryAdmission, ProcessHistoryHandle},
    process_monitor::{CaptureState, ProcessSnapshot},
    process_ranking::ProcessRanking,
    process_refresh::ProcessRefreshSettings,
};
use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

const HISTORY_WAIT_TEXT: &str =
    "历史区间接纳正在等待；实时速率已暂停，已接纳累计保留。服务健康尚未重新确认。";
const HISTORY_STALE_TEXT: &str = "历史延迟区间已接纳；实时速率仍不可用，等待新的采集区间。";

/// Its private construction binds history availability to an accepted batch's lifetime.
pub(super) struct HistoryAdmission {
    token: Option<ProcessHistoryAdmission>,
}

pub(super) struct Update {
    pub(super) text: String,
    pub(super) operation: &'static str,
    pub(super) error: Option<i32>,
    pub(super) tcp: Option<ProcessSnapshot>,
}

pub(super) struct Publisher {
    history_paused: Cell<bool>,
    history: Option<ProcessHistoryHandle>,
    activity: RefCell<ProcessDetailsModel>,
    ranking: RefCell<ProcessRanking>,
    view: SharedView,
    events: Sender<ProcessMonitorView>,
    stopped: Arc<AtomicBool>,
}
pub(super) struct AdmittedProjection {
    pub(super) live: bool,
    pub(super) waited: bool,
    pub(super) text: String,
}
impl Publisher {
    pub(super) fn new(
        history: Option<ProcessHistoryHandle>,
        view: SharedView,
        events: Sender<ProcessMonitorView>,
        stopped: Arc<AtomicBool>,
    ) -> Self {
        Self {
            history_paused: Cell::new(false),
            history,
            activity: RefCell::new(ProcessDetailsModel::default()),
            ranking: RefCell::new(ProcessRanking::default()),
            view,
            events,
            stopped,
        }
    }

    pub(super) fn refresh_ms(&self) -> u32 {
        self.view
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .refresh
            .settings
            .as_ref()
            .map_or(500, |settings| settings.refresh_ms)
    }

    pub(super) fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// A token belongs only to the next nonblocking read/batch. Closed history
    /// admission ends that read; a controller without history has an untracked token.
    pub(super) fn begin_history_admission(&self) -> Option<HistoryAdmission> {
        let token = match &self.history {
            Some(history) => Some(history.begin_admission()?),
            None => None,
        };
        Some(HistoryAdmission { token })
    }

    pub(super) fn refresh_settings(&self, settings: Result<ProcessRefreshSettings, String>) {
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
    pub(super) fn cadence(&self, effective_ms: Option<u32>, lost: u64) {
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
    pub(super) fn send(&self, update: Update) {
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
    pub(super) fn send_admitted(
        &self,
        mut update: Update,
        admission: &HistoryAdmission,
        received_at: Instant,
    ) -> std::io::Result<AdmittedProjection> {
        let waited = Cell::new(false);
        let available = update
            .tcp
            .as_ref()
            .is_some_and(|snapshot| snapshot.state.has_ranking_rates());
        if let Some(admission) = &admission.token {
            if let Some(snapshot) = update.tcp.as_ref().filter(|snapshot| {
                snapshot.state == CaptureState::Available && snapshot.interval_ns > 0
            }) {
                admission.observe(snapshot, || {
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
    pub(super) fn requested(&self, requested: bool) {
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

pub(super) fn capture_text(snapshot: &ProcessSnapshot) -> String {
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
