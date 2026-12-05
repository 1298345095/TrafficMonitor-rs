//! The connection table worker and its diagnostics share one capture epoch.
use std::io;
use traffic_monitor_core::{
    diagnostics::{Event, Level, RunLog},
    process_monitor::{
        CaptureError, CaptureState, ConnectionMonitor, ConnectionSnapshot, ProcessSnapshot,
    },
};

pub(super) struct SessionConnections {
    monitor: ConnectionMonitor,
    target_budget_reported: bool,
    last_table_status: Option<TableStatus>,
}

#[derive(PartialEq, Eq)]
struct TableStatus {
    errors: Vec<CaptureError>,
    truncated: bool,
    unavailable: usize,
}

impl SessionConnections {
    pub(super) fn start(session_id: u64) -> Self {
        Self {
            monitor: ConnectionMonitor::start(session_id),
            target_budget_reported: false,
            last_table_status: None,
        }
    }

    pub(super) fn attach_table(
        &mut self,
        snapshot: &mut ProcessSnapshot,
        log: &mut RunLog,
    ) -> io::Result<()> {
        if snapshot.state != CaptureState::Available {
            return Ok(());
        }
        let identities: Vec<_> = snapshot
            .processes
            .iter()
            .map(|process| process.identity.clone())
            .collect();
        let session_id = snapshot.session_id;
        if self.monitor.observe(&identities) && !self.target_budget_reported {
            log.record(Event {
                level: Level::Warning,
                module: "process_connections",
                operation: "target_budget",
                result: "degraded",
                windows_error: None,
                details: &format!(
                    "session_id={session_id}; at most 512 recently active lifetime targets; \
                     evicted members are unavailable, not zero; other verified targets remain exact"
                ),
            })?;
            self.target_budget_reported = true;
        }
        snapshot.connections = self.monitor.snapshot();
        if let Some(table) = &snapshot.connections {
            self.record_table_status(table, log)?;
        }
        Ok(())
    }

    fn record_table_status(
        &mut self,
        table: &ConnectionSnapshot,
        log: &mut RunLog,
    ) -> io::Result<()> {
        let unavailable = table
            .processes
            .iter()
            .filter(|process| process.identity.started_at_100ns.is_none())
            .count();
        let status = TableStatus {
            errors: table.errors.clone(),
            truncated: table.truncated,
            unavailable,
        };
        if self.last_table_status.as_ref() == Some(&status) {
            return Ok(());
        }
        let available = status.errors.is_empty() && !status.truncated && unavailable == 0;
        log.record(Event {
            level: if available {
                Level::Info
            } else {
                Level::Warning
            },
            module: "process_connections",
            operation: "table_state",
            result: if available { "available" } else { "partial" },
            windows_error: status.errors.iter().find_map(|error| error.windows_error),
            details: &format!(
                "session_id={}; table_sequence={}; targets={}; unavailable_identities={unavailable}; \
                 truncated={}; errors={:?}; four all-interface tables; no endpoints or paths logged",
                table.session_id, table.sequence, table.processes.len(), table.truncated, table.errors
            ),
        })?;
        self.last_table_status = Some(status);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn identical_table_status_is_reported_again_in_a_new_epoch() {
        let dir = std::env::temp_dir().join(format!(
            "TrafficMonitor-connection-status-{}",
            std::process::id()
        ));
        let mut log = RunLog::start_service(&dir).unwrap();
        let mut connections = SessionConnections::start(11);
        let mut table = ConnectionSnapshot {
            session_id: 11,
            sequence: 1,
            sampled_at_unix_ms: 0,
            processes: Vec::new(),
            errors: Vec::new(),
            truncated: false,
        };
        connections.record_table_status(&table, &mut log).unwrap();
        table.sequence += 1;
        connections.record_table_status(&table, &mut log).unwrap();
        table.truncated = true;
        connections.record_table_status(&table, &mut log).unwrap();

        table.session_id = 12;
        table.sequence = 1;
        connections = SessionConnections::start(table.session_id);
        connections.record_table_status(&table, &mut log).unwrap();

        let records = fs::read_to_string(log.path()).unwrap();
        let mut events = records
            .lines()
            .filter(|line| line.contains("operation=table_state"));
        for (result, table) in [
            ("result=available", "session_id=11; table_sequence=1;"),
            ("result=partial", "session_id=11; table_sequence=2;"),
            ("result=partial", "session_id=12; table_sequence=1;"),
        ] {
            let event = events.next().unwrap();
            assert!(event.contains(result) && event.contains(table), "{event}");
        }
        assert!(events.next().is_none());

        drop(log);
        fs::remove_dir_all(dir).unwrap();
    }
}
