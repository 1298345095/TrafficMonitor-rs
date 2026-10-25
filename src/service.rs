//! Optional machine collector. Only explicit UI actions change SCM configuration.
#![allow(unsafe_code, reason = "owned Windows service and pipe handles")]
#![deny(unsafe_op_in_unsafe_fn)]
mod installation;
mod intervals;
pub use intervals::IntervalBatch;
pub(crate) mod recovery;
mod runtime;
mod watchdog;
pub use installation::{
    ServiceAction, ServiceLocation, ServiceState, manage, query, request_elevation,
};
pub use runtime::dispatch;

use crate::process_monitor::fixture_provenance::{
    FixtureBoundary, FixtureCommand, FixtureConfig, FixtureHandle, FixtureReply, MAX_REQUEST_BYTES,
};
use crate::{
    monitor::NetworkSelection,
    process_monitor::{
        CaptureError, CaptureState, MAX_FLOWS, MAX_PROCESSES, NetworkTopology, ProcessSnapshot,
        select_snapshot, select_snapshot_with_diagnostics,
    },
};
use std::io;
use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, HANDLE, HLOCAL,
            INVALID_HANDLE_VALUE, LocalFree,
        },
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
            },
            CheckTokenMembership, PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{
            CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_MODE,
            OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION,
            SECURITY_SQOS_PRESENT, WriteFile,
        },
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
            GetNamedPipeClientSessionId, GetNamedPipeServerProcessId, ImpersonateNamedPipeClient,
            PIPE_NOWAIT, PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE,
            PeekNamedPipe, SetNamedPipeHandleState,
        },
    },
    core::{BOOL, PCWSTR, w},
};

pub const PIPE_NAME: &str = r"\\.\pipe\TrafficMonitor-rs.Collection.v1";
const FRAME: usize = 16;
const MAX_MESSAGE: usize = 1024 * 1024;

#[cfg(test)]
mod refresh_tests {
    use super::*;
    use crate::process_monitor::{Direction, ProcessIdentity, TcpSampler, TcpTraffic};
    use std::time::Duration;

    #[test]
    fn four_periods_reach_publisher_deadline_and_multiple_leases_report_fastest() {
        let name = format!(r"\\.\pipe\tm-refresh-periods-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
        client.request_collection(true).unwrap();
        server.poll().unwrap();
        client.receive().unwrap().unwrap();
        for period in [100, 250, 500, 1000] {
            client.set_refresh_ms(period).unwrap();
            server.poll().unwrap();
            assert_eq!(client.receive().unwrap().unwrap().refresh_ms, period);
            assert!(!server.publication_due(Duration::from_millis(u64::from(period - 1))));
            assert!(server.publication_due(Duration::from_millis(u64::from(period))));
            assert!(server.publication_due(Duration::from_millis(u64::from(period + 40))));
            let mut sampler = TcpSampler::new(u64::from(period));
            sampler.record(TcpTraffic {
                identity: ProcessIdentity {
                    pid: 1,
                    started_at_100ns: Some(1),
                    name: "period.exe".into(),
                },
                direction: Direction::Download,
                bytes: (period + 25) * 2,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(u64::from(period + 25)), 1000),
            );
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(u64::from((period + 25) * 2)), 2000),
            );
            let mut failed = ProcessSnapshot::idle();
            failed.session_id = u64::from(period);
            failed.sequence = 3;
            failed.state = CaptureState::Failed;
            failed.error = Some(CaptureError {
                operation: "controlled failure".into(),
                windows_error: Some(5),
                message: "unavailable".into(),
            });
            server.publish_snapshot(failed);
            client.request_intervals().unwrap();
            server.poll().unwrap();
            let batch = client.receive_intervals().unwrap().unwrap();
            assert_eq!(batch.snapshots.len(), 3);
            let measured = &batch.snapshots[0];
            assert_eq!(measured.interval_ns, u64::from(period + 25) * 1_000_000);
            assert!(
                (measured.processes[0]
                    .download_bytes_per_second(measured.interval_ns)
                    .unwrap()
                    - 2000.0)
                    .abs()
                    < 0.000_001
            );
            assert_eq!(batch.snapshots[1].state, CaptureState::Available);
            assert!(
                batch.snapshots[1].processes.is_empty(),
                "complete empty interval is valid zero"
            );
            assert_eq!(batch.snapshots[2].state, CaptureState::Failed);
            assert_eq!(
                batch.snapshots[2].error.as_ref().unwrap().windows_error,
                Some(5)
            );
        }
        let mut faster = PipeClient::connect(&name, std::process::id()).unwrap();
        faster.set_refresh_ms(250).unwrap();
        server.poll().unwrap();
        faster.receive().unwrap().unwrap();
        faster.request_collection(true).unwrap();
        server.poll().unwrap();
        assert_eq!(faster.receive().unwrap().unwrap().refresh_ms, 250);
        client.request_status().unwrap();
        server.poll().unwrap();
        assert_eq!(client.receive().unwrap().unwrap().refresh_ms, 250);
        assert!(client.set_refresh_ms(50).is_err());
        assert_eq!(server.refresh_ms(), 250);
        faster.request_collection(false).unwrap();
        server.poll().unwrap();
        faster.receive().unwrap().unwrap();
        assert_eq!(server.refresh_ms(), 1000);
    }

    #[test]
    fn bounded_delivery_reports_overflow_and_does_not_turn_a_missing_interval_into_zero() {
        let name = format!(r"\\.\pipe\tm-refresh-overflow-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
        client.request_collection(true).unwrap();
        server.poll().unwrap();
        client.receive().unwrap().unwrap();
        let mut sampler = TcpSampler::new(92);
        for sequence in 1..=40 {
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), sequence * 100),
            );
        }
        client.request_intervals().unwrap();
        server.poll().unwrap();
        let batch = client.receive_intervals().unwrap().unwrap();
        assert_eq!(batch.lost_intervals, 8);
        assert_eq!(batch.snapshots.len(), 32);
        assert_eq!(batch.snapshots[0].sequence, 9);
        assert!(
            batch
                .snapshots
                .iter()
                .all(|snapshot| snapshot.state == CaptureState::Available
                    && snapshot.processes.is_empty())
        );
        client.request_intervals().unwrap();
        server.poll().unwrap();
        let empty = client.receive_intervals().unwrap().unwrap();
        assert!(empty.snapshots.is_empty());
        assert_eq!(empty.lost_intervals, 0);
    }

    #[test]
    fn delivery_byte_budget_splits_frames_and_accounts_for_every_evicted_interval() {
        let name = format!(r"\\.\pipe\tm-refresh-byte-budget-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let mut client = PipeClient::connect(&name, std::process::id()).unwrap();
        client.request_collection(true).unwrap();
        server.poll().unwrap();
        client.receive().unwrap().unwrap();
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.state = CaptureState::Available;
        snapshot.interval_ns = 100_000_000;
        snapshot.session_id = 93;
        snapshot.processes = (0..512)
            .map(|pid| crate::process_monitor::ProcessTraffic {
                identity: ProcessIdentity {
                    pid,
                    started_at_100ns: Some(1),
                    name: "x".repeat(256),
                },
                upload_bytes: 200,
                download_bytes: 0,
            })
            .collect();
        for sequence in 1..=16 {
            snapshot.sequence = sequence;
            server.publish_snapshot(snapshot.clone());
        }
        let mut delivered = Vec::new();
        let mut lost = 0;
        loop {
            client.request_intervals().unwrap();
            server.poll().unwrap();
            let batch = client.receive_intervals().unwrap().unwrap();
            assert!(serde_json::to_vec(&batch).unwrap().len() <= MAX_MESSAGE);
            lost += batch.lost_intervals;
            if batch.snapshots.is_empty() {
                break;
            }
            delivered.extend(batch.snapshots.iter().map(|snapshot| snapshot.sequence));
        }
        assert!(lost > 0 && lost < 16);
        assert_eq!(delivered, (lost + 1..=16).collect::<Vec<_>>());
    }

    #[test]
    fn slower_independent_pipe_consumers_receive_all_completed_intervals_once() {
        let name = format!(r"\\.\pipe\tm-refresh-batch-{}", std::process::id());
        let mut server = PipeServer::bind(&name).unwrap();
        let mut first = PipeClient::connect(&name, std::process::id()).unwrap();
        let mut second = PipeClient::connect(&name, std::process::id()).unwrap();
        for client in [&mut first, &mut second] {
            client.set_refresh_ms(100).unwrap();
            server.poll().unwrap();
            client.receive().unwrap().unwrap();
            client.request_collection(true).unwrap();
            server.poll().unwrap();
            client.receive().unwrap().unwrap();
        }
        assert_eq!(server.refresh_ms(), 100);
        let mut sampler = TcpSampler::new(91);
        for sequence in 1..=5 {
            sampler.record(TcpTraffic {
                identity: ProcessIdentity {
                    pid: 12,
                    started_at_100ns: Some(40),
                    name: "fixture.exe".into(),
                },
                bytes: 300,
                direction: Direction::Upload,
            });
            server.publish_snapshot(
                sampler.sample(Duration::from_millis(sequence * 100), sequence * 100),
            );
        }
        for client in [&mut first, &mut second] {
            client.request_intervals().unwrap();
            server.poll().unwrap();
            let batch = client.receive_intervals().unwrap().unwrap();
            assert_eq!(batch.refresh_ms, 100);
            assert_eq!(batch.lost_intervals, 0);
            assert_eq!(
                batch
                    .snapshots
                    .iter()
                    .map(|s| s.sequence)
                    .collect::<Vec<_>>(),
                vec![1, 2, 3, 4, 5]
            );
            assert_eq!(
                batch
                    .snapshots
                    .iter()
                    .map(|s| s.processes[0].upload_bytes)
                    .sum::<u64>(),
                1500
            );
            assert_eq!(
                batch.snapshots[0].processes[0]
                    .upload_bytes_per_second(batch.snapshots[0].interval_ns),
                Some(3000.0)
            );
            client.request_intervals().unwrap();
            server.poll().unwrap();
            assert!(
                client
                    .receive_intervals()
                    .unwrap()
                    .unwrap()
                    .snapshots
                    .is_empty()
            );
        }
    }
}

pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
#[allow(clippy::needless_pass_by_value, reason = "Result::map_err conversion")]
pub(crate) fn win(error: windows::core::Error) -> io::Error {
    io::Error::from_raw_os_error(error.code().0 & 0xffff)
}
pub(crate) struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the wrapper uniquely owns this valid kernel handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub(crate) struct Descriptor(pub PSECURITY_DESCRIPTOR);
impl Descriptor {
    pub(crate) fn new(sddl: &str) -> io::Result<Self> {
        let value = wide(sddl);
        let mut result = PSECURITY_DESCRIPTOR::default();
        // SAFETY: source is terminated and output points to initialized storage; LocalFree owns result.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(value.as_ptr()),
                1,
                &raw mut result,
                None,
            )
        }
        .map_err(win)?;
        Ok(Self(result))
    }
}
impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: ConvertStringSecurityDescriptorToSecurityDescriptorW allocated this descriptor.
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionState {
    Idle,
    Requested,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionStatus {
    pub state: CollectionState,
    pub requests: u32,
    /// Shared collector cadence: the fastest requested period wins among active leases.
    pub refresh_ms: u32,
}

struct Connection {
    intervals: intervals::Mailbox,
    refresh_ms: u32,
    fixture_used: bool,
    pipe: Handle,
    connected: bool,
    requested: bool,
    peer_pid: u32,
    selection: NetworkSelection,
    after_sequence: Option<(u64, u64)>,
}
impl Connection {
    // Both ordinary replies and fixture evidence use this exact lease/selection boundary.
    fn projection(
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

/// A bounded, local-only pipe endpoint. Collection requests belong to connections,
/// so a desktop exit releases its request even if no final message can be sent.
pub struct PipeServer {
    fixture: FixtureHandle,
    fixture_owner: Option<usize>,
    connections: Vec<Connection>,
    snapshot: ProcessSnapshot,
    topology: Option<NetworkTopology>,
}
impl PipeServer {
    /// Creates the application endpoint; a pre-existing endpoint fails closed.
    /// # Errors
    /// Returns the OS error if the pipe cannot be securely created.
    pub fn bind(name: &str) -> io::Result<Self> {
        let name = wide(name);
        // Interactive users may read/write, but FILE_CREATE_PIPE_INSTANCE is deliberately absent.
        let descriptor =
            Descriptor::new("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;OW)(A;;0x12019b;;;IU)")?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(0),
            lpSecurityDescriptor: descriptor.0.0,
            bInheritHandle: false.into(),
        };
        let mut connections = Vec::new();
        for index in 0..8 {
            let flags = PIPE_ACCESS_DUPLEX
                | if index == 0 {
                    FILE_FLAG_FIRST_PIPE_INSTANCE
                } else {
                    FILE_FLAGS_AND_ATTRIBUTES(0)
                };
            // SAFETY: name and security descriptor remain alive during creation; returned handle is owned.
            let pipe = unsafe {
                CreateNamedPipeW(
                    PCWSTR(name.as_ptr()),
                    flags,
                    PIPE_TYPE_MESSAGE
                        | PIPE_READMODE_MESSAGE
                        | PIPE_NOWAIT
                        | PIPE_REJECT_REMOTE_CLIENTS,
                    8,
                    u32::try_from(MAX_MESSAGE).unwrap_or(0),
                    u32::try_from(MAX_MESSAGE).unwrap_or(0),
                    0,
                    Some(&raw const attributes),
                )
            };
            if pipe == INVALID_HANDLE_VALUE {
                return Err(win(windows::core::Error::from_thread()));
            }
            connections.push(Connection {
                intervals: intervals::Mailbox::default(),
                refresh_ms: 500,
                fixture_used: false,
                pipe: Handle(pipe),
                connected: false,
                requested: false,
                peer_pid: 0,
                selection: NetworkSelection::Automatic,
                after_sequence: None,
            });
        }
        Ok(Self {
            fixture: FixtureHandle::default(),
            fixture_owner: None,
            connections,
            snapshot: ProcessSnapshot::idle(),
            topology: None,
        })
    }

    /// Queues a completed interval for each active lease before replacing the latest view.
    /// Only bounded transient delivery is retained; user history belongs to the desktop.
    pub fn publish_snapshot(&mut self, snapshot: ProcessSnapshot) {
        self.snapshot = snapshot;
        self.admit_intervals();
        self.seal_fixture();
    }
    fn admit_intervals(&mut self) {
        for connection in self
            .connections
            .iter_mut()
            .filter(|connection| connection.requested)
        {
            let (mut snapshot, _) =
                connection.projection(&self.snapshot, self.topology.as_ref(), false);
            limit_connections(&mut snapshot);
            connection.intervals.push(snapshot);
        }
    }
    /// One collector serves all active leases; no desktop window owns a collector.
    #[must_use]
    pub fn refresh_ms(&self) -> u32 {
        self.connections
            .iter()
            .filter(|connection| connection.requested)
            .map(|connection| connection.refresh_ms)
            .min()
            .unwrap_or(500)
    }
    /// Uses elapsed wall time; completed intervals retain their sampler's actual duration.
    #[must_use]
    pub fn publication_due(&self, elapsed: std::time::Duration) -> bool {
        elapsed >= std::time::Duration::from_millis(u64::from(self.refresh_ms()))
    }
    pub(crate) fn fixture_provenance(&self) -> FixtureHandle {
        self.fixture.clone()
    }
    fn seal_fixture(&self) {
        if let Some(owner) = self.fixture_owner {
            let (view, fenced) =
                self.connections[owner].projection(&self.snapshot, self.topology.as_ref(), false);
            self.fixture
                .seal(&self.snapshot, self.topology.as_ref(), &view, fenced);
        }
    }
    fn fixture_boundary(&self, index: usize) -> FixtureBoundary {
        let connection = &self.connections[index];
        let (view, fenced) = connection.projection(&self.snapshot, self.topology.as_ref(), false);
        FixtureBoundary {
            requested: connection.requested,
            selection: view.selection,
            fenced,
            state: view.state,
            session_id: view.session_id,
            sequence: view.sequence,
            interval_ns: view.interval_ns,
            source_mode: view.capture_source.as_ref().map(|source| source.mode),
            consumer_thread_id: view.consumer_thread_id,
            heartbeat_age_ms: view.consumer_heartbeat_age_ms,
            native_source_ready: view
                .capture_source
                .as_ref()
                .is_some_and(|source| source.configured_network && source.heartbeat_verified),
        }
    }

    /// Publishes native traffic with its current adapter table. A changed table discards
    /// the crossing interval, so old events cannot be reassigned to a new interface.
    pub fn publish_network_snapshot(
        &mut self,
        mut snapshot: ProcessSnapshot,
        topology: Result<NetworkTopology, CaptureError>,
    ) {
        match topology {
            Ok(topology) => {
                if snapshot.state != CaptureState::Failed
                    && self.topology.as_ref().is_some_and(|old| old != &topology)
                {
                    snapshot.flows.clear();
                    snapshot.processes.clear();
                    snapshot.state = CaptureState::Interrupted;
                    snapshot.error = Some(CaptureError {
                        operation: "network topology".into(),
                        windows_error: None,
                        message:
                            "interface/address/default-route changed; crossing interval discarded"
                                .into(),
                    });
                }
                self.topology = Some(topology);
            }
            Err(error) => {
                self.topology = None;
                snapshot.flows.clear();
                snapshot.processes.clear();
                snapshot.state = CaptureState::Failed;
                snapshot.error = Some(error);
            }
        }
        self.snapshot = snapshot;
        self.admit_intervals();
        self.seal_fixture();
    }
    pub(crate) fn attribution_status(&self) -> (CaptureState, Option<CaptureError>) {
        if let Some(topology) = &self.topology {
            for connection in self.connections.iter().filter(|c| c.requested) {
                let snapshot =
                    select_snapshot(self.snapshot.clone(), connection.selection, topology);
                if snapshot.error.is_some() {
                    return (snapshot.state, snapshot.error);
                }
            }
        }
        (self.snapshot.state, self.snapshot.error.clone())
    }

    #[must_use]
    pub fn status(&self) -> CollectionStatus {
        let requests = self
            .connections
            .iter()
            .filter(|connection| connection.requested)
            .fold(0_u32, |count, _| count + 1);
        CollectionStatus {
            state: if requests == 0 {
                CollectionState::Idle
            } else {
                CollectionState::Requested
            },
            requests,
            refresh_ms: self.refresh_ms(),
        }
    }

    /// Performs a bounded nonblocking pass. Invalid/unauthorized peers are disconnected.
    /// # Errors
    /// Returns errors which prevent accepting connections.
    #[allow(
        clippy::too_many_lines,
        reason = "one bounded pass owns the connection authentication, lease and reply lifetime"
    )]
    pub fn poll(&mut self) -> io::Result<()> {
        self.fixture.tick();
        for index in 0..self.connections.len() {
            let connection = &mut self.connections[index];
            if !connection.connected {
                // SAFETY: pipe is live, nonblocking, and no overlapped operation is outstanding.
                match unsafe { ConnectNamedPipe(connection.pipe.0, None) } {
                    Ok(()) => connection.connected = true,
                    Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => {
                        connection.connected = true;
                    }
                    Err(error) if error.code() == ERROR_PIPE_LISTENING.to_hresult() => continue,
                    Err(error) if matches!(error.code().0 & 0xffff, 109 | 232) => {
                        disconnect(connection);
                        continue;
                    }
                    Err(error) => return Err(win(error)),
                }
            }
            let bytes = match read_message(connection.pipe.0) {
                Ok(None) => continue,
                Ok(Some(bytes)) => bytes,
                _ => {
                    disconnect(connection);
                    continue;
                }
            };
            if bytes.starts_with(b"TMF1") {
                self.poll_fixture(index, &bytes);
                continue;
            }
            let request = match <[u8; FRAME]>::try_from(bytes) {
                Ok(frame)
                    if frame[..4] == *b"TMR1"
                        && ((matches!(frame[4], 0..=3)
                            && frame[5..].iter().all(|byte| *byte == 0))
                            || (frame[4] == 3
                                && frame[5] == 1
                                && frame[6..].iter().all(|byte| *byte == 0))
                            || (frame[4] == 6 && frame[5..].iter().all(|b| *b == 0))
                            || (frame[4] == 5
                                && frame[5..8].iter().all(|b| *b == 0)
                                && (100..=2000).contains(&u32::from_le_bytes(
                                    frame[8..12].try_into().unwrap_or_default(),
                                ))
                                && frame[12..].iter().all(|b| *b == 0))
                            || (frame[4] == 4
                                && frame[5] <= 2
                                && frame[6] <= 1
                                && frame[7] == 0
                                && (frame[5] == 1 || frame[8..].iter().all(|b| *b == 0)))) =>
                {
                    frame
                }
                _ => {
                    disconnect(connection);
                    continue;
                }
            };
            let Some(peer_pid) = interactive_peer(connection.pipe.0) else {
                disconnect(connection);
                continue;
            };
            connection.peer_pid = peer_pid;
            if request[4] == 6 {
                let refresh_ms = self.refresh_ms();
                let connection = &mut self.connections[index];
                let Ok((reply, count)) = connection.intervals.reply(refresh_ms) else {
                    disconnect(connection);
                    continue;
                };
                if write_message(connection.pipe.0, &reply).is_err() {
                    disconnect(connection);
                } else {
                    connection.intervals.delivered(count);
                }
                continue;
            }
            if request[4] == 3 {
                let (mut snapshot, _) =
                    connection.projection(&self.snapshot, self.topology.as_ref(), request[5] == 1);
                if let Some(mut connections) = snapshot.connections.take() {
                    // Reserve actual serialized traffic bytes, including escaped names/diagnostics.
                    // Dropping connection rows never changes traffic or claims a complete count.
                    let base = serde_json::to_vec(&snapshot)
                        .map_err(io::Error::other)?
                        .len();
                    let budget = MAX_MESSAGE
                        .saturating_sub(base + 32)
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
                let reply = serde_json::to_vec(&snapshot).map_err(io::Error::other)?;
                if reply.len() > MAX_MESSAGE || write_message(connection.pipe.0, &reply).is_err() {
                    disconnect(connection);
                }
                continue;
            }
            match request[4] {
                1 => {
                    let new_request = !connection.requested;
                    if new_request {
                        let session = self.snapshot.session_id;
                        let sequence = self.snapshot.sequence;
                        // Selection may be acknowledged before the lease request.
                        // Preserve its crossing-interval fence in the same session.
                        let fence = match connection.after_sequence {
                            Some((pending_session, pending_sequence))
                                if pending_session == session =>
                            {
                                pending_sequence.max(sequence)
                            }
                            _ => sequence,
                        };
                        connection.after_sequence = Some((session, fence));
                    }
                    connection.requested = true;
                    if new_request && self.snapshot.session_id != 0 {
                        let (snapshot, _) =
                            connection.projection(&self.snapshot, self.topology.as_ref(), false);
                        connection.intervals.push(snapshot);
                    }
                }
                2 => {
                    connection.requested = false;
                    connection.intervals = intervals::Mailbox::default();
                }
                5 => {
                    connection.refresh_ms =
                        u32::from_le_bytes(request[8..12].try_into().unwrap_or_default());
                }
                4 => {
                    let selection = match request[5] {
                        0 => NetworkSelection::Automatic,
                        1 => {
                            let mut id = [0; 8];
                            id.copy_from_slice(&request[8..16]);
                            NetworkSelection::Interface(u64::from_le_bytes(id))
                        }
                        _ => NetworkSelection::All,
                    };
                    if selection != connection.selection || request[6] == 1 {
                        if self.fixture_owner == Some(index) {
                            self.fixture.invalidate("OwnerSelectionChanged");
                        }
                        connection.selection = selection;
                        connection.intervals = intervals::Mailbox::default();
                        connection.after_sequence = Some((
                            self.snapshot.session_id,
                            self.snapshot.sequence.saturating_add(1),
                        ));
                        if connection.requested {
                            let (snapshot, _) = connection.projection(
                                &self.snapshot,
                                self.topology.as_ref(),
                                false,
                            );
                            connection.intervals.push(snapshot);
                        }
                    }
                }
                _ => {}
            }
            let status = self.status();
            let mut reply = [0; FRAME];
            reply[..4].copy_from_slice(b"TMS1");
            reply[4] = u8::from(status.state == CollectionState::Requested);
            reply[8..12].copy_from_slice(&status.requests.to_le_bytes());
            reply[12..16].copy_from_slice(&status.refresh_ms.to_le_bytes());
            if write_frame(self.connections[index].pipe.0, &reply).is_err() {
                disconnect(&mut self.connections[index]);
            }
        }
        if let Some(index) = self.fixture_owner {
            if !self.connections[index].connected {
                self.fixture.clear();
                self.fixture_owner = None;
            } else if !self.connections[index].requested {
                self.fixture.stop("Released");
            }
        }
        Ok(())
    }
    fn poll_fixture(&mut self, index: usize, bytes: &[u8]) {
        let peer = interactive_peer(self.connections[index].pipe.0);
        if bytes.len() > MAX_REQUEST_BYTES || peer.is_none() {
            disconnect(&mut self.connections[index]);
            return;
        }
        let command = serde_json::from_slice::<FixtureCommand>(&bytes[4..]);
        if matches!(&command, Ok(FixtureCommand::Boundary)) {
            if let Ok(bytes) = serde_json::to_vec(&self.fixture_boundary(index)) {
                let _ = write_message(self.connections[index].pipe.0, &bytes);
            }
            return;
        }
        let reply: FixtureReply = (|| {
            let command = command.map_err(|_| "invalid fixture command".to_owned())?;
            match command {
                FixtureCommand::Boundary => return Err("invalid fixture command".into()),
                FixtureCommand::Arm(config) => {
                    if !self.connections[index].requested
                        || self.connections[index].fixture_used
                        || self.fixture_owner.is_some()
                        || config.selection != self.connections[index].selection
                        || !self.fixture_boundary(index).ready()
                    {
                        return Err("fixture arm requires unused matching requested lease".into());
                    }
                    let pid = peer.unwrap_or(0);
                    let birth =
                        crate::process_monitor::fixture_provenance::fixture_process_birth(pid)
                            .map_err(|_| "fixture caller lifetime unavailable".to_owned())?;
                    config
                        .validate(pid, birth)
                        .map_err(|_| "invalid exact fixture scope".to_owned())?;
                    for target in &config.targets {
                        if crate::process_monitor::fixture_provenance::fixture_process_birth(
                            target.pid,
                        )
                        .ok()
                            != Some(target.birth_filetime)
                        {
                            return Err("fixture target lifetime mismatch".into());
                        }
                    }
                    self.fixture
                        .arm(config, pid, birth)
                        .map_err(|_| "fixture window already used".to_owned())?;
                    self.fixture_owner = Some(index);
                    self.connections[index].fixture_used = true;
                }
                FixtureCommand::Read | FixtureCommand::Stop => {
                    if self.fixture_owner != Some(index) {
                        return Err("no fixture window owned by this connection".into());
                    }
                    if matches!(command, FixtureCommand::Stop) {
                        self.fixture.stop("Stopped");
                    }
                }
            }
            Ok(self.fixture.receipt())
        })();
        if let Ok(bytes) = serde_json::to_vec(&reply) {
            let _ = write_message(self.connections[index].pipe.0, &bytes);
        }
    }

    pub(crate) fn requesting_processes(&self) -> Vec<u32> {
        self.connections
            .iter()
            .filter(|connection| connection.requested)
            .map(|connection| connection.peer_pid)
            .collect()
    }
    pub(crate) fn requested_networks(&self) -> Vec<(u32, NetworkSelection)> {
        self.connections
            .iter()
            .filter(|c| c.requested)
            .map(|c| (c.peer_pid, c.selection))
            .collect()
    }
}

fn disconnect(connection: &mut Connection) {
    // SAFETY: disconnect only our pipe instance; pending data and its lease are discarded.
    let _ = unsafe { DisconnectNamedPipe(connection.pipe.0) };
    connection.connected = false;
    connection.requested = false;
    connection.intervals = intervals::Mailbox::default();
    connection.refresh_ms = 500;
    connection.selection = NetworkSelection::Automatic;
    connection.after_sequence = None;
    connection.fixture_used = false;
}

fn interactive_peer(pipe: HANDLE) -> Option<u32> {
    let mut pid = 0;
    let mut session = 0;
    // SAFETY: both outputs are writable and pipe has a client whose message was just read.
    if unsafe { GetNamedPipeClientProcessId(pipe, &raw mut pid) }.is_err()
        || pid == 0
        || unsafe { GetNamedPipeClientSessionId(pipe, &raw mut session) }.is_err()
        || session == 0
    {
        return None;
    }
    // SAFETY: impersonation is confined to this function and unconditionally reverted below.
    if unsafe { ImpersonateNamedPipeClient(pipe) }.is_err() {
        return None;
    }
    let mut sid = PSID::default();
    let mut member = BOOL(0);
    // SAFETY: constant SID string; membership checks the impersonated token, not an asserted PID.

    unsafe {
        let parsed = ConvertStringSidToSidW(w!("S-1-5-4"), &raw mut sid).is_ok();
        let result =
            parsed && CheckTokenMembership(None, sid, &raw mut member).is_ok() && member.as_bool();
        if parsed {
            LocalFree(Some(HLOCAL(sid.0)));
        }
        // Continuing privileged work while impersonating is forbidden; terminate on OS failure.
        if RevertToSelf().is_err() {
            std::process::abort();
        }
        result.then_some(pid)
    }
}

/// Desktop connection. The caller supplies the SCM-observed server PID, preventing pipe spoofing.
pub struct PipeClient {
    pipe: Handle,
}
impl PipeClient {
    /// Selects the data-completion period for this lease. The fastest active lease wins.
    /// # Errors
    /// Rejects periods outside the retained legacy range, or a disconnected/busy pipe.
    pub fn set_refresh_ms(&mut self, refresh_ms: u32) -> io::Result<()> {
        if !(100..=2000).contains(&refresh_ms) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "process refresh must be 100..2000 ms",
            ));
        }
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMR1");
        frame[4] = 5;
        frame[8..12].copy_from_slice(&refresh_ms.to_le_bytes());
        write_frame(self.pipe.0, &frame)
    }
    /// Requests the next bounded batch of completed intervals, including explicit delivery loss.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_intervals(&mut self) -> io::Result<()> {
        self.send(6)
    }
    /// # Errors
    /// Rejects invalid batch framing, cadence or interval limits.
    pub fn receive_intervals(&mut self) -> io::Result<Option<IntervalBatch>> {
        let Some(bytes) = read_message(self.pipe.0)? else {
            return Ok(None);
        };
        let batch: IntervalBatch = serde_json::from_slice(&bytes)?;
        if !(100..=2000).contains(&batch.refresh_ms)
            || batch.snapshots.len() > intervals::MAX_INTERVALS
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid process interval batch",
            ));
        }
        for snapshot in &batch.snapshots {
            validate_snapshot(snapshot)?;
        }
        Ok(Some(batch))
    }
    /// Requests only this lease's scalar source/fence readiness; never global flows.
    /// # Errors
    /// Returns a pipe framing error without changing collection demand or arming a recorder.
    pub fn request_fixture_boundary(&mut self) -> io::Result<()> {
        self.send_fixture(&FixtureCommand::Boundary)
    }
    /// # Errors
    /// Returns disconnected/invalid scalar replies.
    pub fn receive_fixture_boundary(&mut self) -> io::Result<Option<FixtureBoundary>> {
        read_message(self.pipe.0)?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other))
            .transpose()
    }
    /// # Errors
    /// Returns framing errors. Arm is explicit, bounded and does not acquire a lease.
    pub fn arm_fixture(&mut self, config: FixtureConfig) -> io::Result<()> {
        self.send_fixture(&FixtureCommand::Arm(config))
    }
    /// # Errors
    /// Returns pipe errors; the reply contains only the already-armed fixture projection.
    pub fn read_fixture(&mut self) -> io::Result<()> {
        self.send_fixture(&FixtureCommand::Read)
    }
    /// # Errors
    /// Returns pipe errors; stop is permanent for this window, never a lease change.
    pub fn stop_fixture(&mut self) -> io::Result<()> {
        self.send_fixture(&FixtureCommand::Stop)
    }
    fn send_fixture(&self, command: &FixtureCommand) -> io::Result<()> {
        let mut bytes = b"TMF1".to_vec();
        bytes.extend(serde_json::to_vec(command).map_err(io::Error::other)?);
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "fixture request exceeds cap",
            ));
        }
        write_message(self.pipe.0, &bytes)
    }
    /// # Errors
    /// Returns invalid/oversized replies, without interpreting ordinary global snapshots.
    pub fn receive_fixture(&mut self) -> io::Result<Option<FixtureReply>> {
        read_message(self.pipe.0)?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other))
            .transpose()
    }
    /// Connects only to a server with the expected OS-reported process identity.
    /// # Errors
    /// Returns missing/busy/access errors or `PermissionDenied` for an unexpected server.
    pub fn connect(name: &str, expected_pid: u32) -> io::Result<Self> {
        let name = wide(name);
        // SECURITY_IDENTIFICATION limits what a compromised server can do with the desktop token.
        // SAFETY: terminated name; unique returned handle; no overlapped I/O.
        let pipe = Handle(
            unsafe {
                CreateFileW(
                    PCWSTR(name.as_ptr()),
                    0x0012_019b,
                    FILE_SHARE_MODE(0),
                    None,
                    OPEN_EXISTING,
                    SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    None,
                )
            }
            .map_err(win)?,
        );
        let mut pid = 0;
        // SAFETY: query uses the actual connected pipe and writable output.
        unsafe { GetNamedPipeServerProcessId(pipe.0, &raw mut pid) }.map_err(win)?;
        if expected_pid == 0 || pid != expected_pid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "unexpected collection service process",
            ));
        }
        let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
        // SAFETY: mode is valid for a message pipe and lives through the call.
        unsafe { SetNamedPipeHandleState(pipe.0, Some(&raw const mode), None, None) }
            .map_err(win)?;
        Ok(Self { pipe })
    }
    /// Sends a collection lease request; availability is reported by the TCP snapshot.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_collection(&mut self, requested: bool) -> io::Result<()> {
        self.send(if requested { 1 } else { 2 })
    }
    /// Updates only this connection's network choice, preserving its collection lease.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn select_network(&mut self, selection: NetworkSelection) -> io::Result<()> {
        self.send_network_selection(selection, false)
    }
    /// Carries an explicit changed-choice boundary across a replacement connection.
    pub(crate) fn select_network_at_boundary(
        &mut self,
        selection: NetworkSelection,
    ) -> io::Result<()> {
        self.send_network_selection(selection, true)
    }
    fn send_network_selection(
        &mut self,
        selection: NetworkSelection,
        changed: bool,
    ) -> io::Result<()> {
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMR1");
        frame[4] = 4;
        frame[6] = u8::from(changed);
        match selection {
            NetworkSelection::Automatic => {}
            NetworkSelection::Interface(id) => {
                frame[5] = 1;
                frame[8..16].copy_from_slice(&id.to_le_bytes());
            }
            NetworkSelection::All => frame[5] = 2,
        }
        write_frame(self.pipe.0, &frame)
    }
    /// Requests actual service state without changing collection demand.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_status(&mut self) -> io::Result<()> {
        self.send(0)
    }
    /// Requests the latest TCP interval without performing collection on the desktop.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_snapshot(&mut self) -> io::Result<()> {
        self.send(3)
    }

    /// Requests one interval with bounded, potentially sensitive attribution inputs.
    /// Does not change collection demand, selection, or the availability verdict.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_snapshot_with_attribution_diagnostics(&mut self) -> io::Result<()> {
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMR1");
        frame[4] = 3;
        frame[5] = 1;
        write_frame(self.pipe.0, &frame)
    }

    /// Reads a bounded snapshot without waiting; a released lease receives Idle.
    /// # Errors
    /// Returns disconnected or invalid protocol errors.
    pub fn receive_snapshot(&mut self) -> io::Result<Option<ProcessSnapshot>> {
        let Some(bytes) = read_message(self.pipe.0)? else {
            return Ok(None);
        };
        let snapshot: ProcessSnapshot = serde_json::from_slice(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        validate_snapshot(&snapshot)?;
        Ok(Some(snapshot))
    }
    fn send(&self, command: u8) -> io::Result<()> {
        let mut frame = [0; FRAME];
        frame[..4].copy_from_slice(b"TMR1");
        frame[4] = command;
        write_frame(self.pipe.0, &frame)
    }
    /// Reads one response without waiting on the desktop UI thread.
    /// # Errors
    /// Returns a disconnect or invalid protocol error.
    pub fn receive(&mut self) -> io::Result<Option<CollectionStatus>> {
        let Some(frame) = read_frame(self.pipe.0)? else {
            return Ok(None);
        };
        let refresh_ms = u32::from_le_bytes(frame[12..16].try_into().unwrap_or_default());
        if frame[..4] != *b"TMS1"
            || frame[4] > 1
            || frame[5..8] != [0; 3]
            || (refresh_ms != 0 && !(100..=2000).contains(&refresh_ms))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid service response",
            ));
        }
        Ok(Some(CollectionStatus {
            state: if frame[4] == 0 {
                CollectionState::Idle
            } else {
                CollectionState::Requested
            },
            requests: u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]),
            refresh_ms,
        }))
    }
}

fn validate_snapshot(snapshot: &ProcessSnapshot) -> io::Result<()> {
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

fn limit_connections(snapshot: &mut ProcessSnapshot) {
    if let Some(mut connections) = snapshot.connections.take() {
        if let Ok(base) = serde_json::to_vec(snapshot) {
            let budget = MAX_MESSAGE
                .saturating_sub(base.len() + 288)
                .min(crate::process_monitor::connections::MAX_CONNECTION_BYTES);
            connections.limit_bytes(budget);
            if serde_json::to_vec(&connections).is_ok_and(|bytes| bytes.len() <= budget) {
                snapshot.connections = Some(connections);
            }
        }
    }
}
fn read_frame(pipe: HANDLE) -> io::Result<Option<[u8; FRAME]>> {
    read_message(pipe)?
        .map(|bytes| {
            bytes.try_into().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidData, "incorrect service frame length")
            })
        })
        .transpose()
}
fn read_message(pipe: HANDLE) -> io::Result<Option<Vec<u8>>> {
    let mut available = 0;
    // SAFETY: no buffer is supplied; writable output reports the first message size without consuming data.
    unsafe { PeekNamedPipe(pipe, None, 0, None, None, Some(&raw mut available)) }.map_err(win)?;
    if available == 0 {
        return Ok(None);
    }
    if available as usize > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "service message exceeds limit",
        ));
    }
    let mut frame = vec![0; available as usize];
    let mut count = 0;
    // SAFETY: buffer/count are valid writable storage; handle is synchronous and nonblocking.
    match unsafe { ReadFile(pipe, Some(&mut frame), Some(&raw mut count), None) } {
        Ok(()) if count == available => Ok(Some(frame)),
        Ok(()) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incorrect service frame length",
        )),
        Err(error) if error.code() == ERROR_NO_DATA.to_hresult() => {
            // A disconnected server endpoint also reports NO_DATA. Peek distinguishes it.
            // SAFETY: no buffer is supplied and no bytes are consumed.
            unsafe { PeekNamedPipe(pipe, None, 0, None, None, None) }.map_err(win)?;
            Ok(None)
        }
        Err(error) => Err(win(error)),
    }
}
fn write_frame(pipe: HANDLE, frame: &[u8; FRAME]) -> io::Result<()> {
    write_message(pipe, frame)
}
fn write_message(pipe: HANDLE, frame: &[u8]) -> io::Result<()> {
    let mut count = 0;
    // SAFETY: frame remains valid for this synchronous nonblocking write.
    unsafe { WriteFile(pipe, Some(frame), Some(&raw mut count), None) }.map_err(win)?;
    if count as usize != frame.len() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "service pipe is full",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod fixture_fence_tests {
    use super::*;
    use crate::process_monitor::{
        CaptureMode, CaptureSource, Direction, NetworkEventBytes, NetworkInterface,
        ProcessIdentity, Protocol, TcpSampler,
        fixture_provenance::{
            Accounting, FixtureTarget, NumericProperty, SourceRecord, fixture_process_birth,
        },
    };
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    fn poll_reply(server: &mut PipeServer, client: &mut PipeClient) -> FixtureReply {
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            server.poll().unwrap();
            if let Some(reply) = client.receive_fixture().unwrap() {
                return reply;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn status(server: &mut PipeServer, client: &mut PipeClient) {
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            server.poll().unwrap();
            if client.receive().unwrap().is_some() {
                return;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn boundary(server: &mut PipeServer, client: &mut PipeClient) -> FixtureBoundary {
        client.request_fixture_boundary().unwrap();
        let end = Instant::now() + Duration::from_secs(2);
        loop {
            server.poll().unwrap();
            if let Some(boundary) = client.receive_fixture_boundary().unwrap() {
                return boundary;
            }
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn snapshot(sequence: u64, identity: ProcessIdentity) -> ProcessSnapshot {
        let mut sampler = TcpSampler::new(70);
        sampler.record_network(
            identity,
            NetworkEventBytes {
                pid: std::process::id(),
                bytes: 4096,
                direction: Direction::Upload,
                protocol: Protocol::Tcp,
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
            },
        );
        let mut snapshot = sampler.sample(Duration::from_secs(1), 1000);
        snapshot.sequence = sequence;
        snapshot.consumer_thread_id = Some(93);
        snapshot.consumer_heartbeat_age_ms = Some(0);
        snapshot.capture_source = Some(CaptureSource {
            mode: CaptureMode::Owned,
            session_name: Some(String::new()),
            session_guid: Some(String::new()),
            owner: None,
            configured_network: true,
            network_schemas: Vec::new(),
            heartbeat_verified: true,
            unavailable: None,
            tcp: None,
        });
        snapshot
    }
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "one real private pipe holds the owner, source record and selection crossing in the same lifetime"
    )]
    fn owner_selection_crossing_is_starting_in_both_the_reply_and_fixture_bucket() {
        let pid = std::process::id();
        let birth = fixture_process_birth(pid).unwrap();
        let identity = ProcessIdentity {
            pid,
            started_at_100ns: Some(birth),
            name: String::new(),
        };
        let table = NetworkTopology {
            automatic_interface: Some(7),
            interfaces: vec![NetworkInterface {
                id: 7,
                connected: true,
                loopback: false,
                tunnel: true,
                addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
            }],
        };
        let name = format!(r"\\.\pipe\TrafficMonitor-fixture-fence-{pid}");
        let mut server = PipeServer::bind(&name).unwrap();
        server.publish_network_snapshot(snapshot(0, identity.clone()), Ok(table.clone()));
        let mut client = PipeClient::connect(&name, pid).unwrap();
        client.request_collection(true).unwrap();
        status(&mut server, &mut client);
        server.publish_network_snapshot(snapshot(1, identity.clone()), Ok(table.clone()));
        client
            .arm_fixture(FixtureConfig {
                run_token: "0123456789abcdef0123456789abcdef".into(),
                selection: NetworkSelection::Automatic,
                targets: vec![FixtureTarget {
                    pid,
                    birth_filetime: birth,
                    protocol: Protocol::Tcp,
                    local: "192.0.2.1:5000".parse().unwrap(),
                    remote: "203.0.113.2:443".parse().unwrap(),
                    mapping_receipt_sha256: None,
                }],
            })
            .unwrap();
        poll_reply(&mut server, &mut client).unwrap();
        let time = i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                / 100
                + 116_444_736_000_000_000,
        )
        .unwrap();
        server.fixture.record(
            &identity,
            SourceRecord {
                consumer_thread_id: 93,
                session_id: 70,
                sequence: 2,
                provider: "9a280ac0-c8e0-11d1-84e2-00c04fb998a2".into(),
                opcode: 10,
                version: 2,
                native_filetime_100ns: time,
                payload_pid: pid,
                birth_filetime: birth,
                size: 4096,
                protocol: Protocol::Tcp,
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                connid: NumericProperty {
                    value: None,
                    width_bytes: None,
                    windows_error: Some(1168),
                },
                seqnum: NumericProperty {
                    value: None,
                    width_bytes: None,
                    windows_error: Some(1168),
                },
                accounting: Accounting::SentToSampler,
            },
        );
        client.select_network(NetworkSelection::All).unwrap();
        status(&mut server, &mut client);
        server.publish_network_snapshot(snapshot(2, identity), Ok(table));
        client.request_snapshot().unwrap();
        let end = Instant::now() + Duration::from_secs(2);
        let ordinary = loop {
            server.poll().unwrap();
            if let Some(snapshot) = client.receive_snapshot().unwrap() {
                break snapshot;
            }
            assert!(Instant::now() < end);
        };
        assert_eq!(ordinary.state, CaptureState::Starting);
        assert!(ordinary.flows.is_empty());
        client.stop_fixture().unwrap();
        let receipt = poll_reply(&mut server, &mut client).unwrap().unwrap();
        assert_eq!(receipt.buckets[0].state, CaptureState::Starting);
        assert!(receipt.buckets[0].flows.is_empty());
        assert_eq!(receipt.buckets[0].selected_interval_ns, 0);
        assert_eq!(
            receipt.stop_reason.as_deref(),
            Some("OwnerSelectionChanged")
        );
        assert!(!receipt.complete);
    }
    #[test]
    fn arm_requires_the_selected_fresh_published_etw_boundary() {
        let pid = std::process::id();
        let birth = fixture_process_birth(pid).unwrap();
        let identity = ProcessIdentity {
            pid,
            started_at_100ns: Some(birth),
            name: String::new(),
        };
        let table = NetworkTopology {
            automatic_interface: Some(7),
            interfaces: vec![NetworkInterface {
                id: 7,
                connected: true,
                loopback: false,
                tunnel: true,
                addresses: vec![("192.0.2.1".parse().unwrap(), 24)],
            }],
        };
        let name = format!(r"\\.\pipe\TrafficMonitor-fixture-ready-{pid}");
        let mut server = PipeServer::bind(&name).unwrap();
        server.publish_network_snapshot(snapshot(10, identity.clone()), Ok(table.clone()));
        let mut client = PipeClient::connect(&name, pid).unwrap();
        client.request_collection(true).unwrap();
        status(&mut server, &mut client);
        client.select_network(NetworkSelection::All).unwrap();
        status(&mut server, &mut client);
        let config = FixtureConfig {
            run_token: "0123456789abcdef0123456789abcdef".into(),
            selection: NetworkSelection::All,
            targets: vec![FixtureTarget {
                pid,
                birth_filetime: birth,
                protocol: Protocol::Tcp,
                local: "192.0.2.1:5000".parse().unwrap(),
                remote: "203.0.113.2:443".parse().unwrap(),
                mapping_receipt_sha256: None,
            }],
        };
        assert!(!boundary(&mut server, &mut client).ready());
        client.arm_fixture(config.clone()).unwrap();
        assert!(poll_reply(&mut server, &mut client).is_err());
        server.publish_network_snapshot(snapshot(11, identity.clone()), Ok(table.clone()));
        assert!(!boundary(&mut server, &mut client).ready());
        let mut non_etw = snapshot(12, identity.clone());
        non_etw.capture_source = None;
        server.publish_network_snapshot(non_etw, Ok(table.clone()));
        let unavailable = boundary(&mut server, &mut client);
        assert_eq!(unavailable.state, CaptureState::Available);
        assert!(
            !unavailable.ready(),
            "Available without a published ETW source is insufficient"
        );
        client.arm_fixture(config.clone()).unwrap();
        assert!(poll_reply(&mut server, &mut client).is_err());
        server.publish_network_snapshot(snapshot(13, identity), Ok(table));
        let fresh = boundary(&mut server, &mut client);
        assert!(fresh.ready());
        assert!(!fresh.fenced);
        client.arm_fixture(config).unwrap();
        assert!(poll_reply(&mut server, &mut client).is_ok());
    }
}
