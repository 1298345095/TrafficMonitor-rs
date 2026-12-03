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
    // The encoded reply owns these intervals while a write is pending. Some may
    // leave the bounded queue before that write completes; only the rest are acked.
    sending: Option<usize>,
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
                if let Some(remaining) = self.sending.as_mut().filter(|count| **count > 0) {
                    *remaining -= 1;
                } else {
                    self.lost = self.lost.saturating_add(1);
                }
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
    pub fn sending(&mut self, count: usize) {
        debug_assert!(self.sending.is_none());
        debug_assert!(count <= self.pending.len());
        self.sending = Some(count);
        // This loss count is now owned by the encoded reply. New losses belong
        // to the next reply, including when the current frame contains no rows.
        self.lost = 0;
    }
    pub fn delivered(&mut self) {
        if let Some(remaining) = self.sending.take() {
            for (_, size) in self.pending.drain(..remaining) {
                self.bytes -= size;
            }
        }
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
                name,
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
            decoded.snapshots.iter().map(|s| s.sequence).collect::<Vec<_>>(),
            [1, 2]
        );
        mailbox.sending(count);
        // A completed interval arriving before acknowledgement must survive it.
        mailbox.push(snapshot(4, "new.exe".into()));
        mailbox.delivered();
        let (reply, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 2);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(
            decoded.snapshots.iter().map(|s| s.sequence).collect::<Vec<_>>(),
            [3, 4]
        );
        assert_eq!(decoded.lost_intervals, 0);
        mailbox.sending(count);
        mailbox.delivered();
        assert_eq!(mailbox.pending.len(), 0);
        assert_eq!(mailbox.bytes, 0);
    }

    fn sequences(mailbox: &Mailbox) -> Vec<u64> {
        mailbox.pending.iter().map(|(item, _)| item.sequence).collect()
    }

    #[test]
    fn an_empty_pending_reply_preserves_intervals_arriving_before_completion() {
        let mut mailbox = Mailbox {
            lost: 7,
            ..Mailbox::default()
        };
        let (reply, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 0);
        mailbox.sending(count);
        assert_eq!(mailbox.sending, Some(0));
        mailbox.push(snapshot(1, "new.exe".into()));
        mailbox.delivered();
        assert_eq!(sequences(&mailbox), [1]);
        assert_eq!(mailbox.lost, 0);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert!(decoded.snapshots.is_empty());
        assert_eq!(decoded.lost_intervals, 7);
    }

    #[test]
    fn pending_write_acknowledges_only_the_original_prefix_still_in_the_queue() {
        let mut mailbox = Mailbox::default();
        for sequence in 1..=32 {
            mailbox.push(snapshot(sequence, "old.exe".into()));
        }
        let (reply, count) = mailbox.reply(500).unwrap();
        mailbox.sending(count);
        for sequence in 33..=37 {
            mailbox.push(snapshot(sequence, "new.exe".into()));
        }
        assert_eq!(mailbox.pending.len(), MAX_INTERVALS);
        mailbox.delivered();
        assert_eq!(sequences(&mailbox), (33..=37).collect::<Vec<_>>());
        assert_eq!(mailbox.lost, 0);
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(decoded.snapshots.len(), 32);
        assert_eq!(decoded.snapshots.first().unwrap().sequence, 1);
        assert_eq!(decoded.snapshots.last().unwrap().sequence, 32);
        assert_eq!(
            mailbox.bytes,
            mailbox.pending.iter().map(|(_, size)| size).sum::<usize>()
        );
    }

    #[test]
    fn pending_write_keeps_new_losses_after_the_entire_encoded_prefix_is_evicted() {
        let mut mailbox = Mailbox::default();
        for sequence in 1..=35 {
            mailbox.push(snapshot(sequence, "old.exe".into()));
        }
        let (reply, count) = mailbox.reply(500).unwrap();
        mailbox.sending(count);
        for sequence in 36..=75 {
            mailbox.push(snapshot(sequence, "new.exe".into()));
        }
        assert_eq!(mailbox.sending, Some(0));
        mailbox.delivered();
        assert_eq!(sequences(&mailbox), (44..=75).collect::<Vec<_>>());
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(decoded.lost_intervals, 3);
        assert_eq!(decoded.snapshots.first().unwrap().sequence, 4);
        assert_eq!(decoded.snapshots.last().unwrap().sequence, 35);
        let (next, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 32);
        let next: IntervalBatch = serde_json::from_slice(&next).unwrap();
        assert_eq!(next.lost_intervals, 8);
    }

    #[test]
    fn byte_budget_evictions_distinguish_encoded_intervals_from_unsent_intervals() {
        let mut mailbox = Mailbox::default();
        let name = "\"\\\n".repeat(MAX_MESSAGE / 16);
        for sequence in 1..=3 {
            mailbox.push(snapshot(sequence, name.clone()));
        }
        let (reply, count) = mailbox.reply(500).unwrap();
        assert_eq!(count, 2);
        mailbox.sending(count);
        for sequence in 4..=8 {
            mailbox.push(snapshot(sequence, name.clone()));
            assert!(mailbox.bytes <= MAX_PENDING_BYTES);
        }
        mailbox.delivered();
        assert_eq!(sequences(&mailbox), (4..=8).collect::<Vec<_>>());
        assert_eq!(mailbox.lost, 1);
        assert_eq!(
            mailbox.bytes,
            mailbox.pending.iter().map(|(_, size)| size).sum::<usize>()
        );
        let decoded: IntervalBatch = serde_json::from_slice(&reply).unwrap();
        assert_eq!(
            decoded.snapshots.iter().map(|s| s.sequence).collect::<Vec<_>>(),
            [1, 2]
        );
    }
}
