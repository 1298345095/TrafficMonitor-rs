//! Explicit, bounded fixture evidence; never a second collector or ordinary snapshot field.
use super::{
    CaptureState, NetworkEventBytes, NetworkTopology, ProcessIdentity, ProcessSnapshot, Protocol,
    select_snapshot_with_diagnostics,
};
use crate::network::NetworkSelection;
use serde::{Deserialize, Serialize};
use std::{
    io,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows_time::DateTime;

pub const MAX_RECORDS: usize = 1024;
pub const MAX_BUCKETS: usize = 48;
pub const MAX_RECEIPT_BYTES: usize = 896 * 1024;
pub const MAX_REQUEST_BYTES: usize = 4096;
pub const WINDOW_SECONDS: u64 = 45;
#[derive(Debug, Serialize, Deserialize)]
pub enum FixtureCommand {
    Boundary,
    Arm(FixtureConfig),
    Read,
    Stop,
}
pub type FixtureReply = Result<Option<FixtureReceipt>, String>;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureBoundary {
    pub requested: bool,
    pub selection: NetworkSelection,
    pub fenced: bool,
    pub state: CaptureState,
    pub session_id: u64,
    pub sequence: u64,
    pub interval_ns: u64,
    pub source_mode: Option<super::CaptureMode>,
    pub consumer_thread_id: Option<u32>,
    pub heartbeat_age_ms: Option<u64>,
    pub native_source_ready: bool,
}
impl FixtureBoundary {
    #[must_use]
    pub fn ready(&self) -> bool {
        self.requested
            && !self.fenced
            && self.state == CaptureState::Available
            && self.interval_ns > 0
            && self.native_source_ready
            && self.source_mode.is_some_and(|mode| {
                matches!(
                    mode,
                    super::CaptureMode::Owned | super::CaptureMode::AttachedReadOnly
                )
            })
            && self.consumer_thread_id.is_some_and(|tid| tid != 0)
            && self.heartbeat_age_ms.is_some_and(|age| age < 10000)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureTarget {
    pub pid: u32,
    pub birth_filetime: u64,
    pub protocol: Protocol,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    /// A reference only. Coordinator must independently prove isolation of this exact transport.
    pub mapping_receipt_sha256: Option<String>,
}
impl FixtureTarget {
    fn matches(&self, identity: &ProcessIdentity, event: NetworkEventBytes) -> bool {
        identity.pid == self.pid
            && identity.started_at_100ns == Some(self.birth_filetime)
            && event.protocol == self.protocol
            && ((event.source == self.local && event.destination == self.remote)
                || (event.source == self.remote && event.destination == self.local))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureConfig {
    pub run_token: String,
    pub selection: NetworkSelection,
    pub targets: Vec<FixtureTarget>,
}
fn hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}
#[must_use]
pub fn fixture_endpoint_is_valid(address: SocketAddr) -> bool {
    address.port() != 0
        && !address.ip().is_loopback()
        && !address.ip().is_unspecified()
        && !address.ip().is_multicast()
        && !matches!(address.ip(),std::net::IpAddr::V4(ip) if ip.is_broadcast())
        && !matches!(address.ip(),std::net::IpAddr::V6(ip) if ip.to_ipv4_mapped().is_some_and(|ip|ip.is_loopback()||ip.is_unspecified()||ip.is_multicast()||ip.is_broadcast()))
}
impl FixtureConfig {
    /// # Errors
    /// Rejects wildcard/loopback endpoints, unpinned lifetimes and unreferenced extra mappings.
    pub fn validate(&self, owner_pid: u32, owner_birth: u64) -> io::Result<()> {
        if !hex(&self.run_token, 32)
            || self.targets.is_empty()
            || self.targets.len() > 4
            || self.targets[0].pid != owner_pid
            || self.targets[0].birth_filetime != owner_birth
            || self.targets.iter().enumerate().any(|(index, target)| {
                target.pid == 0
                    || target.birth_filetime == 0
                    || !fixture_endpoint_is_valid(target.local)
                    || !fixture_endpoint_is_valid(target.remote)
                    || target.local.is_ipv4() != target.remote.is_ipv4()
                    || (index > 0
                        && !target
                            .mapping_receipt_sha256
                            .as_ref()
                            .is_some_and(|value| hex(value, 64)))
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid exact fixture scope",
            ));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NumericProperty {
    pub value: Option<u64>,
    pub width_bytes: Option<u8>,
    pub windows_error: Option<u32>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Accounting {
    SentToSampler,
    ExcludedCopyOrRetransmit,
    AttachmentNotReady,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SourceRecord {
    pub consumer_thread_id: u32,
    pub session_id: u64,
    pub sequence: u64,
    pub provider: String,
    pub opcode: u8,
    pub version: u8,
    pub native_filetime_100ns: i64,
    pub payload_pid: u32,
    pub birth_filetime: u64,
    pub size: u32,
    pub protocol: Protocol,
    pub source: SocketAddr,
    pub destination: SocketAddr,
    pub connid: NumericProperty,
    pub seqnum: NumericProperty,
    pub accounting: Accounting,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureFlow {
    pub pid: u32,
    pub birth_filetime: u64,
    pub protocol: Protocol,
    pub source: SocketAddr,
    pub destination: SocketAddr,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub interface_id: Option<u64>,
    pub attribution: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureBucket {
    pub lease_fenced: bool,
    pub consumer_thread_id: Option<u32>,
    pub source_mode: super::CaptureMode,
    pub topology: Option<NetworkTopology>,
    pub topology_omitted_interfaces: usize,
    pub session_id: u64,
    pub sequence: u64,
    pub interval_ns: u64,
    pub selected_interval_ns: u64,
    pub state: CaptureState,
    pub fixture_state: CaptureState,
    pub service_unattributed_events: u64,
    pub events_lost: u64,
    pub buffers_lost: u64,
    pub flows: Vec<FixtureFlow>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FixtureReceipt {
    pub config: FixtureConfig,
    pub start_filetime_100ns: i64,
    pub timestamp_semantics: String,
    pub coverage_note: String,
    pub stop_reason: Option<String>,
    pub omitted_at_least: u64,
    pub schema_error_windows: Option<i32>,
    pub complete: bool,
    pub records: Vec<SourceRecord>,
    pub buckets: Vec<FixtureBucket>,
}
struct Window {
    started: Instant,
    receipt: FixtureReceipt,
}
#[derive(Clone, Default)]
pub struct FixtureHandle(Arc<Mutex<Option<Window>>>);
impl FixtureHandle {
    /// # Errors
    /// Rejects a concurrent window or a scope not bound to the requesting pipe lifetime.
    pub(crate) fn arm(&self, config: FixtureConfig, pid: u32, birth: u64) -> io::Result<()> {
        config.validate(pid, birth)?;
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if slot.is_some() {
            return Err(io::Error::other("fixture window already used"));
        }
        *slot=Some(Window { started:Instant::now(), receipt:FixtureReceipt {
            config, start_filetime_100ns:filetime_now(),
            timestamp_semantics:"ProcessTrace default converted FILETIME; 100ns since 1601; RAW_TIMESTAMP absent; not original QPC ticks".into(),
            coverage_note:"Complete means retained matched records are sealed without caps/loss; not proof all workload events were delivered. Only explicit local-address topology is returned; classification used the original stored table.".into(),
            stop_reason:None, omitted_at_least:0, schema_error_windows:None, complete:false, records:Vec::new(),buckets:Vec::new(),
        }});
        Ok(())
    }
    pub(crate) fn clear(&self) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
    }
    pub(crate) fn stop(&self, reason: &str) {
        if let Some(window) = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
            && window.receipt.stop_reason.is_none()
        {
            window.receipt.stop_reason = Some(reason.into());
        }
    }
    pub(crate) fn invalidate(&self, reason: &str) {
        if let Some(window) = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
            && window.receipt.stop_reason.is_none()
        {
            window.receipt.stop_reason = Some(reason.into());
            window.receipt.omitted_at_least = window.receipt.omitted_at_least.saturating_add(1);
        }
    }
    pub(crate) fn receipt(&self) -> Option<FixtureReceipt> {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let window = slot.as_mut()?;
        expire(window);
        let mut receipt = window.receipt.clone();
        receipt.complete = receipt.stop_reason.is_some()
            && receipt.omitted_at_least == 0
            && !receipt.records.is_empty()
            && receipt.records.iter().all(|record| {
                receipt.buckets.iter().any(|bucket| {
                    bucket.session_id == record.session_id
                        && bucket.sequence == record.sequence
                        && bucket.consumer_thread_id == Some(record.consumer_thread_id)
                        && record.consumer_thread_id != 0
                        && bucket.state == CaptureState::Available
                        && bucket.events_lost == 0
                        && bucket.buffers_lost == 0
                })
            });
        Some(receipt)
    }
    pub(crate) fn matches(
        &self,
        identity: &ProcessIdentity,
        event: NetworkEventBytes,
        time: i64,
    ) -> bool {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(window) = slot.as_mut() else {
            return false;
        };
        expire(window);
        window.receipt.stop_reason.is_none()
            && time >= window.receipt.start_filetime_100ns
            && window
                .receipt
                .config
                .targets
                .iter()
                .any(|target| target.matches(identity, event))
    }
    pub(crate) fn wants_pid(&self, pid: u32, time: i64) -> bool {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(window) = slot.as_mut() else {
            return false;
        };
        expire(window);
        window.receipt.stop_reason.is_none()
            && time >= window.receipt.start_filetime_100ns
            && window
                .receipt
                .config
                .targets
                .iter()
                .any(|target| target.pid == pid)
    }
    pub(crate) fn active(&self) -> bool {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(window) = slot.as_mut() else {
            return false;
        };
        expire(window);
        window.receipt.stop_reason.is_none()
    }
    pub(crate) fn tick(&self) {
        if let Some(window) = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
        {
            expire(window);
        }
    }
    pub(crate) fn schema_unavailable(&self, status: Option<i32>) {
        if let Some(window) = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_mut()
            && window.receipt.stop_reason.is_none()
        {
            window.receipt.stop_reason = Some("ConfiguredPidSchemaUnverifiable".into());
            window.receipt.schema_error_windows = status;
            window.receipt.omitted_at_least = window.receipt.omitted_at_least.saturating_add(1);
        }
    }
    pub(crate) fn record(&self, identity: &ProcessIdentity, record: SourceRecord) {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(window) = slot.as_mut() else { return };
        expire(window);
        let receipt = &mut window.receipt;
        let event = NetworkEventBytes {
            pid: record.payload_pid,
            bytes: record.size,
            direction: super::Direction::Upload,
            protocol: record.protocol,
            source: record.source,
            destination: record.destination,
        };
        if receipt.stop_reason.is_some()
            || record.native_filetime_100ns < receipt.start_filetime_100ns
            || record.payload_pid != identity.pid
            || record.birth_filetime != identity.started_at_100ns.unwrap_or(0)
            || !receipt
                .config
                .targets
                .iter()
                .any(|target| target.matches(identity, event))
        {
            return;
        }
        if receipt.records.first().is_some_and(|first| {
            first.session_id != record.session_id
                || first.consumer_thread_id != record.consumer_thread_id
        }) {
            receipt.stop_reason = Some("SourceEpochChanged".into());
            receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            return;
        }
        if receipt.records.len() == MAX_RECORDS {
            receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            receipt.stop_reason = Some("RecordCap".into());
            return;
        }
        receipt.records.push(record);
        if serde_json::to_vec(receipt).map_or(true, |bytes| bytes.len() > MAX_RECEIPT_BYTES - 1024)
        {
            receipt.records.pop();
            receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            receipt.stop_reason = Some("ByteCap".into());
        }
    }
    #[allow(
        clippy::too_many_lines,
        reason = "one fixture-only projection retains the original stored classification while removing all unrelated rows before serialization"
    )]
    pub(crate) fn seal(
        &self,
        snapshot: &ProcessSnapshot,
        topology: Option<&NetworkTopology>,
        owner_view: &ProcessSnapshot,
        lease_fenced: bool,
    ) {
        let mut slot = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(window) = slot.as_mut() else { return };
        let receipt = &mut window.receipt;
        let Some(source) = snapshot.capture_source.as_ref().filter(|source| {
            matches!(
                source.mode,
                super::CaptureMode::Owned | super::CaptureMode::AttachedReadOnly
            )
        }) else {
            if receipt.stop_reason.is_none() && !receipt.records.is_empty() {
                receipt.stop_reason = Some("PublishedSourceNotEtw".into());
                receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            }
            return;
        };
        if receipt.stop_reason.is_none()
            && receipt.records.first().is_some_and(|first| {
                first.session_id != snapshot.session_id
                    || Some(first.consumer_thread_id) != snapshot.consumer_thread_id
            })
        {
            receipt.stop_reason = Some("PublishedSourceChanged".into());
            receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            return;
        }
        if !receipt.records.iter().any(|record| {
            record.session_id == snapshot.session_id && record.sequence == snapshot.sequence
        }) || receipt.buckets.iter().any(|bucket| {
            bucket.session_id == snapshot.session_id && bucket.sequence == snapshot.sequence
        }) {
            return;
        }
        let mut filtered = snapshot.clone();
        filtered.processes.clear();
        filtered.connections = None;
        filtered.attribution_diagnostics = None;
        filtered.flows.retain(|flow| {
            receipt.config.targets.iter().any(|target| {
                target.matches(
                    &flow.identity,
                    NetworkEventBytes {
                        pid: flow.identity.pid,
                        bytes: 0,
                        direction: super::Direction::Upload,
                        protocol: flow.protocol,
                        source: flow.source,
                        destination: flow.destination,
                    },
                )
            })
        });
        let selected = topology.map_or_else(
            || filtered.clone(),
            |topology| {
                select_snapshot_with_diagnostics(
                    filtered.clone(),
                    receipt.config.selection,
                    topology,
                )
            },
        );
        let mut flows: Vec<_> = selected
            .flows
            .iter()
            .map(|flow| flow_receipt(flow, "Accepted".into()))
            .collect();
        if let Some(diagnostics) = selected.attribution_diagnostics {
            flows.extend(diagnostics.rejected_flows.iter().map(|rejected| {
                flow_receipt(&rejected.flow, format!("Rejected:{:?}", rejected.reason))
            }));
        }
        if let Some(table) = topology {
            let all = super::select_snapshot(filtered.clone(), NetworkSelection::All, table);
            for flow in &all.flows {
                if !flows.iter().any(|saved| {
                    saved.pid == flow.identity.pid
                        && saved.birth_filetime == flow.identity.started_at_100ns.unwrap_or(0)
                        && saved.protocol == flow.protocol
                        && saved.source == flow.source
                        && saved.destination == flow.destination
                }) {
                    flows.push(flow_receipt(flow, "NotSelected".into()));
                }
            }
        }
        if lease_fenced {
            flows.clear();
        }
        let projected_topology = topology.map(|table| {
            let mut table = table.clone();
            table.interfaces.retain(|interface| {
                interface.addresses.iter().any(|(ip, _)| {
                    receipt
                        .config
                        .targets
                        .iter()
                        .any(|target| target.local.ip() == *ip)
                })
            });
            for interface in &mut table.interfaces {
                interface.addresses.retain(|(ip, _)| {
                    receipt
                        .config
                        .targets
                        .iter()
                        .any(|target| target.local.ip() == *ip)
                });
            }
            table
        });
        receipt.buckets.push(FixtureBucket {
            lease_fenced,
            consumer_thread_id: snapshot.consumer_thread_id,
            source_mode: source.mode,
            topology_omitted_interfaces: topology
                .map_or(0, |table| table.interfaces.len())
                .saturating_sub(
                    projected_topology
                        .as_ref()
                        .map_or(0, |table| table.interfaces.len()),
                ),
            topology: projected_topology,
            session_id: snapshot.session_id,
            sequence: snapshot.sequence,
            interval_ns: snapshot.interval_ns,
            selected_interval_ns: owner_view.interval_ns,
            state: owner_view.state,
            fixture_state: if lease_fenced {
                owner_view.state
            } else {
                selected.state
            },
            service_unattributed_events: owner_view.unattributed_events,
            events_lost: snapshot.events_lost,
            buffers_lost: snapshot.buffers_lost,
            flows,
        });
        if receipt.buckets.len() > MAX_BUCKETS
            || serde_json::to_vec(receipt).map_or(true, |bytes| bytes.len() > MAX_RECEIPT_BYTES)
        {
            receipt.buckets.pop();
            receipt.omitted_at_least = receipt.omitted_at_least.saturating_add(1);
            receipt.stop_reason = Some("BucketOrByteCap".into());
        }
    }
}
fn expire(window: &mut Window) {
    if window.started.elapsed() >= Duration::from_secs(WINDOW_SECONDS)
        && window.receipt.stop_reason.is_none()
    {
        window.receipt.stop_reason = Some("Expired".into());
    }
}
fn flow_receipt(flow: &super::FlowTraffic, attribution: String) -> FixtureFlow {
    FixtureFlow {
        pid: flow.identity.pid,
        birth_filetime: flow.identity.started_at_100ns.unwrap_or(0),
        protocol: flow.protocol,
        source: flow.source,
        destination: flow.destination,
        upload_bytes: flow.upload_bytes,
        download_bytes: flow.download_bytes,
        interface_id: flow.interface_id,
        attribution,
    }
}
fn filetime_now() -> i64 {
    filetime_at(SystemTime::now())
}
fn filetime_at(time: SystemTime) -> i64 {
    // An invalid clock must not make pre-Unix evidence look fresh.
    if time < UNIX_EPOCH {
        return i64::MAX;
    }
    DateTime::try_from(time).map_or(i64::MAX, DateTime::ticks)
}

/// Queries only an explicitly supplied fixture process, never a global process table.
/// # Errors
/// Returns the exact process-query/lifetime error; missing birth is never guessed.
#[allow(unsafe_code, reason = "read-only pinned fixture lifetime query")]
pub fn fixture_process_birth(pid: u32) -> io::Result<u64> {
    use windows::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    };
    // SAFETY: read-only native query; the wrapper uniquely closes the returned process handle.
    let handle = unsafe {
        windows_core::Owned::new(
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                .map_err(crate::windows_error::win)?,
        )
    };
    let (mut birth, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: initialized distinct writable FILETIME outputs and live owned process handle.
    unsafe {
        GetProcessTimes(
            *handle,
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .map_err(crate::windows_error::win)?;
    Ok((u64::from(birth.dwHighDateTime) << 32) | u64::from(birth.dwLowDateTime))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_fixture_clock_keeps_the_unavailable_cutoff() {
        assert_eq!(filetime_at(UNIX_EPOCH - Duration::from_secs(1)), i64::MAX);
        assert_eq!(filetime_at(UNIX_EPOCH), DateTime::UNIX_EPOCH.ticks());
        assert_eq!(
            filetime_at(UNIX_EPOCH + Duration::new(1, 123_456_789)),
            DateTime::UNIX_EPOCH.ticks() + 11_234_567
        );
    }

    #[test]
    fn a_published_non_etw_frame_cannot_seal_pending_native_source_records() {
        let missing = super::super::TcpSampler::new(7).sample(Duration::from_secs(1), 1000);
        let mut tcp = super::super::tcp_fallback::TcpFallbackSampler::new(8);
        tcp.sample(Ok(Vec::new()), Duration::from_secs(1), 1000);
        let available_tcp = tcp.sample(Ok(Vec::new()), Duration::from_secs(2), 2000);
        assert_eq!(available_tcp.state, CaptureState::Available);
        for snapshot in [missing, available_tcp] {
            let handle = FixtureHandle::default();
            handle.arm(config(), 42, 123).unwrap();
            handle.record(
                &ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(123),
                    name: "".into(),
                },
                record(),
            );
            handle.seal(&snapshot, None, &snapshot, false);
            assert!(
                handle.receipt().unwrap().buckets.is_empty(),
                "non-ETW/candidate frames must not certify native source provenance"
            );
            let receipt = handle.receipt().unwrap();
            assert_eq!(
                receipt.stop_reason.as_deref(),
                Some("PublishedSourceNotEtw")
            );
            assert!(!receipt.complete);
        }
    }
    fn config() -> FixtureConfig {
        FixtureConfig {
            run_token: "0123456789abcdef0123456789abcdef".into(),
            selection: NetworkSelection::All,
            targets: vec![FixtureTarget {
                pid: 42,
                birth_filetime: 123,
                protocol: Protocol::Tcp,
                local: "192.0.2.1:5000".parse().unwrap(),
                remote: "203.0.113.2:443".parse().unwrap(),
                mapping_receipt_sha256: None,
            }],
        }
    }
    fn record() -> SourceRecord {
        SourceRecord {
            consumer_thread_id: 93,
            session_id: 7,
            sequence: 1,
            provider: "9a280ac0-c8e0-11d1-84e2-00c04fb998a2".into(),
            opcode: 10,
            version: 2,
            native_filetime_100ns: filetime_now(),
            payload_pid: 42,
            birth_filetime: 123,
            size: 4096,
            protocol: Protocol::Tcp,
            source: "192.0.2.1:5000".parse().unwrap(),
            destination: "203.0.113.2:443".parse().unwrap(),
            connid: NumericProperty {
                value: Some(0x1_0000_0001),
                width_bytes: Some(8),
                windows_error: None,
            },
            seqnum: NumericProperty {
                value: Some(u64::from(u32::MAX)),
                width_bytes: Some(4),
                windows_error: None,
            },
            accounting: Accounting::SentToSampler,
        }
    }
    #[test]
    fn exact_fixture_source_is_retained_without_names_and_pinned_birth_is_required() {
        let handle = FixtureHandle::default();
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(123),
            name: "must-not-leak.exe".into(),
        };
        handle.arm(config(), 42, 123).unwrap();
        handle.record(&identity, record());
        let receipt = handle.receipt().unwrap();
        assert_eq!(receipt.records.len(), 1);
        assert_eq!(receipt.records[0].connid.value, Some(0x1_0000_0001));
        assert!(
            !String::from_utf8(serde_json::to_vec(&receipt).unwrap())
                .unwrap()
                .contains("must-not-leak")
        );
        let mut reused = identity;
        reused.started_at_100ns = Some(124);
        handle.record(&reused, record());
        assert_eq!(handle.receipt().unwrap().records.len(), 1);
    }
    #[test]
    fn off_exact_tuple_expiry_and_fixed_record_cap_never_collect_a_broader_scope() {
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(123),
            name: "fixture".into(),
        };
        let handle = FixtureHandle::default();
        handle.record(&identity, record());
        assert!(handle.receipt().is_none());
        handle.arm(config(), 42, 123).unwrap();
        let mut other = record();
        other.destination = "203.0.113.9:443".parse().unwrap();
        handle.record(&identity, other);
        let mut backlog = record();
        backlog.native_filetime_100ns = 1;
        handle.record(&identity, backlog);
        assert!(handle.receipt().unwrap().records.is_empty());
        for _ in 0..=MAX_RECORDS {
            handle.record(&identity, record());
        }
        let receipt = handle.receipt().unwrap();
        assert_eq!(receipt.records.len(), 1024);
        assert_eq!(receipt.omitted_at_least, 1);
        assert!(!receipt.complete);
        assert_eq!(receipt.stop_reason.as_deref(), Some("RecordCap"));
        let timer = FixtureHandle::default();
        timer.arm(config(), 42, 123).unwrap();
        timer.0.lock().unwrap().as_mut().unwrap().started =
            Instant::now().checked_sub(Duration::from_secs(46)).unwrap();
        timer.record(&identity, record());
        assert!(timer.receipt().unwrap().records.is_empty());
        assert_eq!(
            timer.receipt().unwrap().stop_reason.as_deref(),
            Some("Expired")
        );
    }
    #[test]
    fn changing_a_published_source_epoch_never_relabels_retained_native_records() {
        for (epoch, tid) in [(8, 93), (7, 94)] {
            let handle = FixtureHandle::default();
            handle.arm(config(), 42, 123).unwrap();
            let identity = ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(123),
                name: "".into(),
            };
            handle.record(&identity, record());
            let mut next = record();
            next.session_id = epoch;
            next.consumer_thread_id = tid;
            handle.record(&identity, next);
            let receipt = handle.receipt().unwrap();
            assert_eq!(receipt.records.len(), 1);
            assert_eq!(receipt.records[0].session_id, 7);
            assert_eq!(receipt.stop_reason.as_deref(), Some("SourceEpochChanged"));
            assert!(!receipt.complete);
        }
    }
    #[test]
    fn source_and_actual_selected_bucket_share_identity_without_global_flow_projection() {
        let handle = FixtureHandle::default();
        handle.arm(config(), 42, 123).unwrap();
        let identity = ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(123),
            name: "private-fixture-name".into(),
        };
        handle.record(&identity, record());
        let mut sampler = super::super::TcpSampler::new(7);
        sampler.record_network(
            identity,
            NetworkEventBytes {
                pid: 42,
                bytes: 4096,
                direction: super::super::Direction::Upload,
                protocol: Protocol::Tcp,
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
            },
        );
        sampler.record_network(
            ProcessIdentity {
                pid: 99,
                started_at_100ns: Some(987),
                name: "private-unrelated-name".into(),
            },
            NetworkEventBytes {
                pid: 99,
                bytes: 8192,
                direction: super::super::Direction::Upload,
                protocol: Protocol::Tcp,
                source: "10.80.40.9:999".parse().unwrap(),
                destination: "10.90.40.8:777".parse().unwrap(),
            },
        );
        let mut snapshot = sampler.sample(Duration::from_secs(1), 1000);
        snapshot.consumer_thread_id = Some(93);
        snapshot.capture_source = Some(super::super::CaptureSource {
            mode: super::super::CaptureMode::Owned,
            session_name: Some(String::new()),
            session_guid: Some(String::new()),
            owner: None,
            configured_network: true,
            network_schemas: Vec::new(),
            heartbeat_verified: true,
            unavailable: None,
            tcp: None,
        });
        let topology = NetworkTopology {
            automatic_interface: Some(7),
            interfaces: vec![
                super::super::NetworkInterface {
                    id: 7,
                    connected: true,
                    loopback: false,
                    tunnel: true,
                    addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
                },
                super::super::NetworkInterface {
                    id: 9,
                    connected: true,
                    loopback: false,
                    tunnel: false,
                    addresses: vec![("10.80.40.9".parse().unwrap(), 24)],
                },
            ],
        };
        handle.seal(&snapshot, Some(&topology), &snapshot, false);
        handle.stop("Stopped");
        let receipt = handle.receipt().unwrap();
        assert!(receipt.complete);
        assert_eq!(receipt.buckets[0].session_id, 7);
        assert_eq!(receipt.buckets[0].sequence, 1);
        assert_eq!(receipt.buckets[0].flows.len(), 1);
        assert_eq!(receipt.buckets[0].flows[0].upload_bytes, 4096);
        assert_eq!(receipt.buckets[0].flows[0].interface_id, Some(7));
        let json = serde_json::to_string(&receipt).unwrap();
        assert!(!json.contains("private-"));
        assert!(!json.contains("10.80.40.9"));
        assert!(!json.contains("10.90.40.8"));
        let mut lost = snapshot;
        lost.sequence = 2;
        lost.events_lost = 1;
        let active = FixtureHandle::default();
        active.arm(config(), 42, 123).unwrap();
        let mut event = record();
        event.sequence = 2;
        active.record(
            &ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(123),
                name: "".into(),
            },
            event,
        );
        active.seal(&lost, Some(&topology), &lost, false);
        active.stop("Stopped");
        assert!(!active.receipt().unwrap().complete);
    }
}
