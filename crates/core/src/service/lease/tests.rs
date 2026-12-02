use super::*;
use crate::{
    process_monitor::{CaptureError, ProcessIdentity, ProcessTraffic},
    service::IntervalBatch,
};

fn snapshot(sequence: u64) -> ProcessSnapshot {
    let mut snapshot = ProcessSnapshot::idle();
    snapshot.session_id = 70;
    snapshot.sequence = sequence;
    snapshot.state = CaptureState::Available;
    snapshot.interval_ns = 100_000_000;
    snapshot.processes.push(ProcessTraffic {
        identity: ProcessIdentity {
            pid: 7,
            started_at_100ns: Some(12),
            name: "sample.exe".into(),
        },
        upload_bytes: 100,
        download_bytes: 200,
    });
    snapshot
}

fn batch(lease: &CollectionLease) -> IntervalBatch {
    serde_json::from_slice(&lease.interval_reply(500).unwrap().0).unwrap()
}

#[test]
fn selection_acknowledged_before_acquiring_a_lease_keeps_its_crossing_fence() {
    let mut lease = CollectionLease::default();
    assert!(lease.select_network(NetworkSelection::All, false, &snapshot(10), None));
    lease.request_collection(true, &snapshot(10), None);
    assert!(lease.requested());
    let (crossing, fenced) = lease.projection(&snapshot(11), None, false);
    assert!(fenced);
    assert_eq!(crossing.state, CaptureState::Starting);
    assert_eq!(crossing.interval_ns, 0);
    assert_eq!(
        crossing.processes,
        [] as [crate::process_monitor::ProcessTraffic; 0]
    );
    let (fresh, fenced) = lease.projection(&snapshot(12), None, false);
    assert!(!fenced);
    assert_eq!(fresh.state, CaptureState::Available);
    assert_eq!(fresh.selection, NetworkSelection::All);
    assert_eq!(fresh.processes[0].download_bytes, 200);
}

#[test]
fn unchanged_selection_keeps_the_lease_but_an_explicit_boundary_discards_the_crossing() {
    let mut lease = CollectionLease::default();
    lease.request_collection(true, &snapshot(10), None);
    assert!(!lease.select_network(NetworkSelection::Automatic, false, &snapshot(10), None));
    assert_eq!(
        lease.projection(&snapshot(11), None, false).0.state,
        CaptureState::Available
    );
    assert!(lease.select_network(NetworkSelection::Automatic, true, &snapshot(11), None));
    assert!(lease.requested());
    assert!(lease.projection(&snapshot(12), None, false).1);
    assert!(!lease.projection(&snapshot(13), None, false).1);
}

#[test]
fn releasing_one_lease_clears_its_intervals_and_preserves_another_lease() {
    let mut first = CollectionLease::default();
    let mut second = CollectionLease::default();
    for lease in [&mut first, &mut second] {
        lease.request_collection(true, &snapshot(10), None);
        lease.enqueue(snapshot(11));
    }
    first.request_collection(false, &snapshot(11), None);
    assert!(!first.requested());
    assert_eq!(
        batch(&first).snapshots,
        [] as [crate::process_monitor::ProcessSnapshot; 0]
    );
    assert_eq!(
        first.projection(&snapshot(11), None, false).0.state,
        CaptureState::Idle
    );
    assert!(second.requested());
    assert_eq!(batch(&second).snapshots.len(), 2);
    assert_eq!(
        second.projection(&snapshot(11), None, false).0.state,
        CaptureState::Available
    );
}

#[test]
fn selection_replaces_pending_intervals_with_a_fenced_projection() {
    let mut lease = CollectionLease::default();
    lease.request_collection(true, &snapshot(10), None);
    lease.enqueue(snapshot(11));
    lease.select_network(NetworkSelection::Interface(8), false, &snapshot(11), None);
    let batch = batch(&lease);
    assert_eq!(batch.snapshots.len(), 1);
    assert_eq!(batch.snapshots[0].state, CaptureState::Starting);
    assert_eq!(batch.snapshots[0].selection, NetworkSelection::Interface(8));
    assert_eq!(
        batch.snapshots[0].processes,
        [] as [crate::process_monitor::ProcessTraffic; 0]
    );
    assert_eq!(batch.lost_intervals, 0);
}

#[test]
fn a_failure_is_visible_through_a_fence_and_a_new_session_starts_fresh() {
    let mut lease = CollectionLease::default();
    lease.request_collection(true, &snapshot(10), None);
    lease.select_network(NetworkSelection::All, false, &snapshot(10), None);
    let mut failed = snapshot(10);
    failed.state = CaptureState::Failed;
    failed.error = Some(CaptureError {
        operation: "capture".into(),
        windows_error: Some(5),
        message: "failed".into(),
    });
    let (view, fenced) = lease.projection(&failed, None, false);
    assert!(!fenced);
    assert_eq!(view.state, CaptureState::Failed);
    assert_eq!(view.error.unwrap().windows_error, Some(5));
    let mut next = snapshot(1);
    next.session_id = 71;
    let (view, fenced) = lease.projection(&next, None, false);
    assert!(!fenced);
    assert_eq!(view.state, CaptureState::Available);
}
