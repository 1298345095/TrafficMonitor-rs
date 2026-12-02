//! Shared process-monitor snapshots and refresh status presented to desktop views.
use crate::{
    process_details::ProcessDetailsModel, process_monitor::ProcessSnapshot,
    process_ranking::ProcessRanking, process_refresh::ProcessRefreshSettings,
};
use std::sync::{Arc, Mutex};

pub(super) type SharedView = Arc<Mutex<Arc<ProcessMonitorView>>>;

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
