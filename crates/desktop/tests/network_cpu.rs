#![allow(
    clippy::float_cmp,
    reason = "worked examples have exactly representable expected values"
)]
use std::time::Duration;
use traffic_monitor_rs::monitor::{
    BaseMonitor, CounterSample, CpuCounters, InterfaceCounters, MemoryReading, NetworkSelection,
    Reading,
};

fn sample(
    seconds: u64,
    download: u64,
    upload: u64,
    idle: u64,
    kernel: u64,
    user: u64,
) -> CounterSample {
    CounterSample {
        elapsed: Duration::from_secs(seconds),
        interfaces: Ok(vec![InterfaceCounters {
            id: 7,
            name: "Ethernet".into(),
            connected: true,
            loopback: false,
            download_bytes: download,
            upload_bytes: upload,
        }]),
        automatic_interface: Some(7),
        cpu: Ok(CpuCounters { idle, kernel, user }),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Available {
            used_bytes: 1024,
            total_bytes: 4096,
        },
    }
}

#[test]
fn base_snapshot_uses_elapsed_time_and_kernel_includes_idle() {
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let first = monitor.observe(sample(10, 5000, 1000, 100, 200, 300));
    assert_eq!(first.network, Reading::Sampling);
    assert_eq!(first.cpu_percent, Reading::Sampling);
    // Two seconds, 8192 bytes received and 2048 sent. CPU: 300 idle of 400 total ticks.
    let next = monitor.observe(sample(12, 13192, 3048, 400, 500, 400));
    let Reading::Available(rate) = next.network else {
        panic!("expected rates")
    };
    assert_eq!(rate.download_bytes_per_second, 4096.0);
    assert_eq!(rate.upload_bytes_per_second, 1024.0);
    assert_eq!(next.cpu_percent, Reading::Available(25.0));
    assert_eq!(next.effective_interfaces, vec![7]);
}

#[test]
fn changing_network_selection_rebaselines_traffic_and_preserves_cpu_time() {
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let _ = monitor.observe(sample(10, 5000, 1000, 100, 200, 300));
    monitor.select(NetworkSelection::Interface(7));
    let changed = monitor.observe(sample(12, 13192, 3048, 400, 500, 400));
    assert_eq!(changed.cpu_percent, Reading::Available(25.0));
    assert_eq!(changed.network, Reading::Sampling);
    assert!(changed.measured_traffic.is_none());
    assert!(changed.interval.is_none());

    let next = monitor.observe(sample(13, 13704, 3304, 410, 510, 410));
    assert_eq!(next.cpu_percent, Reading::Available(50.0));
    let traffic = next.measured_traffic.unwrap();
    assert_eq!((traffic.download_bytes, traffic.upload_bytes), (512, 256));
}

#[test]
fn reset_gap_disconnect_and_selection_changes_require_a_new_baseline() {
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let _ = monitor.observe(sample(1, 5000, 1000, 100, 200, 300));
    assert_eq!(
        monitor.observe(sample(2, 10, 20, 0, 0, 0)).network,
        Reading::Sampling
    );
    let zero = monitor.observe(sample(3, 10, 20, 10, 10, 0));
    assert_eq!(zero.cpu_percent, Reading::Available(0.0));
    assert_eq!(
        zero.network,
        Reading::Available(traffic_monitor_rs::monitor::NetworkRate {
            download_bytes_per_second: 0.0,
            upload_bytes_per_second: 0.0
        })
    );
    let after_gap = monitor.observe(sample(60, 1_000_000, 1_000_000, 100, 200, 300));
    assert_eq!(after_gap.network, Reading::Sampling);
    assert_eq!(after_gap.cpu_percent, Reading::Sampling);
    let mut disconnected = sample(61, 1_000_000, 1_000_000, 100, 200, 300);
    disconnected.interfaces.as_mut().unwrap()[0].connected = false;
    assert!(matches!(
        monitor.observe(disconnected).network,
        Reading::Unavailable(_)
    ));
    assert_eq!(
        monitor
            .observe(sample(62, 1_000_100, 1_000_100, 100, 200, 300))
            .network,
        Reading::Sampling
    );
    monitor.select(NetworkSelection::Interface(7));
    assert_eq!(
        monitor
            .observe(sample(63, 1_000_200, 1_000_200, 100, 200, 300))
            .network,
        Reading::Sampling
    );
    monitor.select(NetworkSelection::Interface(88));
    assert!(matches!(
        monitor
            .observe(sample(64, 1_000_200, 1_000_200, 100, 200, 300))
            .network,
        Reading::Unavailable(_)
    ));
}

#[test]
fn all_connections_aggregate_only_connected_non_loopback_interfaces_and_rebaseline_topology() {
    let mut monitor = BaseMonitor::new(NetworkSelection::All);
    let mut first = sample(1, 100, 200, 10, 20, 30);
    let mut second = sample(2, 1100, 700, 20, 40, 60);
    for (frame, download, upload) in [(&mut first, 500, 600), (&mut second, 2500, 1600)] {
        frame.interfaces.as_mut().unwrap().extend([
            InterfaceCounters {
                id: 8,
                name: "Wi-Fi".into(),
                connected: true,
                loopback: false,
                download_bytes: download,
                upload_bytes: upload,
            },
            InterfaceCounters {
                id: 9,
                name: "Loopback".into(),
                connected: true,
                loopback: true,
                download_bytes: download,
                upload_bytes: upload,
            },
        ]);
    }
    let _ = monitor.observe(first);
    let reading = monitor.observe(second);
    assert_eq!(reading.effective_interfaces, vec![7, 8]);
    assert_eq!(
        reading.network,
        Reading::Available(traffic_monitor_rs::monitor::NetworkRate {
            download_bytes_per_second: 3000.0,
            upload_bytes_per_second: 1500.0
        })
    );
    assert_eq!(
        monitor.observe(sample(3, 1200, 800, 30, 60, 90)).network,
        Reading::Sampling
    );
}

#[test]
fn real_windows_counters_deliver_cpu_and_network_without_service() {
    let mut source = traffic_monitor_rs::monitor::SystemCounters::new();
    let mut monitor = BaseMonitor::new(NetworkSelection::All);
    let first = monitor.observe(source.sample());
    assert_ne!(
        first.interfaces,
        [] as [traffic_monitor_rs::monitor::InterfaceCounters; 0]
    );
    std::thread::sleep(Duration::from_millis(120));
    let second = monitor.observe(source.sample());
    assert!(matches!(second.cpu_percent, Reading::Available(p) if (0.0..=100.0).contains(&p)));
    assert!(matches!(second.network, Reading::Available(_)));
}

#[test]
fn failed_and_non_forward_samples_never_look_like_zero_or_reuse_a_stale_baseline() {
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let _ = monitor.observe(sample(1, 100, 200, 10, 20, 30));
    let mut failure = sample(2, 200, 300, 20, 40, 60);
    failure.interfaces = Err("GetIfTable2: access denied (5)".into());
    failure.cpu = Err("GetSystemTimes: error (5)".into());
    let failed = monitor.observe(failure);
    assert!(failed.network_text().contains("不可用"));
    assert!(failed.cpu_text().contains("不可用"));
    let recovered = monitor.observe(sample(3, 300, 400, 30, 60, 90));
    assert_eq!(recovered.network, Reading::Sampling);
    assert_eq!(recovered.cpu_percent, Reading::Sampling);
    let same_time = monitor.observe(sample(3, 500, 600, 40, 80, 120));
    assert_eq!(same_time.network, Reading::Sampling);
    assert_eq!(same_time.cpu_percent, Reading::Sampling);
    let mut route_change = sample(4, 600, 700, 50, 100, 150);
    route_change.automatic_interface = Some(8);
    route_change.interfaces.as_mut().unwrap()[0].id = 8;
    assert_eq!(monitor.observe(route_change).network, Reading::Sampling);
    monitor.reset();
    assert_eq!(
        monitor
            .observe(sample(5, 800, 900, 60, 120, 180))
            .cpu_percent,
        Reading::Sampling
    );
}
