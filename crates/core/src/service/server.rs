//! Collection leases and typed request dispatch over local authenticated connections.
use super::{
    intervals,
    lease::CollectionLease,
    native::ServerPipe,
    protocol::{CollectionState, CollectionStatus, MAX_MESSAGE, Request},
    snapshot::{SNAPSHOT_ENVELOPE_BYTES, limit_connections},
};
use crate::{
    network::NetworkSelection,
    process_monitor::{
        CaptureError, CaptureState, NetworkTopology, ProcessSnapshot,
        fixture_provenance::{
            FixtureBoundary, FixtureCommand, FixtureHandle, FixtureReply, MAX_REQUEST_BYTES,
        },
        select_snapshot,
    },
};
use std::io;

enum Reply {
    Message,
    Intervals,
}

struct Connection {
    pipe: ServerPipe,
    connected: bool,
    pending_reply: Option<Reply>,
    peer_pid: u32,
    fixture_used: bool,
    lease: CollectionLease,
}
impl Connection {
    fn new(pipe: ServerPipe) -> Self {
        Self {
            pipe,
            connected: false,
            pending_reply: None,
            peer_pid: 0,
            fixture_used: false,
            lease: CollectionLease::default(),
        }
    }

    fn disconnect(&mut self) {
        self.pipe.disconnect();
        self.connected = false;
        self.pending_reply = None;
        self.lease = CollectionLease::default();
        self.fixture_used = false;
    }

    fn reply(&mut self, bytes: Vec<u8>, kind: Reply) {
        self.pending_reply = Some(kind);
        match self.pipe.start_write(bytes) {
            Ok(true) => self.complete_reply(),
            Ok(false) => {}
            Err(_) => self.disconnect(),
        }
    }

    fn complete_reply(&mut self) {
        if matches!(self.pending_reply.take(), Some(Reply::Intervals)) {
            self.lease.intervals_delivered();
        }
    }

    fn poll_reply(&mut self) -> bool {
        if self.pending_reply.is_none() {
            return true;
        }
        match self.pipe.poll_write() {
            Ok(true) => {
                self.complete_reply();
                true
            }
            Ok(false) => false,
            Err(_) => {
                self.disconnect();
                false
            }
        }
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
        Ok(Self {
            fixture: FixtureHandle::default(),
            fixture_owner: None,
            connections: ServerPipe::bind(name)?
                .into_iter()
                .map(Connection::new)
                .collect(),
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
            .filter(|connection| connection.lease.requested())
        {
            let (mut snapshot, _) =
                connection
                    .lease
                    .projection(&self.snapshot, self.topology.as_ref(), false);
            // A table-serialization failure omits only the independent table on this
            // best-effort delivery path. The ordinary snapshot request propagates it.
            let _ = limit_connections(
                &mut snapshot,
                SNAPSHOT_ENVELOPE_BYTES + intervals::ENVELOPE_BYTES,
            );
            connection.lease.enqueue(snapshot);
        }
    }
    /// One collector serves all active leases; no desktop window owns a collector.
    #[must_use]
    pub fn refresh_ms(&self) -> u32 {
        self.connections
            .iter()
            .filter(|connection| connection.lease.requested())
            .map(|connection| connection.lease.refresh_ms())
            .min()
            .unwrap_or(500)
    }
    /// Uses elapsed wall time; completed intervals retain their sampler's actual duration.
    #[must_use]
    pub fn publication_due(&self, elapsed: std::time::Duration) -> bool {
        elapsed >= std::time::Duration::from_millis(u64::from(self.refresh_ms()))
    }
    #[must_use]
    pub fn fixture_provenance(&self) -> FixtureHandle {
        self.fixture.clone()
    }
    fn seal_fixture(&self) {
        if let Some(owner) = self.fixture_owner {
            let (view, fenced) = self.connections[owner].lease.projection(
                &self.snapshot,
                self.topology.as_ref(),
                false,
            );
            self.fixture
                .seal(&self.snapshot, self.topology.as_ref(), &view, fenced);
        }
    }
    fn fixture_boundary(&self, index: usize) -> FixtureBoundary {
        let connection = &self.connections[index];
        let (view, fenced) =
            connection
                .lease
                .projection(&self.snapshot, self.topology.as_ref(), false);
        FixtureBoundary {
            requested: connection.lease.requested(),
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
    #[must_use]
    pub fn attribution_status(&self) -> (CaptureState, Option<CaptureError>) {
        if let Some(topology) = &self.topology {
            for connection in self.connections.iter().filter(|c| c.lease.requested()) {
                let snapshot = select_snapshot(
                    self.snapshot.clone(),
                    connection.lease.selection(),
                    topology,
                );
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
            .filter(|connection| connection.lease.requested())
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
    pub fn poll(&mut self) -> io::Result<()> {
        self.fixture.tick();
        for index in 0..self.connections.len() {
            let connection = &mut self.connections[index];
            if !connection.connected {
                match connection.pipe.accept() {
                    Ok(true) => connection.connected = true,
                    Ok(false) => continue,
                    Err(error) if matches!(error.raw_os_error(), Some(109 | 232)) => {
                        connection.disconnect();
                        continue;
                    }
                    Err(error) => return Err(error),
                }
            }
            // A slow reader holds only its own reply. Complete its write before
            // reading another request, so dispatch, impersonation and delivery
            // acknowledgement stay in request order for this connection.
            if !connection.poll_reply() {
                continue;
            }
            let bytes = match connection.pipe.read() {
                Ok(None) => continue,
                Ok(Some(bytes)) => bytes,
                Err(_) => {
                    connection.disconnect();
                    continue;
                }
            };
            if bytes.starts_with(b"TMF1") {
                self.poll_fixture(index, &bytes);
                continue;
            }
            let Ok(request) = Request::decode(&bytes) else {
                connection.disconnect();
                continue;
            };
            let Some(peer_pid) = connection.pipe.interactive_peer() else {
                connection.disconnect();
                continue;
            };
            connection.peer_pid = peer_pid;
            self.dispatch(index, request)?;
        }
        if let Some(index) = self.fixture_owner {
            if !self.connections[index].connected {
                self.fixture.clear();
                self.fixture_owner = None;
            } else if !self.connections[index].lease.requested() {
                self.fixture.stop("Released");
            }
        }
        Ok(())
    }
    fn dispatch(&mut self, index: usize, request: Request) -> io::Result<()> {
        match request {
            Request::Intervals => {
                let refresh_ms = self.refresh_ms();
                let connection = &mut self.connections[index];
                let Ok((reply, count)) = connection.lease.interval_reply(refresh_ms) else {
                    connection.disconnect();
                    return Ok(());
                };
                connection.lease.intervals_sending(count);
                connection.reply(reply, Reply::Intervals);
                return Ok(());
            }
            Request::Snapshot { diagnostics } => {
                let connection = &mut self.connections[index];
                let (mut snapshot, _) = connection.lease.projection(
                    &self.snapshot,
                    self.topology.as_ref(),
                    diagnostics,
                );
                limit_connections(&mut snapshot, SNAPSHOT_ENVELOPE_BYTES)?;
                let reply = serde_json::to_vec(&snapshot).map_err(io::Error::other)?;
                if reply.len() > MAX_MESSAGE {
                    connection.disconnect();
                } else {
                    connection.reply(reply, Reply::Message);
                }
                return Ok(());
            }
            Request::Collection(requested) => {
                self.connections[index].lease.request_collection(
                    requested,
                    &self.snapshot,
                    self.topology.as_ref(),
                );
            }
            Request::Refresh(refresh_ms) => {
                self.connections[index].lease.set_refresh_ms(refresh_ms);
            }
            Request::SelectNetwork { selection, changed } => {
                if selection != self.connections[index].lease.selection() || changed {
                    if self.fixture_owner == Some(index) {
                        self.fixture.invalidate("OwnerSelectionChanged");
                    }
                    self.connections[index].lease.select_network(
                        selection,
                        changed,
                        &self.snapshot,
                        self.topology.as_ref(),
                    );
                }
            }
            Request::Status => {}
        }
        let reply = self.status().encode().to_vec();
        self.connections[index].reply(reply, Reply::Message);
        Ok(())
    }

    fn poll_fixture(&mut self, index: usize, bytes: &[u8]) {
        let peer = self.connections[index].pipe.interactive_peer();
        if bytes.len() > MAX_REQUEST_BYTES || peer.is_none() {
            self.connections[index].disconnect();
            return;
        }
        let command = serde_json::from_slice::<FixtureCommand>(&bytes[4..]);
        if matches!(&command, Ok(FixtureCommand::Boundary)) {
            if let Ok(bytes) = serde_json::to_vec(&self.fixture_boundary(index)) {
                self.connections[index].reply(bytes, Reply::Message);
            }
            return;
        }
        let reply: FixtureReply = (|| {
            let command = command.map_err(|_| "invalid fixture command".to_owned())?;
            match command {
                FixtureCommand::Boundary => return Err("invalid fixture command".into()),
                FixtureCommand::Arm(config) => {
                    if !self.connections[index].lease.requested()
                        || self.connections[index].fixture_used
                        || self.fixture_owner.is_some()
                        || config.selection != self.connections[index].lease.selection()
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
            self.connections[index].reply(bytes, Reply::Message);
        }
    }

    #[must_use]
    pub fn requesting_processes(&self) -> Vec<u32> {
        self.connections
            .iter()
            .filter(|connection| connection.lease.requested())
            .map(|connection| connection.peer_pid)
            .collect()
    }
    #[must_use]
    pub fn requested_networks(&self) -> Vec<(u32, NetworkSelection)> {
        self.connections
            .iter()
            .filter(|c| c.lease.requested())
            .map(|c| (c.peer_pid, c.lease.selection()))
            .collect()
    }
}

#[cfg(test)]
mod fixture_fence_tests;
#[cfg(test)]
mod overlapped_tests;
#[cfg(test)]
mod refresh_tests;
