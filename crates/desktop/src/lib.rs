rust_i18n::i18n!("locales", fallback = "zh-CN");

pub mod application_icon;
pub use traffic_monitor_core::crashes;
pub use traffic_monitor_core::diagnostics;
pub mod display_content;
pub mod display_settings;
pub mod file_pickers;
pub mod floating;
pub mod geolocation;
pub mod history;
pub mod history_browser;
pub mod host_settings;
pub mod host_shortcuts;
mod legacy_ini;
pub mod localization;
pub mod login;
pub mod monitor;
pub mod native_background;
pub mod native_image;
#[path = "desktop_metric_label.rs"]
pub mod native_metric_label;
pub mod native_ranking;
pub mod native_status;
pub mod native_tooltip;
pub mod native_ui_dpi;
pub mod native_ui_font;
pub mod network_details;
pub mod notifications;
pub mod process_actions;
pub mod process_details;
pub mod process_history;
pub mod process_icons;
pub mod process_import;
pub use traffic_monitor_core::network;
pub mod process_monitor;
pub mod process_ranking;
pub mod process_refresh;
pub mod process_signatures;
pub mod ranking_interactions;
mod registry;
mod rendering;
pub mod service;
pub mod skins;
pub mod taskbar;
pub mod taskbar_appearance;
pub mod taskbar_target;
pub mod tray;
pub mod updates;
pub mod user_data;

#[cfg(test)]
extern crate self as traffic_monitor_rs;
#[cfg(test)]
mod process_details_paint_test;
