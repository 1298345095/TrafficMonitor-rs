//! Snapshot limits shared by the client boundary and per-lease delivery.
use super::protocol::MAX_MESSAGE;
use crate::process_monitor::{MAX_FLOWS, MAX_PROCESSES, ProcessSnapshot};
use std::{io, sync::Arc};

pub(super) const SNAPSHOT_ENVELOPE_BYTES: usize = 32;

pub(super) fn validate_snapshot(snapshot: &ProcessSnapshot) -> io::Result<()> {
    if snapshot.processes.len() > MAX_PROCESSES
        || snapshot
            .connections
            .as_ref()
            .is_some_and(|connections| !connections.within_limits())
        || snapshot.flows.len() > MAX_FLOWS
        || snapshot
            .attribution_diagnostics
            .as_ref()
            .is_some_and(|evidence| !evidence.within_limits())
        || snapshot
            .processes
            .iter()
            .any(|row| row.identity.name.chars().count() > 256)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "TCP snapshot limits exceeded",
        ));
    }
    Ok(())
}

pub(super) fn limit_connections(
    snapshot: &mut ProcessSnapshot,
    envelope_bytes: usize,
) -> io::Result<()> {
    if let Some(mut connections) = snapshot.connections.take() {
        // Reserve actual escaped traffic/diagnostic bytes and this caller's envelope.
        // Dropping table rows never changes traffic or claims a complete count.
        let base = serde_json::to_vec(snapshot).map_err(io::Error::other)?;
        let budget = MAX_MESSAGE
            .saturating_sub(base.len() + envelope_bytes)
            .min(crate::process_monitor::connections::MAX_CONNECTION_BYTES);
        if serde_json::to_vec(&connections)
            .map_err(io::Error::other)?
            .len()
            > budget
        {
            // Ordinary leases share the unchanged table. A smaller frame budget
            // trims only this reply's copy, leaving other leases and the source intact.
            Arc::make_mut(&mut connections).limit_bytes(budget);
            if serde_json::to_vec(&connections)
                .map_err(io::Error::other)?
                .len()
                > budget
            {
                return Ok(());
            }
        }
        snapshot.connections = Some(connections);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        process_monitor::{
            CaptureState, ConnectionRow, ConnectionSnapshot, FlowTraffic, ProcessConnections,
            ProcessIdentity, ProcessTraffic, Protocol,
        },
        service::{intervals, lease::CollectionLease},
    };

    fn snapshot() -> ProcessSnapshot {
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "worker\"\\😀.exe".into(),
        };
        let connection = ConnectionRow {
            protocol: Protocol::Tcp,
            local: "192.0.2.1:5000".parse().unwrap(),
            remote: Some("203.0.113.2:443".parse().unwrap()),
            tcp_state: Some(5),
        };
        ProcessSnapshot {
            session_id: 7,
            sequence: 2,
            sampled_at_unix_ms: 1000,
            interval_ns: 100_000_000,
            state: CaptureState::Available,
            processes: vec![ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: 100,
                download_bytes: 200,
            }],
            flows: vec![FlowTraffic {
                identity: identity.clone(),
                protocol: Protocol::Tcp,
                source: connection.local,
                destination: connection.remote.unwrap(),
                interface_id: None,
                upload_bytes: 100,
                download_bytes: 200,
            }],
            connections: Some(Arc::new(ConnectionSnapshot {
                session_id: 7,
                sequence: 1,
                sampled_at_unix_ms: 1000,
                processes: vec![ProcessConnections {
                    identity,
                    path: Some("C:\\fixture\\\"worker\".exe".into()),
                    path_error: None,
                    rows: vec![connection; 16],
                    rows_complete: true,
                }],
                errors: Vec::new(),
                truncated: false,
            })),
            ..ProcessSnapshot::idle()
        }
    }

    fn requested_lease() -> CollectionLease {
        let mut lease = CollectionLease::default();
        lease.request_collection(true, &ProcessSnapshot::idle(), None);
        lease
    }

    fn envelope_for(snapshot: &ProcessSnapshot, table_budget: usize) -> usize {
        let mut base = snapshot.clone();
        base.connections = None;
        MAX_MESSAGE - serde_json::to_vec(&base).unwrap().len() - table_budget
    }

    #[test]
    fn ordinary_snapshot_and_interval_leases_share_the_original_table() {
        let source = snapshot();
        let original = source.connections.as_ref().unwrap();
        for envelope in [
            SNAPSHOT_ENVELOPE_BYTES,
            SNAPSHOT_ENVELOPE_BYTES + intervals::ENVELOPE_BYTES,
        ] {
            let (mut view, fenced) = requested_lease().projection(&source, None, false);
            assert!(!fenced);
            assert!(Arc::ptr_eq(original, view.connections.as_ref().unwrap()));
            limit_connections(&mut view, envelope).unwrap();
            assert!(Arc::ptr_eq(original, view.connections.as_ref().unwrap()));
            assert_eq!(view, source);
            validate_snapshot(&view).unwrap();
        }
    }

    #[test]
    fn a_smaller_frame_budget_trims_only_its_lease_copy() {
        let source = snapshot();
        let original = source.connections.as_ref().unwrap();
        let (mut limited, _) = requested_lease().projection(&source, None, false);
        let (other, _) = requested_lease().projection(&source, None, false);
        let budget = serde_json::to_vec(original).unwrap().len() / 2;
        let envelope = envelope_for(&limited, budget);
        limit_connections(&mut limited, envelope).unwrap();
        let trimmed = limited.connections.as_ref().unwrap();
        assert!(!Arc::ptr_eq(original, trimmed));
        assert!(trimmed.truncated);
        assert!(!trimmed.processes[0].rows_complete);
        assert!(trimmed.processes[0].rows.len() < original.processes[0].rows.len());
        assert!(serde_json::to_vec(trimmed).unwrap().len() <= budget);
        assert_eq!(limited.processes, source.processes);
        assert_eq!(limited.flows, source.flows);
        assert!(Arc::ptr_eq(original, other.connections.as_ref().unwrap()));
        assert_eq!(other, source);
        assert!(!original.truncated);
        assert!(original.processes[0].rows_complete);
        assert_eq!(original.processes[0].rows.len(), 16);
        validate_snapshot(&limited).unwrap();
    }

    #[test]
    fn a_frame_without_table_space_keeps_traffic_and_other_readers_intact() {
        let source = snapshot();
        let (mut limited, _) = requested_lease().projection(&source, None, false);
        let envelope = envelope_for(&limited, 0);
        limit_connections(&mut limited, envelope).unwrap();
        assert!(limited.connections.is_none());
        assert_eq!(limited.processes, source.processes);
        assert_eq!(limited.flows, source.flows);
        let original = source.connections.as_ref().unwrap();
        assert!(!original.truncated);
        assert_eq!(original.processes[0].rows.len(), 16);
        validate_snapshot(&limited).unwrap();
    }

    #[test]
    fn shared_connections_keep_the_owned_table_json_format() {
        #[derive(serde::Serialize)]
        struct LegacyWire<'a> {
            #[serde(flatten)]
            snapshot: &'a ProcessSnapshot,
            connections: &'a ConnectionSnapshot,
        }

        let source = snapshot();
        let mut base = source.clone();
        base.connections = None;
        let legacy = serde_json::to_vec(&LegacyWire {
            snapshot: &base,
            connections: source.connections.as_deref().unwrap(),
        })
        .unwrap();
        assert_eq!(serde_json::to_vec(&source).unwrap(), legacy);
        let received: ProcessSnapshot = serde_json::from_slice(&legacy).unwrap();
        assert_eq!(received, source);
        validate_snapshot(&received).unwrap();
        let omitted = serde_json::to_value(&base).unwrap();
        assert!(omitted.get("connections").is_none());
        let received: ProcessSnapshot = serde_json::from_value(omitted).unwrap();
        assert!(received.connections.is_none());
    }
}
