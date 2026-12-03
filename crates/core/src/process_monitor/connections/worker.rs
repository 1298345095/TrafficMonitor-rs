//! One background connection-table lifetime per active collection session.
use super::{ConnectionSnapshot, MAX_CONNECTION_PROCESSES};
use crate::process_monitor::{CaptureError, ProcessIdentity};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct Shared {
    targets: Mutex<Vec<ProcessIdentity>>,
    latest: Mutex<Option<Arc<ConnectionSnapshot>>>,
    stopped: AtomicBool,
}
impl Shared {
    fn new() -> Self {
        Self {
            targets: Mutex::new(Vec::new()),
            latest: Mutex::new(None),
            stopped: AtomicBool::new(false),
        }
    }
    fn publish(&self, snapshot: ConnectionSnapshot) -> bool {
        let snapshot = Arc::new(snapshot);
        let previous = {
            let mut latest = self
                .latest
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            // Native queries run outside this slot; retirement and publication share it.
            if self.stopped.load(Ordering::Acquire) {
                drop(latest);
                return false;
            }
            latest.replace(snapshot)
        };
        drop(previous);
        true
    }
    fn retire(&self) {
        let previous = {
            let mut latest = self
                .latest
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.stopped.store(true, Ordering::Release);
            latest.take()
        };
        drop(previous);
    }
    fn snapshot(&self) -> Option<Arc<ConnectionSnapshot>> {
        self.latest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
fn unix_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}
pub struct ConnectionMonitor {
    shared: Arc<Shared>,
    wake: SyncSender<()>,
}
impl ConnectionMonitor {
    /// Starts only this session's independent read-only table worker; no ETW or service lease.
    #[must_use]
    pub fn start(session_id: u64) -> Self {
        Self::spawn(session_id, ConnectionSnapshot::query)
    }
    fn spawn(
        session_id: u64,
        mut query: impl FnMut(u64, u64, u64, &[ProcessIdentity]) -> ConnectionSnapshot
        + Send
        + 'static,
    ) -> Self {
        let shared = Arc::new(Shared::new());
        let (wake, receiver) = mpsc::sync_channel(1);
        let worker = Arc::clone(&shared);
        if let Err(error) = std::thread::Builder::new()
            .name("process-connection-tables".into())
            .spawn(move || {
                let mut sequence = 0;
                loop {
                    let _ = receiver.recv_timeout(Duration::from_secs(3));
                    if worker.stopped.load(Ordering::Acquire) {
                        break;
                    }
                    let identities = worker
                        .targets
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone();
                    if identities.is_empty() {
                        continue;
                    }
                    sequence += 1;
                    let now = unix_ms();
                    let snapshot = query(session_id, sequence, now, &identities);
                    if !worker.publish(snapshot) {
                        break;
                    }
                }
            })
        {
            shared.publish(ConnectionSnapshot {
                session_id,
                sequence: 0,
                sampled_at_unix_ms: unix_ms(),
                processes: Vec::new(),
                truncated: false,
                errors: vec![CaptureError {
                    operation: "connection worker start".into(),
                    windows_error: error.raw_os_error(),
                    message: error.to_string(),
                }],
            });
        }
        Self { shared, wake }
    }
    /// Retains up to 512 recently active identities, including quiet targets between observations.
    /// New lifetime for one PID replaces its old target; eviction produces unavailable, never zero.
    pub fn observe(&self, identities: &[ProcessIdentity]) -> bool {
        let mut targets = self
            .shared
            .targets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let empty = targets.is_empty();
        let mut evicted = false;
        for identity in identities {
            if let Some(index) = targets.iter().position(|target| target.pid == identity.pid) {
                targets.remove(index);
            }
            targets.push(identity.clone());
            if targets.len() > MAX_CONNECTION_PROCESSES {
                targets.remove(0);
                evicted = true;
            }
        }
        drop(targets);
        if empty && !identities.is_empty() {
            let _ = self.wake.try_send(());
        }
        evicted
    }
    #[must_use]
    pub fn snapshot(&self) -> Option<Arc<ConnectionSnapshot>> {
        self.shared.snapshot()
    }
}
impl Drop for ConnectionMonitor {
    fn drop(&mut self) {
        self.shared.retire();
        let _ = self.wake.try_send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process_monitor::ProcessSnapshot;

    fn snapshot(sequence: u64) -> ConnectionSnapshot {
        ConnectionSnapshot {
            session_id: 7,
            sequence,
            sampled_at_unix_ms: 1000,
            processes: Vec::new(),
            errors: Vec::new(),
            truncated: false,
        }
    }

    #[test]
    fn reads_and_sample_clones_share_one_table_and_keep_retired_versions() {
        let shared = Arc::new(Shared::new());
        let (wake, _receiver) = mpsc::sync_channel(1);
        let monitor = ConnectionMonitor {
            shared: Arc::clone(&shared),
            wake,
        };
        assert!(monitor.snapshot().is_none());
        assert!(shared.publish(snapshot(1)));
        let first = monitor.snapshot().unwrap();
        assert!(Arc::ptr_eq(&first, &monitor.snapshot().unwrap()));
        let sample = ProcessSnapshot {
            connections: Some(Arc::clone(&first)),
            ..ProcessSnapshot::idle()
        };
        let copy = sample.clone();
        assert!(Arc::ptr_eq(&first, copy.connections.as_ref().unwrap()));
        let mut edited = copy.clone();
        Arc::make_mut(edited.connections.as_mut().unwrap()).sequence = 99;
        assert_eq!(edited.connections.as_ref().unwrap().sequence, 99);
        assert_eq!(copy.connections.as_ref().unwrap().sequence, 1);
        assert_eq!(monitor.snapshot().unwrap().sequence, 1);

        assert!(shared.publish(snapshot(2)));
        let second = monitor.snapshot().unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(first.sequence, 1);
        assert_eq!(second.sequence, 2);
        drop(monitor);
        assert!(shared.snapshot().is_none());
        assert!(!shared.publish(snapshot(3)));
        assert!(shared.snapshot().is_none());
        assert_eq!(first.sequence, 1);
        assert_eq!(second.sequence, 2);
    }

    #[test]
    fn retirement_finishes_during_a_native_query_and_rejects_its_late_result() {
        struct Finished(mpsc::Sender<()>);
        impl Drop for Finished {
            fn drop(&mut self) {
                let _ = self.0.send(());
            }
        }

        let (entered, queries) = mpsc::channel();
        let (resume, release) = mpsc::channel();
        let (finished, stopped) = mpsc::channel();
        let finished = Finished(finished);
        let monitor = ConnectionMonitor::spawn(7, move |session, sequence, _, identities| {
            let _keep_alive = &finished;
            entered.send((session, sequence, identities.len())).unwrap();
            release.recv().unwrap();
            snapshot(sequence)
        });
        let shared = Arc::clone(&monitor.shared);
        assert!(shared.publish(snapshot(0)));
        let previous = monitor.snapshot().unwrap();
        monitor.observe(&[ProcessIdentity {
            pid: 42,
            started_at_100ns: Some(100),
            name: "worker.exe".into(),
        }]);
        assert_eq!(
            queries.recv_timeout(Duration::from_secs(5)).unwrap(),
            (7, 1, 1)
        );
        let (closed, closing) = mpsc::channel();
        let close = std::thread::spawn(move || {
            drop(monitor);
            closed.send(()).unwrap();
        });
        let closed_while_running = closing.recv_timeout(Duration::from_secs(5));
        resume.send(()).unwrap();
        close.join().unwrap();
        assert!(closed_while_running.is_ok());
        stopped.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(shared.stopped.load(Ordering::Acquire));
        assert!(shared.snapshot().is_none());
        assert_eq!(previous.sequence, 0);
    }
}
