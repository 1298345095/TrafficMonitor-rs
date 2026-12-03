use std::{collections::BTreeSet, sync::Arc};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsModel, ProcessSort},
    process_monitor::{
        CaptureState, ConnectionRow, ConnectionSnapshot, ProcessConnections, ProcessIdentity,
        ProcessSnapshot, ProcessTraffic, Protocol,
    },
};

fn identity(pid: u32, born: u64) -> ProcessIdentity {
    ProcessIdentity {
        pid,
        started_at_100ns: Some(born),
        name: "browser.exe".into(),
    }
}

#[test]
fn group_and_member_counts_are_derived_from_the_same_live_connection_rows() {
    let first = identity(40, 100);
    let second = identity(41, 200);
    let connection = ConnectionRow {
        protocol: Protocol::Tcp,
        local: "127.0.0.1:5000".parse().unwrap(),
        remote: Some("127.0.0.1:80".parse().unwrap()),
        tcp_state: Some(5),
    };
    let mut snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![first.clone(), second.clone()]
            .into_iter()
            .map(|identity| ProcessTraffic {
                identity,
                upload_bytes: 1,
                download_bytes: 0,
            })
            .collect(),
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            processes: vec![
                ProcessConnections {
                    identity: first.clone(),
                    path: Some("C:\\browser.exe".into()),
                    path_error: None,
                    rows: vec![connection],
                    rows_complete: true,
                },
                ProcessConnections {
                    identity: second.clone(),
                    path: Some("C:\\browser.exe".into()),
                    path_error: None,
                    rows: vec![],
                    rows_complete: true,
                },
            ],
            errors: vec![],
            truncated: false,
        })),
        ..ProcessSnapshot::idle()
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let expanded = BTreeSet::from(["browser.exe".into()]);
    let rows = model.rows(ProcessSort::Pid, false, &expanded);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].connection_count, Some(1));
    assert_eq!(rows[1].connection_count, Some(1));
    assert_eq!(rows[2].connection_count, Some(0));
    assert_eq!(model.connection_details(&first).unwrap().rows.len(), 1);
    assert_eq!(model.connection_details(&second).unwrap().rows.len(), 0);
    assert!(std::ptr::eq(
        model.connection_details(&first).unwrap(),
        &raw const snapshot.connections.as_ref().unwrap().processes[0]
    ));
    let previous = model.clone();
    // A connection closes without another traffic event: count and details both update.
    snapshot.sequence = 2;
    snapshot.processes.clear();
    let connections = Arc::make_mut(snapshot.connections.as_mut().unwrap());
    connections.sequence = 2;
    connections.processes[0].rows.clear();
    model.update(Some(&snapshot));
    assert_eq!(
        model.rows(ProcessSort::Pid, false, &expanded)[0].connection_count,
        Some(0)
    );
    assert_eq!(
        model.connection_details(&first).unwrap().rows,
        [] as [traffic_monitor_rs::process_monitor::ConnectionRow; 0]
    );
    assert_eq!(previous.connection_details(&first).unwrap().rows.len(), 1);
}

#[test]
fn unavailable_partial_stale_and_reused_lifetimes_never_inherit_a_connection_count() {
    let old = identity(40, 100);
    let current = identity(40, 200);
    let mut snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: old.clone(),
            upload_bytes: 1,
            download_bytes: 0,
        }],
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            processes: vec![ProcessConnections {
                identity: old.clone(),
                path: None,
                path_error: None,
                rows: vec![],
                rows_complete: true,
            }],
            errors: vec![],
            truncated: false,
        })),
        ..ProcessSnapshot::idle()
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    assert_eq!(
        model.rows(ProcessSort::Pid, false, &BTreeSet::new())[0].connection_count,
        Some(0)
    );
    snapshot.sequence = 2;
    snapshot.processes[0].identity = current.clone();
    Arc::make_mut(snapshot.connections.as_mut().unwrap()).processes[0].identity = current.clone();
    model.update(Some(&snapshot));
    assert!(model.connection_details(&old).is_none());
    assert!(model.connection_message(&old).contains("身份"));
    assert!(model.connection_details(&current).is_some());
    snapshot.sequence = 3;
    let connections = Arc::make_mut(snapshot.connections.as_mut().unwrap());
    connections.truncated = true;
    connections.processes[0].rows_complete = false;
    model.update(Some(&snapshot));
    assert!(
        model
            .rows(ProcessSort::Pid, false, &BTreeSet::new())
            .iter()
            .all(|row| row.connection_count.is_none())
    );
    assert!(model.connection_message(&current).contains("不完整"));
    assert!(model.connection_details(&current).is_some());
    snapshot.sequence = 4;
    snapshot.sampled_at_unix_ms = 9000;
    model.update(Some(&snapshot));
    assert!(model.connection_details(&current).is_none());
    assert!(model.connection_message(&current).contains("不可用"));
    model.update(None);
    assert!(model.connection_details(&current).is_none());
}

#[test]
fn endpoint_and_state_text_preserve_ipv6_scope_and_udp_has_no_tcp_state() {
    let tcp = ConnectionRow {
        protocol: Protocol::Tcp,
        local: "[fe80::1%12]:443".parse().unwrap(),
        remote: None,
        tcp_state: Some(2),
    };
    assert_eq!(tcp.local_text(), "[fe80::1%12]:443");
    assert_eq!(tcp.remote_text(), "*:*");
    assert_eq!(tcp.state_text(), "LISTENING");
    let udp = ConnectionRow {
        protocol: Protocol::Udp,
        local: "0.0.0.0:5353".parse().unwrap(),
        remote: None,
        tcp_state: Some(5),
    };
    assert_eq!(udp.state_text(), "-");
    let established = ConnectionRow {
        tcp_state: Some(5),
        ..tcp
    };
    assert_eq!(established.state_text(), "ESTABLISHED");
}

#[test]
fn one_untracked_or_inaccessible_member_does_not_turn_another_verified_zero_unavailable() {
    let first = identity(40, 100);
    let second = identity(41, 200);
    let mut model = ProcessDetailsModel::default();
    let snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: [first.clone(), second.clone()]
            .into_iter()
            .map(|identity| ProcessTraffic {
                identity,
                upload_bytes: 1,
                download_bytes: 0,
            })
            .collect(),
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            errors: vec![],
            truncated: true,
            processes: vec![ProcessConnections {
                identity: first.clone(),
                path: None,
                path_error: Some(traffic_monitor_rs::process_monitor::CaptureError {
                    operation: "QueryFullProcessImageNameW".into(),
                    windows_error: Some(5),
                    message: "access denied".into(),
                }),
                rows: vec![],
                rows_complete: true,
            }],
        })),
        ..ProcessSnapshot::idle()
    };
    model.update(Some(&snapshot));
    let rows = model.rows(
        ProcessSort::Pid,
        false,
        &BTreeSet::from(["browser.exe".into()]),
    );
    assert_eq!(rows[0].connection_count, None);
    assert_eq!(rows[1].connection_count, Some(0));
    assert_eq!(rows[2].connection_count, None);
    assert!(model.connection_message(&second).contains("目标超限"));
    assert!(
        model
            .connection_details(&first)
            .unwrap()
            .path_error
            .is_some()
    );
}

#[test]
fn global_query_failure_remains_diagnosable_without_any_member_result() {
    let process = identity(40, 100);
    let snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 1000,
            processes: vec![],
            truncated: false,
            errors: vec![traffic_monitor_rs::process_monitor::CaptureError {
                operation: "connection worker start".into(),
                windows_error: Some(8),
                message: "not enough memory".into(),
            }],
        })),
        ..ProcessSnapshot::idle()
    };
    let mut model = ProcessDetailsModel::default();
    model.update(Some(&snapshot));
    let message = model.connection_message(&process);
    assert!(message.contains("connection worker start"));
    assert!(message.contains('8'));
    assert!(message.contains("not enough memory"));
}
