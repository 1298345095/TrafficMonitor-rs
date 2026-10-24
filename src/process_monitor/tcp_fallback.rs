//! Connection-scoped TCP EStats deltas; kernel collection is shared and is never disabled here.
mod backend;
mod native;
use super::{
    CaptureError, CaptureState, FlowTraffic, ProcessIdentity, ProcessSnapshot, Protocol, TcpSampler,
};
use std::{collections::BTreeMap, net::SocketAddr, time::Duration};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TcpConnectionKey {
    pub identity: ProcessIdentity,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub created_at_100ns: i64,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct TcpCounters {
    pub enabled: bool,
    pub newly_enabled: bool,
    pub outgoing: u64,
    pub incoming: u64,
}
pub(crate) struct TcpObservation {
    pub connection: TcpConnectionKey,
    pub counters: Result<TcpCounters, CaptureError>,
}
pub(crate) struct TcpFallbackSampler {
    sampler: TcpSampler,
    previous: BTreeMap<TcpConnectionKey, TcpCounters>,
    initialized: bool,
}
impl TcpFallbackSampler {
    pub(crate) fn new(epoch: u64) -> Self {
        Self {
            sampler: TcpSampler::new(epoch),
            previous: BTreeMap::new(),
            initialized: false,
        }
    }
    pub(crate) fn sample(
        &mut self,
        poll: Result<Vec<TcpObservation>, CaptureError>,
        elapsed: Duration,
        unix_ms: u64,
    ) -> ProcessSnapshot {
        let first = !self.initialized;
        self.initialized = true;
        let mut next = BTreeMap::new();
        let mut baseline = first;
        let mut error = None;
        match poll {
            Err(failure) => {
                error = Some(failure);
                self.previous.clear();
            }
            Ok(observations) => {
                for observation in observations {
                    if observation.connection.identity.started_at_100ns.is_none()
                        || observation.connection.identity.pid == 0
                        || observation.connection.created_at_100ns <= 0
                    {
                        error.get_or_insert(CaptureError {
                            operation: "TCP process lifetime".into(),
                            windows_error: None,
                            message: "process lifetime or connection creation evidence unavailable"
                                .into(),
                        });
                        continue;
                    }
                    match observation.counters {
                        Err(failure) => {
                            error = Some(failure);
                        }
                        Ok(counters) if counters.enabled => {
                            let previous = self
                                .previous
                                .get(&observation.connection)
                                .filter(|_| !counters.newly_enabled);
                            if let Some((up, down)) = previous.and_then(|previous| {
                                Some((
                                    counters.outgoing.checked_sub(previous.outgoing)?,
                                    counters.incoming.checked_sub(previous.incoming)?,
                                ))
                            }) {
                                self.sampler.record_flow(FlowTraffic {
                                    identity: observation.connection.identity.clone(),
                                    protocol: Protocol::Tcp,
                                    source: observation.connection.local,
                                    destination: observation.connection.remote,
                                    interface_id: None,
                                    upload_bytes: up,
                                    download_bytes: down,
                                });
                            } else {
                                baseline = true;
                            }
                            next.insert(observation.connection, counters);
                        }
                        Ok(_) => {
                            baseline = true;
                            error.get_or_insert(CaptureError {
                                operation: "TCP EStats collection disabled".into(),
                                windows_error: None,
                                message:
                                    "RW.EnableCollection is false; dynamic counters are undefined"
                                        .into(),
                            });
                        }
                    }
                }
            }
        }
        if self.previous.keys().any(|key| !next.contains_key(key)) {
            baseline = true;
            error.get_or_insert(CaptureError {
                operation: "TCP EStats connection lifecycle".into(), windows_error: None,
                message: "connection disappeared or became unreadable; final unread counter tail is unavailable".into(),
            });
        }
        self.previous = next;
        let mut snapshot = self.sampler.sample(elapsed, unix_ms);
        if let Some(error) = error {
            snapshot.state = CaptureState::Interrupted;
            snapshot.error = Some(error);
        } else if baseline {
            snapshot.state = if first {
                CaptureState::Starting
            } else {
                CaptureState::Interrupted
            };
            if !first {
                snapshot.error = Some(CaptureError { operation: "TCP EStats baseline".into(), windows_error: None, message: "new connection, counter reset or read gap; only a new baseline is available".into() });
            }
        }
        if snapshot.state != CaptureState::Available {
            snapshot.interval_ns = 0;
            snapshot.processes.clear();
            snapshot.flows.clear();
        }
        snapshot
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_monitor::{CaptureState, ProcessIdentity};
    use std::time::Duration;

    fn observation(out: u64, incoming: u64) -> TcpObservation {
        TcpObservation {
            connection: TcpConnectionKey {
                identity: ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "fixture.exe".into(),
                },
                local: "192.0.2.1:40000".parse().unwrap(),
                remote: "198.51.100.2:443".parse().unwrap(),
                created_at_100ns: 200,
            },
            counters: Ok(TcpCounters {
                enabled: true,
                newly_enabled: false,
                outgoing: out,
                incoming,
            }),
        }
    }
    #[test]
    fn reenabled_collection_always_discards_old_baseline_even_when_windows_keeps_counters() {
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(Ok(vec![observation(1000, 0)]), Duration::from_secs(1), 1000);
        let mut reenabled = observation(9000, 0);
        reenabled.counters.as_mut().unwrap().newly_enabled = true;
        let gap = sampler.sample(Ok(vec![reenabled]), Duration::from_secs(2), 2000);
        assert_eq!(gap.state, CaptureState::Interrupted);
        assert_eq!(gap.interval_ns, 0);
        assert!(gap.processes.is_empty());
        let next = sampler.sample(Ok(vec![observation(9500, 0)]), Duration::from_secs(3), 3000);
        assert_eq!(next.processes[0].upload_bytes, 500);
    }

    #[test]
    fn unknown_process_lifetime_never_receives_repeated_connection_bytes() {
        let mut sampler = TcpFallbackSampler::new(42);
        let row = |out| {
            let mut row = observation(out, 0);
            row.connection.identity.started_at_100ns = None;
            row
        };
        sampler.sample(Ok(vec![row(1000)]), Duration::from_secs(1), 1000);
        let unknown = sampler.sample(Ok(vec![row(2000)]), Duration::from_secs(2), 2000);
        assert_eq!(unknown.state, CaptureState::Interrupted);
        assert!(unknown.processes.is_empty());
        assert_eq!(unknown.error.unwrap().operation, "TCP process lifetime");
    }

    #[test]
    fn disabled_collection_never_reads_undefined_bytes_and_a_read_gap_starts_a_new_baseline() {
        let mut sampler = TcpFallbackSampler::new(42);
        sampler.sample(
            Ok(vec![observation(1000, 2000)]),
            Duration::from_secs(1),
            1000,
        );
        let mut disabled = observation(9_000_000_000, 9_000_000_000);
        disabled.counters.as_mut().unwrap().enabled = false;
        let failed = sampler.sample(Ok(vec![disabled]), Duration::from_secs(2), 2000);
        assert_eq!(failed.state, CaptureState::Interrupted);
        assert_eq!(
            failed.error.unwrap().operation,
            "TCP EStats collection disabled"
        );
        assert!(failed.processes.is_empty());
        let restored = sampler.sample(
            Ok(vec![observation(100_000, 200_000)]),
            Duration::from_secs(3),
            3000,
        );
        assert_eq!(restored.state, CaptureState::Interrupted);
        assert!(restored.processes.is_empty());
        let next = sampler.sample(
            Ok(vec![observation(104_096, 208_192)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(next.state, CaptureState::Available);
        assert_eq!(next.processes[0].upload_bytes, 4096);
        assert_eq!(next.processes[0].download_bytes, 8192);
    }

    #[test]
    fn connection_close_discards_the_unread_tail_interval_without_subtracting_pid_totals() {
        let mut sampler = TcpFallbackSampler::new(42);
        let second = |out| {
            let mut row = observation(out, 0);
            row.connection.local = "192.0.2.1:40001".parse().unwrap();
            row
        };
        sampler.sample(
            Ok(vec![observation(1000, 0), second(2000)]),
            Duration::from_secs(2),
            2000,
        );
        let complete = sampler.sample(
            Ok(vec![observation(1500, 0), second(2500)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(complete.processes[0].upload_bytes, 1000);
        let closing = sampler.sample(Ok(vec![second(3000)]), Duration::from_secs(6), 6000);
        assert_eq!(
            closing.state,
            CaptureState::Interrupted,
            "a closed connection's unread tail cannot be reported as complete zero"
        );
        assert_eq!(closing.interval_ns, 0);
        assert!(closing.processes.is_empty());
        let later = sampler.sample(Ok(vec![second(3500)]), Duration::from_secs(8), 8000);
        assert_eq!(later.state, CaptureState::Available);
        assert_eq!(later.processes[0].upload_bytes, 500);
    }

    #[test]
    fn first_poll_only_establishes_baselines_and_later_deltas_preserve_more_than_four_gibibytes() {
        let mut sampler = TcpFallbackSampler::new(42);
        let first = sampler.sample(
            Ok(vec![observation(10_000, 20_000)]),
            Duration::from_secs(2),
            2000,
        );
        assert_eq!(first.state, CaptureState::Starting);
        assert_eq!(first.interval_ns, 0);
        assert!(first.processes.is_empty());
        let next = sampler.sample(
            Ok(vec![observation(5_368_719_120, 24_096)]),
            Duration::from_secs(4),
            4000,
        );
        assert_eq!(next.state, CaptureState::Available);
        assert_eq!(next.interval_ns, 2_000_000_000);
        assert_eq!(next.processes[0].upload_bytes, 5_368_709_120);
        assert_eq!(next.processes[0].download_bytes, 4096);
        assert_eq!(next.flows[0].upload_bytes, 5_368_709_120);
    }
}
