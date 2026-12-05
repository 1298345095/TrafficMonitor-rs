//! Logger configuration and controller rights; attachment never owns a STOP handle.
use super::SESSION_NAME;
use crate::{process_monitor::heartbeat::Provider, windows_error::win};
use std::io;
use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, ControlTraceW, EVENT_TRACE_CONTROL_QUERY, EVENT_TRACE_CONTROL_STOP,
    EVENT_TRACE_FLAG_NETWORK_TCPIP, EVENT_TRACE_FLAG_PROCESS, EVENT_TRACE_PROPERTIES,
    EVENT_TRACE_REAL_TIME_MODE, EVENT_TRACE_SYSTEM_LOGGER_MODE, StartTraceW,
    WNODE_FLAG_TRACED_GUID,
};
use windows_core::GUID;
use windows_strings::PCWSTR;

const SESSION_GUID: GUID = GUID::from_u128(0x6417ac99_168e_4709_b7a0_eec05a2f3da1);

#[repr(C)]
pub(super) struct Properties {
    pub(super) value: EVENT_TRACE_PROPERTIES,
    pub(super) name: [u16; 128],
    logfile: [u16; 1024],
}
impl Properties {
    pub(super) fn new(session_id: u64) -> Self {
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
    pub(super) fn query() -> Self {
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
pub(super) enum Session {
    Owned(CONTROLTRACE_HANDLE),
    // This branch deliberately has no controller handle or durable ownership proof.
    Attached { guid: GUID },
}
impl Session {
    pub(super) fn release_with(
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

impl Session {
    pub(super) fn start(session_id: u64) -> io::Result<(Self, Provider)> {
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
        Ok((Self::Owned(session), heartbeat))
    }

    pub(super) fn query(&self) -> (u32, Properties) {
        let mut properties = Properties::query();
        // SAFETY: owned handles are queried directly; attached mode only queries the fixed name.
        let result = unsafe {
            ControlTraceW(
                match self {
                    Self::Owned(handle) => *handle,
                    Self::Attached { .. } => CONTROLTRACE_HANDLE::default(),
                },
                match self {
                    Self::Owned(_) => PCWSTR::null(),
                    Self::Attached { .. } => PCWSTR(properties.name.as_ptr()),
                },
                &raw mut properties.value,
                EVENT_TRACE_CONTROL_QUERY,
            )
        };
        (result.0, properties)
    }

    pub(super) fn query_existing() -> io::Result<Properties> {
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
        .map_err(win)?;
        Ok(properties)
    }

    pub(super) fn stop(&self, session_id: u64) -> Option<u32> {
        let mut properties = Properties::new(session_id);
        self.release_with(
            |handle| {
                // SAFETY: only the Owned variant can supply a controller handle to STOP.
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
        )
    }
}
