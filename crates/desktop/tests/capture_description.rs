use traffic_monitor_rs::{
    localization,
    process_monitor::{
        AttachmentReason, CaptureDescription, CaptureMode, CaptureSource, CaptureState,
        TcpCoverage, TcpFamily, UdpCoverage,
    },
};

fn tcp() -> TcpCoverage {
    TcpCoverage {
        families: vec![TcpFamily::Ipv4, TcpFamily::Ipv6],
        counter_state: CaptureState::Available,
        readable_connections: 2,
        baseline_connections: 1,
        unreadable_connections: 0,
        discarded_baselines: 0,
        counter_error: None,
        etw_error: None,
        udp: None,
        fallback_reason: None,
    }
}

#[test]
fn desktop_projection_retains_tcp_family_and_unsupported_udp_text() {
    let text = tcp().description();
    assert!(text.contains("IPv4") && text.contains("IPv6"));
    assert!(text.contains(localization::text("ui.udp_is_not_supported")));
}

#[test]
fn desktop_projection_retains_udp_receive_limitations() {
    let coverage = UdpCoverage {
        state: CaptureState::Available,
        interfaces: vec![1],
        error: None,
    };
    let text = coverage.description();
    assert!(text.contains("IPv4") && text.contains("IPv6"));
    assert!(text.contains("广播") && text.contains("组播"));
}

#[test]
fn desktop_capture_description_uses_the_shared_source_metadata() {
    let source = CaptureSource {
        mode: CaptureMode::AttachedReadOnly,
        session_name: Some("fixture-session".into()),
        session_guid: None,
        owner: Some("fixture-owner".into()),
        configured_network: true,
        network_schemas: vec!["TCP/IPv6".into()],
        heartbeat_verified: false,
        unavailable: Some(AttachmentReason::EstablishingBaseline),
        tcp: None,
    };
    let text = source.description();
    assert!(text.contains("fixture-session") && text.contains("fixture-owner"));
    assert!(text.contains("TCP/IPv6"));
    assert!(text.contains(localization::text(
        "ui.establishing_a_new_real_time_sampling_baseline"
    )));
}
