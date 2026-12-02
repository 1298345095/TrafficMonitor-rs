use traffic_monitor_core::process_monitor::{Direction, Protocol};
pub fn loopback_mdns_topology() -> traffic_monitor_core::process_monitor::NetworkTopology {
    use traffic_monitor_core::process_monitor::{NetworkInterface, NetworkTopology};
    NetworkTopology {
        automatic_interface: Some(2),
        interfaces: vec![
            NetworkInterface {
                id: 1,
                connected: true,
                loopback: true,
                tunnel: false,
                addresses: vec![
                    ("127.0.0.1".parse().unwrap(), 8),
                    ("::1".parse().unwrap(), 128),
                ],
            },
            NetworkInterface {
                id: 2,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![("192.0.2.36".parse().unwrap(), 24)],
            },
        ],
    }
}
pub fn loopback_mdns_interval(
    sequence: u64,
    mdns: bool,
) -> traffic_monitor_core::process_monitor::ProcessSnapshot {
    use traffic_monitor_core::process_monitor::{NetworkEventBytes, ProcessIdentity, TcpSampler};
    let mut sampler = TcpSampler::new(77);
    sampler.record_network(
        ProcessIdentity {
            pid: 7,
            started_at_100ns: Some(70),
            name: "loopback.exe".into(),
        },
        NetworkEventBytes {
            pid: 7,
            bytes: 4096,
            direction: Direction::Upload,
            protocol: Protocol::Tcp,
            source: "127.0.0.1:50000".parse().unwrap(),
            destination: "127.0.0.1:50001".parse().unwrap(),
        },
    );
    if mdns {
        // Anonymised captured LAN receive: neither endpoint is a local interface address.
        sampler.record_network(
            ProcessIdentity {
                pid: 8,
                started_at_100ns: Some(80),
                name: "mdns.exe".into(),
            },
            NetworkEventBytes {
                pid: 8,
                bytes: 136,
                direction: Direction::Download,
                protocol: Protocol::Udp,
                source: "192.0.2.1:5353".parse().unwrap(),
                destination: "224.0.0.251:5353".parse().unwrap(),
            },
        );
    }
    let mut snapshot = sampler.sample(std::time::Duration::from_secs(1), sequence * 1000);
    snapshot.sequence = sequence;
    snapshot
}
