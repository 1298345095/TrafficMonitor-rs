//! Owned system logger or a read-only foreign consumer; controller rights never cross modes.
#![allow(unsafe_code, reason = "owned ETW session and callback context")]
#![deny(unsafe_op_in_unsafe_fn)]
mod attached;
mod ownership;
use super::heartbeat::{self, Progress, Provider};
use super::{
    CaptureError, CaptureMode, CaptureSource, CaptureState, Direction, ProcessIdentity,
    ProcessSnapshot, Protocol, TcpSampler,
};
use crate::service::{Handle, win};
use std::{
    collections::BTreeMap,
    io,
    sync::{Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::FILETIME,
        System::{
            Diagnostics::Etw::{
                CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, EVENT_RECORD,
                EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP,
                EVENT_TRACE_FLAG_NETWORK_TCPIP, EVENT_TRACE_FLAG_PROCESS, EVENT_TRACE_LOGFILEW,
                EVENT_TRACE_PROPERTIES, EVENT_TRACE_REAL_TIME_MODE, EVENT_TRACE_SYSTEM_LOGGER_MODE,
                OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD, PROCESS_TRACE_MODE_REAL_TIME,
                PROCESSTRACE_HANDLE, PROPERTY_DATA_DESCRIPTOR, ProcessTrace, StartTraceW,
                TdhGetProperty, TdhGetPropertySize, WNODE_FLAG_TRACED_GUID,
            },
            Threading::{
                GetCurrentThreadId, GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
    },
    core::{GUID, PCWSTR, PWSTR, w},
};

pub const SESSION_NAME: &str = "TrafficMonitor-rs Process TCP";
const SESSION_GUID: GUID = GUID::from_u128(0x6417ac99_168e_4709_b7a0_eec05a2f3da1);
const TCP_GUID: GUID = GUID::from_u128(0x9a280ac0_c8e0_11d1_84e2_00c04fb998a2);
const UDP_GUID: GUID = GUID::from_u128(0xbf3a50c5_a9c9_4988_a005_2df0b7c80f80);
const PROCESS_GUID: GUID = GUID::from_u128(0x3d6fa8d0_fe05_11d0_9dda_00c04fd7ba7c);

#[repr(C)]
struct Properties {
    value: EVENT_TRACE_PROPERTIES,
    name: [u16; 128],
    logfile: [u16; 1024],
}
impl Properties {
    fn new(session_id: u64) -> Self {
        let mut result = Self {
            value: EVENT_TRACE_PROPERTIES::default(),
            name: [0; 128],
            logfile: [0; 1024],
        };
        result.value.Wnode.BufferSize = u32::try_from(size_of::<Self>()).unwrap_or(0);
        result.value.Wnode.Guid = GUID::from_u128(SESSION_GUID.to_u128() ^ u128::from(session_id));
        result.value.Wnode.ClientContext = 1;
        result.value.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        result.value.LoggerNameOffset =
            u32::try_from(std::mem::offset_of!(Self, name)).unwrap_or(0);
        for (slot, character) in result.name.iter_mut().zip(SESSION_NAME.encode_utf16()) {
            *slot = character;
        }
        result.value.BufferSize = 64;
        result.value.MinimumBuffers = 4;
        result.value.MaximumBuffers = 64;
        result.value.FlushTimer = 1;
        result.value.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_SYSTEM_LOGGER_MODE;
        result.value.EnableFlags = EVENT_TRACE_FLAG_NETWORK_TCPIP | EVENT_TRACE_FLAG_PROCESS;
        result
    }
    fn query() -> Self {
        let mut result = Self::new(0);
        result.value = EVENT_TRACE_PROPERTIES::default();
        result.value.Wnode.BufferSize = u32::try_from(size_of::<Self>()).unwrap_or(0);
        result.value.LoggerNameOffset =
            u32::try_from(std::mem::offset_of!(Self, name)).unwrap_or(0);
        result.value.LogFileNameOffset =
            u32::try_from(std::mem::offset_of!(Self, logfile)).unwrap_or(0);
        result
    }
}
struct Shared {
    fixture: Option<super::fixture_provenance::FixtureHandle>,
    sampler: TcpSampler,
    identities: BTreeMap<u32, ProcessIdentity>,
    buffers: u64,
    error: Option<CaptureError>,
    ended: bool,
    started: Instant,
    network: RetainedNetwork,
    progress: Progress,
    consumer_thread_id: u32,
    sampling_cutoff_100ns: Option<i64>,
    attachment: Option<attached::Attachment>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct NetworkActivity {
    pub consumer_epoch: u64,
    pub retained: u64,
    pub idle: Duration,
}
#[derive(Default)]
struct RetainedNetwork {
    last: Option<Duration>,
    events: u64,
}

enum Session {
    Owned(CONTROLTRACE_HANDLE),
    // This branch deliberately has no controller handle or durable ownership proof.
    Attached { guid: GUID },
}
impl Session {
    fn release_with(
        &self,
        stop: impl FnOnce(CONTROLTRACE_HANDLE) -> u32,
        close: impl FnOnce(),
    ) -> Option<u32> {
        let stopped = match self {
            Self::Owned(handle) => Some(stop(*handle)),
            Self::Attached { .. } => None,
        };
        close();
        stopped
    }
}

pub struct TcpCollector {
    session: Session,
    consumer: PROCESSTRACE_HANDLE,
    shared: Arc<Mutex<Shared>>,
    started: Instant,
    worker: Option<JoinHandle<()>>,
    previous_loss: (u64, u64),
    session_id: u64,
    heartbeat: Provider,
    owner: Option<ownership::Owner>,
    // Keep every pointer supplied to OpenTrace valid until the consumer has joined.
    _logger_name: Vec<u16>,
    _logfile: Box<EVENT_TRACE_LOGFILEW>,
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
        let state = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        NetworkActivity {
            consumer_epoch: self.session_id,
            retained: state.network.events,
            idle: state
                .started
                .elapsed()
                .saturating_sub(state.network.last.unwrap_or_default()),
        }
    }
    /// Renews only the logical published epoch, retaining the native logger certificate,
    /// heartbeat nonce and this exact consumer. Pre-boundary backlog cannot enter the new epoch.
    pub(crate) fn begin_sampling_epoch(&mut self, epoch: u64) {
        let mut state = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        renew_epoch(&mut state, epoch, self.started.elapsed(), filetime_now());
    }
    /// Binds an explicit default-off fixture recorder to this actual ETW consumer only.
    pub fn set_fixture_provenance(&mut self, fixture: super::fixture_provenance::FixtureHandle) {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .fixture = Some(fixture);
    }
    pub(crate) fn start_owned(
        session_id: u64,
        path: &std::path::Path,
        log: &mut crate::diagnostics::RunLog,
    ) -> Result<Self, StartFailure> {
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
    #[allow(
        clippy::too_many_lines,
        reason = "ETW setup and failure cleanup retain one resource owner"
    )]
    pub fn start(session_id: u64) -> io::Result<Self> {
        let started = Instant::now();
        let mut properties = Properties::new(session_id);
        let mut session = CONTROLTRACE_HANDLE::default();
        // SAFETY: C-aligned properties include the logger name; pointers remain live through StartTrace.
        unsafe {
            StartTraceW(
                &raw mut session,
                PCWSTR(properties.name.as_ptr()),
                &raw mut properties.value,
            )
        }
        .ok()
        .map_err(win)?;
        let heartbeat = match Provider::enable(session) {
            Ok(provider) => provider,
            Err(error) => {
                // SAFETY: only this call's successfully-created session is stopped on setup failure.
                let _ = unsafe {
                    ControlTraceW(
                        session,
                        None,
                        &raw mut properties.value,
                        EVENT_TRACE_CONTROL_STOP,
                    )
                };
                return Err(error);
            }
        };
        Self::consume(
            session_id,
            Session::Owned(session),
            heartbeat,
            None,
            started,
            (0, 0),
        )
    }

    fn attach(session_id: u64) -> Result<Self, StartFailure> {
        let mut properties = Properties::query();
        // SAFETY: read-only query by the fixed name into an owned aligned buffer.
        unsafe {
            ControlTraceW(
                CONTROLTRACE_HANDLE::default(),
                PCWSTR(properties.name.as_ptr()),
                &raw mut properties.value,
                EVENT_TRACE_CONTROL_QUERY,
            )
        }
        .ok()
        .map_err(|error| StartFailure::new("ETW attachment query", &win(error), None))?;
        let mut attachment = attached::Attachment::new(filetime_now());
        attachment.configure(&properties.value, properties.value.Wnode.Guid);
        let source = attachment.source(false);
        if source.unavailable == Some(super::AttachmentReason::NotRealTime) {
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
        let mut properties = Properties::new(session_id);
        let shared = Arc::new(Mutex::new(Shared {
            fixture: None,
            sampler: TcpSampler::new(session_id),
            identities: BTreeMap::new(),
            buffers: 0,
            error: None,
            ended: false,
            started,
            network: RetainedNetwork::default(),
            progress: Progress::new(session_id),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            attachment,
        }));
        let mut logger_name: Vec<_> = SESSION_NAME.encode_utf16().chain(Some(0)).collect();
        let mut logfile = Box::new(EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(logger_name.as_mut_ptr()),
            Context: Arc::as_ptr(&shared).cast_mut().cast(),
            BufferCallback: Some(buffer_callback),
            ..Default::default()
        });
        logfile.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        logfile.Anonymous2.EventRecordCallback = Some(event_callback);
        // SAFETY: descriptor/name remain owned by the collector; Arc context outlives ProcessTrace.
        let consumer = unsafe { OpenTraceW(&raw mut *logfile) };
        if consumer.Value == u64::MAX {
            let error = win(windows::core::Error::from_thread());
            session.release_with(
                |handle| {
                    // SAFETY: only the Owned branch supplies a controller handle.
                    unsafe {
                        ControlTraceW(
                            handle,
                            None,
                            &raw mut properties.value,
                            EVENT_TRACE_CONTROL_STOP,
                        )
                    }
                    .0
                },
                || {},
            );
            return Err(error);
        }
        let context = Arc::clone(&shared);
        let trace_value = consumer.Value;
        let worker = std::thread::Builder::new()
            .name("network-etw-consumer".into())
            .spawn(move || {
                // SAFETY: query only this worker's native identity; publish before entering ProcessTrace.
                let thread_id = unsafe { GetCurrentThreadId() };
                context
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .consumer_thread_id = thread_id;
                // SAFETY: owned consumer handle stays open until this thread exits; context Arc outlives callbacks.
                let result = unsafe {
                    ProcessTrace(&[PROCESSTRACE_HANDLE { Value: trace_value }], None, None)
                };
                let mut state = context
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                state.ended = true;
                if result.0 != 0 && result.0 != 1223 {
                    state.error = Some(capture_error("ProcessTrace", result.0));
                }
            });
        let worker = match worker {
            Ok(worker) => worker,
            Err(error) => {
                session.release_with(
                    |handle| {
                        // SAFETY: only the Owned branch supplies a controller handle.
                        unsafe {
                            ControlTraceW(
                                handle,
                                None,
                                &raw mut properties.value,
                                EVENT_TRACE_CONTROL_STOP,
                            )
                        }
                        .0
                    },
                    || {
                        // SAFETY: consumer is uniquely held; no worker was created.
                        let _ = unsafe { CloseTrace(consumer) };
                    },
                );
                return Err(error);
            }
        };
        Ok(Self {
            session,
            consumer,
            shared,
            started,
            worker: Some(worker),
            previous_loss,
            session_id,
            heartbeat,
            owner: None,
            _logger_name: logger_name,
            _logfile: logfile,
        })
    }

    /// Copies the current interval. No history is retained in the service.
    #[must_use]
    pub fn snapshot(&mut self) -> ProcessSnapshot {
        let emitted = self.heartbeat.emit(self.session_id, self.started.elapsed());
        let mut properties = Properties::query();
        // SAFETY: querying only our live session and a C-aligned writable properties buffer.
        let query = unsafe {
            ControlTraceW(
                match self.session {
                    Session::Owned(handle) => handle,
                    Session::Attached { .. } => CONTROLTRACE_HANDLE::default(),
                },
                match self.session {
                    Session::Owned(_) => PCWSTR::null(),
                    Session::Attached { .. } => PCWSTR(properties.name.as_ptr()),
                },
                &raw mut properties.value,
                EVENT_TRACE_CONTROL_QUERY,
            )
        };
        let mut state = self
            .shared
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
            query.0,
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
fn renew_epoch(state: &mut Shared, epoch: u64, elapsed: Duration, cutoff_100ns: i64) {
    if let Some(fixture) = &state.fixture {
        fixture.invalidate("SourceEpochChanged");
    }
    state.sampler = TcpSampler::new(epoch);
    let _ = state.sampler.sample(elapsed, unix_ms());
    state.sampling_cutoff_100ns = Some(cutoff_100ns);
    state.identities.clear();
}
fn before_sampling_epoch(state: &Shared, timestamp: i64) -> bool {
    state
        .sampling_cutoff_100ns
        .is_some_and(|cutoff| timestamp < cutoff)
}
fn assemble_snapshot(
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
                        super::AttachmentReason::SessionChanged
                            | super::AttachmentReason::ConsumerProgressUnconfirmed
                    )
                )
            {
                source.unavailable = Some(super::AttachmentReason::SessionUnavailable);
            }
        }
    }
    snapshot
}
impl Drop for TcpCollector {
    fn drop(&mut self) {
        let mut properties = Properties::new(self.session_id);
        let stopped = self.session.release_with(
            |handle| {
                // SAFETY: the Owned variant proves this controller handle was created here.
                unsafe {
                    ControlTraceW(
                        handle,
                        None,
                        &raw mut properties.value,
                        EVENT_TRACE_CONTROL_STOP,
                    )
                }
                .0
            },
            || {
                // SAFETY: uniquely owned consumer; name/context remain live until worker join below.
                let _ = unsafe { CloseTrace(self.consumer) };
            },
        );
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if matches!(stopped, Some(0 | 4201)) {
            if let Some(owner) = self.owner.take() {
                owner.clear();
            }
        }
    }
}
fn capture_error(operation: &str, code: u32) -> CaptureError {
    CaptureError {
        operation: operation.into(),
        windows_error: i32::try_from(code).ok(),
        message: io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1)).to_string(),
    }
}
pub(super) fn unix_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(0)
}
fn filetime_now() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            / 100
            + 116_444_736_000_000_000,
    )
    .unwrap_or(i64::MAX)
}
unsafe extern "system" fn buffer_callback(logfile: *mut EVENT_TRACE_LOGFILEW) -> u32 {
    // SAFETY: ETW supplies a live logfile with our Arc-backed context until ProcessTrace returns.
    unsafe {
        if logfile.is_null() || (*logfile).Context.is_null() {
            return 0;
        }
        let shared = &*((*logfile).Context.cast::<Mutex<Shared>>());
        shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .buffers += 1;
    }
    1
}
unsafe extern "system" fn event_callback(record: *mut EVENT_RECORD) {
    // Never unwind through the system callback.
    if std::panic::catch_unwind(|| {
        // SAFETY: ETW owns the record and its data; context is the live Arc allocation supplied at OpenTrace.
        unsafe {
            on_event(record);
        }
    })
    .is_err()
    {
        std::process::abort();
    }
}
unsafe fn on_event(record: *const EVENT_RECORD) {
    // SAFETY: the callback supplies valid native buffers; identity performs the OS process lookup.
    unsafe {
        on_event_with_identity(record, identity);
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "one native callback keeps original accounting and opt-in scalar evidence under the same sampler lock"
)]
unsafe fn on_event_with_identity(
    record: *const EVENT_RECORD,
    mut resolve_identity: impl FnMut(u32, i64) -> ProcessIdentity,
) {
    // SAFETY: callback guarantees initialized EVENT_RECORD for this call, with an Arc-backed context.
    let Some(record) = (unsafe { record.as_ref() }) else {
        return;
    };
    if record.UserContext.is_null() {
        return;
    }
    // SAFETY: context was assigned from Arc<Mutex<Shared>> and kept alive by the consumer thread.
    let shared = unsafe { &*record.UserContext.cast::<Mutex<Shared>>() };
    if shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .attachment
        .as_ref()
        .is_some_and(|attachment| !attachment.current(record.EventHeader.TimeStamp))
    {
        return;
    }
    if record.EventHeader.ProviderId == heartbeat::PROVIDER {
        let mut state = shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let elapsed = state.started.elapsed();
        // SAFETY: this branch still uses the native callback's live initialized record/payload.
        unsafe {
            state.progress.receive(record, elapsed);
        }
        return;
    }
    let provider = record.EventHeader.ProviderId;
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if provider == PROCESS_GUID && matches!(opcode, 1..=4) {
        // SAFETY: record and static property names remain live through TDH's synchronous read.
        if let Ok(pid) = unsafe { property(record, w!("ProcessId")) } {
            let mut state = shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !before_sampling_epoch(&state, record.EventHeader.TimeStamp) {
                state.identities.remove(&pid);
            }
        }
        return;
    }
    // SAFETY: the native callback guarantees all record pointers are live through this call.
    let decoded = unsafe { decode_network_event(record) };
    let mut state = shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // Recheck under the final recording lock: TDH decoding may overlap an epoch handoff.
    if before_sampling_epoch(&state, record.EventHeader.TimeStamp) {
        return;
    }
    match decoded {
        Ok(Some(event)) if event.pid != 0 && event.pid != u32::MAX => {
            if let Some(attachment) = state.attachment.as_mut() {
                attachment.observe(event.protocol, event.source, record.EventHeader.TimeStamp);
                if !attachment.accepts(record.EventHeader.TimeStamp) {
                    if state.fixture.as_ref().is_some_and(|fixture| {
                        fixture.wants_pid(event.pid, record.EventHeader.TimeStamp)
                    }) {
                        let identity = resolve_identity(event.pid, record.EventHeader.TimeStamp);
                        // SAFETY: callback record and schema storage remain initialized for this synchronous projection.
                        unsafe {
                            capture_fixture(
                                record,
                                &state,
                                event,
                                &identity,
                                super::fixture_provenance::Accounting::AttachmentNotReady,
                            );
                        }
                    }
                    return;
                }
            }
            let pid = event.pid;
            if state.identities.len() >= 4096 {
                state.identities.clear();
            }
            let identity = state
                .identities
                .entry(pid)
                .or_insert_with(|| resolve_identity(pid, record.EventHeader.TimeStamp))
                .clone();
            if identity.started_at_100ns.is_none() {
                state.identities.remove(&pid);
            }
            // SAFETY: callback's initialized native record remains live until this function returns.
            let diagnostic_identity = if state
                .fixture
                .as_ref()
                .is_some_and(|fixture| fixture.wants_pid(pid, record.EventHeader.TimeStamp))
            {
                resolve_identity(pid, record.EventHeader.TimeStamp)
            } else {
                identity.clone()
            };
            unsafe {
                capture_fixture(
                    record,
                    &state,
                    event,
                    &diagnostic_identity,
                    super::fixture_provenance::Accounting::SentToSampler,
                );
            }
            state.sampler.record_network(identity, event);
            if !state.sampler.overflowed {
                state.network.last = Some(state.started.elapsed());
                state.network.events = state.network.events.saturating_add(1);
            }
        }
        Ok(None)
            if provider == TCP_GUID
                && matches!(opcode, 14 | 18 | 30 | 34)
                && state
                    .fixture
                    .as_ref()
                    .is_some_and(super::fixture_provenance::FixtureHandle::active) =>
        {
            // Extra schemas are inspected only for an explicit configured PID, and never enter the sampler.
            // SAFETY: original native schema/record are unchanged and live for these TDH reads.
            if let Ok(pid) = unsafe { property(record, w!("PID")) } {
                if state
                    .fixture
                    .as_ref()
                    .is_some_and(|fixture| fixture.wants_pid(pid, record.EventHeader.TimeStamp))
                {
                    // SAFETY: exact original event schema supplies all field widths.
                    match unsafe { decode_network_fields(record, Protocol::Tcp) } {
                        Ok(event) => {
                            let identity = resolve_identity(pid, record.EventHeader.TimeStamp);
                            // SAFETY: same owned callback storage; recorder retains scalars only.
                            unsafe {
                                capture_fixture(
                                    record,
                                    &state,
                                    event,
                                    &identity,
                                    super::fixture_provenance::Accounting::ExcludedCopyOrRetransmit,
                                );
                            }
                        }
                        Err(error) => {
                            if let Some(fixture) = &state.fixture {
                                fixture.schema_unavailable(error.raw_os_error());
                            }
                        }
                    }
                }
            }
        }
        Ok(_) => {}
        Err(error) => {
            state.error = Some(CaptureError {
                operation: "TDH network PID/size/endpoints".into(),
                windows_error: error.raw_os_error(),
                message: error.to_string(),
            });
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpEventBytes {
    pub pid: u32,
    pub bytes: u32,
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkEventBytes {
    pub pid: u32,
    pub bytes: u32,
    pub direction: Direction,
    pub protocol: Protocol,
    pub source: std::net::SocketAddr,
    pub destination: std::net::SocketAddr,
}

/// Decodes only classic TCP/UDP Send/Recv records, excluding retransmit/copy records.
/// # Safety
/// Every pointer in `record` must remain live and initialized for this synchronous TDH call.
/// # Errors
/// Returns the native TDH error for unsupported or truncated network schemas.
pub unsafe fn decode_network_event(record: &EVENT_RECORD) -> io::Result<Option<NetworkEventBytes>> {
    let protocol = if record.EventHeader.ProviderId == TCP_GUID {
        Protocol::Tcp
    } else if record.EventHeader.ProviderId == UDP_GUID {
        Protocol::Udp
    } else {
        return Ok(None);
    };
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if !matches!(opcode, 10 | 11 | 26 | 27) {
        return Ok(None);
    }
    // SAFETY: caller supplies the original live schema/record; eligibility is unchanged.
    unsafe { decode_network_fields(record, protocol).map(Some) }
}
unsafe fn decode_network_fields(
    record: &EVENT_RECORD,
    protocol: Protocol,
) -> io::Result<NetworkEventBytes> {
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if record.UserData.is_null() || record.UserDataLength < 8 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated network event",
        ));
    }
    let convert = |code| io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1));
    // SAFETY: caller guarantees native record storage; each read uses its schema-sized output.
    unsafe {
        let address = |name| -> io::Result<std::net::IpAddr> {
            if opcode < 26 {
                Ok(
                    std::net::Ipv4Addr::from(property_bytes::<4>(record, name).map_err(convert)?)
                        .into(),
                )
            } else {
                Ok(
                    std::net::Ipv6Addr::from(property_bytes::<16>(record, name).map_err(convert)?)
                        .into(),
                )
            }
        };
        Ok(NetworkEventBytes {
            pid: property(record, w!("PID")).map_err(convert)?,
            bytes: property(record, w!("size")).map_err(convert)?,
            direction: if matches!(opcode, 10 | 26) {
                Direction::Upload
            } else {
                Direction::Download
            },
            protocol,
            source: std::net::SocketAddr::new(
                address(w!("saddr"))?,
                u16::from_be_bytes(property_bytes::<2>(record, w!("sport")).map_err(convert)?),
            ),
            destination: std::net::SocketAddr::new(
                address(w!("daddr"))?,
                u16::from_be_bytes(property_bytes::<2>(record, w!("dport")).map_err(convert)?),
            ),
        })
    }
}

unsafe fn capture_fixture(
    record: &EVENT_RECORD,
    state: &Shared,
    event: NetworkEventBytes,
    identity: &ProcessIdentity,
    accounting: super::fixture_provenance::Accounting,
) {
    use super::fixture_provenance::SourceRecord;
    let Some(fixture) = &state.fixture else {
        return;
    };
    if !fixture.matches(identity, event, record.EventHeader.TimeStamp) {
        return;
    }
    fixture.record(
        identity,
        SourceRecord {
            consumer_thread_id: state.consumer_thread_id,
            session_id: state.sampler.session_id,
            sequence: state.sampler.sequence.saturating_add(1),
            provider: format!("{:?}", record.EventHeader.ProviderId),
            opcode: record.EventHeader.EventDescriptor.Opcode,
            version: record.EventHeader.EventDescriptor.Version,
            native_filetime_100ns: record.EventHeader.TimeStamp,
            payload_pid: event.pid,
            birth_filetime: identity.started_at_100ns.unwrap_or(0),
            size: event.bytes,
            protocol: event.protocol,
            source: event.source,
            destination: event.destination,
            // SAFETY: property sizes are queried from this live original record, never assumed from pointer width.
            connid: unsafe { numeric_property(record, w!("connid"), true) },
            // SAFETY: seqnum is schema-sized and constrained to its documented uint32 width.
            seqnum: unsafe { numeric_property(record, w!("seqnum"), false) },
            accounting,
        },
    );
}
unsafe fn numeric_property(
    record: &EVENT_RECORD,
    name: PCWSTR,
    pointer: bool,
) -> super::fixture_provenance::NumericProperty {
    use super::fixture_provenance::NumericProperty;
    let descriptor = PROPERTY_DATA_DESCRIPTOR {
        PropertyName: name.0 as u64,
        ArrayIndex: u32::MAX,
        Reserved: 0,
    };
    let mut width = 0;
    // SAFETY: initialized descriptor/record and writable width live through the synchronous TDH call.
    let status = unsafe { TdhGetPropertySize(record, None, &[descriptor], &raw mut width) };
    if status != 0 {
        return NumericProperty {
            value: None,
            width_bytes: None,
            windows_error: Some(status),
        };
    }
    let value = match width {
        // SAFETY: queried schema requires exactly four writable bytes.
        4 => unsafe {
            property_bytes::<4>(record, name).map(|bytes| u64::from(u32::from_le_bytes(bytes)))
        },
        // SAFETY: pointer property explicitly reports eight bytes; output has that exact capacity.
        8 if pointer => unsafe { property_bytes::<8>(record, name).map(u64::from_le_bytes) },
        _ => Err(13),
    };
    NumericProperty {
        value: value.as_ref().ok().copied(),
        width_bytes: u8::try_from(width).ok(),
        windows_error: value.err(),
    }
}

/// Decodes the native ETW boundary. The payload's PID, rather than the dispatch thread, owns the bytes.
/// # Safety
/// All pointers inside `record` must refer to their documented, initialized ETW buffers for the duration of the call.
/// # Errors
/// Returns TDH's Windows error when a TCP Send/Recv schema cannot be decoded.
pub unsafe fn decode_tcp_event(record: &EVENT_RECORD) -> io::Result<Option<TcpEventBytes>> {
    let opcode = record.EventHeader.EventDescriptor.Opcode;
    if record.EventHeader.ProviderId != TCP_GUID || !matches!(opcode, 10 | 11 | 26 | 27) {
        return Ok(None);
    }
    if record.UserData.is_null() || record.UserDataLength < 8 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated TCP event",
        ));
    }
    // SAFETY: caller guarantees record data is live; static property names and sized output are valid.
    let (pid, bytes) = unsafe { (property(record, w!("PID")), property(record, w!("size"))) };
    let convert = |code| io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(1));
    Ok(Some(TcpEventBytes {
        pid: pid.map_err(convert)?,
        bytes: bytes.map_err(convert)?,
        direction: if matches!(opcode, 10 | 26) {
            Direction::Upload
        } else {
            Direction::Download
        },
    }))
}
unsafe fn property(record: &EVENT_RECORD, name: PCWSTR) -> Result<u32, u32> {
    // SAFETY: caller provides a live native record and static property name.
    unsafe { property_bytes::<4>(record, name).map(u32::from_le_bytes) }
}
unsafe fn property_bytes<const N: usize>(
    record: &EVENT_RECORD,
    name: PCWSTR,
) -> Result<[u8; N], u32> {
    let descriptor = PROPERTY_DATA_DESCRIPTOR {
        PropertyName: name.0 as u64,
        ArrayIndex: u32::MAX,
        Reserved: 0,
    };
    let mut bytes = [0; N];
    // SAFETY: descriptor names static UTF-16 memory; record is live; output has the schema property's documented byte size.
    let status = unsafe { TdhGetProperty(record, None, &[descriptor], &mut bytes) };
    if status == 0 { Ok(bytes) } else { Err(status) }
}
fn identity(pid: u32, event_time: i64) -> ProcessIdentity {
    let mut result = ProcessIdentity {
        pid,
        started_at_100ns: None,
        name: format!("PID {pid} (身份不可用)"),
    };
    // SAFETY: read-only process query, uniquely-owned returned handle.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return result;
    };
    let handle = Handle(handle);
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: four writable FILETIME outputs and a live process query handle.
    if unsafe {
        GetProcessTimes(
            handle.0,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    }
    .is_err()
    {
        return result;
    }
    let created = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    // Never label buffered bytes with a newer process which reused the PID.
    if created > u64::try_from(event_time).unwrap_or(0) {
        return result;
    }
    result.started_at_100ns = Some(created);
    let mut name = [0; 1024];
    let mut count = u32::try_from(name.len()).unwrap_or(0);
    // SAFETY: writable UTF-16 buffer and its actual capacity; returned count excludes terminator.
    if unsafe {
        QueryFullProcessImageNameW(
            handle.0,
            PROCESS_NAME_WIN32,
            PWSTR(name.as_mut_ptr()),
            &raw mut count,
        )
    }
    .is_ok()
    {
        result.name = String::from_utf16_lossy(&name[..count as usize])
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .chars()
            .take(256)
            .collect();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Diagnostics::Etw::{
        EVENT_HEADER_FLAG_64_BIT_HEADER, EVENT_HEADER_FLAG_CLASSIC_HEADER,
    };

    fn arm_epoch_fixture(fixture: &super::super::fixture_provenance::FixtureHandle) {
        use super::super::fixture_provenance::{FixtureConfig, FixtureTarget};
        fixture
            .arm(
                FixtureConfig {
                    run_token: "0123456789abcdef0123456789abcdef".into(),
                    selection: crate::monitor::NetworkSelection::All,
                    targets: vec![FixtureTarget {
                        pid: 42,
                        birth_filetime: 100,
                        protocol: Protocol::Tcp,
                        local: "192.0.2.1:5000".parse().unwrap(),
                        remote: "203.0.113.2:443".parse().unwrap(),
                        mapping_receipt_sha256: None,
                    }],
                },
                42,
                100,
            )
            .unwrap();
    }

    #[test]
    fn renewed_sampling_epoch_keeps_the_consumer_progress_nonce_and_discards_old_event_backlog() {
        let fixture = super::super::fixture_provenance::FixtureHandle::default();
        let shared = Mutex::new(Shared {
            fixture: Some(fixture.clone()),
            sampler: TcpSampler::new(18),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now().checked_sub(Duration::from_secs(5)).unwrap(),
            network: RetainedNetwork::default(),
            progress: Progress::new(18),
            consumer_thread_id: 7,
            sampling_cutoff_100ns: None,
            attachment: None,
        });
        let mut payload = [0_u8; 16];
        payload[..8].copy_from_slice(&18_u64.to_le_bytes());
        payload[8..].copy_from_slice(&5000_u64.to_le_bytes());
        let mut heartbeat_record = EVENT_RECORD::default();
        heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
        heartbeat_record.EventHeader.ProcessId = std::process::id();
        heartbeat_record.EventHeader.EventDescriptor.Id = 1;
        heartbeat_record.UserDataLength = 16;
        heartbeat_record.UserData = payload.as_mut_ptr().cast();
        heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
        // SAFETY: exact initialized heartbeat payload and live owned callback context.
        unsafe {
            on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
        }
        let cutoff = filetime_now();
        renew_epoch(
            &mut shared.lock().unwrap(),
            200,
            Duration::from_secs(5),
            cutoff,
        );
        arm_epoch_fixture(&fixture);
        let mut network_payload = [0_u8; 40];
        network_payload[..4].copy_from_slice(&42_u32.to_le_bytes());
        network_payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
        network_payload[8..12].copy_from_slice(&[203, 0, 113, 2]);
        network_payload[12..16].copy_from_slice(&[192, 0, 2, 1]);
        network_payload[16..18].copy_from_slice(&443_u16.to_be_bytes());
        network_payload[18..20].copy_from_slice(&5000_u16.to_be_bytes());
        let mut record = EVENT_RECORD::default();
        record.EventHeader.ProviderId = TCP_GUID;
        record.EventHeader.EventDescriptor.Version = 2;
        record.EventHeader.EventDescriptor.Opcode = 10;
        record.EventHeader.Flags =
            u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER)
                .unwrap();
        record.UserDataLength = 40;
        record.UserData = network_payload.as_mut_ptr().cast();
        record.UserContext = (&raw const shared).cast_mut().cast();
        record.EventHeader.TimeStamp = cutoff - 1;
        // SAFETY: owned classic schema fixture; a stale event must be rejected before identity lookup.
        unsafe {
            on_event_with_identity(&raw const record, |_, _| {
                panic!("old source interval cannot be relabelled")
            });
        }
        record.EventHeader.TimeStamp = filetime_now();
        // SAFETY: same initialized native fixture, now in the new sampling window.
        unsafe {
            on_event_with_identity(&raw const record, |pid, _| ProcessIdentity {
                pid,
                started_at_100ns: Some(100),
                name: "fixture".into(),
            });
        }
        let snapshot = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(6),
            6000,
            0,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(snapshot.session_id, 200);
        assert_eq!(snapshot.state, CaptureState::Available);
        assert_eq!(snapshot.consumer_thread_id, Some(7));
        assert_eq!(snapshot.consumer_heartbeat_age_ms, Some(1000));
        assert_eq!(snapshot.processes[0].upload_bytes, 4096);
        assert_eq!(snapshot.interval_ns, 1_000_000_000);
        let receipt = fixture.receipt().unwrap();
        assert_eq!(receipt.records.len(), 1);
        assert_eq!(receipt.records[0].session_id, 200);
        assert_eq!(receipt.records[0].consumer_thread_id, 7);
        assert_eq!(receipt.records[0].sequence, snapshot.sequence);
        assert!(receipt.records[0].native_filetime_100ns >= cutoff);
    }

    #[test]
    fn fixture_native_source_preserves_pointer_width_and_excludes_copy_from_totals() {
        use super::super::fixture_provenance::{FixtureConfig, FixtureHandle, FixtureTarget};
        for (flags, width, connection) in [
            (0x40_u16, 8, 0x1_0000_0001_u64),
            (0x20, 4, u64::from(u32::MAX)),
        ] {
            let fixture = FixtureHandle::default();
            fixture
                .arm(
                    FixtureConfig {
                        run_token: "0123456789abcdef0123456789abcdef".into(),
                        selection: crate::monitor::NetworkSelection::All,
                        targets: vec![FixtureTarget {
                            pid: 42,
                            birth_filetime: 123,
                            protocol: Protocol::Tcp,
                            local: "192.0.2.1:5000".parse().unwrap(),
                            remote: "203.0.113.2:443".parse().unwrap(),
                            mapping_receipt_sha256: None,
                        }],
                    },
                    42,
                    123,
                )
                .unwrap();
            let shared = Mutex::new(Shared {
                fixture: Some(fixture.clone()),
                sampler: TcpSampler::new(70),
                identities: BTreeMap::new(),
                buffers: 1,
                error: None,
                ended: false,
                started: Instant::now(),
                network: RetainedNetwork::default(),
                progress: Progress::new(70),
                consumer_thread_id: 0,
                sampling_cutoff_100ns: None,
                attachment: None,
            });
            for opcode in [10_u8, 14, 18] {
                let mut payload = [0_u8; 40];
                payload[..4].copy_from_slice(&42_u32.to_le_bytes());
                payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
                payload[8..12].copy_from_slice(&[203, 0, 113, 2]);
                payload[12..16].copy_from_slice(&[192, 0, 2, 1]);
                payload[16..18].copy_from_slice(&443_u16.to_be_bytes());
                payload[18..20].copy_from_slice(&5000_u16.to_be_bytes());
                let seq = if opcode == 10 { 28 } else { 20 };
                let conn = seq + 4;
                payload[seq..seq + 4].copy_from_slice(&u32::MAX.to_le_bytes());
                payload[conn..conn + width].copy_from_slice(&connection.to_le_bytes()[..width]);
                let mut record = EVENT_RECORD::default();
                record.EventHeader.ProviderId = TCP_GUID;
                record.EventHeader.ProcessId = 999;
                record.EventHeader.Flags = flags | 0x100;
                record.EventHeader.EventDescriptor.Version = 2;
                record.EventHeader.EventDescriptor.Opcode = opcode;
                record.EventHeader.TimeStamp = filetime_now();
                record.UserData = payload.as_mut_ptr().cast();
                record.UserDataLength = u16::try_from(conn + width).unwrap();
                record.UserContext = (&raw const shared).cast_mut().cast();
                // SAFETY: owned initialized native record, payload and Arc-free stack context remain live through the synchronous callback.
                unsafe {
                    on_event_with_identity(&raw const record, |_, _| ProcessIdentity {
                        pid: 42,
                        started_at_100ns: Some(123),
                        name: "secret-name".into(),
                    });
                }
            }
            let receipt = fixture.receipt().unwrap();
            assert_eq!(receipt.records.len(), 3);
            assert_eq!(receipt.records[0].connid.value, Some(connection));
            assert_eq!(
                receipt.records[0].connid.width_bytes,
                Some(u8::try_from(width).unwrap())
            );
            assert_eq!(receipt.records[0].seqnum.value, Some(u64::from(u32::MAX)));
            assert!(receipt.records.iter().all(|record| record.payload_pid == 42
                && record.session_id == 70
                && record.sequence == 1));
            assert!(receipt.records[0].native_filetime_100ns > 116_444_736_000_000_000);
            let snapshot = shared
                .lock()
                .unwrap()
                .sampler
                .sample(Duration::from_secs(1), 1000);
            assert_eq!(snapshot.processes[0].upload_bytes, 4096);
            renew_epoch(
                &mut shared.lock().unwrap(),
                71,
                Duration::from_secs(1),
                filetime_now(),
            );
            let ended = fixture.receipt().unwrap();
            assert_eq!(ended.stop_reason.as_deref(), Some("SourceEpochChanged"));
            assert!(!ended.complete);
            assert!(
                ended.records.iter().all(|record| record.session_id == 70),
                "native source records cannot be relabelled into the renewed sampling epoch"
            );
        }
    }

    #[test]
    fn attached_network_only_session_does_not_report_idle_zero_or_a_consumer_stall() {
        let mut state = Shared {
            sampler: TcpSampler::new(41),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(41),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: Some(attached::Attachment::new(100)),
        };
        state.sampler.record(super::super::TcpTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(1),
                name: "fixture".into(),
            },
            direction: Direction::Upload,
            bytes: 4096,
        });
        let snapshot = assemble_snapshot(
            &mut state,
            Duration::from_secs(20),
            20_000,
            0,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(snapshot.state, CaptureState::Interrupted);
        assert_eq!(
            snapshot.error.as_ref().unwrap().operation,
            "ETW attachment capability"
        );
        assert!(snapshot.processes.is_empty() && snapshot.flows.is_empty());
        assert_eq!(snapshot.interval_ns, 0);
        assert_eq!(
            snapshot.capture_source.unwrap().unavailable,
            Some(super::super::AttachmentReason::HeartbeatUnverified)
        );
    }

    #[test]
    fn releasing_an_attached_consumer_preserves_foreign_session_and_existing_consumer() {
        use std::cell::Cell;
        let session_running = Cell::new(true);
        let consumers = Cell::new(2);
        let session = Session::Attached {
            guid: GUID::from_u128(41),
        };
        let result = session.release_with(
            |_| {
                session_running.set(false);
                0
            },
            || {
                consumers.set(consumers.get() - 1);
            },
        );
        assert_eq!(
            result, None,
            "attached resources carry no controller STOP right"
        );
        assert!(session_running.get());
        assert_eq!(
            consumers.get(),
            1,
            "the pre-existing consumer is independent"
        );
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "owned heartbeat and TDH buffers remain live through baseline and unavailable interval boundaries"
    )]
    fn foreign_native_callback_health_uses_a_new_baseline_and_never_replays_buffered_traffic() {
        let cutoff = filetime_now();
        let shared = Mutex::new(Shared {
            sampler: TcpSampler::new(41),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now().checked_sub(Duration::from_secs(1)).unwrap(),
            network: RetainedNetwork::default(),
            progress: Progress::new(41),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: Some(attached::Attachment::new(cutoff)),
        });
        let mut heartbeat_payload = [0_u8; 16];
        heartbeat_payload[..8].copy_from_slice(&41_u64.to_le_bytes());
        heartbeat_payload[8..].copy_from_slice(&1000_u64.to_le_bytes());
        let mut heartbeat_record = EVENT_RECORD::default();
        heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
        heartbeat_record.EventHeader.ProcessId = std::process::id();
        heartbeat_record.EventHeader.EventDescriptor.Id = 1;
        heartbeat_record.EventHeader.TimeStamp = filetime_now();
        heartbeat_record.UserDataLength = 16;
        heartbeat_record.UserData = heartbeat_payload.as_mut_ptr().cast();
        heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
        // SAFETY: initialized owned payload/context live through the synchronous native callback.
        unsafe {
            on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
        }
        let mut losses = (0, 0);
        let baseline = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(1),
            1000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(baseline.state, CaptureState::Interrupted);
        assert_eq!(
            baseline.capture_source.unwrap().unavailable,
            Some(super::super::AttachmentReason::EstablishingBaseline)
        );
        let idle = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(2),
            2000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(
            idle.state,
            CaptureState::Available,
            "idle requires fresh receipt, not four kinds of user traffic"
        );
        assert!(idle.capture_source.unwrap().network_schemas.is_empty());
        assert_eq!(
            shared.lock().unwrap().network.events,
            0,
            "a private heartbeat is not retained network activity"
        );
        let mut payload = [0_u8; 40];
        payload[..4].copy_from_slice(&42_u32.to_le_bytes());
        payload[4..8].copy_from_slice(&4096_u32.to_le_bytes());
        let mut record = EVENT_RECORD::default();
        record.EventHeader.ProviderId = TCP_GUID;
        record.EventHeader.EventDescriptor.Version = 2;
        record.EventHeader.EventDescriptor.Opcode = 10;
        record.EventHeader.Flags =
            u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER)
                .unwrap();
        record.UserDataLength = 40;
        record.UserData = payload.as_mut_ptr().cast();
        record.UserContext = (&raw const shared).cast_mut().cast();
        record.EventHeader.TimeStamp = cutoff - 1;
        // SAFETY: all native record, payload and Arc-equivalent context pointers refer to live fixtures.
        unsafe {
            on_event_with_identity(&raw const record, |_, _| {
                panic!("backlog cannot resolve or record a process")
            });
        }
        record.EventHeader.TimeStamp = filetime_now();
        assert_eq!(
            shared.lock().unwrap().network.events,
            0,
            "pre-baseline backlog cannot prove recovery"
        );
        // SAFETY: same owned live native fixtures; identity lookup is the only OS seam replaced.
        unsafe {
            on_event_with_identity(&raw const record, |pid, _| ProcessIdentity {
                pid,
                started_at_100ns: Some(7),
                name: "fixture".into(),
            });
        }
        let snapshot = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(3),
            3000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(snapshot.state, CaptureState::Available);
        assert_eq!(snapshot.processes[0].upload_bytes, 4096);
        assert_eq!(shared.lock().unwrap().network.events, 1);
        assert_eq!(snapshot.interval_ns, 1_000_000_000);
        let unavailable = assemble_snapshot(
            &mut shared.lock().unwrap(),
            Duration::from_secs(11),
            11000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(unavailable.state, CaptureState::Failed);
        assert_eq!(
            unavailable.error.unwrap().operation,
            "ETW attached consumer progress"
        );
        assert_eq!(unavailable.interval_ns, 0);
        assert!(unavailable.processes.is_empty());
        // The service's existing Failed path schedules a bounded reader reconstruction.
        // Release must preserve the foreign controller and its pre-existing consumer.
        let stopped = std::cell::Cell::new(false);
        let consumers = std::cell::Cell::new(2);
        Session::Attached {
            guid: GUID::from_u128(41),
        }
        .release_with(
            |_| {
                stopped.set(true);
                0
            },
            || consumers.set(consumers.get() - 1),
        );
        assert!(!stopped.get());
        assert_eq!(consumers.get(), 1);
        let mut reopened = Shared {
            sampler: TcpSampler::new(42),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(42),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: Some(attached::Attachment::new(filetime_now())),
        };
        let recheck = assemble_snapshot(
            &mut reopened,
            Duration::from_secs(20),
            20000,
            0,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(
            recheck.state,
            CaptureState::Interrupted,
            "a replacement without heartbeat capability cannot enter a repeated 10-second failure loop"
        );
        assert_eq!(recheck.interval_ns, 0);
        // Fresh receipts on the replacement consumer can restore valid idle intervals.
        reopened.started = Instant::now().checked_sub(Duration::from_secs(21)).unwrap();
        let reopened = Mutex::new(reopened);
        heartbeat_payload[..8].copy_from_slice(&42_u64.to_le_bytes());
        heartbeat_payload[8..].copy_from_slice(&21_000_u64.to_le_bytes());
        heartbeat_record.EventHeader.TimeStamp = filetime_now();
        heartbeat_record.UserContext = (&raw const reopened).cast_mut().cast();
        // SAFETY: the same owned record/payload now points to the replacement's live context.
        unsafe {
            on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
        }
        let baseline = assemble_snapshot(
            &mut reopened.lock().unwrap(),
            Duration::from_secs(21),
            21000,
            0,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(baseline.state, CaptureState::Interrupted);
        let recovered = assemble_snapshot(
            &mut reopened.lock().unwrap(),
            Duration::from_secs(22),
            22000,
            0,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(recovered.state, CaptureState::Available);
        assert_eq!(recovered.interval_ns, 1_000_000_000);
        assert!(
            recovered.processes.is_empty(),
            "the replacement never replays the old reader's traffic"
        );
        assert!(
            !stopped.get(),
            "recovery does not acquire foreign controller rights"
        );
    }

    #[test]
    fn foreign_query_failure_preserves_native_error_and_marks_configuration_unknown() {
        let mut state = Shared {
            sampler: TcpSampler::new(41),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(41),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: Some(attached::Attachment::new(100)),
        };
        let snapshot = assemble_snapshot(
            &mut state,
            Duration::from_secs(1),
            1000,
            5,
            (0, 0),
            &mut (0, 0),
            None,
        );
        assert_eq!(snapshot.state, CaptureState::Failed);
        assert_eq!(snapshot.error.unwrap().windows_error, Some(5));
        assert!(
            !snapshot.capture_source.unwrap().configured_network,
            "failed QUERY cannot assert current configuration"
        );
        assert_eq!(snapshot.interval_ns, 0);
    }

    #[test]
    fn foreign_configuration_change_invalidates_lifetime_cache_and_progress_before_reusing_data() {
        let guid = GUID::from_u128(41);
        let mut properties = Properties::new(41);
        properties.value.Wnode.Guid = guid;
        let mut attachment = attached::Attachment::new(100);
        attachment.configure(&properties.value, guid);
        let mut state = Shared {
            sampler: TcpSampler::new(41),
            identities: BTreeMap::from([(
                42,
                ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(1),
                    name: "old lifetime".into(),
                },
            )]),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(41),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: Some(attachment),
        };
        // The controller disabled process lifecycle events. A cached PID may have exited/reused.
        properties.value.EnableFlags = EVENT_TRACE_FLAG_NETWORK_TCPIP;
        let snapshot = assemble_snapshot(
            &mut state,
            Duration::from_secs(1),
            1000,
            0,
            (0, 0),
            &mut (0, 0),
            Some((guid, &properties.value)),
        );
        assert_eq!(snapshot.state, CaptureState::Interrupted);
        assert!(
            state.identities.is_empty(),
            "a later valid interval must re-resolve every PID lifetime"
        );
        assert_eq!(
            snapshot.capture_source.unwrap().unavailable,
            Some(super::super::AttachmentReason::MissingSystemNetworkOrProcessEvents)
        );
    }

    #[test]
    fn idle_capture_requires_consumer_receipts_and_polling_cannot_hide_a_stall() {
        let mut state = Shared {
            sampler: TcpSampler::new(18),
            identities: BTreeMap::new(),
            buffers: 1,
            error: None,
            ended: false,
            started: Instant::now(),
            network: RetainedNetwork::default(),
            progress: Progress::new(18),
            consumer_thread_id: 0,
            sampling_cutoff_100ns: None,
            fixture: None,
            attachment: None,
        };
        let mut record = EVENT_RECORD::default();
        let mut payload = [0_u8; 16];
        payload[..8].copy_from_slice(&18_u64.to_le_bytes());
        record.EventHeader.ProviderId = heartbeat::PROVIDER;
        record.EventHeader.ProcessId = std::process::id();
        record.EventHeader.EventDescriptor.Id = 1;
        record.UserDataLength = 16;
        record.UserData = payload.as_mut_ptr().cast();
        // SAFETY: the exact-length initialized fixture payload remains live during receipt parsing.
        unsafe {
            state.progress.receive(&record, Duration::ZERO);
        }
        let mut losses = (0, 0);
        for second in 1..10 {
            let snapshot = assemble_snapshot(
                &mut state,
                Duration::from_secs(second),
                second * 1000,
                0,
                (0, 0),
                &mut losses,
                None,
            );
            assert_eq!(
                snapshot.state,
                CaptureState::Available,
                "idle traffic is healthy while the receipt is fresh"
            );
            assert!(snapshot.processes.is_empty());
        }
        let snapshot = assemble_snapshot(
            &mut state,
            Duration::from_secs(10),
            10_000,
            0,
            (0, 0),
            &mut losses,
            None,
        );
        assert_eq!(snapshot.sequence, 10, "snapshot polling itself continues");
        assert_eq!(snapshot.state, CaptureState::Failed);
        assert_eq!(snapshot.consumer_heartbeat_age_ms, Some(10_000));
        assert_eq!(snapshot.error.unwrap().operation, "ETW consumer progress");
        assert_eq!(snapshot.interval_ns, 0);
        assert!(snapshot.processes.is_empty() && snapshot.flows.is_empty());
    }

    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "owned native buffers stay live across baseline, loss and PID reuse"
    )]
    fn loss_does_not_reuse_an_old_process_identity_in_later_available_snapshots() {
        // Losing either event or real-time buffer records may hide both ProcessStop
        // and ProcessStart for a reused PID. Mock only the Windows identity query;
        // TCP record decoding still runs through the real TDH API.
        for loss in [(1, 0), (0, 1)] {
            let shared = Mutex::new(Shared {
                sampler: TcpSampler::new(55),
                identities: BTreeMap::new(),
                buffers: 0,
                error: None,
                ended: false,
                started: Instant::now(),
                network: RetainedNetwork::default(),
                progress: Progress::new(55),
                consumer_thread_id: 0,
                sampling_cutoff_100ns: None,
                fixture: None,
                attachment: None,
            });
            let mut logfile = EVENT_TRACE_LOGFILEW {
                Context: (&raw const shared).cast_mut().cast(),
                ..Default::default()
            };
            // SAFETY: this owned native buffer carries a live callback context.
            assert_eq!(unsafe { buffer_callback(&raw mut logfile) }, 1);
            let mut heartbeat_payload = [0_u8; 16];
            heartbeat_payload[..8].copy_from_slice(&55_u64.to_le_bytes());
            let mut heartbeat_record = EVENT_RECORD::default();
            heartbeat_record.EventHeader.ProviderId = heartbeat::PROVIDER;
            heartbeat_record.EventHeader.ProcessId = std::process::id();
            heartbeat_record.EventHeader.EventDescriptor.Id = 1;
            heartbeat_record.UserDataLength = 16;
            heartbeat_record.UserData = heartbeat_payload.as_mut_ptr().cast();
            heartbeat_record.UserContext = (&raw const shared).cast_mut().cast();
            // SAFETY: fixture payload/context are initialized and live until the callback returns.
            unsafe {
                on_event_with_identity(&raw const heartbeat_record, |_, _| unreachable!());
            }
            let mut payload = [0_u8; 40];
            payload[..4].copy_from_slice(&42_u32.to_le_bytes());
            payload[4..8].copy_from_slice(&12_288_u32.to_le_bytes());
            let mut record = EVENT_RECORD::default();
            record.EventHeader.ProviderId = TCP_GUID;
            record.EventHeader.EventDescriptor.Version = 2;
            record.EventHeader.EventDescriptor.Opcode = 10;
            record.EventHeader.Flags =
                u16::try_from(EVENT_HEADER_FLAG_64_BIT_HEADER | EVENT_HEADER_FLAG_CLASSIC_HEADER)
                    .unwrap();
            record.UserDataLength = 40;
            record.UserData = payload.as_mut_ptr().cast();
            record.UserContext = (&raw const shared).cast_mut().cast();
            let old = ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: "old.exe".into(),
            };
            let new = ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(200),
                name: "new.exe".into(),
            };
            // SAFETY: native record/payload/context stay initialized and live during TDH decoding.
            unsafe {
                on_event_with_identity(&raw const record, |_, _| old.clone());
            }
            let mut previous_loss = (0, 0);
            let first = assemble_snapshot(
                &mut shared.lock().unwrap(),
                Duration::from_secs(1),
                1000,
                0,
                (0, 0),
                &mut previous_loss,
                None,
            );
            assert_eq!(first.state, CaptureState::Available);
            assert_eq!(first.processes[0].identity, old);
            assert_eq!(first.processes[0].upload_bytes, 12_288);
            let interrupted = assemble_snapshot(
                &mut shared.lock().unwrap(),
                Duration::from_secs(2),
                2000,
                0,
                loss,
                &mut previous_loss,
                None,
            );
            assert_eq!(interrupted.state, CaptureState::Interrupted);
            assert_eq!((interrupted.events_lost, interrupted.buffers_lost), loss);
            // No ProcessStop/ProcessStart is delivered: the same PID now belongs to a new process.
            payload[4..8].copy_from_slice(&4_096_u32.to_le_bytes());
            record.EventHeader.EventDescriptor.Opcode = 11;
            // SAFETY: same owned buffers; the OS lookup fixture now represents the reused PID.
            unsafe {
                on_event_with_identity(&raw const record, |_, _| new.clone());
            }
            let recovered = assemble_snapshot(
                &mut shared.lock().unwrap(),
                Duration::from_secs(3),
                3000,
                0,
                loss,
                &mut previous_loss,
                None,
            );
            assert_eq!(recovered.state, CaptureState::Available);
            assert_eq!(recovered.processes.len(), 1);
            assert_eq!(recovered.processes[0].identity, new);
            assert_eq!(
                (
                    recovered.processes[0].upload_bytes,
                    recovered.processes[0].download_bytes
                ),
                (0, 4096)
            );
        }
    }
}
