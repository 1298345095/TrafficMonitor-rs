//! Safe event accounting, epoch fences and health-to-snapshot projection.
#![forbid(unsafe_code)]
use super::{
    attached,
    clock::{filetime_now, unix_ms},
    decode::NetworkEventBytes,
    evidence::FixtureProjection,
    identity::IdentityCache,
};
use crate::process_monitor::{
    AttachmentReason, CaptureError, CaptureState, ProcessIdentity, ProcessSnapshot, TcpSampler,
    fixture_provenance::{Accounting, FixtureHandle},
    heartbeat::Progress,
};
use std::{
    io,
    time::{Duration, Instant},
};
use windows::{Win32::System::Diagnostics::Etw::EVENT_TRACE_PROPERTIES, core::GUID};

pub(super) struct Shared {
    pub(super) fixture: Option<FixtureHandle>,
    pub(super) sampler: TcpSampler,
    pub(super) identities: IdentityCache,
    pub(super) buffers: u64,
    pub(super) error: Option<CaptureError>,
    pub(super) ended: bool,
    pub(super) started: Instant,
    pub(super) network: RetainedNetwork,
    pub(super) progress: Progress,
    pub(super) consumer_thread_id: u32,
    pub(super) sampling_cutoff_100ns: Option<i64>,
    pub(super) attachment: Option<attached::Attachment>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct NetworkActivity {
    pub consumer_epoch: u64,
    pub retained: u64,
    pub idle: Duration,
}
#[derive(Default)]
pub(super) struct RetainedNetwork {
    pub(super) last: Option<Duration>,
    pub(super) events: u64,
}

impl Shared {
    pub(super) fn new(
        session_id: u64,
        started: Instant,
        attachment: Option<attached::Attachment>,
    ) -> Self {
        Self {
            fixture: None,
            sampler: TcpSampler::new(session_id),
            identities: IdentityCache::default(),
            buffers: 0,
            error: None,
            ended: false,
            started,
            network: RetainedNetwork::default(),
            progress: Progress::new(session_id),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            attachment,
        }
    }

    pub(super) fn network_activity(&self, consumer_epoch: u64) -> NetworkActivity {
        NetworkActivity {
            consumer_epoch,
            retained: self.network.events,
            idle: self
                .started
                .elapsed()
                .saturating_sub(self.network.last.unwrap_or_default()),
        }
    }

    pub(super) fn invalidate_process(&mut self, pid: u32, timestamp: i64) {
        if !before_sampling_epoch(self, timestamp) {
            self.identities.invalidate(pid);
        }
    }

    pub(super) fn fixture_wants_pid(&self, pid: u32, timestamp: i64) -> bool {
        self.fixture
            .as_ref()
            .is_some_and(|fixture| fixture.wants_pid(pid, timestamp))
    }

    pub(super) fn fixture_projection<'a>(
        &'a self,
        timestamp: i64,
        event: NetworkEventBytes,
        identity: &'a ProcessIdentity,
        accounting: Accounting,
    ) -> Option<FixtureProjection<'a>> {
        let fixture = self.fixture.as_ref()?;
        if !fixture.matches(identity, event, timestamp) {
            return None;
        }
        Some(FixtureProjection {
            fixture,
            identity,
            event,
            accounting,
            timestamp,
            consumer_thread_id: self.consumer_thread_id,
            session_id: self.sampler.session_id,
            sequence: self.sampler.sequence.saturating_add(1),
        })
    }

    /// Projects an owned decoded event while the callback holds the sampler lock.
    /// Evidence is emitted before accounting and borrows only this interval's scalar view.
    pub(super) fn record_network(
        &mut self,
        timestamp: i64,
        event: NetworkEventBytes,
        mut resolve_identity: impl FnMut(u32, i64) -> ProcessIdentity,
        mut record_evidence: impl for<'a> FnMut(FixtureProjection<'a>),
    ) {
        if before_sampling_epoch(self, timestamp) || matches!(event.pid, 0 | u32::MAX) {
            return;
        }
        if let Some(attachment) = self.attachment.as_mut() {
            attachment.observe(event.protocol, event.source, timestamp);
            if !attachment.accepts(timestamp) {
                if self.fixture_wants_pid(event.pid, timestamp) {
                    let identity = resolve_identity(event.pid, timestamp);
                    if let Some(projection) = self.fixture_projection(
                        timestamp,
                        event,
                        &identity,
                        Accounting::AttachmentNotReady,
                    ) {
                        record_evidence(projection);
                    }
                }
                return;
            }
        }
        let identity = self
            .identities
            .resolve(event.pid, timestamp, &mut resolve_identity);
        let diagnostic_identity = if self.fixture_wants_pid(event.pid, timestamp) {
            resolve_identity(event.pid, timestamp)
        } else {
            identity.clone()
        };
        if let Some(projection) = self.fixture_projection(
            timestamp,
            event,
            &diagnostic_identity,
            Accounting::SentToSampler,
        ) {
            record_evidence(projection);
        }
        self.sampler.record_network(identity, event);
        if !self.sampler.overflowed {
            self.network.last = Some(self.started.elapsed());
            self.network.events = self.network.events.saturating_add(1);
        }
    }
}

pub(super) fn renew_epoch(state: &mut Shared, epoch: u64, elapsed: Duration, cutoff_100ns: i64) {
    if let Some(fixture) = &state.fixture {
        fixture.invalidate("SourceEpochChanged");
    }
    state.sampler = TcpSampler::new(epoch);
    let _ = state.sampler.sample(elapsed, unix_ms());
    state.sampling_cutoff_100ns = Some(cutoff_100ns);
    state.identities.clear();
}
pub(super) fn before_sampling_epoch(state: &Shared, timestamp: i64) -> bool {
    state
        .sampling_cutoff_100ns
        .is_some_and(|cutoff| timestamp < cutoff)
}
pub(super) fn assemble_snapshot(
    state: &mut Shared,
    elapsed: Duration,
    unix_ms: u64,
    query: u32,
    loss: (u64, u64),
    previous_loss: &mut (u64, u64),
    configuration: Option<(GUID, &EVENT_TRACE_PROPERTIES)>,
) -> ProcessSnapshot {
    if query == 0 {
        if let (Some((guid, properties)), Some(attachment)) =
            (configuration, state.attachment.as_mut())
        {
            if attachment.configure(properties, guid) {
                state.identities.clear();
                state.progress = Progress::new(state.sampler.session_id);
            }
        }
    }
    let mut snapshot = state.sampler.sample(elapsed, unix_ms);
    snapshot.events_lost = loss.0;
    snapshot.buffers_lost = loss.1;
    snapshot.consumer_heartbeat_age_ms = state.progress.age_ms(elapsed);
    snapshot.consumer_thread_id =
        (state.consumer_thread_id != 0).then_some(state.consumer_thread_id);
    let loss = (snapshot.events_lost, snapshot.buffers_lost);
    let loss_changed = loss != *previous_loss;
    *previous_loss = loss;
    if loss_changed {
        // Lost ProcessStop/ProcessStart records invalidate every cached PID lifetime.
        // Re-resolve identities before accepting traffic in a later complete interval.
        state.identities.clear();
    }
    let heartbeat_fresh = state.progress.received() && !state.progress.stalled(elapsed);
    let attachment_reason = state
        .attachment
        .as_mut()
        .and_then(|attachment| attachment.advance(heartbeat_fresh, filetime_now()));
    if attachment_reason.is_some() {
        state.identities.clear();
    }
    if let Some(error) = state.error.clone() {
        snapshot.state = CaptureState::Failed;
        snapshot.error = Some(error);
    } else if state.ended || query != 0 {
        snapshot.state = CaptureState::Failed;
        snapshot.error = Some(if query != 0 {
            capture_error("ETW session query", query)
        } else {
            CaptureError {
                operation: "ProcessTrace".into(),
                windows_error: None,
                message: "ETW consumer ended".into(),
            }
        });
    } else if let Some((capture_state, error)) = state
        .attachment
        .as_ref()
        .and_then(attached::Attachment::disposition)
    {
        snapshot.state = capture_state;
        snapshot.error = Some(error);
    } else if state.progress.stalled(elapsed) {
        snapshot.state = CaptureState::Failed;
        snapshot.error = Some(CaptureError {
            operation: "ETW consumer progress".into(),
            windows_error: None,
            message: "no fresh heartbeat received through the ETW consumer for 10 seconds".into(),
        });
    } else if loss_changed {
        snapshot.state = CaptureState::Interrupted;
        snapshot.error = Some(CaptureError {
            operation: "ETW buffers".into(),
            windows_error: None,
            message: "ETW events or real-time buffers were lost; interval is incomplete".into(),
        });
    } else if state.buffers == 0 || !state.progress.received() {
        snapshot.state = CaptureState::Starting;
    }
    if snapshot.state != CaptureState::Available {
        snapshot.processes.clear();
        snapshot.flows.clear();
        snapshot.interval_ns = 0;
    } else if let Some(attachment) = state.attachment.as_mut() {
        attachment.available();
    }
    snapshot.capture_source = state
        .attachment
        .as_ref()
        .map(|attachment| attachment.source(heartbeat_fresh));
    if snapshot.state == CaptureState::Failed {
        if let Some(source) = snapshot.capture_source.as_mut() {
            source.configured_network &= query == 0;
            source.heartbeat_verified = false;
            if query != 0
                || !matches!(
                    source.unavailable,
                    Some(
                        AttachmentReason::SessionChanged
                            | AttachmentReason::ConsumerProgressUnconfirmed
                    )
                )
            {
                source.unavailable = Some(AttachmentReason::SessionUnavailable);
            }
        }
    }
    snapshot
}
pub(super) fn capture_error(operation: &str, code: u32) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: i32::try_from(code).ok(),
        message: io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1)).to_string(),
    }
}

#[cfg(test)]
mod tests;
