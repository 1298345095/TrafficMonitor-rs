use super::*;
use crate::process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic};
use crate::service::PipeClient;
use std::time::Duration;

#[test]
fn four_periods_reach_publisher_deadline_and_multiple_leases_report_fastest() {
    let name = format!(r"\\.\pipe\tm-refresh-periods-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    for period in [100, 250, 500, 1000] {
        client.set_refresh_ms(period).unwrap();
        server.poll().unwrap();
        assert_eq!(client.receive().unwrap().unwrap().refresh_ms, period);
        assert!(!server.publication_due(Duration::from_millis(u64::from(period - 1))));
        assert!(server.publication_due(Duration::from_millis(u64::from(period))));
        assert!(server.publication_due(Duration::from_millis(u64::from(period + 40))));
        let mut sampler = TcpSampler::new(u64::from(period));
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 1,
                started_at_100ns: Some(1),
                name: "period.exe".into(),
            },
            direction: Direction::Download,
            bytes: (period + 25) * 2,
        });
        server
            .publish_snapshot(sampler.sample(Duration::from_millis(u64::from(period + 25)), 1000));
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(u64::from((period + 25) * 2)), 2000),
        );
        let mut failed = ProcessSnapshot::idle();
        failed.session_id = u64::from(period);
        failed.sequence = 3;
        failed.state = CaptureState::Failed;
        failed.error = Some(CaptureError {
            operation: "controlled failure".into(),
            windows_error: Some(5),
            message: "unavailable".into(),
        });
        server.publish_snapshot(failed);
        client.request_intervals().unwrap();
        server.poll().unwrap();
        let batch = client.receive_intervals().unwrap().unwrap();
        assert_eq!(batch.snapshots.len(), 3);
        let measured = &batch.snapshots[0];
        assert_eq!(measured.interval_ns, u64::from(period + 25) * 1_000_000);
        assert!(
            (measured.processes[0]
                .download_bytes_per_second(measured.interval_ns)
                .unwrap()
                - 2000.0)
                .abs()
                < 0.000_001
        );
        assert_eq!(batch.snapshots[1].state, CaptureState::Available);
        assert!(
            batch.snapshots[1].processes.is_empty(),
            "complete empty interval is valid zero"
        );
        assert_eq!(batch.snapshots[2].state, CaptureState::Failed);
        assert_eq!(
            batch.snapshots[2].error.as_ref().unwrap().windows_error,
            Some(5)
        );
    }
    let mut faster = PipeClient::connect(&name, std::process::id()).unwrap();
    faster.set_refresh_ms(250).unwrap();
    server.poll().unwrap();
    faster.receive().unwrap().unwrap();
    faster.request_collection(true).unwrap();
    server.poll().unwrap();
    assert_eq!(faster.receive().unwrap().unwrap().refresh_ms, 250);
    client.request_status().unwrap();
    server.poll().unwrap();
    assert_eq!(client.receive().unwrap().unwrap().refresh_ms, 250);
    assert!(client.set_refresh_ms(50).is_err());
    assert_eq!(server.refresh_ms(), 250);
    faster.request_collection(false).unwrap();
    server.poll().unwrap();
    faster.receive().unwrap().unwrap();
    assert_eq!(server.refresh_ms(), 1000);
}

#[test]
fn bounded_delivery_reports_overflow_and_does_not_turn_a_missing_interval_into_zero() {
    let name = format!(r"\\.\pipe\tm-refresh-overflow-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    let mut sampler = TcpSampler::new(92);
    for sequence in 1..=40 {
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), sequence * 100),
        );
    }
    client.request_intervals().unwrap();
    server.poll().unwrap();
    let batch = client.receive_intervals().unwrap().unwrap();
    assert_eq!(batch.lost_intervals, 8);
    assert_eq!(batch.snapshots.len(), 32);
    assert_eq!(batch.snapshots[0].sequence, 9);
    assert!(
        batch
            .snapshots
            .iter()
            .all(|snapshot| snapshot.state == CaptureState::Available
                && snapshot.processes.is_empty())
    );
    client.request_intervals().unwrap();
    server.poll().unwrap();
    let empty = client.receive_intervals().unwrap().unwrap();
    assert_eq!(
        empty.snapshots,
        [] as [crate::process_monitor::ProcessSnapshot; 0]
    );
    assert_eq!(empty.lost_intervals, 0);
}

#[test]
fn delivery_byte_budget_splits_frames_and_accounts_for_every_evicted_interval() {
    let name = format!(r"\\.\pipe\tm-refresh-byte-budget-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    server.poll().unwrap();
    client.receive().unwrap().unwrap();
    let mut snapshot = ProcessSnapshot::idle();
    snapshot.state = CaptureState::Available;
    snapshot.interval_ns = 100_000_000;
    snapshot.session_id = 93;
    snapshot.processes = (0..512)
        .map(|pid| crate::process_monitor::ProcessTraffic {
            identity: ProcessIdentity {
                pid,
                started_at_100ns: Some(1),
                name: "x".repeat(256).into(),
            },
            upload_bytes: 200,
            download_bytes: 0,
        })
        .collect();
    for sequence in 1..=16 {
        snapshot.sequence = sequence;
        server.publish_snapshot(snapshot.clone());
    }
    let mut delivered = Vec::new();
    let mut lost = 0;
    loop {
        client.request_intervals().unwrap();
        server.poll().unwrap();
        let batch = client.receive_intervals().unwrap().unwrap();
        assert!(serde_json::to_vec(&batch).unwrap().len() <= MAX_MESSAGE);
        lost += batch.lost_intervals;
        if batch.snapshots.is_empty() {
            break;
        }
        delivered.extend(batch.snapshots.iter().map(|snapshot| snapshot.sequence));
    }
    assert!(lost > 0 && lost < 16);
    assert_eq!(delivered, (lost + 1..=16).collect::<Vec<_>>());
}

#[test]
fn slower_independent_pipe_consumers_receive_all_completed_intervals_once() {
    let name = format!(r"\\.\pipe\tm-refresh-batch-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut first = PipeClient::connect(&name, std::process::id()).unwrap();
    let mut second = PipeClient::connect(&name, std::process::id()).unwrap();
    for client in [&mut first, &mut second] {
        client.set_refresh_ms(100).unwrap();
        server.poll().unwrap();
        client.receive().unwrap().unwrap();
        client.request_collection(true).unwrap();
        server.poll().unwrap();
        client.receive().unwrap().unwrap();
    }
    assert_eq!(server.refresh_ms(), 100);
    let mut sampler = TcpSampler::new(91);
    for sequence in 1..=5 {
        sampler.record(TcpTraffic {
            identity: ProcessIdentity {
                pid: 12,
                started_at_100ns: Some(40),
                name: "fixture.exe".into(),
            },
            bytes: 300,
            direction: Direction::Upload,
        });
        server.publish_snapshot(
            sampler.sample(Duration::from_millis(sequence * 100), sequence * 100),
        );
    }
    for client in [&mut first, &mut second] {
        client.request_intervals().unwrap();
        server.poll().unwrap();
        let batch = client.receive_intervals().unwrap().unwrap();
        assert_eq!(batch.refresh_ms, 100);
        assert_eq!(batch.lost_intervals, 0);
        assert_eq!(
            batch
                .snapshots
                .iter()
                .map(|s| s.sequence)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 5]
        );
        assert_eq!(
            batch
                .snapshots
                .iter()
                .map(|s| s.processes[0].upload_bytes)
                .sum::<u64>(),
            1500
        );
        assert_eq!(
            batch.snapshots[0].processes[0].upload_bytes_per_second(batch.snapshots[0].interval_ns),
            Some(3000.0)
        );
        client.request_intervals().unwrap();
        server.poll().unwrap();
        assert_eq!(
            client.receive_intervals().unwrap().unwrap().snapshots,
            [] as [crate::process_monitor::ProcessSnapshot; 0]
        );
    }
}
