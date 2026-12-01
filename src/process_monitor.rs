//! Session-scoped network measurements. Rates always use measured monotonic intervals.
mod attribution;
pub(crate) mod connections;
mod controller;
pub use controller::ProcessRefreshStatus;
mod coordinator;
pub(crate) use coordinator::CaptureCollector;
mod etw;
pub mod fixture_provenance;
mod heartbeat;
pub(crate) mod tcp_fallback;
pub(crate) mod udp_fallback;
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
pub use tcp_fallback::{TcpCoverage, TcpFamily};
pub use udp_fallback::{FallbackReason, UdpCoverage};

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
    /// Capture progressed, but some received multicast has no provable interface.
    /// Rankings may show this interval's attributed flows with an explicit limitation.
    /// Complete-rate views and history must not treat this as Available.
    Partial,
    Interrupted,
    Failed,
}

impl CaptureState {
    #[must_use]
    pub const fn has_ranking_rates(self) -> bool {
        matches!(self, Self::Available | Self::Partial)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureError {
    pub operation: String,
    pub windows_error: Option<i32>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureMode {
    Owned,
    AttachedReadOnly,
    TcpEStats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachmentReason {
    NotRealTime,
    MissingSystemNetworkOrProcessEvents,
    HeartbeatUnverified,
    EstablishingBaseline,
    SessionChanged,
    SessionUnavailable,
    ConsumerProgressUnconfirmed,
}

/// Configuration is a prerequisite; observed schemas and consumer progress are separate evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSource {
    pub mode: CaptureMode,
    pub session_name: Option<String>,
    pub session_guid: Option<String>,
    /// None means the controller identity has not been proved (provider PID is not an owner).
    pub owner: Option<String>,
    pub configured_network: bool,
    /// Attached consumers report observed schemas separately from configured support.
    /// Owned capture does not populate this optional diagnostic summary.
    pub network_schemas: Vec<String>,
    pub heartbeat_verified: bool,
    pub unavailable: Option<AttachmentReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tcp: Option<TcpCoverage>,
}
impl CaptureSource {
    pub(crate) fn diagnostic_state(&self) -> Self {
        let mut state = self.clone();
        if let Some(tcp) = state.tcp.as_mut() {
            tcp.readable_connections = 0;
            tcp.baseline_connections = 0;
            tcp.unreadable_connections = 0;
            tcp.discarded_baselines = 0;
        }
        state
    }
    #[must_use]
    pub fn description(&self) -> String {
        use crate::localization as l10n;
        let mode = l10n::text(match self.mode {
            CaptureMode::Owned => "ui.owned_etw_session",
            CaptureMode::AttachedReadOnly => "ui.read_only_attached_etw_session",
            CaptureMode::TcpEStats => {
                return self.tcp.as_ref().map_or_else(
                    || {
                        l10n::text("ui.traditional_tcp_estats_counter_state_is_not_verified_yet")
                            .into()
                    },
                    TcpCoverage::description,
                );
            }
        });
        let owner = self
            .owner
            .as_deref()
            .unwrap_or_else(|| l10n::text("ui.owner_unknown"));
        let capability = l10n::text(if self.configured_network {
            "ui.configuration_supports_tcp_udp_ipv4_ipv6_and_process_events"
        } else {
            "ui.required_real_time_network_configuration_unavailable"
        });
        let health = l10n::text(match self.unavailable {
            Some(AttachmentReason::NotRealTime) => "ui.the_external_session_is_not_real_time",
            Some(AttachmentReason::MissingSystemNetworkOrProcessEvents) => {
                "ui.the_external_session_lacks_required_network_or_process_event_configuration"
            }
            Some(AttachmentReason::HeartbeatUnverified) => {
                "ui.same_consumer_heartbeat_unverified_process_traffic_unavailable"
            }
            Some(AttachmentReason::EstablishingBaseline) => {
                "ui.establishing_a_new_real_time_sampling_baseline"
            }
            Some(AttachmentReason::SessionChanged) => {
                "ui.the_external_session_changed_checking_again"
            }
            Some(AttachmentReason::SessionUnavailable) => {
                "ui.external_session_or_consumer_unavailable_capabilities_unknown"
            }
            Some(AttachmentReason::ConsumerProgressUnconfirmed) => {
                "ui.attached_consumer_progress_unconfirmed_reopening_this_consumer"
            }
            None if self.heartbeat_verified => "ui.same_consumer_heartbeat_verified",
            None => "ui.verifying_same_consumer_heartbeat",
        });
        if self.mode == CaptureMode::Owned {
            return l10n::format(
                "ui.message",
                &[
                    mode,
                    self.session_name.as_deref().unwrap_or("-"),
                    owner,
                    capability,
                    health,
                ],
            );
        }
        let observed = if self.network_schemas.is_empty() {
            l10n::text("ui.no_network_records_observed_yet").to_owned()
        } else {
            self.network_schemas.join(", ")
        };
        l10n::format(
            "ui.observed",
            &[
                mode,
                self.session_name.as_deref().unwrap_or("-"),
                owner,
                capability,
                health,
                &observed,
            ],
        )
    }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capture_source: Option<CaptureSource>,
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
            capture_source: None,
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

type FlowKey = (
    ProcessIdentity,
    Protocol,
    SocketAddr,
    SocketAddr,
    Option<u64>,
);

/// The network event-to-snapshot boundary used by the service collector.
pub struct TcpSampler {
    session_id: u64,
    sequence: u64,
    previous: Duration,
    rows: BTreeMap<ProcessIdentity, (u64, u64)>,
    overflowed: bool,
    flows: BTreeMap<FlowKey, (u64, u64)>,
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
            None,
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
    /// Counter polling can produce a delta larger than one ETW event's u32 payload.
    pub(crate) fn record_flow(&mut self, traffic: FlowTraffic) {
        let key = (
            traffic.identity.clone(),
            traffic.protocol,
            traffic.source,
            traffic.destination,
            traffic.interface_id,
        );
        if (self.flows.len() >= MAX_FLOWS && !self.flows.contains_key(&key))
            || (self.rows.len() >= MAX_PROCESSES && !self.rows.contains_key(&traffic.identity))
        {
            self.overflowed = true;
            return;
        }
        let flow = self.flows.entry(key).or_default();
        let row = self.rows.entry(traffic.identity).or_default();
        if let (Some(flow_up), Some(flow_down), Some(up), Some(down)) = (
            flow.0.checked_add(traffic.upload_bytes),
            flow.1.checked_add(traffic.download_bytes),
            row.0.checked_add(traffic.upload_bytes),
            row.1.checked_add(traffic.download_bytes),
        ) {
            *flow = (flow_up, flow_down);
            *row = (up, down);
        } else {
            self.overflowed = true;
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
            consumer_heartbeat_age_ms: None,
            consumer_thread_id: None,
            capture_source: None,
            flows: std::mem::take(&mut self.flows)
                .into_iter()
                .map(
                    |(
                        (identity, protocol, source, destination, interface_id),
                        (upload_bytes, download_bytes),
                    )| FlowTraffic {
                        identity,
                        protocol,
                        source,
                        destination,
                        interface_id,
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
