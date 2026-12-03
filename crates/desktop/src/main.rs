#![windows_subsystem = "windows"]

mod app;

fn main() {
    if let Err(error) = app::run() {
        app::show_error(&error.to_string());
        std::process::exit(1);
    }
}
