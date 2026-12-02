use std::{
    io,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    monitor::NetworkSelection,
    process_monitor::Protocol,
    process_monitor::fixture_provenance::{
        FixtureConfig, FixtureReply, FixtureTarget, fixture_process_birth,
    },
    service::{PipeClient, PipeServer},
};
fn response(server: &mut PipeServer, client: &mut PipeClient) -> FixtureReply {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        server.poll().unwrap();
        if let Some(reply) = client.receive_fixture().unwrap() {
            return reply;
        }
        assert!(
            Instant::now() < deadline,
            "private pipe fixture response timed out"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn lease(server: &mut PipeServer, client: &mut PipeClient, requested: bool) {
    client.request_collection(requested).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        server.poll().unwrap();
        if client.receive().unwrap().is_some() {
            return;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn explicit_private_pipe_window_is_one_shot_and_release_stops_capture() -> io::Result<()> {
    let pid = std::process::id();
    let name = format!(r"\\.\pipe\TrafficMonitor-fixture-source-{pid}");
    let mut server = PipeServer::bind(&name)?;
    let mut client = PipeClient::connect(&name, pid)?;
    lease(&mut server, &mut client, true);
    let mut ready = traffic_monitor_rs::process_monitor::ProcessSnapshot::idle();
    ready.session_id = 7;
    ready.sequence = 2;
    ready.interval_ns = 1_000_000_000;
    ready.state = traffic_monitor_rs::process_monitor::CaptureState::Available;
    ready.consumer_thread_id = Some(93);
    ready.consumer_heartbeat_age_ms = Some(0);
    ready.capture_source = Some(traffic_monitor_rs::process_monitor::CaptureSource {
        mode: traffic_monitor_rs::process_monitor::CaptureMode::Owned,
        session_name: Some(String::new()),
        session_guid: Some(String::new()),
        owner: None,
        configured_network: true,
        network_schemas: Vec::new(),
        heartbeat_verified: true,
        unavailable: None,
        tcp: None,
    });
    server.publish_network_snapshot(
        ready,
        Ok(traffic_monitor_rs::process_monitor::NetworkTopology {
            automatic_interface: Some(7),
            interfaces: vec![traffic_monitor_rs::process_monitor::NetworkInterface {
                id: 7,
                connected: true,
                loopback: false,
                tunnel: true,
                addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
            }],
        }),
    );
    let config = FixtureConfig {
        run_token: "0123456789abcdef0123456789abcdef".into(),
        selection: NetworkSelection::Automatic,
        targets: vec![FixtureTarget {
            pid,
            birth_filetime: fixture_process_birth(pid)?,
            protocol: Protocol::Tcp,
            local: "192.0.2.1:5000".parse().unwrap(),
            remote: "203.0.113.2:443".parse().unwrap(),
            mapping_receipt_sha256: None,
        }],
    };
    client.arm_fixture(config.clone())?;
    let initial = response(&mut server, &mut client).unwrap().unwrap();
    assert!(initial.stop_reason.is_none() && initial.records.is_empty());
    lease(&mut server, &mut client, false);
    client.read_fixture()?;
    assert_eq!(
        response(&mut server, &mut client)
            .unwrap()
            .unwrap()
            .stop_reason
            .as_deref(),
        Some("Released")
    );
    lease(&mut server, &mut client, true);
    client.arm_fixture(config)?;
    assert!(
        response(&mut server, &mut client).is_err(),
        "same connection cannot renew/rearm its finite window"
    );
    Ok(())
}
