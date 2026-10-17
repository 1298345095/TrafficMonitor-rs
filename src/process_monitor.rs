//! Session-scoped TCP measurements. Rates always use measured monotonic intervals.
mod controller;
mod etw;
pub use controller::{
    CollectionStopReason, ProcessMonitorController, ProcessMonitorHandle, ProcessMonitorView,
};
pub use etw::{TcpCollector, TcpEventBytes, decode_tcp_event};

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Duration};

pub const MAX_PROCESSES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ProcessIdentity {
    pub pid: u32,
    /// Windows creation FILETIME, when the process can still be identified.
    pub started_at_100ns: Option<u64>,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Upload,
    Download,
}

#[derive(Debug, Clone)]
pub struct TcpTraffic {
    pub identity: ProcessIdentity,
    pub direction: Direction,
    pub bytes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureState {
    Idle,
    Starting,
    Available,
    Interrupted,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureError {
    pub operation: String,
    pub windows_error: Option<i32>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessTraffic {
    pub identity: ProcessIdentity,
    pub upload_bytes: u64,
    pub download_bytes: u64,
}
impl ProcessTraffic {
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "display rates are approximate floating point values"
    )]
    pub fn upload_bytes_per_second(&self, interval_ns: u64) -> Option<f64> {
        (interval_ns > 0).then(|| self.upload_bytes as f64 * 1_000_000_000.0 / interval_ns as f64)
    }
    #[must_use]
    #[allow(
        clippy::cast_precision_loss,
        reason = "display rates are approximate floating point values"
    )]
    pub fn download_bytes_per_second(&self, interval_ns: u64) -> Option<f64> {
        (interval_ns > 0).then(|| self.download_bytes as f64 * 1_000_000_000.0 / interval_ns as f64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessSnapshot {
    pub session_id: u64,
    pub sequence: u64,
    pub sampled_at_unix_ms: u64,
    pub interval_ns: u64,
    pub state: CaptureState,
    pub error: Option<CaptureError>,
    pub events_lost: u64,
    pub buffers_lost: u64,
    pub processes: Vec<ProcessTraffic>,
}
impl ProcessSnapshot {
    #[must_use]
    pub fn idle() -> Self {
        Self {
            session_id: 0,
            sequence: 0,
            sampled_at_unix_ms: 0,
            interval_ns: 0,
            state: CaptureState::Idle,
            error: None,
            events_lost: 0,
            buffers_lost: 0,
            processes: Vec::new(),
        }
    }
}

/// The TCP event-to-snapshot boundary used by the service collector.
pub struct TcpSampler {
    session_id: u64,
    sequence: u64,
    previous: Duration,
    rows: BTreeMap<ProcessIdentity, (u64, u64)>,
    overflowed: bool,
}
impl TcpSampler {
    #[must_use]
    pub fn new(session_id: u64) -> Self {
        Self {
            session_id,
            sequence: 0,
            previous: Duration::ZERO,
            rows: BTreeMap::new(),
            overflowed: false,
        }
    }
    pub fn record(&mut self, traffic: TcpTraffic) {
        if self.rows.len() >= MAX_PROCESSES && !self.rows.contains_key(&traffic.identity) {
            self.overflowed = true;
            return;
        }
        let row = self.rows.entry(traffic.identity).or_default();
        match traffic.direction {
            Direction::Upload => row.0 = row.0.saturating_add(u64::from(traffic.bytes)),
            Direction::Download => row.1 = row.1.saturating_add(u64::from(traffic.bytes)),
        }
    }
    #[must_use]
    pub fn sample(&mut self, elapsed: Duration, unix_ms: u64) -> ProcessSnapshot {
        let interval = elapsed.checked_sub(self.previous).unwrap_or_default();
        self.previous = elapsed;
        self.sequence += 1;
        let interrupted = self.overflowed || interval.is_zero();
        self.overflowed = false;
        ProcessSnapshot {
            session_id: self.session_id,
            sequence: self.sequence,
            sampled_at_unix_ms: unix_ms,
            interval_ns: u64::try_from(interval.as_nanos()).unwrap_or(u64::MAX),
            state: if interrupted {
                CaptureState::Interrupted
            } else {
                CaptureState::Available
            },
            error: interrupted.then(|| CaptureError {
                operation: "sample".into(),
                windows_error: None,
                message: "TCP snapshot capacity exceeded or sampling clock did not advance".into(),
            }),
            events_lost: 0,
            buffers_lost: 0,
            processes: std::mem::take(&mut self.rows)
                .into_iter()
                .map(
                    |(identity, (upload_bytes, download_bytes))| ProcessTraffic {
                        identity,
                        upload_bytes,
                        download_bytes,
                    },
                )
                .collect(),
        }
    }
}
