//! Shared process-monitor snapshots and refresh status presented to desktop views.
use crate::{
    process_details::ProcessDetailsModel, process_monitor::ProcessSnapshot,
    process_ranking::ProcessRanking, process_refresh::ProcessRefreshSettings,
};
use arc_swap::ArcSwap;
use std::sync::{Arc, Mutex};

pub(super) type SharedView = Arc<ViewPublication>;

/// Readers keep an immutable version; the controller and UI serialize read-modify-write updates.
pub(super) struct ViewPublication {
    current: ArcSwap<ProcessMonitorView>,
    writers: Mutex<()>,
}
impl ViewPublication {
    pub(super) fn new(initial: ProcessMonitorView) -> Self {
        Self {
            current: ArcSwap::from_pointee(initial),
            writers: Mutex::new(()),
        }
    }

    pub(super) fn snapshot(&self) -> Arc<ProcessMonitorView> {
        self.current.load_full()
    }

    /// Load inside the write gate so an immediate UI error cannot be lost to a worker update.
    pub(super) fn update(
        &self,
        update: impl FnOnce(&ProcessMonitorView) -> Option<ProcessMonitorView>,
    ) {
        let writer = self
            .writers
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let current = self.current.load_full();
        if let Some(next) = update(&current) {
            self.current.store(Arc::new(next));
        }
        drop(writer);
    }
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

impl ProcessMonitorView {
    pub(super) fn initial(settings: std::io::Result<ProcessRefreshSettings>) -> Self {
        let refresh = match settings {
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
        Self {
            revision: 0,
            text: crate::localization::text("ui.process_collection_is_disabled").into(),
            operation: "initial",
            windows_error: None,
            tcp: None,
            requested: false,
            details: Arc::new(ProcessDetailsModel::default()),
            ranking: Arc::new(ProcessRanking::default()),
            refresh,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Barrier, mpsc},
        thread,
        time::Duration,
    };

    #[test]
    fn readers_keep_the_previous_version_while_a_writer_builds_the_next() {
        let view = ViewPublication::new(ProcessMonitorView::initial(Ok(
            ProcessRefreshSettings::default(),
        )));
        let previous = view.snapshot();
        let (entered, writing) = mpsc::channel();
        let (resume, release) = mpsc::channel();
        let (observed, read) = mpsc::channel();
        thread::scope(|scope| {
            let view = &view;
            let writer = scope.spawn(move || {
                view.update(|current| {
                    entered.send(()).unwrap();
                    release.recv().unwrap();
                    let mut next = current.clone();
                    next.refresh.error = Some("save failed".into());
                    next.revision += 1;
                    Some(next)
                });
            });
            writing.recv_timeout(Duration::from_secs(2)).unwrap();
            let reader = scope.spawn(move || observed.send(view.snapshot()).unwrap());
            let while_writing = read.recv_timeout(Duration::from_secs(2));
            resume.send(()).unwrap();
            writer.join().unwrap();
            reader.join().unwrap();
            assert!(Arc::ptr_eq(&previous, &while_writing.unwrap()));
        });
        let next = view.snapshot();
        assert_eq!(next.refresh.error.as_deref(), Some("save failed"));
        assert!(previous.refresh.error.is_none());
        assert_eq!(next.revision, previous.revision + 1);
    }

    #[test]
    fn concurrent_refresh_error_and_cadence_updates_retain_both_changes() {
        let view = ViewPublication::new(ProcessMonitorView::initial(Ok(
            ProcessRefreshSettings::default(),
        )));
        let start = Barrier::new(2);
        thread::scope(|scope| {
            scope.spawn(|| {
                start.wait();
                for _ in 0..100 {
                    view.update(|current| {
                        let mut next = current.clone();
                        next.refresh.error = Some("save failed".into());
                        next.revision += 1;
                        Some(next)
                    });
                }
            });
            scope.spawn(|| {
                start.wait();
                for _ in 0..100 {
                    view.update(|current| {
                        let mut next = current.clone();
                        next.refresh.effective_ms = Some(100);
                        next.refresh.lost_intervals += 1;
                        next.revision += 1;
                        Some(next)
                    });
                }
            });
        });
        let current = view.snapshot();
        assert_eq!(current.refresh.error.as_deref(), Some("save failed"));
        assert_eq!(current.refresh.effective_ms, Some(100));
        assert_eq!(current.refresh.lost_intervals, 100);
        assert_eq!(current.revision, 200);
    }
}
