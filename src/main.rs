#![windows_subsystem = "windows"]

mod desktop;
mod geolocation_settings_window;
mod help_window;
mod history_import_window;
mod history_window;
mod host_settings_window;
mod language_window;
mod login_window;
mod network_details_window;
mod notification_window;
mod process_details_window;
mod process_import_window;
mod process_ranking_window;
mod service_panel;
mod settings_controls;
mod shortcut_window;
mod skin_window;

fn main() {
    if let Err(error) = desktop::run() {
        desktop::show_error(&error.to_string());
        std::process::exit(1);
    }
}
