#![windows_subsystem = "windows"]

mod desktop;

fn main() {
    if let Err(error) = desktop::run() {
        desktop::show_error(&error.to_string());
        std::process::exit(1);
    }
}
