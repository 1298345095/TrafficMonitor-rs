use super::*;
use crate::{
    network::NetworkSelection,
    process_monitor::{
        Direction, Protocol,
        fixture_provenance::{FixtureConfig, FixtureTarget},
    },
};

fn identity(pid: u32, birth: Option<u64>) -> ProcessIdentity {
    ProcessIdentity {
        pid,
        started_at_100ns: birth,
        name: "fixture.exe".into(),
    }
}

fn event(pid: u32) -> NetworkEventBytes {
    NetworkEventBytes {
        pid,
        bytes: 4096,
        direction: Direction::Upload,
        protocol: Protocol::Tcp,
        source: "192.0.2.1:5000".parse().unwrap(),
        destination: "203.0.113.2:443".parse().unwrap(),
    }
}

fn fixture() -> FixtureHandle {
    let fixture = FixtureHandle::default();
    fixture
        .arm(
            FixtureConfig {
                run_token: "0123456789abcdef0123456789abcdef".into(),
                selection: NetworkSelection::All,
                targets: vec![FixtureTarget {
                    pid: 42,
                    birth_filetime: 100,
                    protocol: Protocol::Tcp,
                    local: event(42).source,
                    remote: event(42).destination,
                    mapping_receipt_sha256: None,
                }],
            },
            42,
            100,
        )
        .unwrap();
    fixture
}

#[test]
fn decoded_events_obey_the_epoch_fence_before_identity_or_accounting() {
    let mut state = Shared::new(18, Instant::now(), None);
    renew_epoch(&mut state, 200, Duration::from_secs(5), 1000);
    state.record_network(
        999,
        event(42),
        |_, _| panic!("stale event reached identity lookup"),
        |_| panic!("stale evidence"),
    );
    assert_eq!(state.network.events, 0);
    state.record_network(
        1000,
        event(42),
        |pid, _| identity(pid, Some(100)),
        |_| panic!("fixture disabled"),
    );
    let snapshot = state.sampler.sample(Duration::from_secs(6), 6000);
    assert_eq!(snapshot.session_id, 200);
    assert_eq!(snapshot.interval_ns, 1_000_000_000);
    assert_eq!(snapshot.processes[0].upload_bytes, 4096);
    assert_eq!(state.network.events, 1);
}

#[test]
fn process_lifecycle_records_invalidate_only_the_current_epoch_identity() {
    let mut state = Shared::new(18, Instant::now(), None);
    state.sampling_cutoff_100ns = Some(1000);
    state.record_network(1000, event(42), |pid, _| identity(pid, Some(100)), |_| {});
    let _ = state.sampler.sample(Duration::from_secs(1), 1000);
    state.invalidate_process(42, 999);
    state.record_network(
        1001,
        event(42),
        |_, _| panic!("stale lifecycle record evicted identity"),
        |_| {},
    );
    assert_eq!(
        state.sampler.sample(Duration::from_secs(2), 2000).processes[0]
            .identity
            .started_at_100ns,
        Some(100)
    );
    state.invalidate_process(42, 1002);
    state.record_network(1002, event(42), |pid, _| identity(pid, Some(200)), |_| {});
    let snapshot = state.sampler.sample(Duration::from_secs(3), 3000);
    assert_eq!(snapshot.processes.len(), 1);
    assert_eq!(snapshot.processes[0].identity.started_at_100ns, Some(200));
    assert_eq!(snapshot.processes[0].upload_bytes, 4096);
}

#[test]
fn invalid_pids_and_failed_identity_lookups_do_not_poison_the_cache() {
    let mut state = Shared::new(18, Instant::now(), None);
    for pid in [0, u32::MAX] {
        state.record_network(
            1000,
            event(pid),
            |_, _| panic!("invalid PID lookup"),
            |_| panic!("invalid PID evidence"),
        );
    }
    assert_eq!(state.network.events, 0);
    state.record_network(1000, event(42), |pid, _| identity(pid, None), |_| {});
    assert!(state.identities.is_empty());
    state.record_network(1001, event(42), |pid, _| identity(pid, Some(100)), |_| {});
    assert!(!state.identities.is_empty());
    let snapshot = state.sampler.sample(Duration::from_secs(1), 1000);
    assert_eq!(
        snapshot
            .processes
            .iter()
            .map(|row| row.upload_bytes)
            .sum::<u64>(),
        8192
    );
}

#[test]
fn evidence_projects_the_same_consumer_epoch_and_interval_as_accounted_bytes() {
    let mut state = Shared::new(77, Instant::now(), None);
    state.fixture = Some(fixture());
    state.consumer_thread_id = 7;
    let timestamp = filetime_now();
    let mut evidence = Vec::new();
    state.record_network(
        timestamp,
        event(42),
        |pid, _| identity(pid, Some(100)),
        |projection| {
            assert!(matches!(projection.accounting, Accounting::SentToSampler));
            evidence.push((
                projection.session_id,
                projection.sequence,
                projection.consumer_thread_id,
                projection.event.bytes,
                projection.timestamp,
            ));
        },
    );
    let snapshot = state.sampler.sample(Duration::from_secs(1), 1000);
    assert_eq!(
        evidence,
        [(snapshot.session_id, snapshot.sequence, 7, 4096, timestamp)]
    );
    assert_eq!(snapshot.processes[0].upload_bytes, 4096);
    // Reusing the same PID for another lifetime still accounts traffic, but no longer
    // matches the explicitly armed fixture's process identity.
    state.invalidate_process(42, timestamp);
    state.record_network(
        timestamp,
        event(42),
        |pid, _| identity(pid, Some(200)),
        |_| panic!("fixture accepted another process lifetime"),
    );
    assert_eq!(state.network.events, 2);
}

#[test]
fn an_unready_attachment_can_explain_evidence_without_accounting_traffic() {
    let mut state = Shared::new(77, Instant::now(), Some(attached::Attachment::new(0)));
    state.fixture = Some(fixture());
    let timestamp = filetime_now();
    let mut observed = 0;
    state.record_network(
        timestamp,
        event(42),
        |pid, _| identity(pid, Some(100)),
        |projection| {
            assert!(matches!(
                projection.accounting,
                Accounting::AttachmentNotReady
            ));
            observed += 1;
        },
    );
    assert_eq!(observed, 1);
    assert_eq!(state.network.events, 0);
    assert!(state.identities.is_empty());
    assert_eq!(
        state.sampler.sample(Duration::from_secs(1), 1000).processes,
        [] as [crate::process_monitor::ProcessTraffic; 0]
    );
}

#[test]
fn fixture_evidence_rechecks_cached_identity_without_relabeling_accounted_traffic() {
    let mut state = Shared::new(77, Instant::now(), None);
    state.fixture = Some(fixture());
    let timestamp = filetime_now();
    let mut queries = 0;
    let mut evidence = 0;
    for birth in [100, 200] {
        state.record_network(
            timestamp,
            event(42),
            |pid, _| {
                queries += 1;
                identity(pid, Some(birth))
            },
            |_| evidence += 1,
        );
    }
    // First cache miss + two independent diagnostic queries. The second process
    // lifetime cannot produce pinned fixture evidence or replace the cached identity.
    assert_eq!(queries, 3);
    assert_eq!(evidence, 1);
    let snapshot = state.sampler.sample(Duration::from_secs(1), 1000);
    assert_eq!(snapshot.processes.len(), 1);
    assert_eq!(snapshot.processes[0].identity.started_at_100ns, Some(100));
    assert_eq!(snapshot.processes[0].upload_bytes, 8192);
}
