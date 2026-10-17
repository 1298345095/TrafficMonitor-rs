//! Live system endpoints, separate from interval traffic observations.
use super::{CaptureError, ProcessIdentity, Protocol};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
mod native;
mod worker;
pub use worker::ConnectionMonitor;

pub const MAX_CONNECTION_PROCESSES: usize = 512;
pub const MAX_CONNECTION_ROWS: usize = 2048;
pub const MAX_CONNECTION_BYTES: usize = 512 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionRow {
    pub protocol: Protocol,
    pub local: SocketAddr,
    pub remote: Option<SocketAddr>,
    /// Native MIB TCP state. UDP has no applicable TCP state.
    pub tcp_state: Option<u32>,
}
impl ConnectionRow {
    #[must_use]
    pub fn local_text(&self) -> String {
        self.local.to_string()
    }
    #[must_use]
    pub fn remote_text(&self) -> String {
        self.remote
            .filter(|address| !address.ip().is_unspecified())
            .map_or_else(|| "*:*".into(), |address| address.to_string())
    }
    #[must_use]
    pub fn state_text(&self) -> &'static str {
        if self.protocol == Protocol::Udp {
            return "-";
        }
        match self.tcp_state {
            Some(1) => "CLOSED",
            Some(2) => "LISTENING",
            Some(3) => "SYN_SENT",
            Some(4) => "SYN_RCVD",
            Some(5) => "ESTABLISHED",
            Some(6) => "FIN_WAIT1",
            Some(7) => "FIN_WAIT2",
            Some(8) => "CLOSE_WAIT",
            Some(9) => "CLOSING",
            Some(10) => "LAST_ACK",
            Some(11) => "TIME_WAIT",
            Some(12) => "DELETE_TCB",
            _ => "UNKNOWN",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessConnections {
    pub identity: ProcessIdentity,
    pub path: Option<String>,
    pub path_error: Option<CaptureError>,
    pub rows: Vec<ConnectionRow>,
    /// False when this member's rows were truncated or a system table failed.
    pub rows_complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionSnapshot {
    pub session_id: u64,
    pub sequence: u64,
    pub sampled_at_unix_ms: u64,
    pub processes: Vec<ProcessConnections>,
    /// Whole-table failures, distinct from one inaccessible process/path.
    pub errors: Vec<CaptureError>,
    pub truncated: bool,
}
impl ConnectionSnapshot {
    pub(crate) fn limit_bytes(&mut self, budget: usize) {
        while serde_json::to_vec(self).map_or(true, |bytes| bytes.len() > budget) {
            self.truncated = true;
            if self.processes.len() > 1 {
                self.processes.truncate(self.processes.len() / 2);
            } else if let Some(process) = self
                .processes
                .first_mut()
                .filter(|process| !process.rows.is_empty())
            {
                process.rows.truncate(process.rows.len() / 2);
                process.rows_complete = false;
            } else if !self.processes.is_empty() {
                self.processes.clear();
            } else {
                break;
            }
        }
    }
    #[must_use]
    pub fn within_limits(&self) -> bool {
        self.processes.len() <= MAX_CONNECTION_PROCESSES
            && self
                .processes
                .iter()
                .map(|process| process.rows.len())
                .sum::<usize>()
                <= MAX_CONNECTION_ROWS
            && self.processes.iter().all(|process| {
                process.identity.name.chars().count() <= 256
                    && process.path.as_ref().is_none_or(|path| path.len() <= 1024)
            })
            && serde_json::to_vec(self).is_ok_and(|bytes| bytes.len() <= MAX_CONNECTION_BYTES)
    }
    /// Reads live tables on a background caller, independently of ETW traffic.
    /// Query failures are values so partial/unavailable information remains visible.
    #[must_use]
    pub fn query(
        session_id: u64,
        sequence: u64,
        sampled_at_unix_ms: u64,
        identities: &[ProcessIdentity],
    ) -> Self {
        native::query(session_id, sequence, sampled_at_unix_ms, identities)
    }
}
