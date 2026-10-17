use std::time::Duration;
use traffic_monitor_rs::{
    monitor::{
        BaseSnapshot, InterfaceCounters, InterfaceSessionTraffic, MemoryReading, NetworkSelection,
        Reading,
    },
    network_details::{InterfaceDetails, NetworkDetails},
};

fn interface(id: u64, name: &str, connected: bool) -> InterfaceCounters {
    InterfaceCounters {
        id,
        name: name.into(),
        connected,
        loopback: false,
        download_bytes: 1000,
        upload_bytes: 2000,
    }
}

fn base(
    selection: NetworkSelection,
    interfaces: Vec<InterfaceCounters>,
    effective: Vec<u64>,
) -> BaseSnapshot {
    BaseSnapshot {
        network: Reading::Sampling,
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces,
        selection,
        effective_interfaces: effective,
        interval: None,
        interface_session_traffic: vec![InterfaceSessionTraffic {
            id: 10,
            download_bytes: 512,
            upload_bytes: 256,
        }],
        measured_traffic: None,
    }
}

#[test]
fn disconnected_removed_and_failed_details_never_show_previous_addresses() {
    let mut details = NetworkDetails::default();
    let request = details.observe(
        &base(
            NetworkSelection::Interface(10),
            vec![interface(10, "Ethernet", true)],
            vec![10],
        ),
        Duration::from_secs(65),
    );
    details.complete(&request, Ok(vec![properties(10)]));
    assert!(
        details
            .display_text()
            .contains("自程序启动以来已接收：512 字节")
    );
    details.observe(
        &base(
            NetworkSelection::Interface(10),
            vec![interface(10, "Ethernet", false)],
            vec![],
        ),
        Duration::from_secs(66),
    );
    assert!(details.display_text().contains("未连接"));
    assert!(!details.display_text().contains("192.0.2.10"));
    let request = details.observe(
        &base(NetworkSelection::Interface(10), vec![], vec![]),
        Duration::from_secs(67),
    );
    details.complete(&request, Ok(vec![]));
    assert!(details.display_text().contains("已移除或不可用"));
    let request = details.observe(
        &base(
            NetworkSelection::Interface(20),
            vec![interface(20, "Wi-Fi", true)],
            vec![20],
        ),
        Duration::from_secs(68),
    );
    details.complete(
        &request,
        Err(traffic_monitor_rs::monitor::SamplingError {
            message: "GetAdaptersAddresses: access denied".into(),
            windows_error: Some(5),
        }),
    );
    assert!(details.display_text().contains("access denied"));
    assert!(!details.display_text().contains("192.0.2.10"));
}

fn properties(id: u64) -> InterfaceDetails {
    InterfaceDetails {
        id,
        interface_name: format!("Interface {id}"),
        description: "Test adapter".into(),
        interface_type: 6,
        transmit_bps: 1_000_000_000,
        receive_bps: 1_000_000_000,
        physical_address: "00-11-22-33-44-55".into(),
        status: "已连接".into(),
        ipv4: vec![(format!("192.0.2.{id}").parse().unwrap(), 24)],
        gateways: vec!["192.0.2.1".parse().unwrap()],
    }
}

#[test]
fn automatic_connection_change_discards_old_address_results() {
    let mut details = NetworkDetails::default();
    let first = details.observe(
        &base(
            NetworkSelection::Automatic,
            vec![interface(10, "Ethernet", true)],
            vec![10],
        ),
        Duration::ZERO,
    );
    let second = details.observe(
        &base(
            NetworkSelection::Automatic,
            vec![interface(20, "Wi-Fi", true)],
            vec![20],
        ),
        Duration::from_secs(1),
    );
    assert!(!details.complete(&first, Ok(vec![properties(10)])));
    assert!(details.complete(&second, Ok(vec![properties(20)])));
    let text = details.display_text();
    assert!(text.contains("Wi-Fi"));
    assert!(!text.contains("Ethernet"));
    assert!(text.contains("192.0.2.20"));
}

#[test]
fn public_ip_response_is_validated_and_is_never_an_interface_address() {
    use traffic_monitor_rs::network_details::PublicIp;
    let response =
        PublicIp::from_response(r#"{"ip":"2001:db8::10","location":"Example"}"#, true).unwrap();
    assert_eq!(response.address.to_string(), "2001:db8::10");
    assert!(PublicIp::from_response(r#"{"ip":"192.0.2.10"}"#, true).is_err());
    assert!(PublicIp::from_response(r#"{"ip":"not an IP"}"#, false).is_err());
    assert!(PublicIp::from_response(r#"{"location":"missing"}"#, false).is_err());
}

#[test]
fn changed_address_invalidates_late_queries_even_when_luid_is_unchanged() {
    let mut details = NetworkDetails::default();
    let request = details.observe(
        &base(
            NetworkSelection::Interface(10),
            vec![interface(10, "Ethernet", true)],
            vec![10],
        ),
        Duration::ZERO,
    );
    details.complete(&request, Ok(vec![properties(10)]));
    let mut changed = properties(10);
    changed.ipv4 = vec![("198.51.100.5".parse().unwrap(), 24)];
    details.complete(&request, Ok(vec![changed]));
    assert!(!details.complete(&request, Ok(vec![properties(10)])));
    assert!(details.display_text().contains("198.51.100.5"));
}

#[test]
fn link_speed_refresh_preserves_the_connection_request() {
    let mut details = NetworkDetails::default();
    let request = details.observe(
        &base(
            NetworkSelection::Interface(10),
            vec![interface(10, "Wi-Fi", true)],
            vec![10],
        ),
        Duration::ZERO,
    );
    assert!(details.complete(&request, Ok(vec![properties(10)])));
    let mut changed = properties(10);
    changed.receive_bps = 585_000_000;
    changed.transmit_bps = 650_000_000;
    assert!(details.complete(&request, Ok(vec![changed])));
    assert_eq!(details.request(), request);
    assert!(
        details
            .display_text()
            .contains("接收 585 Mbps / 发送 650 Mbps")
    );
}
