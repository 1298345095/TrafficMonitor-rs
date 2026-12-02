//! One explicitly approved, bounded LAN check for this host; never retries.
use std::{
    io,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use traffic_monitor_rs::monitor::{BaseMonitor, NetworkSelection, SystemCounters};

fn observe(source: &mut SystemCounters, monitor: &mut BaseMonitor, id: u64, phase: &str) {
    let raw = source.sample();
    println!(
        "phase={phase} monotonic={:?} raw={:?}",
        raw.elapsed,
        raw.interfaces
            .as_ref()
            .map(|rows| rows.iter().find(|row| row.id == id))
    );
    let snapshot = monitor.observe(raw);
    println!(
        "interval={:?} network={:?} cpu={:?} effective={:?}",
        snapshot.interval, snapshot.network, snapshot.cpu_percent, snapshot.effective_interfaces
    );
}

fn main() -> io::Result<()> {
    let mut source = SystemCounters::new();
    let initial = source.sample();
    let id = initial
        .interfaces
        .as_ref()
        .map_err(|error| io::Error::other(error.to_string()))?
        .iter()
        .find(|row| row.name == "WLAN" && row.connected && !row.loopback)
        .ok_or_else(|| io::Error::other("verified WLAN unavailable; no packets sent"))?
        .id;
    println!(
        "interface=WLAN luid={id} gateway=192.168.1.1 requests=4 payload_each=1024 timeout_ms=1000 ttl=1 dont_fragment=true"
    );
    let mut monitor = BaseMonitor::new(NetworkSelection::Interface(id));
    observe(&mut source, &mut monitor, id, "background-start");
    for _ in 0..3 {
        thread::sleep(Duration::from_secs(1));
        observe(&mut source, &mut monitor, id, "background-before");
    }
    let started = Instant::now();
    let mut ping = Command::new("ping.exe")
        .args([
            "/4",
            "/n",
            "4",
            "/l",
            "1024",
            "/w",
            "1000",
            "/i",
            "1",
            "/f",
            "192.168.1.1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    loop {
        thread::sleep(Duration::from_secs(1));
        observe(&mut source, &mut monitor, id, "echo-window");
        if ping.try_wait()?.is_some() {
            break;
        }
        if started.elapsed() > Duration::from_secs(10) {
            ping.kill()?;
            ping.wait()?;
            return Err(io::Error::other(
                "own ping exceeded bound; stopped without retry",
            ));
        }
    }
    let output = ping.wait_with_output()?;
    std::fs::write("target/gateway-ping-output.bin", &output.stdout)?;
    std::fs::write("target/gateway-ping-error.bin", &output.stderr)?;
    println!(
        "ping_exit={} elapsed={:?} output=target/gateway-ping-output.bin",
        output.status,
        started.elapsed()
    );
    for _ in 0..3 {
        thread::sleep(Duration::from_secs(1));
        observe(&mut source, &mut monitor, id, "background-after");
    }
    monitor.reset();
    observe(&mut source, &mut monitor, id, "reset");
    for _ in 0..2 {
        thread::sleep(Duration::from_secs(1));
        observe(&mut source, &mut monitor, id, "recovery");
    }
    Ok(())
}
