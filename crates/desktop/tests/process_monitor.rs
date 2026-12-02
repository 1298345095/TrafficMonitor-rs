use std::time::Duration;
use traffic_monitor_rs::process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic};

#[test]
fn tcp_snapshot_uses_payload_process_identity_and_actual_elapsed_time() {
    let mut sampler = TcpSampler::new(17);
    let identity = ProcessIdentity {
        pid: 42,
        started_at_100ns: Some(123),
        name: "fixture.exe".into(),
    };
    sampler.record(TcpTraffic {
        identity: identity.clone(),
        direction: Direction::Upload,
        bytes: 12_288,
    });
    sampler.record(TcpTraffic {
        identity: identity.clone(),
        direction: Direction::Download,
        bytes: 4_096,
    });
    let snapshot = sampler.sample(Duration::from_secs(2), 1_700_000_000_000);
    assert_eq!(snapshot.session_id, 17);
    assert_eq!(snapshot.sequence, 1);
    assert_eq!(snapshot.sampled_at_unix_ms, 1_700_000_000_000);
    assert_eq!(snapshot.processes[0].identity, identity);
    assert_eq!(snapshot.processes[0].upload_bytes, 12_288);
    assert_eq!(snapshot.processes[0].download_bytes, 4_096);
    assert_eq!(
        snapshot.processes[0].upload_bytes_per_second(snapshot.interval_ns),
        Some(6_144.0)
    );
    assert_eq!(
        snapshot.processes[0].download_bytes_per_second(snapshot.interval_ns),
        Some(2_048.0)
    );
    assert_eq!(
        sampler
            .sample(Duration::from_secs(3), 1_700_000_001_000)
            .processes,
        [] as [traffic_monitor_rs::process_monitor::ProcessTraffic; 0]
    );
}

#[test]
#[allow(
    unsafe_code,
    reason = "owned classic ETW schema fixture at the native decoding boundary"
)]
fn native_tcp_decoder_uses_event_payload_pid_and_excludes_duplicate_event_types() {
    use traffic_monitor_rs::process_monitor::decode_tcp_event;
    use windows::{
        Win32::System::Diagnostics::Etw::{
            EVENT_HEADER_FLAG_64_BIT_HEADER, EVENT_HEADER_FLAG_CLASSIC_HEADER, EVENT_RECORD,
        },
        core::GUID,
    };
    // Microsoft TcpIp v2 MOF: PID, size, addresses, ports, send timings, seqnum, pointer connid.
    let mut payload = [0_u8; 40];
    payload[..4].copy_from_slice(&42_u32.to_le_bytes());
    payload[4..8].copy_from_slice(&12_288_u32.to_le_bytes());
    let mut record = EVENT_RECORD::default();
    record.EventHeader.ProviderId = GUID::from_u128(0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2);
    record.EventHeader.ProcessId = 999; // Dispatching kernel thread is deliberately different.
    record.EventHeader.Flags =
        u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER).unwrap();
    record.EventHeader.EventDescriptor.Version = 2;
    record.UserDataLength = 40;
    record.UserData = payload.as_mut_ptr().cast();
    for (opcode, direction) in [(10, Direction::Upload), (11, Direction::Download)] {
        record.EventHeader.EventDescriptor.Opcode = opcode;
        // SAFETY: record and owned payload stay initialized and live through TDH decoding.
        let event = unsafe { decode_tcp_event(&record) }.unwrap().unwrap();
        assert_eq!(
            (event.pid, event.bytes, event.direction),
            (42, 12_288, direction)
        );
    }
    for opcode in [12, 13, 14, 18] {
        record.EventHeader.EventDescriptor.Opcode = opcode;
        // SAFETY: same live record; these opcodes are intentionally ignored.
        assert!(unsafe { decode_tcp_event(&record) }.unwrap().is_none());
    }
}
