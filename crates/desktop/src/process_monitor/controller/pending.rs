//! Exactly one request owns the next pipe reply and its response deadline.
use std::time::{Duration, Instant};

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) enum PendingRequest {
    #[default]
    Idle,
    Selection(Instant),
    Refresh(Instant),
    Collection(Instant),
    Status(Instant),
    Intervals(Instant),
}

impl PendingRequest {
    pub(super) fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    pub(super) fn expired(&self) -> bool {
        match self {
            Self::Idle => false,
            Self::Selection(deadline)
            | Self::Refresh(deadline)
            | Self::Collection(deadline)
            | Self::Status(deadline)
            | Self::Intervals(deadline) => Instant::now() >= *deadline,
        }
    }
}

pub(super) fn reply_deadline() -> Instant {
    Instant::now() + RESPONSE_TIMEOUT
}
