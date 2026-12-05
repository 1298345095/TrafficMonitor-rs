//! Value-only control messages for the layout adapter's owning UI thread.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PROTOCOL_VERSION: u32 = 3;
pub const COPY_DATA_TAG: usize = 0x544D_584C;
pub const APPLY_MAX_WIDTH: u32 = 1;
pub const RESTORE: u32 = 2;
pub const DETACH: u32 = 3;
pub const INSPECT: u32 = 4;
pub const APPLY_LEFT_MARGIN: u32 = 5;
pub const RESERVE_TASKBAR: u32 = 6;
pub const VERIFY_TASKBAR: u32 = 7;
pub const CLAIM_TASKBAR: u32 = 8;
pub const RELEASE_TASKBAR: u32 = 9;
pub const RESERVE_TASKBAR_RIGHT: u32 = 10;
pub const APPLY_RIGHT_MARGIN: u32 = 11;
pub const GET_NOTIFICATION_WIDTH: u32 = 12;
pub const WIDTH_RESULT_BASE: usize = 16;
pub const RELEASED_LAST_TASKBAR: usize = 3;

pub const WINDOW_CLASS: &str = "TrafficMonitor.TaskbarXamlLayout.v5";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attach {
    pub process_id: u32,
    pub log_path: Option<PathBuf>,
    pub owner_process_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Command {
    pub version: u32,
    pub operation: u32,
    pub element: u64,
    pub width_dip: f64,
}

impl Command {
    #[must_use]
    pub fn restore() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            operation: RESTORE,
            element: 0,
            width_dip: 0.0,
        }
    }
}
