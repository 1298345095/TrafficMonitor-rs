#![allow(
    unsafe_code,
    reason = "owned native ETW fixtures passed synchronously to TDH"
)]
use traffic_monitor_rs::process_monitor::{Direction, Protocol, decode_network_event};
use windows::{
    Win32::System::Diagnostics::Etw::{
        EVENT_HEADER_FLAG_64_BIT_HEADER, EVENT_HEADER_FLAG_CLASSIC_HEADER, EVENT_RECORD,
    },
    core::GUID,
};

#[test]
fn four_native_protocol_families_preserve_payload_owner_direction_and_endpoints() {
    for (provider, protocol) in [
        (0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2, Protocol::Tcp),
        (0xbf3a50c5_a9c9_4988_a005_2df0b7c80f80, Protocol::Udp),
    ] {
        for (opcode, direction, ipv6) in [
            (10, Direction::Upload, false),
            (11, Direction::Download, false),
            (26, Direction::Upload, true),
            (27, Direction::Download, true),
        ] {
            let mut payload = [0_u8; 72];
            payload[..4].copy_from_slice(&42_u32.to_le_bytes());
            payload[4..8].copy_from_slice(&12288_u32.to_le_bytes());
            let (length, port) = if ipv6 {
                payload[8..24].copy_from_slice(
                    &"2001:db8::2"
                        .parse::<std::net::Ipv6Addr>()
                        .unwrap()
                        .octets(),
                );
                payload[24..40].copy_from_slice(
                    &"2001:db8::1"
                        .parse::<std::net::Ipv6Addr>()
                        .unwrap()
                        .octets(),
                );
                (72, 40)
            } else {
                payload[8..12].copy_from_slice(&[192, 0, 2, 2]);
                payload[12..16].copy_from_slice(&[192, 0, 2, 1]);
                (40, 16)
            };
            payload[port..port + 2].copy_from_slice(&443_u16.to_be_bytes());
            payload[port + 2..port + 4].copy_from_slice(&50123_u16.to_be_bytes());
            let mut event = EVENT_RECORD::default();
            event.EventHeader.ProviderId = GUID::from_u128(provider);
            event.EventHeader.ProcessId = 999;
            event.EventHeader.Flags =
                u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER)
                    .unwrap();
            event.EventHeader.EventDescriptor.Version = 2;
            event.EventHeader.EventDescriptor.Opcode = opcode;
            event.UserDataLength = length;
            event.UserData = payload.as_mut_ptr().cast();
            // SAFETY: all pointers refer to live initialized owned fixtures.
            let decoded = unsafe { decode_network_event(&event) }.unwrap().unwrap();
            assert_eq!(
                (
                    decoded.pid,
                    decoded.bytes,
                    decoded.protocol,
                    decoded.direction
                ),
                (42, 12288, protocol, direction)
            );
            assert_eq!(decoded.source.port(), 50123);
            assert_eq!(decoded.destination.port(), 443);
            assert_eq!(
                decoded.source.ip().to_string(),
                if ipv6 { "2001:db8::1" } else { "192.0.2.1" }
            );
            assert_eq!(
                decoded.destination.ip().to_string(),
                if ipv6 { "2001:db8::2" } else { "192.0.2.2" }
            );
            let mut sampler = traffic_monitor_rs::process_monitor::TcpSampler::new(15);
            sampler.record_network(
                traffic_monitor_rs::process_monitor::ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(123),
                    name: "fixture.exe".into(),
                },
                decoded,
            );
            let snapshot = sampler.sample(std::time::Duration::from_secs(2), 2000);
            assert_eq!(snapshot.processes[0].identity.pid, 42);
            assert_eq!(snapshot.flows[0].protocol, protocol);
            assert_eq!(
                (
                    snapshot.processes[0].upload_bytes,
                    snapshot.processes[0].download_bytes
                ),
                if direction == Direction::Upload {
                    (12288, 0)
                } else {
                    (0, 12288)
                }
            );
            for excluded in [12, 13, 14, 18, 28, 29, 30, 34] {
                event.EventHeader.EventDescriptor.Opcode = excluded;
                // SAFETY: same live record; only the event kind changes.
                assert!(unsafe { decode_network_event(&event) }.unwrap().is_none());
            }
        }
    }
}

fn topology() -> traffic_monitor_rs::process_monitor::NetworkTopology {
    use traffic_monitor_rs::process_monitor::{NetworkInterface, NetworkTopology};
    NetworkTopology {
        automatic_interface: Some(20),
        interfaces: vec![
            NetworkInterface {
                id: 10,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
            },
            NetworkInterface {
                id: 20,
                connected: true,
                loopback: false,
                tunnel: true,
                addresses: vec![("198.18.0.1".parse().unwrap(), 16)],
            },
            NetworkInterface {
                id: 30,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![("2001:db8::1".parse().unwrap(), 64)],
            },
        ],
    }
}
fn snapshot() -> traffic_monitor_rs::process_monitor::ProcessSnapshot {
    use traffic_monitor_rs::process_monitor::{NetworkEventBytes, ProcessIdentity, TcpSampler};
    let mut sampler = TcpSampler::new(20);
    for (source, destination, bytes, protocol) in [
        ("192.0.2.1:50", "203.0.113.1:80", 1000, Protocol::Tcp),
        ("198.18.0.1:50", "198.18.0.2:80", 1000, Protocol::Tcp),
        ("[2001:db8::1]:50", "[2001:db8:1::2]:80", 700, Protocol::Udp),
    ] {
        sampler.record_network(
            ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(123),
                name: "fixture.exe".into(),
            },
            NetworkEventBytes {
                pid: 42,
                bytes,
                direction: Direction::Upload,
                protocol,
                source: source.parse().unwrap(),
                destination: destination.parse().unwrap(),
            },
        );
    }
    sampler.sample(std::time::Duration::from_secs(2), 2000)
}
fn loopback_mdns_topology() -> traffic_monitor_rs::process_monitor::NetworkTopology {
    use traffic_monitor_rs::process_monitor::{NetworkInterface, NetworkTopology};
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

fn loopback_mdns_interval(
    sequence: u64,
    mdns: bool,
) -> traffic_monitor_rs::process_monitor::ProcessSnapshot {
    use traffic_monitor_rs::process_monitor::{NetworkEventBytes, ProcessIdentity, TcpSampler};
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

#[test]
fn loopback_scope_is_not_interrupted_by_an_unattributed_lan_mdns_receive() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    let mut input = loopback_mdns_interval(1, true);
    input.flows.retain(|flow| flow.protocol == Protocol::Udp);
    input.processes.retain(|row| row.identity.pid == 8);
    let mut table = loopback_mdns_topology();
    table.interfaces.retain(|interface| interface.loopback);
    table.automatic_interface = None;
    let output = select_snapshot(input, NetworkSelection::Interface(1), &table);
    assert_eq!(output.state, CaptureState::Available);
    assert_eq!(output.unattributed_events, 0);
    assert!(output.processes.is_empty());
    assert!(output.flows.is_empty());
}

#[test]
fn loopback_top5_stays_live_when_lan_mdns_receives_recur() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
        process_ranking::ProcessRanking,
    };
    for mdns_recurs in [false, true] {
        let mut ranking = ProcessRanking::default();
        for sequence in 1..=4 {
            let input = loopback_mdns_interval(sequence, mdns_recurs && sequence % 2 == 0);
            let output = select_snapshot(
                input,
                NetworkSelection::Interface(1),
                &loopback_mdns_topology(),
            );
            ranking.observe(Some(&output));
            assert_eq!(
                ranking.state(),
                CaptureState::Available,
                "interval {sequence}, mDNS={mdns_recurs}"
            );
            let rows = ranking.top(Direction::Upload);
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].identity.pid, 7);
            assert!((rows[0].upload_bytes_per_second - 4096.0).abs() < f64::EPSILON);
            assert_eq!(output.unattributed_events, 0);
            assert_eq!(output.flows.len(), 1);
        }
    }
}

#[test]
fn non_loopback_selections_keep_unattributed_multicast_unavailable() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    for selection in [
        NetworkSelection::Automatic,
        NetworkSelection::Interface(2),
        NetworkSelection::All,
    ] {
        let output = select_snapshot(
            loopback_mdns_interval(1, true),
            selection,
            &loopback_mdns_topology(),
        );
        assert_eq!(output.state, CaptureState::Interrupted);
        assert_eq!(output.unattributed_events, 1);
        assert!(output.error.is_some());
        assert!(output.flows.is_empty());
    }
}

#[test]
fn loopback_scope_keeps_unresolved_local_endpoints_and_prior_gaps_unavailable() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    for source in [None, Some("0.0.0.0:5353"), Some("[::ffff:127.0.0.1]:5353")] {
        let mut input = loopback_mdns_interval(1, source.is_some());
        if let Some(source) = source {
            let flow = input
                .flows
                .iter_mut()
                .find(|flow| flow.protocol == Protocol::Udp)
                .unwrap();
            flow.source = source.parse().unwrap();
            if source.starts_with('[') {
                flow.destination = "[::ffff:127.0.0.1]:5354".parse().unwrap();
            }
        } else {
            input.unattributed_events = 1;
        }
        let output = select_snapshot(
            input,
            NetworkSelection::Interface(1),
            &loopback_mdns_topology(),
        );
        assert_eq!(output.state, CaptureState::Interrupted);
        assert_eq!(output.unattributed_events, 1);
        assert_eq!(output.flows.len(), 1);
    }
}

#[test]
fn auto_specific_and_all_preserve_distinct_same_process_tun_and_physical_transports() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    let table = topology();
    let auto = select_snapshot(snapshot(), NetworkSelection::Automatic, &table);
    assert_eq!(auto.effective_interfaces, vec![20]);
    assert_eq!(auto.processes[0].upload_bytes, 1000);
    let physical = select_snapshot(snapshot(), NetworkSelection::Interface(10), &table);
    assert_eq!(physical.processes[0].upload_bytes, 1000);
    assert_eq!(physical.flows.len(), 1);
    let all = select_snapshot(snapshot(), NetworkSelection::All, &table);
    assert_eq!(all.processes[0].upload_bytes, 2700);
    assert_eq!(all.flows.len(), 3);
    assert_eq!(all.state, CaptureState::Available);
    let mut only_tun = table;
    only_tun.interfaces.retain(|i| i.id == 20);
    let only = select_snapshot(snapshot(), NetworkSelection::All, &only_tun);
    assert_eq!(only.processes[0].upload_bytes, 1000);
    assert_eq!(only.state, CaptureState::Interrupted); // other known fixture legs cannot be attributed now.
}

#[test]
fn unique_tun_traffic_survives_an_unrelated_physical_path_and_proxy_pid() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    let mut input = snapshot();
    input.flows.retain(|flow| flow.protocol == Protocol::Tcp);
    input
        .flows
        .iter_mut()
        .find(|flow| flow.source.ip().to_string() == "192.0.2.1")
        .unwrap()
        .identity
        .pid = 77;
    let output = select_snapshot(input, NetworkSelection::All, &topology());
    assert_eq!(output.state, CaptureState::Available);
    assert_eq!(output.processes.len(), 2);
    assert_eq!(
        output
            .processes
            .iter()
            .find(|p| p.identity.pid == 42)
            .unwrap()
            .upload_bytes,
        1000
    );
    assert_eq!(
        output
            .processes
            .iter()
            .find(|p| p.identity.pid == 77)
            .unwrap()
            .upload_bytes,
        1000
    );
}

#[test]
fn a_physical_local_address_does_not_prove_interface_when_remote_uses_tun_fake_ip_prefix() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{CaptureState, select_snapshot},
    };
    let mut input = snapshot();
    input
        .flows
        .retain(|flow| flow.source.ip().to_string() == "192.0.2.1");
    input.flows[0].destination = "198.18.20.30:443".parse().unwrap();
    let output = select_snapshot(input, NetworkSelection::Interface(10), &topology());
    assert_eq!(output.state, CaptureState::Interrupted);
    assert_eq!(output.unattributed_events, 1);
    assert!(output.processes.is_empty());
}

#[test]
fn diagnostic_snapshot_retains_rejected_flow_and_same_interval_inputs_without_relaxing_verdict() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-attribution-diagnostic-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client
        .select_network(NetworkSelection::Interface(10))
        .unwrap();
    pipe_status(&mut server, &mut client);
    client.request_collection(true).unwrap();
    pipe_status(&mut server, &mut client);
    let mut input = snapshot();
    input.sequence = 5;
    input.flows[1].source = "198.51.100.70:12345".parse().unwrap();
    input.flows[1].destination = "203.0.113.80:53".parse().unwrap();
    server.publish_network_snapshot(input, Ok(topology()));
    let ordinary = pipe_snapshot(&mut server, &mut client);
    assert_eq!(ordinary.state, CaptureState::Interrupted);
    assert_eq!(ordinary.unattributed_events, 1);
    assert_eq!(ordinary.processes[0].upload_bytes, 1000);
    assert!(
        serde_json::to_value(&ordinary)
            .unwrap()
            .get("attribution_diagnostics")
            .is_none()
    );
    client
        .request_snapshot_with_attribution_diagnostics()
        .unwrap();
    server.poll().unwrap();
    let diagnostic = client.receive_snapshot().unwrap().unwrap();
    assert_eq!(diagnostic.state, ordinary.state);
    assert_eq!(
        (
            diagnostic.session_id,
            diagnostic.sequence,
            diagnostic.sampled_at_unix_ms,
            diagnostic.interval_ns
        ),
        (20, 5, 2000, 2_000_000_000)
    );
    assert_eq!(diagnostic.selection, NetworkSelection::Interface(10));
    assert_eq!(diagnostic.effective_interfaces, vec![10]);
    assert_eq!(diagnostic.flows, ordinary.flows);
    assert_eq!(diagnostic.processes, ordinary.processes);
    assert_eq!(diagnostic.error, ordinary.error);
    let value = serde_json::to_value(diagnostic).unwrap();
    let evidence = &value["attribution_diagnostics"];
    assert_eq!(evidence["omitted_flows"], 0);
    assert_eq!(evidence["rejected_flows"].as_array().unwrap().len(), 1);
    let rejected = &evidence["rejected_flows"][0];
    assert_eq!(rejected["reason"], "NoExactConnectedAddress");
    assert_eq!(rejected["flow"]["identity"]["pid"], 42);
    assert_eq!(rejected["flow"]["identity"]["started_at_100ns"], 123);
    assert_eq!(rejected["flow"]["protocol"], "Tcp");
    assert_eq!(rejected["flow"]["source"], "198.51.100.70:12345");
    assert_eq!(rejected["flow"]["destination"], "203.0.113.80:53");
    assert_eq!(rejected["flow"]["upload_bytes"], 1000);
    assert_eq!(rejected["flow"]["download_bytes"], 0);
    assert_eq!(evidence["topology"]["automatic_interface"], 20);
    assert_eq!(
        evidence["topology"]["interfaces"][0]["addresses"][0],
        serde_json::json!(["192.0.2.1", 24])
    );
    assert_eq!(
        pipe_snapshot(&mut server, &mut client),
        ordinary,
        "diagnostics must be one response only"
    );
}

fn pipe_diagnostic_snapshot(
    server: &mut traffic_monitor_rs::service::PipeServer,
    client: &mut traffic_monitor_rs::service::PipeClient,
) -> traffic_monitor_rs::process_monitor::ProcessSnapshot {
    client
        .request_snapshot_with_attribution_diagnostics()
        .unwrap();
    server.poll().unwrap();
    client.receive_snapshot().unwrap().unwrap()
}

#[test]
fn diagnostic_reasons_distinguish_exact_address_collision_from_tun_prefix_conflict() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    for (case, reason) in [
        ("multiple", "MultipleExactInterfaces"),
        ("tun", "TunnelPrefixConflict"),
    ] {
        let name = format!(
            r"\\.\pipe\TrafficMonitor-attribution-{case}-{}",
            std::process::id()
        );
        let mut server = PipeServer::bind(&name).unwrap();
        let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
        client
            .select_network(NetworkSelection::Interface(10))
            .unwrap();
        pipe_status(&mut server, &mut client);
        client.request_collection(true).unwrap();
        pipe_status(&mut server, &mut client);
        let mut input = snapshot();
        input.sequence = 5;
        input.flows.truncate(1);
        let mut table = topology();
        if case == "multiple" {
            let mut duplicate = table.interfaces[0].clone();
            duplicate.id = 40;
            table.interfaces.push(duplicate);
        } else {
            input.flows[0].destination = "198.18.20.30:443".parse().unwrap();
        }
        server.publish_network_snapshot(input, Ok(table));
        let ordinary = pipe_snapshot(&mut server, &mut client);
        client
            .request_snapshot_with_attribution_diagnostics()
            .unwrap();
        server.poll().unwrap();
        let diagnostic = client.receive_snapshot().unwrap().unwrap();
        assert_eq!(diagnostic.state, CaptureState::Interrupted);
        assert_eq!(diagnostic.error, ordinary.error);
        assert_eq!(diagnostic.unattributed_events, 1);
        assert!(diagnostic.processes.is_empty());
        assert!(diagnostic.flows.is_empty());
        let value = serde_json::to_value(diagnostic).unwrap();
        assert_eq!(
            value["attribution_diagnostics"]["rejected_flows"][0]["reason"],
            reason
        );
    }
}

#[test]
fn attribution_diagnostics_bound_sensitive_rows_and_report_all_omissions() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::{
            CaptureState, NetworkEventBytes, NetworkInterface, NetworkTopology, ProcessIdentity,
            TcpSampler,
        },
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-attribution-bounds-{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client
        .select_network(NetworkSelection::Interface(10))
        .unwrap();
    pipe_status(&mut server, &mut client);
    client.request_collection(true).unwrap();
    pipe_status(&mut server, &mut client);
    let mut sampler = TcpSampler::new(20);
    for port in 1000..1065 {
        sampler.record_network(
            ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(123),
                name: "界".repeat(300),
            },
            NetworkEventBytes {
                pid: 42,
                bytes: 1024,
                direction: Direction::Download,
                protocol: Protocol::Udp,
                source: format!("[2001:db8:ffff::1]:{port}").parse().unwrap(),
                destination: "[2001:db8:ffff::2]:53".parse().unwrap(),
            },
        );
    }
    let mut input = sampler.sample(std::time::Duration::from_secs(2), 2000);
    input.sequence = 5;
    let table = NetworkTopology {
        automatic_interface: Some(10),
        interfaces: (10..50)
            .map(|id| NetworkInterface {
                id,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: (1..=40)
                    .map(|last| (format!("192.0.2.{last}").parse().unwrap(), 24))
                    .collect(),
            })
            .collect(),
    };
    server.publish_network_snapshot(input, Ok(table));
    let diagnostic = pipe_diagnostic_snapshot(&mut server, &mut client);
    assert_eq!(diagnostic.state, CaptureState::Interrupted);
    assert_eq!(diagnostic.unattributed_events, 65);
    let bytes = serde_json::to_vec(&diagnostic).unwrap();
    assert!(
        bytes.len() < 1024 * 1024,
        "the existing message cap must remain intact"
    );
    let value = serde_json::to_value(diagnostic).unwrap();
    let evidence = &value["attribution_diagnostics"];
    assert_eq!(evidence["rejected_flows"].as_array().unwrap().len(), 32);
    assert_eq!(evidence["omitted_flows"], 33);
    assert_eq!(
        evidence["topology"]["interfaces"].as_array().unwrap().len(),
        32
    );
    assert!(
        evidence["topology"]["interfaces"]
            .as_array()
            .unwrap()
            .iter()
            .all(|interface| interface["addresses"].as_array().unwrap().len() == 32)
    );
    assert_eq!(evidence["omitted_interfaces"], 8);
    assert_eq!(evidence["omitted_addresses"], 576);
    assert_eq!(
        evidence["rejected_flows"][0]["flow"]["identity"]["name"]
            .as_str()
            .unwrap()
            .chars()
            .count(),
        256
    );
    assert_eq!(evidence["rejected_flows"][0]["omitted_name_chars"], 44);
    assert_eq!(
        evidence["rejected_flows"][0]["flow"]["download_bytes"],
        1024
    );
    assert_eq!(evidence["rejected_flows"][0]["flow"]["protocol"], "Udp");
    assert!(
        serde_json::to_value(pipe_snapshot(&mut server, &mut client))
            .unwrap()
            .get("attribution_diagnostics")
            .is_none()
    );
}

#[test]
fn native_network_topology_changes_discard_crossing_interval_and_then_recover() {
    use traffic_monitor_rs::{
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10Topology.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    server.publish_network_snapshot(snapshot(), Ok(topology()));
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    let first = client.receive_snapshot().unwrap().unwrap();
    assert_eq!(first.effective_interfaces, vec![20]);
    assert_eq!(first.processes[0].upload_bytes, 1000);
    let mut table = topology();
    table.automatic_interface = Some(10);
    let mut changed = snapshot();
    changed.sequence = 2;
    server.publish_network_snapshot(changed, Ok(table.clone()));
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    let crossing = client.receive_snapshot().unwrap().unwrap();
    assert_eq!(crossing.state, CaptureState::Interrupted);
    assert!(crossing.processes.is_empty());
    assert!(crossing.flows.is_empty());
    let mut fresh = snapshot();
    fresh.sequence = 3;
    server.publish_network_snapshot(fresh, Ok(table));
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    let fresh = client.receive_snapshot().unwrap().unwrap();
    assert_eq!(fresh.state, CaptureState::Available);
    assert_eq!(fresh.sequence, 3);
    assert_eq!(fresh.effective_interfaces, vec![10]);
    assert_eq!(fresh.processes[0].upload_bytes, 1000);
}

#[test]
fn a_lease_never_replays_a_snapshot_published_before_its_request() {
    use traffic_monitor_rs::service::{PipeClient, PipeServer};
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10Replay.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    server.publish_snapshot(snapshot());
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    let snapshot = client.receive_snapshot().unwrap().unwrap();
    assert_eq!(
        snapshot.state,
        traffic_monitor_rs::process_monitor::CaptureState::Starting
    );
    assert!(snapshot.processes.is_empty());
}

#[test]
fn network_changes_discard_the_previous_published_interval_for_each_lease() {
    use std::{
        thread,
        time::{Duration, Instant},
    };
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        server.poll().unwrap();
        if client.receive().unwrap().is_some() {
            break;
        }
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(2));
    }
    client
        .select_network(NetworkSelection::Interface(123))
        .unwrap();
    loop {
        server.poll().unwrap();
        if client.receive().unwrap().is_some() {
            break;
        }
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(2));
    }
    client.request_snapshot().unwrap();
    loop {
        server.poll().unwrap();
        if let Some(snapshot) = client.receive_snapshot().unwrap() {
            assert_eq!(snapshot.selection, NetworkSelection::Interface(123));
            assert_eq!(
                snapshot.state,
                traffic_monitor_rs::process_monitor::CaptureState::Starting
            );
            assert!(snapshot.processes.is_empty());
            break;
        }
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(2));
    }
}

fn pipe_status(
    server: &mut traffic_monitor_rs::service::PipeServer,
    client: &mut traffic_monitor_rs::service::PipeClient,
) -> traffic_monitor_rs::service::CollectionStatus {
    server.poll().unwrap();
    client.receive().unwrap().unwrap()
}

fn pipe_snapshot(
    server: &mut traffic_monitor_rs::service::PipeServer,
    client: &mut traffic_monitor_rs::service::PipeClient,
) -> traffic_monitor_rs::process_monitor::ProcessSnapshot {
    client.request_snapshot().unwrap();
    server.poll().unwrap();
    client.receive_snapshot().unwrap().unwrap()
}

fn publish_interval(server: &mut traffic_monitor_rs::service::PipeServer, sequence: u64) {
    let mut value = snapshot();
    value.sequence = sequence;
    server.publish_network_snapshot(value, Ok(topology()));
}

#[test]
fn selecting_before_request_preserves_the_crossing_fence_while_another_lease_is_active() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10SelectRequest.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut keeper = PipeClient::connect(&name, std::process::id()).unwrap();
    keeper.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut keeper).requests, 1);
    publish_interval(&mut server, 10);

    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client
        .select_network(NetworkSelection::Interface(10))
        .unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    client.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 2);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Starting
    );

    publish_interval(&mut server, 11);
    let crossing = pipe_snapshot(&mut server, &mut client);
    assert_eq!(crossing.state, CaptureState::Starting);
    assert!(crossing.processes.is_empty());
    assert!(crossing.flows.is_empty());
    assert_eq!(crossing.interval_ns, 0);
    publish_interval(&mut server, 12);
    let fresh = pipe_snapshot(&mut server, &mut client);
    assert_eq!(fresh.state, CaptureState::Available);
    assert_eq!(fresh.selection, NetworkSelection::Interface(10));
    assert_eq!(fresh.effective_interfaces, vec![10]);
    assert_eq!(fresh.processes[0].upload_bytes, 1000);
    assert_eq!(server.status().requests, 2);
}

#[test]
fn selecting_the_initial_choice_before_request_accepts_the_next_interval() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10InitialChoice.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    publish_interval(&mut server, 10);
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.select_network(NetworkSelection::Automatic).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 0);
    client.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Starting
    );
    publish_interval(&mut server, 11);
    let fresh = pipe_snapshot(&mut server, &mut client);
    assert_eq!(fresh.state, CaptureState::Available);
    assert_eq!(fresh.effective_interfaces, vec![20]);
    client.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    assert_eq!(pipe_snapshot(&mut server, &mut client), fresh);
}

#[test]
fn selecting_on_an_active_lease_keeps_its_fence_across_a_repeated_request() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10ActiveChoice.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    pipe_status(&mut server, &mut client);
    publish_interval(&mut server, 10);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Available
    );
    client
        .select_network(NetworkSelection::Interface(10))
        .unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    client.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    publish_interval(&mut server, 11);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Starting
    );
    publish_interval(&mut server, 12);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Available
    );
}

#[test]
fn a_previous_sessions_selection_fence_does_not_replace_the_new_sessions_lease_fence() {
    use traffic_monitor_rs::{
        monitor::NetworkSelection,
        process_monitor::CaptureState,
        service::{PipeClient, PipeServer},
    };
    let name = format!(
        r"\\.\pipe\TrafficMonitor-rs.Network10NewSessionFence.{}",
        std::process::id()
    );
    let mut server = PipeServer::bind(&name).unwrap();
    publish_interval(&mut server, 10);
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client
        .select_network(NetworkSelection::Interface(10))
        .unwrap();
    pipe_status(&mut server, &mut client);
    let mut new_session = snapshot();
    new_session.session_id = 21;
    new_session.sequence = 1;
    server.publish_network_snapshot(new_session.clone(), Ok(topology()));
    client.request_collection(true).unwrap();
    assert_eq!(pipe_status(&mut server, &mut client).requests, 1);
    assert_eq!(
        pipe_snapshot(&mut server, &mut client).state,
        CaptureState::Starting
    );
    new_session.sequence = 2;
    server.publish_network_snapshot(new_session, Ok(topology()));
    let fresh = pipe_snapshot(&mut server, &mut client);
    assert_eq!(fresh.session_id, 21);
    assert_eq!(fresh.sequence, 2);
    assert_eq!(fresh.state, CaptureState::Available);
    assert_eq!(fresh.effective_interfaces, vec![10]);
}
