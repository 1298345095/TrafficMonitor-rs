use std::time::Duration;
use traffic_monitor_rs::{
    monitor::{BaseSnapshot, InterfaceCounters, MemoryReading, NetworkSelection, Reading},
    network_details::{InterfaceDetails, NetworkDetails},
};

fn interface(id: u64, name: &str, connected: bool) -> InterfaceCounters {
    InterfaceCounters {
        id, name: name.into(), connected, loopback: false,
        download_bytes: 1000, upload_bytes: 2000,
    }
}

fn base(selection: NetworkSelection, interfaces: Vec<InterfaceCounters>, effective: Vec<u64>) -> BaseSnapshot {
    BaseSnapshot {
        network: Reading::Sampling, cpu_percent: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces, selection, effective_interfaces: effective, interval: None,
    }
}

fn properties(id: u64) -> InterfaceDetails {
    InterfaceDetails {
        id, interface_name: format!("Interface {id}"), description: "Test adapter".into(),
        interface_type: 6, transmit_bps: 1_000_000_000, receive_bps: 1_000_000_000,
        physical_address: "00-11-22-33-44-55".into(), status: "已连接".into(),
        ipv4: vec![(format!("192.0.2.{id}").parse().unwrap(), 24)],
        gateways: vec!["192.0.2.1".parse().unwrap()],
    }
}

#[test]
fn automatic_connection_change_discards_old_address_results() {
    let mut details = NetworkDetails::default();
    let first = details.observe(&base(NetworkSelection::Automatic, vec![interface(10, "Ethernet", true)], vec![10]), Duration::ZERO);
    let second = details.observe(&base(NetworkSelection::Automatic, vec![interface(20, "Wi-Fi", true)], vec![20]), Duration::from_secs(1));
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
    let response = PublicIp::from_response(r#"{"ip":"2001:db8::10","location":"Example"}"#, true).unwrap();
    assert_eq!(response.address.to_string(), "2001:db8::10");
    assert!(PublicIp::from_response(r#"{"ip":"192.0.2.10"}"#, true).is_err());
    assert!(PublicIp::from_response(r#"{"ip":"not an IP"}"#, false).is_err());
    assert!(PublicIp::from_response(r#"{"location":"missing"}"#, false).is_err());
}
