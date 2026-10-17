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
    latest: Mutex<Option<ConnectionSnapshot>>,
    stopped: AtomicBool,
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
        let shared = Arc::new(Shared {
            targets: Mutex::new(Vec::new()),
            latest: Mutex::new(None),
            stopped: AtomicBool::new(false),
        });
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
                    let snapshot =
                        ConnectionSnapshot::query(session_id, sequence, now, &identities);
                    let mut latest = worker
                        .latest
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    // Drop/stop may race a native query. Never publish its result after retirement.
                    if worker.stopped.load(Ordering::Acquire) {
                        break;
                    }
                    *latest = Some(snapshot);
                }
            })
        {
            *shared
                .latest
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(ConnectionSnapshot {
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
    pub fn snapshot(&self) -> Option<ConnectionSnapshot> {
        self.shared
            .latest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
impl Drop for ConnectionMonitor {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Release);
        self.shared
            .latest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let _ = self.wake.try_send(());
    }
}
