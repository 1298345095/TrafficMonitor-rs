//! Bounded manual evidence probe: optional sample count, no service or network traffic.
use std::{thread, time::Duration};
use traffic_monitor_rs::monitor::{BaseMonitor, NetworkSelection, SystemCounters};

fn main() {
    let count = std::env::args()
        .nth(1)
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(12)
        .min(120);
    let mut source = SystemCounters::new();
    let mut monitor = BaseMonitor::new(NetworkSelection::All);
    for index in 0..count {
        if index == count / 2 {
            monitor.reset();
            println!("explicit_reset=true");
        }
        let raw = source.sample();
        if index == 0 {
            println!("interfaces={:?}", raw.interfaces);
        }
        let snapshot = monitor.observe(raw);
        println!(
            "sample={index} interval={:?} cpu={:?} network={:?} effective={:?}",
            snapshot.interval,
            snapshot.cpu_percent,
            snapshot.network,
            snapshot.effective_interfaces
        );
        thread::sleep(Duration::from_secs(1));
    }
}
