//! FFI callbacks validate native lifetimes and hand decoded values to the safe projection.
use super::{
    decode::{PROCESS_GUID, TCP_GUID, decode_network_event, decode_network_fields, property},
    evidence::capture_fixture,
    identity,
    state::{Shared, before_sampling_epoch},
};
use crate::process_monitor::{
    CaptureError, ProcessIdentity, Protocol, fixture_provenance::Accounting, heartbeat,
};
use std::sync::Mutex;
use windows::{
    Win32::System::Diagnostics::Etw::{EVENT_RECORD, EVENT_TRACE_LOGFILEW},
    core::w,
};

pub(super) unsafe extern "system" fn buffer_callback(logfile: *mut EVENT_TRACE_LOGFILEW) -> u32 {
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
pub(super) unsafe extern "system" fn event_callback(record: *mut EVENT_RECORD) {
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
        on_event_with_identity(record, identity::resolve);
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "one native callback keeps original accounting and opt-in scalar evidence under the same sampler lock"
)]
pub(super) unsafe fn on_event_with_identity(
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
            state.invalidate_process(pid, record.EventHeader.TimeStamp);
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
        Ok(Some(event)) => {
            state.record_network(
                record.EventHeader.TimeStamp,
                event,
                &mut resolve_identity,
                |projection| {
                    // SAFETY: this decoded event and its projection still belong to the
                    // live native record, under the same sampler lock before accounting.
                    unsafe {
                        capture_fixture(record, projection);
                    }
                },
            );
        }
        Ok(None)
            if provider == TCP_GUID
                && matches!(opcode, 14 | 18 | 30 | 34)
                && state.fixture.as_ref().is_some_and(
                    crate::process_monitor::fixture_provenance::FixtureHandle::active,
                ) =>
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
                            if let Some(projection) = state.fixture_projection(
                                record.EventHeader.TimeStamp,
                                event,
                                &identity,
                                Accounting::ExcludedCopyOrRetransmit,
                            ) {
                                // SAFETY: same owned callback storage; recorder retains scalars only.
                                unsafe {
                                    capture_fixture(record, projection);
                                }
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
