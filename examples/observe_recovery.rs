//! Bounded observation of the production controller. Does not install or inject faults.
use std::{
    fs::OpenOptions,
    io::{self, Write},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    diagnostics::BUILD_ID,
    process_monitor::{CollectionStopReason, ProcessMonitorController},
    service,
};

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let output = args.next().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "usage: observe_recovery OUTPUT.jsonl SECONDS (1..=300)",
        )
    })?;
    let seconds = args
        .next()
        .and_then(|value| value.to_str().and_then(|value| value.parse::<u64>().ok()))
        .filter(|value| (1..=300).contains(value))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "SECONDS must be 1..=300"))?;
    if args.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unexpected argument",
        ));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    writeln!(
        file,
        "{}",
        serde_json::json!({"event":"observer_start", "build":BUILD_ID, "pid":std::process::id(), "seconds":seconds, "started_at_unix_ms":SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()})
    )?;
    let controller = ProcessMonitorController::start();
    let handle = controller.handle();
    handle.request_collection(true);
    let origin = Instant::now();
    let mut revision = None;
    while origin.elapsed() < Duration::from_secs(seconds) {
        for event in controller.events() {
            writeln!(
                file,
                "{}",
                serde_json::json!({"event":"controller_event", "elapsed_ms":origin.elapsed().as_millis(), "operation":event.operation, "text":event.text, "windows_error":event.windows_error})
            )?;
        }
        let view = handle.snapshot();
        if revision != Some(view.revision) {
            writeln!(
                file,
                "{}",
                serde_json::json!({"event":"view", "elapsed_ms":origin.elapsed().as_millis(), "revision":view.revision, "operation":view.operation, "requested":view.requested, "service":format!("{:?}",service::query()), "text":view.text, "snapshot":view.tcp.as_deref()})
            )?;
            file.flush()?;
            revision = Some(view.revision);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    handle.shutdown(CollectionStopReason::UserExit);
    let deadline = Instant::now() + Duration::from_secs(2);
    while handle.snapshot().requested && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    writeln!(
        file,
        "{}",
        serde_json::json!({"event":"observer_end", "elapsed_ms":origin.elapsed().as_millis(), "requested":handle.snapshot().requested, "operation":handle.snapshot().operation})
    )?;
    file.sync_all()
}
