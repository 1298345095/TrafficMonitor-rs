use std::time::Duration;
use traffic_monitor_rs::{
    monitor::NetworkSelection,
    process_monitor::{
        CaptureState, Direction, NetworkEventBytes, NetworkInterface, NetworkTopology,
        ProcessIdentity, ProcessSnapshot, Protocol, TcpSampler, select_snapshot,
    },
    process_ranking::ProcessRanking,
};

fn topology() -> NetworkTopology {
    NetworkTopology {
        automatic_interface: Some(2),
        interfaces: vec![
            NetworkInterface {
                id: 2,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![
                    ("192.0.2.36".parse().unwrap(), 24),
                    ("2001:db8:1::36".parse().unwrap(), 64),
                    ("fe80::36".parse().unwrap(), 64),
                ],
            },
            NetworkInterface {
                id: 3,
                connected: true,
                loopback: false,
                tunnel: false,
                addresses: vec![
                    ("198.51.100.1".parse().unwrap(), 24),
                    ("fe80::37".parse().unwrap(), 64),
                ],
            },
        ],
    }
}

fn interval(sequence: u64, multicast: bool) -> ProcessSnapshot {
    let mut sampler = TcpSampler::new(77);
    let mut record =
        |pid, name: &str, protocol, source: &str, destination: &str, bytes, direction| {
            sampler.record_network(
                ProcessIdentity {
                    pid,
                    started_at_100ns: Some(u64::from(pid)),
                    name: name.into(),
                },
                NetworkEventBytes {
                    pid,
                    bytes,
                    direction,
                    protocol,
                    source: source.parse().unwrap(),
                    destination: destination.parse().unwrap(),
                },
            );
        };
    record(
        7,
        "transfer.exe",
        Protocol::Tcp,
        "192.0.2.36:50000",
        "203.0.113.1:443",
        4096,
        Direction::Upload,
    );
    if multicast {
        // Anonymised replay of the two rejected receives in captured interval 765.
        record(
            8,
            "discovery.exe",
            Protocol::Udp,
            "192.0.2.207:5353",
            "224.0.0.251:5353",
            77,
            Direction::Download,
        );
        record(
            8,
            "discovery.exe",
            Protocol::Udp,
            "[fe80::207]:5353",
            "[ff02::fb]:5353",
            77,
            Direction::Download,
        );
    }
    let mut snapshot = sampler.sample(Duration::from_secs(1), sequence * 1000);
    snapshot.sequence = sequence;
    snapshot
}

#[test]
fn recurring_multicast_does_not_erase_current_attributed_ranking() {
    let mut ranking = ProcessRanking::default();
    for sequence in 1..=4 {
        let multicast = sequence % 2 == 0;
        let snapshot = select_snapshot(
            interval(sequence, multicast),
            NetworkSelection::Automatic,
            &topology(),
        );
        ranking.observe(Some(&snapshot));
        let rows = ranking.top(Direction::Upload);
        let transfer = rows.iter().find(|row| row.identity.pid == 7).expect(
            "known current traffic must remain visible when unrelated multicast lacks an interface",
        );
        assert!((transfer.upload_bytes_per_second - 4096.0).abs() < f64::EPSILON);
        if multicast {
            assert_eq!(
                ranking.state(),
                CaptureState::Partial,
                "unresolved multicast must be explicitly partial"
            );
            assert_eq!(snapshot.unattributed_events, 2);
            assert_eq!(
                snapshot.flows.len(),
                1,
                "do not invent multicast interfaces"
            );
        }
    }
}

#[test]
fn capture_gaps_and_unresolved_unicast_still_remove_current_ranking() {
    #[derive(Debug)]
    enum Problem {
        LostEvents,
        LostBuffers,
        UnattributedCaptureEvents,
        InterruptedCapture,
        FailedCapture,
        UnresolvedUnicast,
        UnspecifiedSource,
        MulticastSend,
        NonUdpMulticast,
    }
    for problem in [
        Problem::LostEvents,
        Problem::LostBuffers,
        Problem::UnattributedCaptureEvents,
        Problem::InterruptedCapture,
        Problem::FailedCapture,
        Problem::UnresolvedUnicast,
        Problem::UnspecifiedSource,
        Problem::MulticastSend,
        Problem::NonUdpMulticast,
    ] {
        let mut input = interval(1, true);
        match problem {
            Problem::LostEvents => input.events_lost = 1,
            Problem::LostBuffers => input.buffers_lost = 1,
            Problem::UnattributedCaptureEvents => input.unattributed_events = 1,
            Problem::InterruptedCapture => input.state = CaptureState::Interrupted,
            Problem::FailedCapture => input.state = CaptureState::Failed,
            Problem::UnresolvedUnicast => {
                input.flows[1].destination = "203.0.113.2:5353".parse().unwrap();
            }
            Problem::UnspecifiedSource => input.flows[1].source = "0.0.0.0:5353".parse().unwrap(),
            Problem::MulticastSend => {
                input.flows[1].upload_bytes = 77;
                input.flows[1].download_bytes = 0;
            }
            Problem::NonUdpMulticast => input.flows[1].protocol = Protocol::Tcp,
        }
        let snapshot = select_snapshot(input, NetworkSelection::Automatic, &topology());
        assert!(!snapshot.state.has_ranking_rates(), "{problem:?}");
        let mut ranking = ProcessRanking::default();
        ranking.observe(Some(&snapshot));
        assert!(ranking.top(Direction::Upload).is_empty());
    }
}

#[test]
fn partial_ranking_requires_a_measured_nonzero_interval() {
    let mut snapshot = select_snapshot(interval(1, true), NetworkSelection::Automatic, &topology());
    snapshot.interval_ns = 0;
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&snapshot));
    assert_eq!(ranking.state(), CaptureState::Interrupted);
    assert!(ranking.top(Direction::Upload).is_empty());
}

#[test]
fn partial_interval_does_not_show_retained_process_as_a_measured_zero() {
    let mut ranking = ProcessRanking::default();
    let first = select_snapshot(interval(1, false), NetworkSelection::Automatic, &topology());
    ranking.observe(Some(&first));
    assert_eq!(ranking.top(Direction::Upload).len(), 1);
    let mut input = interval(2, true);
    input.flows.retain(|flow| flow.protocol == Protocol::Udp);
    let partial = select_snapshot(input, NetworkSelection::Automatic, &topology());
    ranking.observe(Some(&partial));
    assert_eq!(ranking.state(), CaptureState::Partial);
    assert!(ranking.top(Direction::Upload).is_empty());

    let mut empty_interval = interval(3, false);
    empty_interval.flows.clear();
    let complete = select_snapshot(empty_interval, NetworkSelection::Automatic, &topology());
    ranking.observe(Some(&complete));
    let rows = ranking.top(Direction::Upload);
    assert_eq!(ranking.state(), CaptureState::Available);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].upload_bytes_per_second.abs() < f64::EPSILON);
}
