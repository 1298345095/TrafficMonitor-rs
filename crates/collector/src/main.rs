use traffic_monitor_collector::dispatch;
use traffic_monitor_core::service::{ServiceAction, manage, query};

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let result = match arguments.as_slice() {
        [command] if command == "--service" => dispatch(),
        [command] if command == "--install" => manage(ServiceAction::Install),
        [command] if command == "--update" => manage(ServiceAction::Update),
        [command] if command == "--uninstall" => manage(ServiceAction::Uninstall),
        [command] if command == "--start" => manage(ServiceAction::Start),
        [command] if command == "--stop" => manage(ServiceAction::Stop),
        [command] if command == "--status" => query().map(|state| println!("{state:?}")),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "expected --service, --install, --update, --uninstall, --start, --stop, or --status",
        )),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(error.raw_os_error().unwrap_or(1));
    }
}
