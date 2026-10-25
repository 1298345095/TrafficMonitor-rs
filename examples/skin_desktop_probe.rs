//! Production desktop controller with an explicitly supplied independent acceptance data root.
#![allow(
    dead_code,
    reason = "the acceptance entry point calls run_with_data rather than production run"
)]
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/geolocation_settings_window.rs"]
mod geolocation_settings_window;
#[path = "../src/help_window.rs"]
mod help_window;
#[path = "../src/history_import_window.rs"]
mod history_import_window;
#[path = "../src/history_window.rs"]
mod history_window;
#[path = "../src/host_settings_window.rs"]
mod host_settings_window;
#[path = "../src/language_window.rs"]
mod language_window;
#[path = "../src/login_window.rs"]
mod login_window;
#[path = "../src/network_details_window.rs"]
mod network_details_window;
#[path = "../src/notification_window.rs"]
mod notification_window;
#[path = "support/private_taskbar_probe.rs"]
mod private_taskbar_probe;
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[path = "../src/process_import_window.rs"]
mod process_import_window;
#[path = "../src/process_ranking_window.rs"]
mod process_ranking_window;
#[path = "../src/service_panel.rs"]
mod service_panel;
#[path = "../src/settings_controls.rs"]
mod settings_controls;
#[path = "../src/shortcut_window.rs"]
mod shortcut_window;
#[path = "../src/skin_window.rs"]
mod skin_window;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new("--private-taskbar-probe"))
    {
        return private_taskbar_probe::run().map_err(Into::into);
    }
    let root = std::env::args_os()
        .nth(1)
        .ok_or("explicit independent data root required")?;
    let data = traffic_monitor_rs::user_data::UserData::open_at(std::path::Path::new(&root))?;
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }.save(data.root())?;
    println!("pid={} data={}", std::process::id(), data.root().display());
    desktop::run_with_data(&data)
}
