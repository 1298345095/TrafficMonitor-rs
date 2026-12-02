use super::*;
use crate::process_monitor::fixture_provenance::FixtureConfig;
use crate::process_monitor::{
    CaptureMode, CaptureSource, Direction, NetworkEventBytes, NetworkInterface, ProcessIdentity,
    Protocol, TcpSampler,
    fixture_provenance::{
        Accounting, FixtureTarget, NumericProperty, SourceRecord, fixture_process_birth,
    },
};
use crate::service::PipeClient;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
fn poll_reply(server: &mut PipeServer, client: &mut PipeClient) -> FixtureReply {
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        server.poll().unwrap();
        if let Some(reply) = client.receive_fixture().unwrap() {
            return reply;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn status(server: &mut PipeServer, client: &mut PipeClient) {
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        server.poll().unwrap();
        if client.receive().unwrap().is_some() {
            return;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn boundary(server: &mut PipeServer, client: &mut PipeClient) -> FixtureBoundary {
    client.request_fixture_boundary().unwrap();
    let end = Instant::now() + Duration::from_secs(2);
    loop {
        server.poll().unwrap();
        if let Some(boundary) = client.receive_fixture_boundary().unwrap() {
            return boundary;
        }
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn snapshot(sequence: u64, identity: ProcessIdentity) -> ProcessSnapshot {
    let mut sampler = TcpSampler::new(70);
    sampler.record_network(
        identity,
        NetworkEventBytes {
            pid: std::process::id(),
            bytes: 4096,
            direction: Direction::Upload,
            protocol: Protocol::Tcp,
            source: "192.0.2.1:5000".parse().unwrap(),
            destination: "203.0.113.2:443".parse().unwrap(),
        },
    );
    let mut snapshot = sampler.sample(Duration::from_secs(1), 1000);
    snapshot.sequence = sequence;
    snapshot.consumer_thread_id = Some(93);
    snapshot.consumer_heartbeat_age_ms = Some(0);
    snapshot.capture_source = Some(CaptureSource {
        mode: CaptureMode::Owned,
        session_name: Some(String::new()),
        session_guid: Some(String::new()),
        owner: None,
        configured_network: true,
        network_schemas: Vec::new(),
        heartbeat_verified: true,
        unavailable: None,
        tcp: None,
    });
    snapshot
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one real private pipe holds the owner, source record and selection crossing in the same lifetime"
)]
fn owner_selection_crossing_is_starting_in_both_the_reply_and_fixture_bucket() {
    let pid = std::process::id();
    let birth = fixture_process_birth(pid).unwrap();
    let identity = ProcessIdentity {
        pid,
        started_at_100ns: Some(birth),
        name: String::new(),
    };
    let table = NetworkTopology {
        automatic_interface: Some(7),
        interfaces: vec![NetworkInterface {
            id: 7,
            connected: true,
            loopback: false,
            tunnel: true,
            addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
        }],
    };
    let name = format!(r"\\.\pipe\TrafficMonitor-fixture-fence-{pid}");
    let mut server = PipeServer::bind(&name).unwrap();
    server.publish_network_snapshot(snapshot(0, identity.clone()), Ok(table.clone()));
    let mut client = PipeClient::connect(&name, pid).unwrap();
    client.request_collection(true).unwrap();
    status(&mut server, &mut client);
    server.publish_network_snapshot(snapshot(1, identity.clone()), Ok(table.clone()));
    client
        .arm_fixture(FixtureConfig {
            run_token: "0123456789abcdef0123456789abcdef".into(),
            selection: NetworkSelection::Automatic,
            targets: vec![FixtureTarget {
                pid,
                birth_filetime: birth,
                protocol: Protocol::Tcp,
                local: "192.0.2.1:5000".parse().unwrap(),
                remote: "203.0.113.2:443".parse().unwrap(),
                mapping_receipt_sha256: None,
            }],
        })
        .unwrap();
    poll_reply(&mut server, &mut client).unwrap();
    let time = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            / 100
            + 116_444_736_000_000_000,
    )
    .unwrap();
    server.fixture.record(
        &identity,
        SourceRecord {
            consumer_thread_id: 93,
            session_id: 70,
            sequence: 2,
            provider: "9a280ac0-c8e0-11d1-84e2-00c04fb998a2".into(),
            opcode: 10,
            version: 2,
            native_filetime_100ns: time,
            payload_pid: pid,
            birth_filetime: birth,
            size: 4096,
            protocol: Protocol::Tcp,
            source: "192.0.2.1:5000".parse().unwrap(),
            destination: "203.0.113.2:443".parse().unwrap(),
            connid: NumericProperty {
                value: None,
                width_bytes: None,
                windows_error: Some(1168),
            },
            seqnum: NumericProperty {
                value: None,
                width_bytes: None,
                windows_error: Some(1168),
            },
            accounting: Accounting::SentToSampler,
        },
    );
    client.select_network(NetworkSelection::All).unwrap();
    status(&mut server, &mut client);
    server.publish_network_snapshot(snapshot(2, identity), Ok(table));
    client.request_snapshot().unwrap();
    let end = Instant::now() + Duration::from_secs(2);
    let ordinary = loop {
        server.poll().unwrap();
        if let Some(snapshot) = client.receive_snapshot().unwrap() {
            break snapshot;
        }
        assert!(Instant::now() < end);
    };
    assert_eq!(ordinary.state, CaptureState::Starting);
    assert_eq!(
        ordinary.flows,
        [] as [crate::process_monitor::FlowTraffic; 0]
    );
    client.stop_fixture().unwrap();
    let receipt = poll_reply(&mut server, &mut client).unwrap().unwrap();
    assert_eq!(receipt.buckets[0].state, CaptureState::Starting);
    assert!(receipt.buckets[0].flows.is_empty());
    assert_eq!(receipt.buckets[0].selected_interval_ns, 0);
    assert_eq!(
        receipt.stop_reason.as_deref(),
        Some("OwnerSelectionChanged")
    );
    assert!(!receipt.complete);
}
#[test]
fn arm_requires_the_selected_fresh_published_etw_boundary() {
    let pid = std::process::id();
    let birth = fixture_process_birth(pid).unwrap();
    let identity = ProcessIdentity {
        pid,
        started_at_100ns: Some(birth),
        name: String::new(),
    };
    let table = NetworkTopology {
        automatic_interface: Some(7),
        interfaces: vec![NetworkInterface {
            id: 7,
            connected: true,
            loopback: false,
            tunnel: true,
            addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
        }],
    };
    let name = format!(r"\\.\pipe\TrafficMonitor-fixture-ready-{pid}");
    let mut server = PipeServer::bind(&name).unwrap();
    server.publish_network_snapshot(snapshot(10, identity.clone()), Ok(table.clone()));
    let mut client = PipeClient::connect(&name, pid).unwrap();
    client.request_collection(true).unwrap();
    status(&mut server, &mut client);
    client.select_network(NetworkSelection::All).unwrap();
    status(&mut server, &mut client);
    let config = FixtureConfig {
        run_token: "0123456789abcdef0123456789abcdef".into(),
        selection: NetworkSelection::All,
        targets: vec![FixtureTarget {
            pid,
            birth_filetime: birth,
            protocol: Protocol::Tcp,
            local: "192.0.2.1:5000".parse().unwrap(),
            remote: "203.0.113.2:443".parse().unwrap(),
            mapping_receipt_sha256: None,
        }],
    };
    assert!(!boundary(&mut server, &mut client).ready());
    client.arm_fixture(config.clone()).unwrap();
    assert!(poll_reply(&mut server, &mut client).is_err());
    server.publish_network_snapshot(snapshot(11, identity.clone()), Ok(table.clone()));
    assert!(!boundary(&mut server, &mut client).ready());
    let mut non_etw = snapshot(12, identity.clone());
    non_etw.capture_source = None;
    server.publish_network_snapshot(non_etw, Ok(table.clone()));
    let unavailable = boundary(&mut server, &mut client);
    assert_eq!(unavailable.state, CaptureState::Available);
    assert!(
        !unavailable.ready(),
        "Available without a published ETW source is insufficient"
    );
    client.arm_fixture(config.clone()).unwrap();
    assert!(poll_reply(&mut server, &mut client).is_err());
    server.publish_network_snapshot(snapshot(13, identity), Ok(table));
    let fresh = boundary(&mut server, &mut client);
    assert!(fresh.ready());
    assert!(!fresh.fenced);
    client.arm_fixture(config).unwrap();
    assert!(poll_reply(&mut server, &mut client).is_ok());
}
