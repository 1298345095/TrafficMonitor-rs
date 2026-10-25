//! Explicit own-store desktop fixture. Never enables process collection.
#![allow(
    dead_code,
    reason = "includes the production desktop's companion windows"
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
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    user_data::UserData,
};
#[path = "ranking_acceptance/native.rs"]
mod acceptance;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args_os()
        .nth(1)
        .ok_or("supply an explicit independent data directory")?;
    let data = UserData::open_at(root)?;
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }.save(data.root())?;
    let settings = SettingsStore::new(&data);
    if settings.load()?.used_defaults {
        settings.save(&DisplaySettings::new(
            vec![
                MonitorItem::ProcessUpload,
                MonitorItem::ProcessDownload,
                MonitorItem::Cpu,
                MonitorItem::Memory,
            ],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )?)?;
    }
    println!(
        "ranking acceptance pid={} store={}",
        std::process::id(),
        data.root().display()
    );
    let driver = std::env::args()
        .any(|arg| arg == "--verify")
        .then(|| acceptance::start(data.root().to_path_buf()));
    let result = desktop::run_with_data(&data);
    if let Some(driver) = driver {
        driver.join().map_err(|_| "acceptance driver panicked")??;
    }
    result
}
