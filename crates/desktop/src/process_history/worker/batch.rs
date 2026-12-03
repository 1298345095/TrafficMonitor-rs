//! Coalesces only adjacent observations already available to the single history owner.
use super::{Command, HistoryTime, ProcessHistory};
use crate::process_monitor::ProcessSnapshot;
use std::{
    io,
    sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError},
};

pub(super) const MAX_OBSERVATIONS: usize = 32;

pub(super) struct Outcome {
    pub next: Option<Result<Command, RecvTimeoutError>>,
    pub result: io::Result<()>,
    // A failed save remains the view's primary error and keeps its native error code.
    // A concurrent record failure is still emitted independently as a diagnostic.
    pub record_error: Option<io::Error>,
}

pub(super) fn observe(
    history: &mut ProcessHistory,
    first: ProcessSnapshot,
    receiver: &Receiver<Command>,
) -> Outcome {
    let mut snapshot = first;
    let mut next = None;
    let mut record_error = None;
    for index in 0..MAX_OBSERVATIONS {
        if let Err(error) = HistoryTime::date_from_unix_ms(snapshot.sampled_at_unix_ms)
            .and_then(|date| history.record_date(&snapshot, date))
        {
            record_error = Some(error);
            break;
        }
        if index + 1 == MAX_OBSERVATIONS {
            break;
        }
        match receiver.try_recv() {
            Ok(Command::Observe(value)) => snapshot = *value,
            Ok(command) => {
                next = Some(Ok(command));
                break;
            }
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                // Preserve the owner's final-save path, including its retry after a failed flush.
                next = Some(Err(RecvTimeoutError::Disconnected));
                break;
            }
        }
    }
    // Even an all-duplicate batch retries data retained by a previous failed save.
    let (result, record_error) = match (record_error, history.save()) {
        (Some(record), Err(save)) => (Err(save), Some(record)),
        (Some(record), Ok(())) => (Err(record), None),
        (None, result) => (result, None),
    };
    Outcome {
        next,
        result,
        record_error,
    }
}
