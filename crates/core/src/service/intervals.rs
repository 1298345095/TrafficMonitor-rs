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

// Encoding borrows the queued intervals; delivery acknowledgement owns their removal.
// Keep the wire fields identical to the owned decoding type above.
#[derive(Serialize)]
struct IntervalBatchRef<'a> {
    refresh_ms: u32,
    lost_intervals: u64,
    snapshots: Vec<&'a ProcessSnapshot>,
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
            .map(|(snapshot, _)| snapshot)
            .collect::<Vec<_>>();
        let count = snapshots.len();
        let reply = serde_json::to_vec(&IntervalBatchRef {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_monitor::{ProcessIdentity, ProcessTraffic};

    fn snapshot(sequence: u64, name: String) -> ProcessSnapshot {
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.session_id = 7;
        snapshot.sequence = sequence;
        snapshot.processes.push(ProcessTraffic {
            identity: ProcessIdentity {
                pid: 12,
                started_at_100ns: Some(34),
                name: name.into(),
            },
            upload_bytes: 56,
            download_bytes: 78,
        });
        snapshot
    }

    #[test]
    fn borrowed_reply_preserves_the_owned_wire_format_and_pending_intervals() {
        let snapshots = vec![
            snapshot(1, "quoted\"\\\n进程.exe".into()),
            snapshot(2, "next.exe".into()),
        ];
        let mut mailbox = Mailbox::default();
        for snapshot in &snapshots {
            mailbox.push(snapshot.clone());
        }
        mailbox.lost = u64::MAX;
        let pending_bytes = mailbox.bytes;
        let expected = IntervalBatch {
            refresh_ms: u32::MAX,
            lost_intervals: u64::MAX,
            snapshots,
        };
        let (reply, count) = mailbox.reply(u32::MAX).unwrap();
        assert_eq!(reply, serde_json::to_vec(&expected).unwrap());
        assert_eq!(count, 2);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(decoded.refresh_ms, expected.refresh_ms);
        assert_eq!(decoded.lost_intervals, expected.lost_intervals);
        assert_eq!(decoded.snapshots, expected.snapshots);
        assert_eq!(mailbox.reply(u32::MAX).unwrap(), (reply, count));
        assert_eq!(mailbox.pending.len(), count);
        assert_eq!(mailbox.bytes, pending_bytes);
    }

    #[test]
    fn bounded_reply_acknowledges_only_the_encoded_prefix() {
        let mut mailbox = Mailbox::default();
        // Escaping doubles these characters; three intervals fit the mailbox,
        // while only two fit one frame.
        let name = "\"\\\n".repeat(MAX_MESSAGE / 16);
        for sequence in 1..=3 {
            mailbox.push(snapshot(sequence, name.clone()));
        }
        let (reply, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 2);
        assert!(reply.len() <= MAX_MESSAGE);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(
            decoded
                .snapshots
                .iter()
                .map(|s| s.sequence)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        // A completed interval arriving before acknowledgement must survive it.
        mailbox.push(snapshot(4, "new.exe".into()));
        mailbox.delivered(count);
        let (reply, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 2);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(
            decoded
                .snapshots
                .iter()
                .map(|s| s.sequence)
                .collect::<Vec<_>>(),
            [3, 4]
        );
        assert_eq!(decoded.lost_intervals, 0);
        mailbox.delivered(count);
        assert_eq!(mailbox.pending.len(), 0);
        assert_eq!(mailbox.bytes, 0);
    }
}
