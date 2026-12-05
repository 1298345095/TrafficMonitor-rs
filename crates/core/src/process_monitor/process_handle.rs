//! Read-only identity queries on the same process handle used by the caller.
#![allow(
    unsafe_code,
    reason = "owned query handles and bounded Win32 output buffers"
)]

use super::{CaptureError, ProcessIdentity};
use crate::windows_error::win;
use smol_str::{SmolStr, format_smolstr};
use windows::Win32::{
    Foundation::{FILETIME, HANDLE},
    System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
    },
};
use windows_core::Owned;
use windows_strings::PWSTR;

/// Reads the creation `FILETIME` in 100 ns ticks from an already-open process handle.
///
/// # Errors
/// Returns the Windows error if the process creation time cannot be queried.
pub fn process_creation_time(handle: &Owned<HANDLE>) -> windows_result::Result<u64> {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: the handle stays open and all four distinct outputs are writable through the call.
    unsafe {
        GetProcessTimes(
            **handle,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
        )
    }?;
    Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

pub(super) fn creation_time_for_pid(pid: u32) -> std::io::Result<u64> {
    // SAFETY: OpenProcess returns a unique query-only handle, closed by Owned.
    let handle = unsafe {
        Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(win)?)
    };
    process_creation_time(&handle).map_err(win)
}

pub(super) fn process_name(handle: &Owned<HANDLE>) -> windows_result::Result<SmolStr> {
    let mut path = [0_u16; 1024];
    let mut length = u32::try_from(path.len()).expect("bounded path buffer");
    // SAFETY: the input length matches the writable buffer and the query handle remains open.
    unsafe {
        QueryFullProcessImageNameW(
            **handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut length,
        )
    }?;
    Ok(String::from_utf16_lossy(&path[..length as usize])
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .chars()
        .take(256)
        .collect())
}

pub(super) struct PinnedProcess {
    pub(super) handle: Owned<HANDLE>,
    pub(super) identity: ProcessIdentity,
}
impl PinnedProcess {
    pub(super) fn open(
        pid: u32,
        open_operation: &str,
        birth_operation: &str,
    ) -> Result<Self, CaptureError> {
        // SAFETY: the query/synchronize handle is uniquely owned through later liveness checks.
        let handle = unsafe {
            Owned::new(
                OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                    false,
                    pid,
                )
                .map_err(|error| CaptureError::from_io(open_operation, &win(error)))?,
            )
        };
        let birth = process_creation_time(&handle)
            .map_err(|error| CaptureError::from_io(birth_operation, &win(error)))?;
        let name = process_name(&handle).unwrap_or_else(|_| format_smolstr!("PID {pid}"));
        Ok(Self {
            handle,
            identity: ProcessIdentity {
                pid,
                started_at_100ns: (birth != 0).then_some(birth),
                name,
            },
        })
    }
}
