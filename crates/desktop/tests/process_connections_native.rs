#![allow(
    unsafe_code,
    reason = "own-process creation time for the production identity-targeted reader"
)]
use std::net::{TcpListener, UdpSocket};
use traffic_monitor_rs::process_monitor::{
    ConnectionMonitor, ConnectionSnapshot, ProcessIdentity, Protocol,
};

fn own_identity() -> ProcessIdentity {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
    };
    let mut birth = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: pseudo-handle belongs to this process; initialized outputs live through the call.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .unwrap();
    }
    ProcessIdentity {
        pid: std::process::id(),
        started_at_100ns: Some(
            u64::from(birth.dwLowDateTime) | u64::from(birth.dwHighDateTime) << 32,
        ),
        name: "connection-fixture.exe".into(),
    }
}

#[test]
fn native_four_tables_show_owned_listeners_and_udp_endpoints_then_remove_closed_sockets() {
    let tcp4 = TcpListener::bind("127.0.0.1:0").unwrap();
    let tcp6 = TcpListener::bind("[::1]:0").unwrap();
    let udp4 = UdpSocket::bind("127.0.0.1:0").unwrap();
    let udp6 = UdpSocket::bind("[::1]:0").unwrap();
    let expected = [
        (Protocol::Tcp, tcp4.local_addr().unwrap()),
        (Protocol::Tcp, tcp6.local_addr().unwrap()),
        (Protocol::Udp, udp4.local_addr().unwrap()),
        (Protocol::Udp, udp6.local_addr().unwrap()),
    ];
    let target = own_identity();
    let snapshot = ConnectionSnapshot::query(17, 1, 1000, std::slice::from_ref(&target));
    assert!(snapshot.errors.is_empty(), "table query failed");
    assert!(
        !snapshot.truncated,
        "fixture requires a complete bounded table: processes={}, rows={}, bytes={}",
        snapshot.processes.len(),
        snapshot
            .processes
            .iter()
            .map(|process| process.rows.len())
            .sum::<usize>(),
        serde_json::to_vec(&snapshot).unwrap().len()
    );
    let owned = snapshot
        .processes
        .iter()
        .find(|process| process.identity.pid == std::process::id())
        .unwrap();
    assert!(owned.identity.started_at_100ns.is_some());
    assert!(
        owned
            .path
            .as_ref()
            .is_some_and(|path| path.to_ascii_lowercase().ends_with(".exe"))
    );
    let identity = owned.identity.clone();
    for (protocol, endpoint) in &expected {
        let row = owned
            .rows
            .iter()
            .find(|row| row.protocol == *protocol && row.local == *endpoint)
            .expect("owned endpoint missing");
        assert_eq!(row.remote_text(), "*:*");
        assert_eq!(
            row.state_text(),
            if *protocol == Protocol::Tcp {
                "LISTENING"
            } else {
                "-"
            }
        );
    }
    drop((tcp4, tcp6, udp4, udp6));
    let closed = ConnectionSnapshot::query(17, 2, 2000, &[target]);
    let owned = closed
        .processes
        .iter()
        .find(|process| process.identity == identity)
        .unwrap();
    assert!(
        owned
            .rows
            .iter()
            .all(|row| !expected.contains(&(row.protocol, row.local)))
    );
    println!(
        "owned PID {}: four local-only TCP/UDP IPv4/IPv6 endpoints observed and removed; lifetime retained",
        std::process::id()
    );
}

#[test]
fn background_connection_monitor_updates_quiet_targets_and_new_session_starts_empty() {
    use std::time::{Duration, Instant};
    let identity = own_identity();
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let endpoint = udp.local_addr().unwrap();
    let monitor = ConnectionMonitor::start(71);
    let started = Instant::now();
    monitor.observe(std::slice::from_ref(&identity));
    assert!(started.elapsed() < Duration::from_millis(100));
    let wait = |found: bool| {
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            if monitor.snapshot().is_some_and(|snapshot| {
                snapshot.processes.iter().any(|process| {
                    process.identity == identity
                        && process.rows.iter().any(|row| row.local == endpoint) == found
                })
            }) {
                return;
            }
            assert!(
                Instant::now() < until,
                "background connection snapshot did not advance"
            );
            std::thread::sleep(Duration::from_millis(25));
        }
    };
    wait(true);
    drop(udp);
    wait(false); // no new ETW/traffic/observe call is needed for closure.
    drop(monitor);
    let replacement = ConnectionMonitor::start(72);
    assert!(replacement.snapshot().is_none());
    replacement.observe(std::slice::from_ref(&identity));
    let until = Instant::now() + Duration::from_secs(6);
    while replacement.snapshot().is_none() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(replacement.snapshot().unwrap().session_id, 72);
}

#[test]
fn native_reader_rejects_wrong_birth_and_unknown_identity_instead_of_reported_zero() {
    let mut wrong = own_identity();
    wrong.started_at_100ns = wrong.started_at_100ns.map(|value| value + 1);
    let mut unknown = own_identity();
    unknown.started_at_100ns = None;
    for target in [wrong, unknown] {
        let snapshot = ConnectionSnapshot::query(91, 1, 1000, &[target]);
        let process = &snapshot.processes[0];
        assert!(process.identity.started_at_100ns.is_none());
        assert!(process.path.is_none());
        assert_eq!(
            process.rows,
            [] as [traffic_monitor_rs::process_monitor::ConnectionRow; 0]
        );
        assert!(
            process
                .path_error
                .as_ref()
                .unwrap()
                .operation
                .contains("identity")
        );
    }
}

#[test]
fn background_target_eviction_keeps_other_verified_members_complete() {
    use std::time::{Duration, Instant};
    let own = own_identity();
    let mut targets: Vec<_> = (100_000..100_513)
        .map(|pid| ProcessIdentity {
            pid,
            started_at_100ns: Some(1),
            name: "unobserved-fixture.exe".into(),
        })
        .collect();
    let omitted = targets[0].clone();
    targets.push(own.clone());
    let monitor = ConnectionMonitor::start(92);
    monitor.observe(&targets);
    let until = Instant::now() + Duration::from_secs(6);
    let snapshot = loop {
        if let Some(snapshot) = monitor.snapshot() {
            break snapshot;
        }
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(25));
    };
    assert_eq!(snapshot.processes.len(), 512);
    assert!(
        !snapshot
            .processes
            .iter()
            .any(|process| process.identity.pid == omitted.pid)
    );
    let verified = snapshot
        .processes
        .iter()
        .find(|process| process.identity == own)
        .unwrap();
    assert!(verified.rows_complete);
    assert!(!snapshot.truncated);
}
