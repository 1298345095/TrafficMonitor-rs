//! Session-scoped network measurements. Rates always use measured monotonic intervals.
mod attribution;
pub(crate) mod connections;
mod controller;
mod etw;
mod heartbeat;
pub(crate) use attribution::select_snapshot_with_diagnostics;
pub use attribution::{
    AttributionDiagnostics, AttributionFailure, NetworkInterface, NetworkTopology, RejectedFlow,
    select_snapshot,
};
pub use connections::{ConnectionMonitor, ConnectionRow, ConnectionSnapshot, ProcessConnections};
pub use controller::{
    CollectionStopReason, ProcessMonitorController, ProcessMonitorHandle, ProcessMonitorView,
};
pub use etw::{
    NetworkEventBytes, TcpCollector, TcpEventBytes, decode_network_event, decode_tcp_event,
};

use crate::monitor::NetworkSelection;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::{collections::BTreeMap, time::Duration};

pub const MAX_PROCESSES: usize = 512;
pub const MAX_FLOWS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Protocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowTraffic {
    pub identity: ProcessIdentity,
    pub protocol: Protocol,
    pub source: SocketAddr,
    pub destination: SocketAddr,
    pub interface_id: Option<u64>,
    pub upload_bytes: u64,
    pub download_bytes: u64,
}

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
    /// Age of the newest heartbeat actually received by the native ETW consumer.
    #[serde(default)]
    pub consumer_heartbeat_age_ms: Option<u64>,
    /// Native consumer thread, for correlated diagnostics and external debugger selection.
    #[serde(default)]
    pub consumer_thread_id: Option<u32>,
    pub processes: Vec<ProcessTraffic>,
    pub flows: Vec<FlowTraffic>,
    pub selection: NetworkSelection,
    pub effective_interfaces: Vec<u64>,
    pub unattributed_events: u64,
    /// Explicitly requested, bounded attribution inputs for this interval only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution_diagnostics: Option<AttributionDiagnostics>,
    /// Independent live system tables; never inferred from interval traffic flows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connections: Option<ConnectionSnapshot>,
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
            consumer_heartbeat_age_ms: None,
            consumer_thread_id: None,
            processes: Vec::new(),
            flows: Vec::new(),
            selection: NetworkSelection::Automatic,
            effective_interfaces: Vec::new(),
            unattributed_events: 0,
            attribution_diagnostics: None,
            connections: None,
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
    flows: BTreeMap<(ProcessIdentity, Protocol, SocketAddr, SocketAddr), (u64, u64)>,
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
            flows: BTreeMap::new(),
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
    pub fn record_network(&mut self, identity: ProcessIdentity, event: NetworkEventBytes) {
        let key = (
            identity.clone(),
            event.protocol,
            event.source,
            event.destination,
        );
        if self.flows.len() >= MAX_FLOWS && !self.flows.contains_key(&key) {
            self.overflowed = true;
            return;
        }
        let flow = self.flows.entry(key).or_default();
        match event.direction {
            Direction::Upload => flow.0 = flow.0.saturating_add(u64::from(event.bytes)),
            Direction::Download => flow.1 = flow.1.saturating_add(u64::from(event.bytes)),
        }
        self.record(TcpTraffic {
            identity,
            direction: event.direction,
            bytes: event.bytes,
        });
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
            consumer_heartbeat_age_ms: None,
            consumer_thread_id: None,
            flows: std::mem::take(&mut self.flows)
                .into_iter()
                .map(
                    |(
                        (identity, protocol, source, destination),
                        (upload_bytes, download_bytes),
                    )| FlowTraffic {
                        identity,
                        protocol,
                        source,
                        destination,
                        interface_id: None,
                        upload_bytes,
                        download_bytes,
                    },
                )
                .collect(),
            selection: NetworkSelection::All,
            effective_interfaces: Vec::new(),
            unattributed_events: 0,
            attribution_diagnostics: None,
            connections: None,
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
