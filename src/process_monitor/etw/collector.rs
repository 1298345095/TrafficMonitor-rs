//! Coordinates session ownership, consumer lifetime and published interval snapshots.
use super::{
    SESSION_NAME, attached,
    clock::{filetime_now, unix_ms},
    consumer::Consumer,
    ownership,
    session::{Properties, Session},
    state::{NetworkActivity, Shared, assemble_snapshot, renew_epoch},
};
use crate::process_monitor::{
    AttachmentReason, CaptureError, CaptureMode, CaptureSource, ProcessSnapshot,
    fixture_provenance::FixtureHandle, heartbeat::Provider,
};
use std::{io, time::Instant};

pub struct TcpCollector {
    session: Session,
    consumer: Consumer,
    started: Instant,
    previous_loss: (u64, u64),
    session_id: u64,
    heartbeat: Provider,
    owner: Option<ownership::Owner>,
}
#[derive(Debug)]
pub(crate) struct StartFailure {
    pub(crate) error: CaptureError,
    pub(crate) source: Option<Box<CaptureSource>>,
}
impl StartFailure {
    fn new(operation: &str, error: &io::Error, source: Option<CaptureSource>) -> Self {
        Self {
            error: CaptureError {
                operation: operation.into(),
                windows_error: error.raw_os_error(),
                message: error.to_string(),
            },
            source: source.map(Box::new),
        }
    }
}
impl TcpCollector {
    pub(crate) fn network_activity(&self) -> NetworkActivity {
        self.consumer
            .state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .network_activity(self.session_id)
    }
    /// Renews only the logical published epoch, retaining the native logger certificate,
    /// heartbeat nonce and this exact consumer. Pre-boundary backlog cannot enter the new epoch.
    pub(crate) fn begin_sampling_epoch(&mut self, epoch: u64) {
        let mut state = self
            .consumer
            .state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        renew_epoch(&mut state, epoch, self.started.elapsed(), filetime_now());
    }
    /// Binds an explicit default-off fixture recorder to this actual ETW consumer only.
    pub fn set_fixture_provenance(&mut self, fixture: FixtureHandle) {
        self.consumer
            .state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .fixture = Some(fixture);
    }
    pub(crate) fn start_owned(
        session_id: u64,
        path: &std::path::Path,
        log: &mut crate::diagnostics::RunLog,
    ) -> Result<Self, super::StartFailure> {
        let owner = ownership::Owner::claim(path, session_id, log)
            .map_err(|error| StartFailure::new("ETW ownership", &error, None))?;
        let mut collector = match Self::start(session_id) {
            Ok(collector) => collector,
            Err(error) => {
                if error.raw_os_error() == Some(183) {
                    // StartTrace did not create a session. Remove only this attempt's own proof;
                    // do not route a known foreign collision through controller cleanup.
                    owner.clear();
                    let attached = Self::attach(session_id).map_err(|mut failure| {
                        failure.error.message = format!(
                            "StartTrace=183 (same name or GUID); {}",
                            failure.error.message
                        );
                        failure
                    });
                    let _ = log.record(crate::diagnostics::Event {
                        level: crate::diagnostics::Level::Warning, module: "process_monitor", operation: "session_attach",
                        result: if attached.is_ok() { "read_only" } else { "failed" },
                        windows_error: attached.as_ref().err().and_then(|failure| failure.error.windows_error),
                        details: &format!("StartTrace=183 (same name or GUID); session={SESSION_NAME}; owner=unknown; no foreign configuration changes; attach={:?}", attached.as_ref().err()),
                    });
                    return attached;
                }
                owner.failed_start(log);
                return Err(StartFailure::new("StartTrace/owned consumer", &error, None));
            }
        };
        collector.owner = Some(owner);
        Ok(collector)
    }
    /// Starts an independent real-time system session. Administrative privilege is required.
    /// # Errors
    /// Returns the exact Windows error; an existing logger is never taken over.
    pub fn start(session_id: u64) -> io::Result<Self> {
        let started = Instant::now();
        let (session, heartbeat) = Session::start(session_id)?;
        Self::consume(session_id, session, heartbeat, None, started, (0, 0))
    }

    fn attach(session_id: u64) -> Result<Self, StartFailure> {
        let properties = Session::query_existing()
            .map_err(|error| StartFailure::new("ETW attachment query", &error, None))?;
        let mut attachment = attached::Attachment::new(filetime_now());
        attachment.configure(&properties.value, properties.value.Wnode.Guid);
        let source = attachment.source(false);
        if source.unavailable == Some(AttachmentReason::NotRealTime) {
            return Err(StartFailure::new(
                "ETW attachment capability",
                &io::Error::other(
                    "foreign session is not real time; owner unknown; configuration was not changed",
                ),
                Some(source),
            ));
        }
        let heartbeat = Provider::register().map_err(|error| {
            StartFailure::new("ETW heartbeat registration", &error, Some(source.clone()))
        })?;
        let loss = (
            u64::from(properties.value.EventsLost),
            u64::from(properties.value.RealTimeBuffersLost),
        );
        Self::consume(
            session_id,
            Session::Attached {
                guid: properties.value.Wnode.Guid,
            },
            heartbeat,
            Some(attachment),
            Instant::now(),
            loss,
        )
        .map_err(|error| StartFailure::new("OpenTrace/attached consumer", &error, Some(source)))
    }

    fn consume(
        session_id: u64,
        session: Session,
        heartbeat: Provider,
        attachment: Option<attached::Attachment>,
        started: Instant,
        previous_loss: (u64, u64),
    ) -> io::Result<Self> {
        let state = Shared::new(session_id, started, attachment);
        let consumer = Consumer::open(&session, session_id, state)?;
        Ok(Self {
            session,
            consumer,
            started,
            previous_loss,
            session_id,
            heartbeat,
            owner: None,
        })
    }

    /// Copies the current interval. No history is retained in the service.
    #[must_use]
    pub fn snapshot(&mut self) -> ProcessSnapshot {
        let emitted = self.heartbeat.emit(self.session_id, self.started.elapsed());
        let (query, properties) = self.session.query();
        let mut state = self
            .consumer
            .state()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Err(error) = emitted {
            state.error = Some(CaptureError {
                operation: "ETW heartbeat write".into(),
                windows_error: error.raw_os_error(),
                message: error.to_string(),
            });
        }
        let mut snapshot = assemble_snapshot(
            &mut state,
            self.started.elapsed(),
            unix_ms(),
            query,
            (
                u64::from(properties.value.EventsLost),
                u64::from(properties.value.RealTimeBuffersLost),
            ),
            &mut self.previous_loss,
            match self.session {
                Session::Owned(_) => None,
                Session::Attached { guid } => Some((guid, &properties.value)),
            },
        );
        if matches!(self.session, Session::Owned(_)) {
            snapshot.capture_source = Some(CaptureSource {
                mode: CaptureMode::Owned,
                session_name: Some(SESSION_NAME.into()),
                session_guid: Some(format!(
                    "{:?}",
                    Properties::new(self.session_id).value.Wnode.Guid
                )),
                owner: Some("TrafficMonitor-rs".into()),
                configured_network: true,
                network_schemas: Vec::new(),
                heartbeat_verified: state.progress.received()
                    && !state.progress.stalled(self.started.elapsed()),
                unavailable: None,
                tcp: None,
            });
        }
        snapshot
    }
}
impl Drop for TcpCollector {
    fn drop(&mut self) {
        let stopped = self.session.stop(self.session_id);
        // The callback context and all OpenTrace storage stay alive through close and join.
        self.consumer.close();
        if matches!(stopped, Some(0 | 4201)) {
            if let Some(owner) = self.owner.take() {
                owner.clear();
            }
        }
    }
}
