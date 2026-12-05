//! A small event traverses the same ETW session and consumer as network traffic.
//! Successful `EventWrite` is not health evidence; only a fresh callback receipt is.
#![allow(unsafe_code, reason = "owned ETW provider and native callback payload")]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::windows_error::win;
use std::{io, time::Duration};
use windows::Win32::System::Diagnostics::Etw::{
    CONTROLTRACE_HANDLE, EVENT_CONTROL_CODE_ENABLE_PROVIDER, EVENT_DATA_DESCRIPTOR,
    EVENT_DESCRIPTOR, EVENT_RECORD, EnableTraceEx2, EventRegister, EventUnregister, EventWrite,
    REGHANDLE,
};
use windows_core::GUID;

pub(super) const PROVIDER: GUID = GUID::from_u128(0xd242030b_8602_4a61_9d74_9f650b38ba37);
pub(super) const LIMIT: Duration = Duration::from_secs(10);
const EVENT: EVENT_DESCRIPTOR = EVENT_DESCRIPTOR {
    Id: 1,
    Version: 0,
    Channel: 0,
    Level: 4,
    Opcode: 0,
    Task: 0,
    Keyword: 1,
};

pub(super) struct Provider(REGHANDLE);
impl Provider {
    pub(super) fn enable(session: CONTROLTRACE_HANDLE) -> io::Result<Self> {
        let provider = Self::register()?;
        // SAFETY: only the collector's owned session receives this static private provider.
        unsafe {
            EnableTraceEx2(
                session,
                &PROVIDER,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                4,
                1,
                0,
                1000,
                None,
            )
        }
        .ok()
        .map_err(win)?;
        Ok(provider)
    }

    /// Registration/emission is not session configuration and never proves receipt.
    pub(super) fn register() -> io::Result<Self> {
        let mut handle = REGHANDLE::default();
        // SAFETY: static GUID, no callback/context, unique output registration handle.
        native(unsafe { EventRegister(&PROVIDER, None, None, &raw mut handle) })?;
        Ok(Self(handle))
    }

    pub(super) fn emit(&self, session_id: u64, elapsed: Duration) -> io::Result<()> {
        let mut payload = [0; 16];
        payload[..8].copy_from_slice(&session_id.to_le_bytes());
        payload[8..].copy_from_slice(&millis(elapsed).to_le_bytes());
        let descriptor = EVENT_DATA_DESCRIPTOR {
            Ptr: payload.as_ptr() as u64,
            Size: 16,
            ..Default::default()
        };
        // SAFETY: registration is live and the descriptor/payload remain valid for synchronous copy.
        native(unsafe { EventWrite(self.0, &EVENT, Some(&[descriptor])) })
    }
}
impl Drop for Provider {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns this provider registration; no callback is registered.
        unsafe {
            EventUnregister(self.0);
        }
    }
}
fn native(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(code).unwrap_or(1),
        ))
    }
}
fn millis(elapsed: Duration) -> u64 {
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

pub(super) struct Progress {
    session_id: u64,
    last_sent_ms: Option<u64>,
}
impl Progress {
    pub(super) fn new(session_id: u64) -> Self {
        Self {
            session_id,
            last_sent_ms: None,
        }
    }
    pub(super) fn clear_receipt(&mut self) {
        self.last_sent_ms = None;
    }
    /// # Safety
    /// The event and its `UserData` must remain live initialized ETW buffers for this call.
    pub(super) unsafe fn receive(&mut self, record: &EVENT_RECORD, elapsed: Duration) {
        if record.EventHeader.ProviderId != PROVIDER
            || record.EventHeader.EventDescriptor.Id != EVENT.Id
            || record.EventHeader.ProcessId != std::process::id()
            || record.UserDataLength != 16
            || record.UserData.is_null()
        {
            return;
        }
        // SAFETY: caller guarantees the native payload, whose exact length was checked above.
        let payload = unsafe { std::slice::from_raw_parts(record.UserData.cast::<u8>(), 16) };
        let session_id = u64::from_le_bytes(payload[..8].try_into().unwrap_or_default());
        let sent_ms = u64::from_le_bytes(payload[8..].try_into().unwrap_or_default());
        let now = millis(elapsed);
        if session_id == self.session_id
            && sent_ms <= now
            && now - sent_ms < millis(LIMIT)
            && self.last_sent_ms.is_none_or(|last| sent_ms > last)
        {
            self.last_sent_ms = Some(sent_ms);
        }
    }
    pub(super) fn received(&self) -> bool {
        self.last_sent_ms.is_some()
    }
    pub(super) fn age_ms(&self, elapsed: Duration) -> Option<u64> {
        self.last_sent_ms
            .map(|sent| millis(elapsed).saturating_sub(sent))
    }
    pub(super) fn stalled(&self, elapsed: Duration) -> bool {
        millis(elapsed).saturating_sub(self.last_sent_ms.unwrap_or(0)) >= millis(LIMIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_fresh_native_consumer_receipt_proves_progress_even_without_network_packets() {
        let mut progress = Progress::new(123);
        assert!(!progress.received());
        assert!(progress.stalled(Duration::from_secs(10)));
        let mut record = EVENT_RECORD::default();
        let mut payload = [0_u8; 16];
        payload[..8].copy_from_slice(&123_u64.to_le_bytes());
        payload[8..].copy_from_slice(&1000_u64.to_le_bytes());
        record.EventHeader.ProviderId = PROVIDER;
        record.EventHeader.ProcessId = std::process::id();
        record.EventHeader.EventDescriptor = EVENT;
        record.UserData = payload.as_mut_ptr().cast();
        record.UserDataLength = 16;
        // SAFETY: record and its exact 16-byte payload are live initialized local fixtures.
        unsafe {
            progress.receive(&record, Duration::from_secs(2));
        }
        assert!(progress.received());
        assert!(!progress.stalled(Duration::from_secs(10)));
        // Replaying a once-valid callback must not refresh the watchdog.
        unsafe {
            progress.receive(&record, Duration::from_secs(10));
        }
        assert!(progress.stalled(Duration::from_secs(11)));
        payload[8..].copy_from_slice(&11_000_u64.to_le_bytes());
        unsafe {
            progress.receive(&record, Duration::from_secs(11));
        }
        assert!(!progress.stalled(Duration::from_secs(20)));
        assert!(progress.stalled(Duration::from_secs(21)));
        payload[..8].copy_from_slice(&999_u64.to_le_bytes());
        payload[8..].copy_from_slice(&21_000_u64.to_le_bytes());
        unsafe {
            progress.receive(&record, Duration::from_secs(21));
        }
        assert!(progress.stalled(Duration::from_secs(21)));
    }
}
