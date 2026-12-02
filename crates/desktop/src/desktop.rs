//! Desktop composition boundary. Native messages, views and persistence adapters
//! operate on explicit ownership groups; cross-thread UI messages live in `ui_protocol`.
#![allow(unsafe_code, reason = "audited native Win32 UI resource owner")]
#![deny(unsafe_op_in_unsafe_fn)]

// The same composition module is embedded by the application, tests and acceptance examples.
#[allow(
    unused_imports,
    reason = "entry points used by different desktop hosts"
)]
pub use lifecycle::{run, run_with_data};
#[allow(unused_imports, reason = "native menu regression seams")]
pub(crate) use menus::{create_desktop_menu, create_tray_menu};
pub use native::show_error;
#[allow(unused_imports, reason = "native painting regression seams")]
pub(crate) use traffic_monitor_rs::native_metric_label as metric_label;
#[allow(unused_imports, reason = "native painting regression seams")]
pub(crate) use traffic_monitor_rs::native_metric_label::update as update_metric_label;

use windows::Win32::UI::WindowsAndMessaging::WM_APP;
use windows_strings::{PCWSTR, w};

#[path = "desktop/bridge.rs"]
mod bridge;
#[path = "desktop/commands.rs"]
mod commands;
#[path = "desktop/diagnostics.rs"]
mod diagnostics;
#[path = "desktop/dispatch.rs"]
mod dispatch;
#[path = "desktop/display.rs"]
mod display;
#[path = "desktop/floating.rs"]
mod floating;
#[path = "desktop/history.rs"]
mod history;
#[path = "desktop/imports.rs"]
mod imports;
#[path = "desktop/lifecycle.rs"]
mod lifecycle;
#[path = "desktop/menus.rs"]
mod menus;
#[path = "desktop/message_loop.rs"]
mod message_loop;
#[path = "desktop/modern_commands.rs"]
mod modern_backend;
#[path = "modern_ui.rs"]
mod modern_ui;
#[path = "desktop/native.rs"]
mod native;
#[path = "desktop/options.rs"]
mod options;
#[path = "desktop/process.rs"]
mod process;
#[path = "desktop/refresh.rs"]
mod refresh;
#[path = "desktop/shortcuts.rs"]
mod shortcuts;
#[path = "desktop/skin.rs"]
mod skin;
#[path = "desktop/startup.rs"]
mod startup;
#[path = "desktop/state.rs"]
mod state;
#[path = "desktop/taskbar.rs"]
mod taskbar;
#[path = "taskbar_appearance_window.rs"]
mod taskbar_appearance_window;
#[path = "desktop/tray.rs"]
mod tray;
#[path = "desktop/ui_protocol.rs"]
mod ui_protocol;
#[path = "desktop/views.rs"]
mod views;

const CLASS_NAME: PCWSTR = w!("TrafficMonitorRs.Desktop.v1");
const TITLE: PCWSTR = w!("TrafficMonitor Rust");
const MEMORY_LABEL: i32 = 1001;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const MODERN_MESSAGE: u32 = WM_APP + 75;
const TRAY_ID: u32 = 1;
const OPEN_COMMAND: u16 = 40001;
const EXIT_COMMAND: u16 = 40002;
const DEBUG_CONTROL: u16 = 1003;
const LOGS_CONTROL: u16 = 1004;
const CRASHES_CONTROL: u16 = 1300;
const SAMPLE_TIMER: usize = 1;
const TASKBAR_TIMER: usize = 2;
const RANKING_TIMER: usize = 3;
const PROCESS_DATA_TIMER: usize = 4;
const CONNECTION_CHOICE: u16 = 1200;
const TRAY_SETTINGS: u16 = 43500;
const TRAY_AUTO: u16 = 43501;
const TRAY_SHOW: u16 = 43502;
const TRAY_ICON_FIRST: u16 = 43510;
const TRAY_ICON_LAST: u16 = 43515;
const OPEN_TASK_MANAGER: u16 = 45104;
