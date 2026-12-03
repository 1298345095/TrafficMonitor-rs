use super::{CaptureState, CollectionState, MAX_MESSAGE, PipeServer, ProcessSnapshot, Reply};
use crate::{
    process_monitor::{ProcessIdentity, ProcessTraffic},
    service::{PipeClient, snapshot::validate_snapshot},
};
use std::time::{Duration, Instant};

const REPLIES: usize = 8;

fn until<T>(
    server: &mut PipeServer,
    description: &str,
    mut ready: impl FnMut(&mut PipeServer) -> Option<T>,
) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        server.poll().unwrap();
        if let Some(value) = ready(server) {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out: {description}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn requesting_client(server: &mut PipeServer, name: &str) -> PipeClient {
    let mut client = PipeClient::connect(name, std::process::id()).unwrap();
    client.request_collection(true).unwrap();
    let status = until(server, "collection acknowledgment", |_| {
        client.receive().unwrap()
    });
    assert_eq!(status.state, CollectionState::Requested);
    client
}

fn large_snapshot() -> ProcessSnapshot {
    let mut snapshot = ProcessSnapshot::idle();
    snapshot.state = CaptureState::Available;
    snapshot.session_id = 811;
    snapshot.sequence = 1;
    snapshot.interval_ns = 100_000_000;
    snapshot.processes = (0..512)
        .map(|pid| ProcessTraffic {
            identity: ProcessIdentity {
                pid,
                started_at_100ns: Some(1),
                name: "🦀".repeat(256),
            },
            upload_bytes: 100,
            download_bytes: 200,
        })
        .collect();
    validate_snapshot(&snapshot).unwrap();
    let bytes = serde_json::to_vec(&snapshot).unwrap();
    assert!(bytes.len() > MAX_MESSAGE / 2 && bytes.len() < MAX_MESSAGE);
    snapshot
}

fn fill_replies(server: &mut PipeServer, client: &mut PipeClient, index: usize) {
    // Several individually valid frames exceed the production instance's 1 MiB
    // output quota. Leave them unread so this client eventually holds a real write.
    for _ in 0..REPLIES {
        client.request_snapshot().unwrap();
    }
    until(server, "slow client's pending reply", |server| {
        matches!(
            server.connections[index].pending_reply.as_ref(),
            Some(Reply::Message)
        )
        .then_some(())
    });
}

#[test]
fn a_slow_pending_reader_preserves_other_leases_and_disconnect_releases_its_request() {
    let name = format!(r"\\.\pipe\tm-overlapped-independent-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut slow = requesting_client(&mut server, &name);
    let slow_index = server
        .connections
        .iter()
        .position(|connection| connection.lease.requested())
        .unwrap();
    let mut fast = requesting_client(&mut server, &name);
    let snapshot = large_snapshot();
    server.publish_snapshot(snapshot.clone());
    fill_replies(&mut server, &mut slow, slow_index);

    fast.set_refresh_ms(250).unwrap();
    let status = until(&mut server, "independent refresh acknowledgment", |_| {
        fast.receive().unwrap()
    });
    assert_eq!(status.requests, 2);
    assert_eq!(status.refresh_ms, 250);
    fast.request_status().unwrap();
    let status = until(&mut server, "independent status reply", |_| {
        fast.receive().unwrap()
    });
    assert_eq!(status.requests, 2);
    assert!(server.connections[slow_index].pending_reply.is_some());

    let mut next = snapshot;
    next.sequence = 2;
    next.processes.clear();
    server.publish_snapshot(next);
    fast.request_intervals().unwrap();
    let intervals = until(&mut server, "independent interval reply", |_| {
        fast.receive_intervals().unwrap()
    });
    assert_eq!(intervals.lost_intervals, 0);
    assert_eq!(
        intervals
            .snapshots
            .iter()
            .map(|snapshot| snapshot.sequence)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert!(server.connections[slow_index].pending_reply.is_some());
    drop(slow);
    until(&mut server, "disconnected slow lease release", |server| {
        (server.status().requests == 1).then_some(())
    });
    assert!(!server.connections[slow_index].lease.requested());
    assert!(server.connections[slow_index].pending_reply.is_none());
    fast.request_status().unwrap();
    let status = until(&mut server, "remaining lease after disconnect", |_| {
        fast.receive().unwrap()
    });
    assert_eq!(status.requests, 1);
    assert_eq!(status.refresh_ms, 250);
}

#[test]
fn pending_replies_keep_pipelined_refresh_and_release_in_fifo_order() {
    let name = format!(r"\\.\pipe\tm-overlapped-fifo-{}", std::process::id());
    let mut server = PipeServer::bind(&name).unwrap();
    let mut client = requesting_client(&mut server, &name);
    let index = server
        .connections
        .iter()
        .position(|connection| connection.lease.requested())
        .unwrap();
    server.publish_snapshot(large_snapshot());
    fill_replies(&mut server, &mut client, index);
    client.set_refresh_ms(100).unwrap();
    client.request_collection(false).unwrap();
    server.poll().unwrap();
    assert!(server.connections[index].pending_reply.is_some());
    assert!(server.connections[index].lease.requested());
    assert_eq!(server.connections[index].lease.refresh_ms(), 500);

    for _ in 0..REPLIES {
        let snapshot = until(&mut server, "queued snapshot reply", |_| {
            client.receive_snapshot().unwrap()
        });
        assert_eq!(snapshot.session_id, 811);
        assert_eq!(snapshot.sequence, 1);
        assert_eq!(snapshot.state, CaptureState::Available);
        assert_eq!(snapshot.processes.len(), 512);
    }
    let refreshed = until(&mut server, "FIFO refresh acknowledgment", |_| {
        client.receive().unwrap()
    });
    assert_eq!(refreshed.requests, 1);
    assert_eq!(refreshed.refresh_ms, 100);
    let released = until(&mut server, "FIFO release acknowledgment", |_| {
        client.receive().unwrap()
    });
    assert_eq!(released.requests, 0);
    assert_eq!(released.state, CollectionState::Idle);
    assert_eq!(server.status().requests, 0);
}
