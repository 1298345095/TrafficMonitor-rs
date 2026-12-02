//! Desktop lifecycle and display projection over shared collection values.
pub use traffic_monitor_core::process_monitor::*;
mod controller;
mod description;
pub use controller::{
    CollectionStopReason, ProcessMonitorController, ProcessMonitorHandle, ProcessMonitorView,
    ProcessRefreshStatus,
};
pub use description::CaptureDescription;
