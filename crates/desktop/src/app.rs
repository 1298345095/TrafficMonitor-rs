//! Application composition root. Native messages, views and persistence adapters
//! operate on explicit ownership groups; cross-thread UI messages live in `ui_protocol`.
#![allow(unsafe_code, reason = "audited native Win32 UI resource owner")]
#![deny(unsafe_op_in_unsafe_fn)]

// The application entry point and module-owned tests share this composition module.
#[allow(unused_imports, reason = "native menu regression seams")]
pub(crate) use menus::{create_desktop_menu, create_tray_menu};
#[allow(
    unused_imports,
    reason = "entry points used by different desktop hosts"
)]
pub use {
    lifecycle::{run, run_with_data},
    native::show_error,
};

use windows::Win32::UI::WindowsAndMessaging::WM_APP;
use windows_strings::{PCWSTR, w};

mod bridge;
mod command_ids;
mod commands;
mod diagnostics;
mod dispatch;
mod display;
mod floating;
mod history;
mod imports;
mod lifecycle;
mod menus;
mod message_loop;
mod modern_backend;
mod modern_ui;
mod native;
mod process;
mod ranking_hover;
mod refresh;
mod shortcuts;
mod skin;
mod startup;
mod state;
mod taskbar;
mod tray;
mod ui_protocol;
mod views;

#[cfg(test)]
mod lifecycle_tests;

const CLASS_NAME: PCWSTR = w!("TrafficMonitorRs.Desktop.v1");
const TITLE: PCWSTR = w!("TrafficMonitor Rust");
const TRAY_MESSAGE: u32 = WM_APP + 1;
const MODERN_MESSAGE: u32 = WM_APP + 75;
const ENVIRONMENT_REFRESH_MESSAGE: u32 = WM_APP + 76;
const TRAY_ID: u32 = 1;
const OPEN_COMMAND: u16 = 40001;
const EXIT_COMMAND: u16 = 40002;
const LOGS_CONTROL: u16 = 1004;
const CRASHES_CONTROL: u16 = 1300;
const SAMPLE_TIMER: usize = 1;
const TASKBAR_TIMER: usize = 2;
const RANKING_TIMER: usize = 3;
const TRAY_SETTINGS: u16 = 43500;
const TRAY_AUTO: u16 = 43501;
const TRAY_SHOW: u16 = 43502;
const TRAY_ICON_FIRST: u16 = 43510;
const TRAY_ICON_LAST: u16 = 43515;
const OPEN_TASK_MANAGER: u16 = 45104;
