//! Process lifetime resolution and bounded PID reuse protection.
use crate::process_monitor::ProcessIdentity;
use std::collections::BTreeMap;
use windows::{
    Win32::{
        Foundation::FILETIME,
        System::Threading::{
            GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    },
    core::PWSTR,
};
use windows_core::Owned;

const MAX_IDENTITIES: usize = 4096;

#[derive(Default)]
pub(super) struct IdentityCache {
    entries: BTreeMap<u32, ProcessIdentity>,
}
impl IdentityCache {
    pub(super) fn resolve(
        &mut self,
        pid: u32,
        timestamp: i64,
        mut query: impl FnMut(u32, i64) -> ProcessIdentity,
    ) -> ProcessIdentity {
        if self.entries.len() >= MAX_IDENTITIES {
            self.entries.clear();
        }
        let identity = self
            .entries
            .entry(pid)
            .or_insert_with(|| query(pid, timestamp))
            .clone();
        // A failed lookup never becomes a persistent answer for this PID.
        if identity.started_at_100ns.is_none() {
            self.entries.remove(&pid);
        }
        identity
    }

    pub(super) fn invalidate(&mut self, pid: u32) {
        self.entries.remove(&pid);
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub(super) fn resolve(pid: u32, event_time: i64) -> ProcessIdentity {
    let mut result = ProcessIdentity {
        pid,
        started_at_100ns: None,
        name: format!("PID {pid} (身份不可用)"),
    };
    // SAFETY: read-only process query, uniquely-owned returned handle.
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return result;
    };
    // SAFETY: successful OpenProcess transferred this unique process handle.
    let handle = unsafe { Owned::new(handle) };
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: four writable FILETIME outputs and a live process query handle.
    if unsafe {
        GetProcessTimes(
            *handle,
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
            *handle,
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
