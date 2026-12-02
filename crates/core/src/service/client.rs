//! Desktop operations over the authenticated, nonblocking collection transport.
use super::{
    intervals::{self, IntervalBatch},
    native::Pipe,
    protocol::{CollectionStatus, Request, valid_refresh_ms},
    snapshot::validate_snapshot,
};
use crate::{
    network::NetworkSelection,
    process_monitor::{
        ProcessSnapshot,
        fixture_provenance::{
            FixtureBoundary, FixtureCommand, FixtureConfig, FixtureReply, MAX_REQUEST_BYTES,
        },
    },
};
use std::io;

/// Desktop connection. The caller supplies the SCM-observed server PID, preventing pipe spoofing.
pub struct PipeClient {
    pipe: Pipe,
}
impl PipeClient {
    /// Selects the data-completion period for this lease. The fastest active lease wins.
    /// # Errors
    /// Rejects periods outside the retained legacy range, or a disconnected/busy pipe.
    pub fn set_refresh_ms(&mut self, refresh_ms: u32) -> io::Result<()> {
        self.send(Request::Refresh(refresh_ms))
    }
    /// Requests the next bounded batch of completed intervals, including explicit delivery loss.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_intervals(&mut self) -> io::Result<()> {
        self.send(Request::Intervals)
    }
    /// # Errors
    /// Rejects invalid batch framing, cadence or interval limits.
    pub fn receive_intervals(&mut self) -> io::Result<Option<IntervalBatch>> {
        let Some(bytes) = self.pipe.read()? else {
            return Ok(None);
        };
        let batch: IntervalBatch = serde_json::from_slice(&bytes)?;
        if !valid_refresh_ms(batch.refresh_ms) || batch.snapshots.len() > intervals::MAX_INTERVALS {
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
        self.pipe
            .read()?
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
        self.pipe.write(&bytes)
    }
    /// # Errors
    /// Returns invalid/oversized replies, without interpreting ordinary global snapshots.
    pub fn receive_fixture(&mut self) -> io::Result<Option<FixtureReply>> {
        self.pipe
            .read()?
            .map(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::other))
            .transpose()
    }
    /// Connects only to a server with the expected OS-reported process identity.
    /// # Errors
    /// Returns missing/busy/access errors or `PermissionDenied` for an unexpected server.
    pub fn connect(name: &str, expected_pid: u32) -> io::Result<Self> {
        Ok(Self {
            pipe: Pipe::connect(name, expected_pid)?,
        })
    }
    /// Sends a collection lease request; availability is reported by the TCP snapshot.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_collection(&mut self, requested: bool) -> io::Result<()> {
        self.send(Request::Collection(requested))
    }
    /// Updates only this connection's network choice, preserving its collection lease.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn select_network(&mut self, selection: NetworkSelection) -> io::Result<()> {
        self.send_network_selection(selection, false)
    }
    /// Carries an explicit changed-choice boundary across a replacement connection.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn select_network_at_boundary(&mut self, selection: NetworkSelection) -> io::Result<()> {
        self.send_network_selection(selection, true)
    }
    fn send_network_selection(
        &mut self,
        selection: NetworkSelection,
        changed: bool,
    ) -> io::Result<()> {
        self.send(Request::SelectNetwork { selection, changed })
    }
    /// Requests actual service state without changing collection demand.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_status(&mut self) -> io::Result<()> {
        self.send(Request::Status)
    }
    /// Requests the latest TCP interval without performing collection on the desktop.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_snapshot(&mut self) -> io::Result<()> {
        self.send(Request::Snapshot { diagnostics: false })
    }

    /// Requests one interval with bounded, potentially sensitive attribution inputs.
    /// Does not change collection demand, selection, or the availability verdict.
    /// # Errors
    /// Returns a disconnected or busy pipe error.
    pub fn request_snapshot_with_attribution_diagnostics(&mut self) -> io::Result<()> {
        self.send(Request::Snapshot { diagnostics: true })
    }

    /// Reads a bounded snapshot without waiting; a released lease receives Idle.
    /// # Errors
    /// Returns disconnected or invalid protocol errors.
    pub fn receive_snapshot(&mut self) -> io::Result<Option<ProcessSnapshot>> {
        let Some(bytes) = self.pipe.read()? else {
            return Ok(None);
        };
        let snapshot: ProcessSnapshot = serde_json::from_slice(&bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        validate_snapshot(&snapshot)?;
        Ok(Some(snapshot))
    }
    fn send(&self, command: Request) -> io::Result<()> {
        self.pipe.write(&command.encode()?)
    }
    /// Reads one response without waiting on the desktop UI thread.
    /// # Errors
    /// Returns a disconnect or invalid protocol error.
    pub fn receive(&mut self) -> io::Result<Option<CollectionStatus>> {
        self.pipe
            .read()?
            .map(|bytes| CollectionStatus::decode(&bytes))
            .transpose()
    }
}
