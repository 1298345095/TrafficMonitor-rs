//! Owns the native consumer and every allocation borrowed by its callbacks.
use super::{
    SESSION_NAME,
    callbacks::{buffer_callback, event_callback},
    session::Session,
    state::{Shared, capture_error},
};
use crate::service::win;
use std::{
    io,
    sync::{Arc, Mutex},
    thread::JoinHandle,
};
use windows::{
    Win32::System::{
        Diagnostics::Etw::{
            CloseTrace, EVENT_TRACE_LOGFILEW, OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD,
            PROCESS_TRACE_MODE_REAL_TIME, PROCESSTRACE_HANDLE, ProcessTrace,
        },
        Threading::GetCurrentThreadId,
    },
    core::PWSTR,
};

pub(super) struct Consumer {
    handle: Option<PROCESSTRACE_HANDLE>,
    shared: Arc<Mutex<Shared>>,
    worker: Option<JoinHandle<()>>,
    // OpenTrace borrows these pointers. Drop closes and joins before releasing either allocation.
    _logger_name: Vec<u16>,
    _logfile: Box<EVENT_TRACE_LOGFILEW>,
}

impl Consumer {
    pub(super) fn open(session: &Session, session_id: u64, state: Shared) -> io::Result<Self> {
        let shared = Arc::new(Mutex::new(state));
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
        // SAFETY: descriptor/name stay owned here; the shared allocation outlives ProcessTrace.
        let handle = unsafe { OpenTraceW(&raw mut *logfile) };
        if handle.Value == u64::MAX {
            let error = win(windows::core::Error::from_thread());
            let _ = session.stop(session_id);
            return Err(error);
        }
        let context = Arc::clone(&shared);
        let trace_value = handle.Value;
        let worker = std::thread::Builder::new()
            .name("network-etw-consumer".into())
            .spawn(move || consume(trace_value, &context));
        let worker = match worker {
            Ok(worker) => worker,
            Err(error) => {
                // Preserve failed-start ordering: stop an owned logger, close the consumer,
                // then let the still-live descriptor/name/context allocations be released.
                let _ = session.stop(session_id);
                // SAFETY: the handle is uniquely owned and no consumer thread was created.
                let _ = unsafe { CloseTrace(handle) };
                return Err(error);
            }
        };
        Ok(Self {
            handle: Some(handle),
            shared,
            worker: Some(worker),
            _logger_name: logger_name,
            _logfile: logfile,
        })
    }

    pub(super) fn state(&self) -> &Mutex<Shared> {
        &self.shared
    }

    /// Idempotent shutdown keeps callback storage alive until `ProcessTrace` has returned.
    pub(super) fn close(&mut self) {
        if let Some(handle) = self.handle.take() {
            // SAFETY: uniquely owned consumer; name/logfile/context remain live through join.
            let _ = unsafe { CloseTrace(handle) };
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Consumer {
    fn drop(&mut self) {
        self.close();
    }
}

fn consume(trace_value: u64, context: &Mutex<Shared>) {
    // SAFETY: obtain only this worker's native identity before entering ProcessTrace.
    let thread_id = unsafe { GetCurrentThreadId() };
    context
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .consumer_thread_id = thread_id;
    // SAFETY: the owned handle is open and the context allocation outlives every callback.
    let result = unsafe { ProcessTrace(&[PROCESSTRACE_HANDLE { Value: trace_value }], None, None) };
    let mut state = context
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.ended = true;
    if result.0 != 0 && result.0 != 1223 {
        state.error = Some(capture_error("ProcessTrace", result.0));
    }
}
