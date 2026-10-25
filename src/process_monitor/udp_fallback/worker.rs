//! A private, bounded raw-input worker owns its input resources until stop-and-join completes.
use super::ownership::Observation;
use crate::process_monitor::{CaptureError, CaptureState};
use std::{
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub(super) const MAX_PENDING: usize = 1024;
#[derive(Default)]
pub(super) struct InputBatch {
    pub observations: Vec<Observation>,
    pub error: Option<CaptureError>,
}
pub(super) trait RawInput: Send + 'static {
    fn poll(&mut self, timeout: Duration) -> Result<InputBatch, CaptureError>;
}
pub(super) struct Drain {
    pub observations: Vec<Observation>,
    pub state: CaptureState,
    pub error: Option<CaptureError>,
}
struct Status {
    polls: u64,
    last_progress: Instant,
    terminal: Option<CaptureError>,
    interval_error: Option<CaptureError>,
}
pub(super) struct RawWorker {
    pending: Receiver<Observation>,
    stop: Arc<AtomicBool>,
    status: Arc<Mutex<Status>>,
    thread: Option<JoinHandle<()>>,
}
impl RawWorker {
    pub(super) fn start(input: impl RawInput) -> io::Result<Self> {
        let (send, pending) = mpsc::sync_channel(MAX_PENDING);
        let stop = Arc::new(AtomicBool::new(false));
        let status = Arc::new(Mutex::new(Status {
            polls: 0,
            last_progress: Instant::now(),
            terminal: None,
            interval_error: None,
        }));
        let control = Arc::clone(&stop);
        let progress = Arc::clone(&status);
        let thread = thread::Builder::new()
            .name("udp-raw-observer".into())
            .spawn(move || run(input, &send, &control, &progress))?;
        Ok(Self {
            pending,
            stop,
            status,
            thread: Some(thread),
        })
    }
    pub(super) fn drain(&mut self) -> Drain {
        let mut status = self
            .status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // A whole input batch and its loss indication belong to the same drain boundary.
        let observations = (0..MAX_PENDING)
            .map_while(|_| self.pending.try_recv().ok())
            .collect();
        let mut error = status
            .terminal
            .clone()
            .or_else(|| status.interval_error.take());
        let state = if status.terminal.is_some()
            || self.thread.as_ref().is_some_and(JoinHandle::is_finished)
        {
            error.get_or_insert_with(|| failure("UDP raw worker", "raw input worker ended"));
            CaptureState::Failed
        } else if status.last_progress.elapsed() >= Duration::from_secs(10) {
            error.get_or_insert_with(|| {
                failure(
                    "UDP raw worker progress",
                    "bounded raw-input poll progress cannot be confirmed",
                )
            });
            CaptureState::Failed
        } else if error.is_some() {
            CaptureState::Interrupted
        } else if status.polls == 0 {
            CaptureState::Starting
        } else {
            CaptureState::Available
        };
        Drain {
            observations,
            state,
            error,
        }
    }
}
impl Drop for RawWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
fn run(
    mut input: impl RawInput,
    send: &SyncSender<Observation>,
    stop: &AtomicBool,
    status: &Mutex<Status>,
) {
    while !stop.load(Ordering::Acquire) {
        let batch = match input.poll(Duration::from_millis(50)) {
            Ok(batch) => batch,
            Err(error) => {
                status
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .terminal = Some(error);
                return;
            }
        };
        if stop.load(Ordering::Acquire) {
            break;
        }
        let mut state = status
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.polls = state.polls.saturating_add(1);
        state.last_progress = Instant::now();
        if let Some(error) = batch.error {
            state.interval_error.get_or_insert(error);
        }
        for packet in batch.observations {
            match send.try_send(packet) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    state.interval_error.get_or_insert_with(|| {
                        failure(
                            "UDP raw queue",
                            "pending packet cap exceeded; interval contains an observation gap",
                        )
                    });
                }
                Err(TrySendError::Disconnected(_)) => return,
            }
        }
    }
}
fn failure(operation: &str, message: &str) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: None,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::packet::Datagram;
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    };
    struct PrivateInput {
        receive: Receiver<Result<InputBatch, CaptureError>>,
        closed: Arc<AtomicBool>,
    }
    impl RawInput for PrivateInput {
        fn poll(&mut self, timeout: Duration) -> Result<InputBatch, CaptureError> {
            self.receive
                .recv_timeout(timeout)
                .unwrap_or_else(|_| Ok(InputBatch::default()))
        }
    }
    impl Drop for PrivateInput {
        fn drop(&mut self) {
            self.closed.store(true, Ordering::Release);
        }
    }
    #[test]
    fn bounded_raw_batch_loss_and_native_failure_are_never_reported_as_available_zero() {
        let (send, receive) = mpsc::channel();
        let closed = Arc::new(AtomicBool::new(false));
        let event = Observation {
            packet: Datagram {
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                ipv4_bytes: 44,
            },
            interface_id: 7,
            received_filetime_100ns: 300,
            inferred: None,
        };
        send.send(Ok(InputBatch {
            observations: vec![event; MAX_PENDING + 1],
            error: None,
        }))
        .unwrap();
        let mut worker = RawWorker::start(PrivateInput {
            receive,
            closed: Arc::clone(&closed),
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let frame = worker.drain();
            if frame.state == CaptureState::Interrupted {
                assert_eq!(frame.observations.len(), MAX_PENDING);
                assert_eq!(frame.error.unwrap().operation, "UDP raw queue");
                break;
            }
            assert!(
                frame.observations.is_empty(),
                "batch observations and gap evidence must cross the same drain boundary"
            );
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        send.send(Err(CaptureError {
            operation: "recv/IPv4".into(),
            windows_error: Some(10040),
            message: "controlled truncated datagram".into(),
        }))
        .unwrap();
        loop {
            let frame = worker.drain();
            if frame.state == CaptureState::Failed {
                assert_eq!(frame.error.unwrap().windows_error, Some(10040));
                break;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(1));
        }
        drop(worker);
        assert!(closed.load(Ordering::Acquire));
    }
    #[test]
    fn stopping_raw_worker_closes_its_owned_input_before_returning_and_releases_pending_packets() {
        let (send, receive) = mpsc::channel();
        let closed = Arc::new(AtomicBool::new(false));
        let event = Observation {
            packet: Datagram {
                source: "192.0.2.1:5000".parse().unwrap(),
                destination: "203.0.113.2:443".parse().unwrap(),
                ipv4_bytes: 44,
            },
            interface_id: 7,
            received_filetime_100ns: 300,
            inferred: None,
        };
        send.send(Ok(InputBatch {
            observations: vec![event.clone()],
            error: None,
        }))
        .unwrap();
        let mut worker = RawWorker::start(PrivateInput {
            receive,
            closed: Arc::clone(&closed),
        })
        .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let frame = worker.drain();
            if !frame.observations.is_empty() {
                assert_eq!(frame.observations.len(), 1);
                assert_eq!(frame.state, CaptureState::Available);
                assert!(frame.error.is_none());
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "private input was not drained"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
        send.send(Ok(InputBatch {
            observations: vec![event],
            error: None,
        }))
        .unwrap();
        drop(worker);
        assert!(
            closed.load(Ordering::Acquire),
            "returning from stop must release the actual owned input, not merely hide its data"
        );
        drop(send);
    }
}
