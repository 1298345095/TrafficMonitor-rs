//! Per-connection collection demand, selection fences and transient interval ownership.
use super::intervals::Mailbox;
use crate::{
    network::NetworkSelection,
    process_monitor::{
        CaptureState, NetworkTopology, ProcessSnapshot, select_snapshot,
        select_snapshot_with_diagnostics,
    },
};
use std::io;

pub(super) struct CollectionLease {
    intervals: Mailbox,
    refresh_ms: u32,
    requested: bool,
    selection: NetworkSelection,
    after_sequence: Option<(u64, u64)>,
}

impl Default for CollectionLease {
    fn default() -> Self {
        Self {
            intervals: Mailbox::default(),
            refresh_ms: 500,
            requested: false,
            selection: NetworkSelection::Automatic,
            after_sequence: None,
        }
    }
}

impl CollectionLease {
    pub(super) fn requested(&self) -> bool {
        self.requested
    }

    pub(super) fn selection(&self) -> NetworkSelection {
        self.selection
    }

    pub(super) fn refresh_ms(&self) -> u32 {
        self.refresh_ms
    }

    pub(super) fn set_refresh_ms(&mut self, refresh_ms: u32) {
        self.refresh_ms = refresh_ms;
    }

    pub(super) fn request_collection(
        &mut self,
        requested: bool,
        snapshot: &ProcessSnapshot,
        topology: Option<&NetworkTopology>,
    ) {
        if !requested {
            self.requested = false;
            self.intervals = Mailbox::default();
            return;
        }
        let new_request = !self.requested;
        if new_request {
            let session = snapshot.session_id;
            let sequence = snapshot.sequence;
            // A selection can be acknowledged before collection is requested.
            // Acquiring its lease must retain the crossing interval's existing fence.
            let fence = match self.after_sequence {
                Some((pending_session, pending_sequence)) if pending_session == session => {
                    pending_sequence.max(sequence)
                }
                _ => sequence,
            };
            self.after_sequence = Some((session, fence));
        }
        self.requested = true;
        if new_request && snapshot.session_id != 0 {
            let (view, _) = self.projection(snapshot, topology, false);
            self.intervals.push(view);
        }
    }

    /// Returns whether the lease changed, so its fixture owner can invalidate evidence.
    pub(super) fn select_network(
        &mut self,
        selection: NetworkSelection,
        changed: bool,
        snapshot: &ProcessSnapshot,
        topology: Option<&NetworkTopology>,
    ) -> bool {
        if selection == self.selection && !changed {
            return false;
        }
        self.selection = selection;
        self.intervals = Mailbox::default();
        self.after_sequence = Some((snapshot.session_id, snapshot.sequence.saturating_add(1)));
        if self.requested {
            let (view, _) = self.projection(snapshot, topology, false);
            self.intervals.push(view);
        }
        true
    }

    pub(super) fn enqueue(&mut self, snapshot: ProcessSnapshot) {
        self.intervals.push(snapshot);
    }

    pub(super) fn interval_reply(&self, refresh_ms: u32) -> io::Result<(Vec<u8>, usize)> {
        self.intervals.reply(refresh_ms)
    }

    pub(super) fn intervals_sending(&mut self, count: usize) {
        self.intervals.sending(count);
    }

    pub(super) fn intervals_delivered(&mut self) {
        self.intervals.delivered();
    }

    // Both ordinary replies and fixture evidence use this exact lease/selection boundary.
    pub(super) fn projection(
        &self,
        raw: &ProcessSnapshot,
        topology: Option<&NetworkTopology>,
        diagnostics: bool,
    ) -> (ProcessSnapshot, bool) {
        let mut snapshot = if self.requested {
            raw.clone()
        } else {
            ProcessSnapshot::idle()
        };
        let mut fenced = false;
        if self.requested {
            if let Some(topology) = topology {
                snapshot = if diagnostics {
                    select_snapshot_with_diagnostics(snapshot, self.selection, topology)
                } else {
                    select_snapshot(snapshot, self.selection, topology)
                };
            }
            if snapshot.state != CaptureState::Failed
                && self.after_sequence.is_some_and(|(session, sequence)| {
                    snapshot.session_id == session && snapshot.sequence <= sequence
                })
            {
                fenced = true;
                snapshot.state = CaptureState::Starting;
                snapshot.error = None;
                snapshot.processes.clear();
                snapshot.flows.clear();
                snapshot.connections = None;
                snapshot.attribution_diagnostics = None;
                snapshot.interval_ns = 0;
            }
            snapshot.selection = self.selection;
        }
        if snapshot.state != CaptureState::Available {
            snapshot.connections = None;
        }
        (snapshot, fenced)
    }
}

#[cfg(test)]
mod tests;
