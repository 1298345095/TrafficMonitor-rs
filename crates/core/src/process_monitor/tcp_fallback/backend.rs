//! The IP Helper boundary can only request collection=true; it has no disable operation.
use super::{TcpConnectionKey, TcpCounters, TcpObservation};
use crate::process_monitor::{CaptureError, ProcessIdentity};
use std::{collections::BTreeSet, net::SocketAddr};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct TcpConnection {
    pub pid: u32,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub created_at_100ns: i64,
}
pub(super) trait TcpApi {
    fn rows(&mut self) -> Result<Vec<TcpConnection>, CaptureError>;
    fn identity(&mut self, pid: u32) -> Result<ProcessIdentity, CaptureError>;
    fn alive(&mut self, identity: &ProcessIdentity) -> Result<bool, CaptureError>;
    fn read(&mut self, connection: &TcpConnection) -> Result<TcpCounters, CaptureError>;
    fn enable(&mut self, connection: &TcpConnection) -> Result<(), CaptureError>;
}
pub(super) fn poll_with(api: &mut impl TcpApi) -> Result<Vec<TcpObservation>, CaptureError> {
    let rows = api.rows()?;
    unique_tuples(&rows)?;
    let mut observations = Vec::new();
    for row in rows {
        if super::loopback(row.local) || super::loopback(row.remote) {
            continue;
        }
        let (identity, counters) = match api.identity(row.pid) {
            Ok(identity) => {
                let counters = read_enabled(api, &row);
                (identity, counters)
            }
            Err(error) => (
                ProcessIdentity {
                    pid: row.pid,
                    started_at_100ns: None,
                    name: smol_str::format_smolstr!("PID {}", row.pid),
                },
                Err(error),
            ),
        };
        observations.push(TcpObservation {
            connection: TcpConnectionKey {
                identity,
                local: row.local,
                remote: row.remote,
                created_at_100ns: row.created_at_100ns,
            },
            counters,
        });
    }
    let after = api.rows()?;
    unique_tuples(&after)?;
    let after: BTreeSet<_> = after.into_iter().collect();
    for observation in &mut observations {
        if observation.counters.is_err() {
            continue;
        }
        let key = &observation.connection;
        let row = TcpConnection {
            pid: key.identity.pid,
            local: key.local,
            remote: key.remote,
            created_at_100ns: key.created_at_100ns,
        };
        if after.contains(&row) {
            observation.counters = match api.alive(&key.identity) {
                Ok(true) => observation.counters.clone(),
                Ok(false) => Err(CaptureError {
                    operation: "TCP process lifetime".into(),
                    windows_error: None,
                    message: "owning process ended during the counter read".into(),
                }),
                Err(error) => Err(error),
            };
        } else {
            observation.counters = Err(CaptureError {
                operation: "TCP connection changed".into(),
                windows_error: None,
                message:
                    "connection tuple/generation changed while reading EStats; sample discarded"
                        .into(),
            });
        }
    }
    Ok(observations)
}
fn unique_tuples(rows: &[TcpConnection]) -> Result<(), CaptureError> {
    let mut seen = BTreeSet::new();
    for row in rows {
        if super::loopback(row.local) || super::loopback(row.remote) {
            continue;
        }
        // EStats selects by endpoints, without PID or creation time. Ambiguous table
        // evidence cannot safely identify which connection its counters describe.
        if !seen.insert((
            super::flow_endpoint(row.local),
            super::flow_endpoint(row.remote),
        )) {
            return Err(CaptureError {
                operation: "TCP connection evidence".into(),
                windows_error: None,
                message:
                    "duplicate or mapped-alias connection tuple; counter attribution is unavailable"
                        .into(),
            });
        }
    }
    Ok(())
}
fn read_enabled(api: &mut impl TcpApi, row: &TcpConnection) -> Result<TcpCounters, CaptureError> {
    let mut counters = api.read(row)?;
    if !counters.enabled {
        api.enable(row)?;
        counters = api.read(row)?;
        if !counters.enabled {
            return Err(CaptureError { operation: "TCP EStats collection disabled".into(), windows_error: None, message: "RW.EnableCollection remains false after successful enable; counters are undefined".into() });
        }
        counters.newly_enabled = true;
    }
    Ok(counters)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    struct Fixture {
        rows: VecDeque<Vec<TcpConnection>>,
        reads: usize,
        enables: usize,
        fail_enable: bool,
        values: VecDeque<Result<TcpCounters, CaptureError>>,
    }
    fn connection() -> TcpConnection {
        TcpConnection {
            pid: 42,
            local: "192.0.2.1:40000".parse().unwrap(),
            remote: "198.51.100.2:443".parse().unwrap(),
            created_at_100ns: 200,
        }
    }
    impl TcpApi for Fixture {
        fn rows(&mut self) -> Result<Vec<TcpConnection>, CaptureError> {
            Ok(self.rows.pop_front().unwrap())
        }
        fn identity(&mut self, pid: u32) -> Result<ProcessIdentity, CaptureError> {
            Ok(ProcessIdentity {
                pid,
                started_at_100ns: Some(100),
                name: "fixture.exe".into(),
            })
        }
        fn alive(&mut self, _: &ProcessIdentity) -> Result<bool, CaptureError> {
            Ok(true)
        }
        fn read(&mut self, _: &TcpConnection) -> Result<TcpCounters, CaptureError> {
            self.reads += 1;
            if let Some(value) = self.values.pop_front() {
                return value;
            }
            Ok(TcpCounters {
                enabled: false,
                newly_enabled: false,
                outgoing: u64::MAX,
                incoming: u64::MAX,
            })
        }
        fn enable(&mut self, _: &TcpConnection) -> Result<(), CaptureError> {
            self.enables += 1;
            if self.fail_enable {
                Err(CaptureError {
                    operation: "SetPerTcpConnectionEStats".into(),
                    windows_error: Some(5),
                    message: "controlled access denied".into(),
                })
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn duplicate_or_mapped_alias_rows_are_rejected_before_touching_shared_counters() {
        let row = connection();
        let mut alias = row.clone();
        alias.local = "[::ffff:192.0.2.1]:40000".parse().unwrap();
        alias.remote = "[::ffff:198.51.100.2]:443".parse().unwrap();
        for duplicate in [row.clone(), alias] {
            let before = vec![row.clone(), duplicate];
            let mut api = Fixture {
                rows: VecDeque::from([before.clone(), before]),
                reads: 0,
                enables: 0,
                fail_enable: false,
                values: VecDeque::new(),
            };
            let result = poll_with(&mut api);
            assert!(result.is_err());
            assert_eq!(api.reads, 0);
            assert_eq!(api.enables, 0);
        }
    }
    #[test]
    fn failed_enable_preserves_native_status_and_never_accepts_undefined_counter_data() {
        let row = connection();
        let mut api = Fixture {
            rows: VecDeque::from([vec![row.clone()], vec![row]]),
            reads: 0,
            enables: 0,
            fail_enable: true,
            values: VecDeque::new(),
        };
        let observations = poll_with(&mut api).unwrap();
        assert_eq!(
            observations[0].counters.as_ref().unwrap_err().windows_error,
            Some(5)
        );
        assert_eq!(
            api.reads, 1,
            "failed enable cannot be remembered as enabled or read as valid zero"
        );
        assert_eq!(api.enables, 1);
    }
    #[test]
    fn tuple_reuse_during_read_cannot_charge_the_new_connection_to_the_old_generation() {
        let row = connection();
        let mut replaced = row.clone();
        replaced.created_at_100ns = 300;
        let mut api = Fixture {
            rows: VecDeque::from([vec![row], vec![replaced]]),
            reads: 0,
            enables: 0,
            fail_enable: false,
            values: VecDeque::from([Ok(TcpCounters {
                enabled: true,
                newly_enabled: false,
                outgoing: 9000,
                incoming: 4000,
            })]),
        };
        let observations = poll_with(&mut api).unwrap();
        assert_eq!(
            observations[0].counters.as_ref().unwrap_err().operation,
            "TCP connection changed"
        );
        assert_eq!(
            api.enables, 0,
            "an already-enabled shared counter is only read"
        );
    }
}
