//! Snapshot limits shared by the client boundary and per-lease delivery.
use super::protocol::MAX_MESSAGE;
use crate::process_monitor::{MAX_FLOWS, MAX_PROCESSES, ProcessSnapshot};
use std::io;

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
        connections.limit_bytes(budget);
        if serde_json::to_vec(&connections)
            .map_err(io::Error::other)?
            .len()
            <= budget
        {
            snapshot.connections = Some(connections);
        }
    }
    Ok(())
}
