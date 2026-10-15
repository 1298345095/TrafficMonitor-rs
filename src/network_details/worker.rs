use super::{DetailsRequest, InterfaceDetails, query_interfaces};
use crate::monitor::SamplingError;
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};

pub type DetailsResult = (DetailsRequest, Result<Vec<InterfaceDetails>, SamplingError>);

/// A details-only worker. Closing the view drops its sender; an in-flight query
/// finishes on its own thread and never touches a window handle or the base worker.
pub struct DetailsWorker {
    commands: SyncSender<DetailsRequest>,
    results: Receiver<DetailsResult>,
}
impl DetailsWorker {
    /// # Errors
    /// Returns the OS error if the details thread cannot start.
    pub fn start() -> io::Result<Self> {
        let (commands, receiver) = mpsc::sync_channel::<DetailsRequest>(1);
        let (output, results) = mpsc::channel();
        thread::Builder::new()
            .name("network-details".into())
            .spawn(move || {
                while let Ok(request) = receiver.recv() {
                    let result = query_interfaces(&request.interface_ids);
                    if output.send((request, result)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self { commands, results })
    }
    /// A full request slot never blocks the UI; a later timer retries the current choice.
    pub fn request(&self, request: DetailsRequest) {
        let _ = self.commands.try_send(request);
    }
    #[must_use]
    pub fn poll(&self) -> Option<DetailsResult> {
        self.results.try_recv().ok()
    }
}
