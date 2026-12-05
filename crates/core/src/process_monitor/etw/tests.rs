use super::*;
use super::{
    callbacks::{buffer_callback, on_event_with_identity},
    clock::filetime_now,
    decode::TCP_GUID,
    identity::IdentityCache,
    session::{Properties, Session},
    state::{RetainedNetwork, Shared, assemble_snapshot, renew_epoch},
};
use crate::process_monitor::{
    CaptureState, Direction, ProcessIdentity, Protocol, TcpSampler,
    heartbeat::{self, Progress},
};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::Win32::System::Diagnostics::Etw::{
    EVENT_HEADER_FLAG_64_BIT_HEADER, EVENT_HEADER_FLAG_CLASSIC_HEADER,
};
use windows::Win32::System::Diagnostics::Etw::{
    EVENT_RECORD, EVENT_TRACE_FLAG_NETWORK_TCPIP, EVENT_TRACE_LOGFILEW,
};
use windows_core::GUID;

fn arm_epoch_fixture(fixture: &super::super::fixture_provenance::FixtureHandle) {
    use super::super::fixture_provenance::{FixtureConfig, FixtureTarget};
    fixture
        .arm(
            FixtureConfig {
                run_token: "0123456789abcdef0123456789abcdef".into(),
                selection: crate::network::NetworkSelection::All,
                targets: vec![FixtureTarget {
                    pid: 42,
                    birth_filetime: 100,
                    protocol: Protocol::Tcp,
                    local: "192.0.2.1:5000".parse().unwrap(),
                    remote: "203.0.113.2:443".parse().unwrap(),
                    mapping_receipt_sha256: None,
                }],
            },
            42,
            100,
        )
        .unwrap();
}

#[test]
fn renewed_sampling_epoch_keeps_the_consumer_progress_nonce_and_discards_old_event_backlog() {
    let fixture = super::super::fixture_provenance::FixtureHandle::default();
    let shared = Mutex::new(Shared {
        fixture: Some(fixture.clone()),
        sampler: TcpSampler::new(18),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now().checked_sub(Duration::from_secs(5)).unwrap(),
        network: RetainedNetwork::default(),
        progress: Progress::new(18),
        consumer_thread_id: 7,
        sampling_cutoff_100ns: None,
        attachment: None,
    });
    let mut payload = [0_u8; 16];
    payload[..8].copy_from_slice(&18_u64.to_le_bytes());
    payload[8..].copy_from_slice(&5000_u64.to_le_bytes());
    let mut heartbeat_record = EVENT_RECORD::default();
    heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
    heartbeat_record.EventHeader.ProcessId = std::process::id();
    heartbeat_record.EventHeader.EventDescriptor.Id = 1;
    heartbeat_record.UserDataLength = 16;
    heartbeat_record.UserData = payload.as_mut_ptr().cast();
    heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
    // SAFETY: exact initialized heartbeat payload and live owned callback context.
    unsafe {
        on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
    }
    let cutoff = filetime_now();
    renew_epoch(
        &mut shared.lock().unwrap(),
        200,
        Duration::from_secs(5),
        cutoff,
    );
    arm_epoch_fixture(&fixture);
    let mut network_payload = [0_u8; 40];
    network_payload[..4].copy_from_slice(&42_u32.to_le_bytes());
    network_payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
    network_payload[8..12].copy_from_slice(&[203, 0, 113, 2]);
    network_payload[12..16].copy_from_slice(&[192, 0, 2, 1]);
    network_payload[16..18].copy_from_slice(&443_u16.to_be_bytes());
    network_payload[18..20].copy_from_slice(&5000_u16.to_be_bytes());
    let mut record = EVENT_RECORD::default();
    record.EventHeader.ProviderId = TCP_GUID;
    record.EventHeader.EventDescriptor.Version = 2;
    record.EventHeader.EventDescriptor.Opcode = 10;
    record.EventHeader.Flags =
        u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER).unwrap();
    record.UserDataLength = 40;
    record.UserData = network_payload.as_mut_ptr().cast();
    record.UserContext = (&raw const shared).cast_mut().cast();
    record.EventHeader.TimeStamp = cutoff - 1;
    // SAFETY: owned classic schema fixture; a stale event must be rejected before identity lookup.
    unsafe {
        on_event_with_identity(&raw const record, |_, _| {
            panic!("old source interval cannot be relabelled")
        });
    }
    record.EventHeader.TimeStamp = filetime_now();
    // SAFETY: same initialized native fixture, now in the new sampling window.
    unsafe {
        on_event_with_identity(&raw const record, |pid, _| ProcessIdentity {
            pid,
            started_at_100ns: Some(100),
            name: "fixture".into(),
        });
    }
    let snapshot = assemble_snapshot(
        &mut shared.lock().unwrap(),
        Duration::from_secs(6),
        6000,
        0,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(snapshot.session_id, 200);
    assert_eq!(snapshot.state, CaptureState::Available);
    assert_eq!(snapshot.consumer_thread_id, Some(7));
    assert_eq!(snapshot.consumer_heartbeat_age_ms, Some(1000));
    assert_eq!(snapshot.processes[0].upload_bytes, 4096);
    assert_eq!(snapshot.interval_ns, 1_000_000_000);
    let receipt = fixture.receipt().unwrap();
    assert_eq!(receipt.records.len(), 1);
    assert_eq!(receipt.records[0].session_id, 200);
    assert_eq!(receipt.records[0].consumer_thread_id, 7);
    assert_eq!(receipt.records[0].sequence, snapshot.sequence);
    assert!(receipt.records[0].native_filetime_100ns >= cutoff);
}

#[test]
fn fixture_native_source_preserves_pointer_width_and_excludes_copy_from_totals() {
    use super::super::fixture_provenance::{FixtureConfig, FixtureHandle, FixtureTarget};
    for (flags, width, connection) in [
        (0x40_u16, 8, 0x1_0000_0001_u64),
        (0x20, 4, u64::from(u32::MAX)),
    ] {
        let fixture = FixtureHandle::default();
        fixture
            .arm(
                FixtureConfig {
                    run_token: "0123456789abcdef0123456789abcdef".into(),
                    selection: crate::network::NetworkSelection::All,
                    targets: vec![FixtureTarget {
                        pid: 42,
                        birth_filetime: 123,
                        protocol: Protocol::Tcp,
                        local: "192.0.2.1:5000".parse().unwrap(),
                        remote: "203.0.113.2:443".parse().unwrap(),
                        mapping_receipt_sha256: None,
                    }],
                },
                42,
                123,
            )
            .unwrap();
        let shared = Mutex::new(Shared {
            fixture: Some(fixture.clone()),
            sampler: TcpSampler::new(70),
            identities: IdentityCache::default(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(70),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            attachment: None,
        });
        for opcode in [10_u8, 14, 18] {
            let mut payload = [0_u8; 40];
            payload[..4].copy_from_slice(&42_u32.to_le_bytes());
            payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
            payload[8..12].copy_from_slice(&[203, 0, 113, 2]);
            payload[12..16].copy_from_slice(&[192, 0, 2, 1]);
            payload[16..18].copy_from_slice(&443_u16.to_be_bytes());
            payload[18..20].copy_from_slice(&5000_u16.to_be_bytes());
            let seq = if opcode == 10 { 28 } else { 20 };
            let conn = seq + 4;
            payload[seq..seq + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            payload[conn..conn + width].copy_from_slice(&connection.to_le_bytes()[..width]);
            let mut record = EVENT_RECORD::default();
            record.EventHeader.ProviderId = TCP_GUID;
            record.EventHeader.ProcessId = 999;
            record.EventHeader.Flags = flags | 0x100;
            record.EventHeader.EventDescriptor.Version = 2;
            record.EventHeader.EventDescriptor.Opcode = opcode;
            record.EventHeader.TimeStamp = filetime_now();
            record.UserData = payload.as_mut_ptr().cast();
            record.UserDataLength = u16::try_from(conn + width).unwrap();
            record.UserContext = (&raw const shared).cast_mut().cast();
            // SAFETY: owned initialized native record, payload and Arc-free stack context remain live through the synchronous callback.
            unsafe {
                on_event_with_identity(&raw const record, |_, _| ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(123),
                    name: "secret-name".into(),
                });
            }
        }
        let receipt = fixture.receipt().unwrap();
        assert_eq!(receipt.records.len(), 3);
        assert_eq!(receipt.records[0].connid.value, Some(connection));
        assert_eq!(
            receipt.records[0].connid.width_bytes,
            Some(u8::try_from(width).unwrap())
        );
        assert_eq!(receipt.records[0].seqnum.value, Some(u64::from(u32::MAX)));
        assert!(receipt.records.iter().all(|record| record.payload_pid == 42
            && record.session_id == 70
            && record.sequence == 1));
        assert!(receipt.records[0].native_filetime_100ns > 116_444_736_000_000_000);
        let snapshot = shared
            .lock()
            .unwrap()
            .sampler
            .sample(Duration::from_secs(1), 1000);
        assert_eq!(snapshot.processes[0].upload_bytes, 4096);
        renew_epoch(
            &mut shared.lock().unwrap(),
            71,
            Duration::from_secs(1),
            filetime_now(),
        );
        let ended = fixture.receipt().unwrap();
        assert_eq!(ended.stop_reason.as_deref(), Some("SourceEpochChanged"));
        assert!(!ended.complete);
        assert!(
            ended.records.iter().all(|record| record.session_id == 70),
            "native source records cannot be relabelled into the renewed sampling epoch"
        );
    }
}

#[test]
fn attached_network_only_session_does_not_report_idle_zero_or_a_consumer_stall() {
    let mut state = Shared {
        sampler: TcpSampler::new(41),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now(),
        network: RetainedNetwork::default(),
        progress: Progress::new(41),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: Some(attached::Attachment::new(100)),
    };
    state.sampler.record(super::super::TcpTraffic {
        identity: ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(1),
            name: "fixture".into(),
        },
        direction: Direction::Upload,
        bytes: 4096,
    });
    let snapshot = assemble_snapshot(
        &mut state,
        Duration::from_secs(20),
        20_000,
        0,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(snapshot.state, CaptureState::Interrupted);
    assert_eq!(
        snapshot.error.as_ref().unwrap().operation,
        "ETW attachment capability"
    );
    assert!(snapshot.processes.is_empty() && snapshot.flows.is_empty());
    assert_eq!(snapshot.interval_ns, 0);
    assert_eq!(
        snapshot.capture_source.unwrap().unavailable,
        Some(super::super::AttachmentReason::HeartbeatUnverified)
    );
}

#[test]
fn releasing_an_attached_consumer_preserves_foreign_session_and_existing_consumer() {
    use std::cell::Cell;
    let session_running = Cell::new(true);
    let consumers = Cell::new(2);
    let session = Session::Attached {
        guid: GUID::from_u128(41),
    };
    let result = session.release_with(
        |_| {
            session_running.set(false);
            0
        },
        || {
            consumers.set(consumers.get() - 1);
        },
    );
    assert_eq!(
        result, None,
        "attached resources carry no controller STOP right"
    );
    assert!(session_running.get());
    assert_eq!(
        consumers.get(),
        1,
        "the pre-existing consumer is independent"
    );
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "owned heartbeat and TDH buffers remain live through baseline and unavailable interval boundaries"
)]
fn foreign_native_callback_health_uses_a_new_baseline_and_never_replays_buffered_traffic() {
    let cutoff = filetime_now();
    let shared = Mutex::new(Shared {
        sampler: TcpSampler::new(41),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now().checked_sub(Duration::from_secs(1)).unwrap(),
        network: RetainedNetwork::default(),
        progress: Progress::new(41),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: Some(attached::Attachment::new(cutoff)),
    });
    let mut heartbeat_payload = [0_u8; 16];
    heartbeat_payload[..8].copy_from_slice(&41_u64.to_le_bytes());
    heartbeat_payload[8..].copy_from_slice(&1000_u64.to_le_bytes());
    let mut heartbeat_record = EVENT_RECORD::default();
    heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
    heartbeat_record.EventHeader.ProcessId = std::process::id();
    heartbeat_record.EventHeader.EventDescriptor.Id = 1;
    heartbeat_record.EventHeader.TimeStamp = filetime_now();
    heartbeat_record.UserDataLength = 16;
    heartbeat_record.UserData = heartbeat_payload.as_mut_ptr().cast();
    heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
    // SAFETY: initialized owned payload/context live through the synchronous native callback.
    unsafe {
        on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
    }
    let mut losses = (0, 0);
    let baseline = assemble_snapshot(
        &mut shared.lock().unwrap(),
        Duration::from_secs(1),
        1000,
        0,
        (0, 0),
        &mut losses,
        None,
    );
    assert_eq!(baseline.state, CaptureState::Interrupted);
    assert_eq!(
        baseline.capture_source.unwrap().unavailable,
        Some(super::super::AttachmentReason::EstablishingBaseline)
    );
    let idle = assemble_snapshot(
        &mut shared.lock().unwrap(),
        Duration::from_secs(2),
        2000,
        0,
        (0, 0),
        &mut losses,
        None,
    );
    assert_eq!(
        idle.state,
        CaptureState::Available,
        "idle requires fresh receipt, not four kinds of user traffic"
    );
    assert_eq!(
        idle.capture_source.unwrap().network_schemas,
        [] as [std::string::String; 0]
    );
    assert_eq!(
        shared.lock().unwrap().network.events,
        0,
        "a private heartbeat is not retained network activity"
    );
    let mut payload = [0_u8; 40];
    payload[..4].copy_from_slice(&42_u32.to_le_bytes());
    payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
    let mut record = EVENT_RECORD::default();
    record.EventHeader.ProviderId = TCP_GUID;
    record.EventHeader.EventDescriptor.Version = 2;
    record.EventHeader.EventDescriptor.Opcode = 10;
    record.EventHeader.Flags =
        u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER).unwrap();
    record.UserDataLength = 40;
    record.UserData = payload.as_mut_ptr().cast();
    record.UserContext = (&raw const shared).cast_mut().cast();
    record.EventHeader.TimeStamp = cutoff - 1;
    // SAFETY: all native record, payload and Arc-equivalent context pointers refer to live fixtures.
    unsafe {
        on_event_with_identity(&raw const record, |_, _| {
            panic!("backlog cannot resolve or record a process")
        });
    }
    record.EventHeader.TimeStamp = filetime_now();
    assert_eq!(
        shared.lock().unwrap().network.events,
        0,
        "pre-baseline backlog cannot prove recovery"
    );
    // SAFETY: same owned live native fixtures; identity lookup is the only OS seam replaced.
    unsafe {
        on_event_with_identity(&raw const record, |pid, _| ProcessIdentity {
            pid,
            started_at_100ns: Some(7),
            name: "fixture".into(),
        });
    }
    let snapshot = assemble_snapshot(
        &mut shared.lock().unwrap(),
        Duration::from_secs(3),
        3000,
        0,
        (0, 0),
        &mut losses,
        None,
    );
    assert_eq!(snapshot.state, CaptureState::Available);
    assert_eq!(snapshot.processes[0].upload_bytes, 4096);
    assert_eq!(shared.lock().unwrap().network.events, 1);
    assert_eq!(snapshot.interval_ns, 1_000_000_000);
    let unavailable = assemble_snapshot(
        &mut shared.lock().unwrap(),
        Duration::from_secs(11),
        11000,
        0,
        (0, 0),
        &mut losses,
        None,
    );
    assert_eq!(unavailable.state, CaptureState::Failed);
    assert_eq!(
        unavailable.error.unwrap().operation,
        "ETW attached consumer progress"
    );
    assert_eq!(unavailable.interval_ns, 0);
    assert_eq!(
        unavailable.processes,
        [] as [crate::process_monitor::ProcessTraffic; 0]
    );
    // The service's existing Failed path schedules a bounded reader reconstruction.
    // Release must preserve the foreign controller and its pre-existing consumer.
    let stopped = std::cell::Cell::new(false);
    let consumers = std::cell::Cell::new(2);
    Session::Attached {
        guid: GUID::from_u128(41),
    }
    .release_with(
        |_| {
            stopped.set(true);
            0
        },
        || consumers.set(consumers.get() - 1),
    );
    assert!(!stopped.get());
    assert_eq!(consumers.get(), 1);
    let mut reopened = Shared {
        sampler: TcpSampler::new(42),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now(),
        network: RetainedNetwork::default(),
        progress: Progress::new(42),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: Some(attached::Attachment::new(filetime_now())),
    };
    let recheck = assemble_snapshot(
        &mut reopened,
        Duration::from_secs(20),
        20000,
        0,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(
        recheck.state,
        CaptureState::Interrupted,
        "a replacement without heartbeat capability cannot enter a repeated 10-second failure loop"
    );
    assert_eq!(recheck.interval_ns, 0);
    // Fresh receipts on the replacement consumer can restore valid idle intervals.
    reopened.started = Instant::now().checked_sub(Duration::from_secs(21)).unwrap();
    let reopened = Mutex::new(reopened);
    heartbeat_payload[..8].copy_from_slice(&42_u64.to_le_bytes());
    heartbeat_payload[8..].copy_from_slice(&21_000_u64.to_le_bytes());
    heartbeat_record.EventHeader.TimeStamp = filetime_now();
    heartbeat_record.UserContext = (&raw const reopened).cast_mut().cast();
    // SAFETY: the same owned record/payload now points to the replacement's live context.
    unsafe {
        on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
    }
    let baseline = assemble_snapshot(
        &mut reopened.lock().unwrap(),
        Duration::from_secs(21),
        21000,
        0,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(baseline.state, CaptureState::Interrupted);
    let recovered = assemble_snapshot(
        &mut reopened.lock().unwrap(),
        Duration::from_secs(22),
        22000,
        0,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(recovered.state, CaptureState::Available);
    assert_eq!(recovered.interval_ns, 1_000_000_000);
    assert!(
        recovered.processes.is_empty(),
        "the replacement never replays the old reader's traffic"
    );
    assert!(
        !stopped.get(),
        "recovery does not acquire foreign controller rights"
    );
}

#[test]
fn foreign_query_failure_preserves_native_error_and_marks_configuration_unknown() {
    let mut state = Shared {
        sampler: TcpSampler::new(41),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now(),
        network: RetainedNetwork::default(),
        progress: Progress::new(41),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: Some(attached::Attachment::new(100)),
    };
    let snapshot = assemble_snapshot(
        &mut state,
        Duration::from_secs(1),
        1000,
        5,
        (0, 0),
        &mut (0, 0),
        None,
    );
    assert_eq!(snapshot.state, CaptureState::Failed);
    assert_eq!(snapshot.error.unwrap().windows_error, Some(5));
    assert!(
        !snapshot.capture_source.unwrap().configured_network,
        "failed QUERY cannot assert current configuration"
    );
    assert_eq!(snapshot.interval_ns, 0);
}

#[test]
fn foreign_configuration_change_invalidates_lifetime_cache_and_progress_before_reusing_data() {
    let guid = GUID::from_u128(41);
    let mut properties = Properties::new(41);
    properties.value.Wnode.Guid = guid;
    let mut attachment = attached::Attachment::new(100);
    attachment.configure(&properties.value, guid);
    let mut state = Shared {
        sampler: TcpSampler::new(41),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now(),
        network: RetainedNetwork::default(),
        progress: Progress::new(41),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: Some(attachment),
    };
    renew_epoch(&mut state, 99, Duration::ZERO, 100);
    let receive = |progress: &mut Progress, nonce: u64, ms: u64| {
        let mut payload = [0; 16];
        payload[..8].copy_from_slice(&nonce.to_le_bytes());
        payload[8..].copy_from_slice(&ms.to_le_bytes());
        let mut record = EVENT_RECORD::default();
        record.EventHeader.ProviderId = heartbeat::PROVIDER;
        record.EventHeader.ProcessId = std::process::id();
        record.EventHeader.EventDescriptor.Id = 1;
        record.UserDataLength = 16;
        record.UserData = payload.as_mut_ptr().cast();
        // SAFETY: this local heartbeat record and its initialized payload outlive receive.
        unsafe { progress.receive(&record, Duration::from_millis(ms)) };
    };
    receive(&mut state.progress, 41, 500);
    assert!(state.progress.received());
    state.identities.resolve(42, 100, |pid, _| ProcessIdentity {
        pid,
        started_at_100ns: Some(1),
        name: "old lifetime".into(),
    });
    // The controller disabled process lifecycle events. A cached PID may have exited/reused.
    properties.value.EnableFlags = EVENT_TRACE_FLAG_NETWORK_TCPIP;
    let snapshot = assemble_snapshot(
        &mut state,
        Duration::from_secs(1),
        1000,
        0,
        (0, 0),
        &mut (0, 0),
        Some((guid, &properties.value)),
    );
    assert_eq!(snapshot.state, CaptureState::Interrupted);
    assert!(
        state.identities.is_empty(),
        "a later valid interval must re-resolve every PID lifetime"
    );
    assert_eq!(
        snapshot.capture_source.unwrap().unavailable,
        Some(super::super::AttachmentReason::MissingSystemNetworkOrProcessEvents)
    );
    assert!(!state.progress.received());
    // Configuration changes clear old evidence. Only the still-attached native
    // consumer's nonce can establish fresh progress in the renewed sampling epoch.
    receive(&mut state.progress, 99, 1500);
    assert!(!state.progress.received());
    receive(&mut state.progress, 41, 1500);
    assert_eq!(state.progress.age_ms(Duration::from_secs(2)), Some(500));
}

#[test]
fn idle_capture_requires_consumer_receipts_and_polling_cannot_hide_a_stall() {
    let mut state = Shared {
        sampler: TcpSampler::new(18),
        identities: IdentityCache::default(),
        buffers: 1,
        error: None,
        ended: false,
        started: Instant::now(),
        network: RetainedNetwork::default(),
        progress: Progress::new(18),
        consumer_thread_id: 0,
        sampling_cutoff_100ns: None,
        fixture: None,
        attachment: None,
    };
    let mut record = EVENT_RECORD::default();
    let mut payload = [0_u8; 16];
    payload[..8].copy_from_slice(&18_u64.to_le_bytes());
    record.EventHeader.ProviderId = heartbeat::PROVIDER;
    record.EventHeader.ProcessId = std::process::id();
    record.EventHeader.EventDescriptor.Id = 1;
    record.UserDataLength = 16;
    record.UserData = payload.as_mut_ptr().cast();
    // SAFETY: the exact-length initialized fixture payload remains live during receipt parsing.
    unsafe {
        state.progress.receive(&record, Duration::ZERO);
    }
    let mut losses = (0, 0);
    for second in 1..10 {
        let snapshot = assemble_snapshot(
            &mut state,
            Duration::from_secs(second),
            second * 1000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(
            snapshot.state,
            CaptureState::Available,
            "idle traffic is healthy while the receipt is fresh"
        );
        assert_eq!(
            snapshot.processes,
            [] as [crate::process_monitor::ProcessTraffic; 0]
        );
    }
    let snapshot = assemble_snapshot(
        &mut state,
        Duration::from_secs(10),
        10_000,
        0,
        (0, 0),
        &mut losses,
        None,
    );
    assert_eq!(snapshot.sequence, 10, "snapshot polling itself continues");
    assert_eq!(snapshot.state, CaptureState::Failed);
    assert_eq!(snapshot.consumer_heartbeat_age_ms, Some(10_000));
    assert_eq!(snapshot.error.unwrap().operation, "ETW consumer progress");
    assert_eq!(snapshot.interval_ns, 0);
    assert!(snapshot.processes.is_empty() && snapshot.flows.is_empty());
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "owned native buffers stay live across baseline, loss and PID reuse"
)]
fn loss_does_not_reuse_an_old_process_identity_in_later_available_snapshots() {
    // Losing either event or real-time buffer records may hide both ProcessStop
    // and ProcessStart for a reused PID. Mock only the Windows identity query;
    // TCP record decoding still runs through the real TDH API.
    for loss in [(1, 0), (0, 1)] {
        let shared = Mutex::new(Shared {
            sampler: TcpSampler::new(55),
            identities: IdentityCache::default(),
            buffers: 0,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(55),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: None,
        });
        let mut logfile = EVENT_TRACE_LOGFILEW {
            Context: (&raw const shared).cast_mut().cast(),
            ..Default::default()
        };
        // SAFETY: this owned native buffer carries a live callback context.
        assert_eq!(unsafe { buffer_callback(&raw mut logfile) }, 1);
        let mut heartbeat_payload = [0_u8; 16];
        heartbeat_payload[..8].copy_from_slice(&55_u64.to_le_bytes());
        let mut heartbeat_record = EVENT_RECORD::default();
        heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
        heartbeat_record.EventHeader.ProcessId = std::process::id();
        heartbeat_record.EventHeader.EventDescriptor.Id = 1;
        heartbeat_record.UserDataLength = 16;
        heartbeat_record.UserData = heartbeat_payload.as_mut_ptr().cast();
        heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
        // SAFETY: fixture payload/context are initialized and live until the callback returns.
        unsafe {
            on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
        }
        let mut payload = [0_u8; 40];
        payload[..4].copy_from_slice(&42_u32.to_le_bytes());
        payload[4..8].copy_from_slice(&12_288_u32.to_le_bytes());
        let mut record = EVENT_RECORD::default();
        record.EventHeader.ProviderId = TCP_GUID;
        record.EventHeader.EventDescriptor.Version = 2;
        record.EventHeader.EventDescriptor.Opcode = 10;
        record.EventHeader.Flags =
            u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER)
                .unwrap();
        record.UserDataLength = 40;
        record.UserData = payload.as_mut_ptr().cast();
        record.UserContext = (&raw const shared).cast_mut().cast();
        let old = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "old.exe".into(),
        };
        let new = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(200),
            name: "new.exe".into(),
        };
        // SAFETY: native record/payload/context stay initialized and live during TDH decoding.
        unsafe {
            on_event_with_identity(&raw const record, |_, _| old.clone());
        }
        let mut previous_loss = (0, 0);
        let first = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(1),
            1000,
            0,
            (0, 0),
            &mut previous_loss,
            None,
        );
        assert_eq!(first.state, CaptureState::Available);
        assert_eq!(first.processes[0].identity, old);
        assert_eq!(first.processes[0].upload_bytes, 12_288);
        let interrupted = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(2),
            2000,
            0,
            loss,
            &mut previous_loss,
            None,
        );
        assert_eq!(interrupted.state, CaptureState::Interrupted);
        assert_eq!((interrupted.events_lost, interrupted.buffers_lost), loss);
        // No ProcessStop/ProcessStart is delivered: the same PID now belongs to a new process.
        payload[4..8].copy_from_slice(&4_096_u32.to_le_bytes());
        record.EventHeader.EventDescriptor.Opcode = 11;
        // SAFETY: same owned buffers; the OS lookup fixture now represents the reused PID.
        unsafe {
            on_event_with_identity(&raw const record, |_, _| new.clone());
        }
        let recovered = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(3),
            3000,
            0,
            loss,
            &mut previous_loss,
            None,
        );
        assert_eq!(recovered.state, CaptureState::Available);
        assert_eq!(recovered.processes.len(), 1);
        assert_eq!(recovered.processes[0].identity, new);
        assert_eq!(
            (
                recovered.processes[0].upload_bytes,
                recovered.processes[0].download_bytes
            ),
            (0, 4096)
        );
    }
}
