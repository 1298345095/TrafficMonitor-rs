use super::{DetailsRequest, InterfaceDetails, query_interfaces};
use crate::monitor::SamplingError;
use std::{
    io,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
};

pub type DetailsResult = (DetailsRequest, Result<Vec<InterfaceDetails>, SamplingError>);

#[derive(Default)]
struct PendingRequest {
    latest: Option<DetailsRequest>,
    closed: bool,
}

/// A details-only worker. Closing discards requests that have not started; an in-flight
/// query finishes on its own thread without touching a window handle or the base worker.
pub struct DetailsWorker {
    wake: SyncSender<()>,
    pending: Arc<Mutex<PendingRequest>>,
    results: Receiver<DetailsResult>,
}
impl DetailsWorker {
    /// # Errors
    /// Returns the OS error if the details thread cannot start.
    pub fn start() -> io::Result<Self> {
        Self::spawn(query_interfaces)
    }

    fn spawn(
        mut query: impl FnMut(&[u64]) -> Result<Vec<InterfaceDetails>, SamplingError>
            + Send
            + 'static,
    ) -> io::Result<Self> {
        let (wake, receiver) = mpsc::sync_channel(1);
        let pending = Arc::new(Mutex::new(PendingRequest::default()));
        let input = Arc::clone(&pending);
        let (output, results) = mpsc::channel();
        thread::Builder::new()
            .name("network-details".into())
            .spawn(move || {
                while receiver.recv().is_ok() {
                    let request = {
                        let mut pending = input
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        if pending.closed {
                            break;
                        }
                        pending.latest.take()
                    };
                    let Some(request) = request else {
                        continue;
                    };
                    let result = query(&request.interface_ids);
                    if input
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .closed
                    {
                        break;
                    }
                    if output.send((request, result)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            wake,
            pending,
            results,
        })
    }
    /// Replaces the pending choice; a full wake slot already schedules the newest request.
    pub fn request(&self, request: DetailsRequest) {
        {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if pending.closed {
                return;
            }
            pending.latest = Some(request);
        }
        let _ = self.wake.try_send(());
    }
    #[must_use]
    pub fn poll(&self) -> Option<DetailsResult> {
        self.results.try_recv().ok()
    }
}

impl Drop for DetailsWorker {
    fn drop(&mut self) {
        {
            let mut pending = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            pending.closed = true;
            pending.latest = None;
        }
        let _ = self.wake.try_send(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn request(generation: u64) -> DetailsRequest {
        DetailsRequest {
            generation,
            interface_ids: vec![generation],
        }
    }

    #[test]
    fn a_slow_query_is_followed_by_the_newest_pending_generation() {
        let (entered, queries) = mpsc::channel();
        let (resume, release) = mpsc::channel();
        let worker = DetailsWorker::spawn(move |interfaces| {
            entered.send(interfaces.to_vec()).unwrap();
            if interfaces == [1] {
                release.recv().unwrap();
            }
            Ok(Vec::new())
        })
        .unwrap();
        worker.request(request(1));
        assert_eq!(queries.recv_timeout(Duration::from_secs(2)).unwrap(), [1]);
        worker.request(request(2));
        worker.request(request(3));
        resume.send(()).unwrap();

        assert_eq!(queries.recv_timeout(Duration::from_secs(2)).unwrap(), [3]);
        let first = worker.results.recv_timeout(Duration::from_secs(2)).unwrap();
        let newest = worker.results.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first.0, request(1));
        assert_eq!(newest.0, request(3));
        assert!(first.1.is_ok() && newest.1.is_ok());
        assert!(queries.try_recv().is_err());
    }

    #[test]
    fn closing_returns_before_the_running_query_and_discards_pending_work() {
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
        let worker = DetailsWorker::spawn(move |interfaces| {
            let _keep_alive = &finished;
            entered.send(interfaces.to_vec()).unwrap();
            release.recv().unwrap();
            Ok(Vec::new())
        })
        .unwrap();
        worker.request(request(1));
        assert_eq!(queries.recv_timeout(Duration::from_secs(2)).unwrap(), [1]);
        worker.request(request(2));
        let (closed, closing) = mpsc::channel();
        let close = thread::spawn(move || {
            drop(worker);
            closed.send(()).unwrap();
        });
        let closed_while_running = closing.recv_timeout(Duration::from_secs(2));
        resume.send(()).unwrap();
        close.join().unwrap();
        assert!(closed_while_running.is_ok());
        stopped.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(queries.try_recv().is_err());
    }
}
