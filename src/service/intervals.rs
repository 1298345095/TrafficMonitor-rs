//! Bounded transient delivery for an authenticated collection lease, never durable history.
use super::protocol::MAX_MESSAGE;
use crate::process_monitor::ProcessSnapshot;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, io};

pub(super) const MAX_INTERVALS: usize = 32;
const MAX_PENDING_BYTES: usize = 2 * MAX_MESSAGE;
// Batch JSON framing and integer fields always fit in this reserved space.
pub(super) const ENVELOPE_BYTES: usize = 256;

#[derive(Debug, Serialize, Deserialize)]
pub struct IntervalBatch {
    pub refresh_ms: u32,
    pub lost_intervals: u64,
    pub snapshots: Vec<ProcessSnapshot>,
}

#[derive(Default)]
pub(super) struct Mailbox {
    pending: VecDeque<(ProcessSnapshot, usize)>,
    bytes: usize,
    lost: u64,
    oversized: bool,
}
impl Mailbox {
    pub fn push(&mut self, snapshot: ProcessSnapshot) {
        let size = serde_json::to_vec(&snapshot).map_or(usize::MAX, |bytes| bytes.len() + 1);
        if size > MAX_MESSAGE - ENVELOPE_BYTES {
            self.lost = self.lost.saturating_add(1);
            self.oversized = true;
            return;
        }
        while self.pending.len() >= MAX_INTERVALS || self.bytes + size > MAX_PENDING_BYTES {
            if let Some((_, size)) = self.pending.pop_front() {
                self.bytes -= size;
                self.lost = self.lost.saturating_add(1);
            }
        }
        self.bytes += size;
        self.pending.push_back((snapshot, size));
    }
    pub fn reply(&self, refresh_ms: u32) -> io::Result<(Vec<u8>, usize)> {
        if self.oversized {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "completed interval exceeds frame limit",
            ));
        }
        let mut bytes = ENVELOPE_BYTES;
        let snapshots = self
            .pending
            .iter()
            .take_while(|(_, size)| {
                bytes += size;
                bytes <= MAX_MESSAGE
            })
            .map(|(snapshot, _)| snapshot.clone())
            .collect::<Vec<_>>();
        let count = snapshots.len();
        let reply = serde_json::to_vec(&IntervalBatch {
            refresh_ms,
            lost_intervals: self.lost,
            snapshots,
        })?;
        if reply.len() > MAX_MESSAGE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "interval batch exceeds frame limit",
            ));
        }
        Ok((reply, count))
    }
    pub fn delivered(&mut self, count: usize) {
        for (_, size) in self.pending.drain(..count) {
            self.bytes -= size;
        }
        self.lost = 0;
    }
}
