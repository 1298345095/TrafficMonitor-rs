use std::sync::Arc;
use traffic_monitor_core::{
    process_monitor::{
        AttributionDiagnostics, AttributionFailure, CaptureState, ConnectionRow,
        ConnectionSnapshot, FlowTraffic, NetworkInterface, NetworkTopology, ProcessConnections,
        ProcessIdentity, ProcessSnapshot, ProcessTraffic, Protocol, RejectedFlow,
    },
    service::{PipeClient, PipeServer},
};

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one owned pipe lifetime and explicit worst-case bounded payload fixture"
)]
fn connection_payload_fits_with_maximum_traffic_and_stays_unavailable_after_release() {
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs-connections-budget-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    let identity = ProcessIdentity {
        pid: 40,
        started_at_100ns: Some(100),
        name: "😀".repeat(256).into(),
    };
    let row = ConnectionRow {
        protocol: Protocol::Tcp,
        local: "[fe80::1%123456789]:65535".parse().unwrap(),
        remote: Some("[fe80::2%123456789]:65535".parse().unwrap()),
        tcp_state: Some(5),
    };
    let mut snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: (0..512)
            .map(|_| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: u64::MAX,
                download_bytes: u64::MAX,
            })
            .collect(),
        flows: (0..256)
            .map(|_| FlowTraffic {
                identity: identity.clone(),
                protocol: Protocol::Tcp,
                source: row.local,
                destination: row.remote.unwrap(),
                interface_id: Some(u64::MAX),
                upload_bytes: u64::MAX,
                download_bytes: u64::MAX,
            })
            .collect(),
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            errors: vec![],
            truncated: false,
            processes: (0..512)
                .map(|index| ProcessConnections {
                    identity: ProcessIdentity {
                        pid: index + 1,
                        ..identity.clone()
                    },
                    path: Some("\\\"".repeat(512)),
                    path_error: None,
                    rows: vec![row.clone(); 4],
                    rows_complete: true,
                })
                .collect(),
        })),
        ..ProcessSnapshot::idle()
    };
    snapshot.attribution_diagnostics = Some(AttributionDiagnostics {
        rejected_flows: snapshot
            .flows
            .iter()
            .take(32)
            .cloned()
            .map(|flow| RejectedFlow {
                flow,
                reason: AttributionFailure::NoExactConnectedAddress,
                omitted_name_chars: 0,
            })
            .collect(),
        omitted_flows: u64::MAX,
        topology: NetworkTopology {
            automatic_interface: Some(u64::MAX),
            interfaces: (0..32)
                .map(|index| NetworkInterface {
                    id: index,
                    connected: true,
                    loopback: false,
                    tunnel: false,
                    addresses: vec![
                        (
                            "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff".parse().unwrap(),
                            128
                        );
                        32
                    ],
                })
                .collect(),
        },
        omitted_interfaces: usize::MAX,
        omitted_addresses: usize::MAX,
    });
    server.publish_snapshot(snapshot);
    client
        .request_snapshot_with_attribution_diagnostics()
        .unwrap();
    server.poll().unwrap();
    let delivered = client
        .receive_snapshot()
        .unwrap()
        .expect("bounded snapshot must be delivered without disconnecting");
    let bytes = serde_json::to_vec(&delivered).unwrap().len();
    assert!(bytes <= 1024 * 1024);
    assert_eq!(delivered.processes.len(), 512);
    assert_eq!(delivered.flows.len(), 256);
    assert_eq!(
        delivered
            .attribution_diagnostics
            .as_ref()
            .unwrap()
            .rejected_flows
            .len(),
        32
    );
    assert_eq!(
        delivered
            .attribution_diagnostics
            .as_ref()
            .unwrap()
            .topology
            .interfaces
            .len(),
        32
    );
    assert!(delivered.connections.as_ref().unwrap().truncated);
    client.request_intervals().unwrap();
    server.poll().unwrap();
    let batch = client.receive_intervals().unwrap().unwrap();
    assert_eq!(batch.lost_intervals, 0);
    assert_eq!(batch.snapshots.len(), 1);
    assert!(serde_json::to_vec(&batch).unwrap().len() <= 1024 * 1024);
    assert_eq!(batch.snapshots[0].processes.len(), 512);
    assert_eq!(batch.snapshots[0].flows.len(), 256);
    assert!(batch.snapshots[0].connections.as_ref().unwrap().truncated);
    client.request_collection(false).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    assert!(
        client
            .receive_snapshot()
            .unwrap()
            .unwrap()
            .connections
            .is_none()
    );
    client.request_intervals().unwrap();
    server.poll().unwrap();
    assert_eq!(
        client.receive_intervals().unwrap().unwrap().snapshots,
        [] as [traffic_monitor_core::process_monitor::ProcessSnapshot; 0]
    );
    println!(
        "maximum traffic plus degraded connection payload delivered in {bytes} bytes; release cleared payload"
    );
}
