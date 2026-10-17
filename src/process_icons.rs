//! Bounded asynchronous shell icon cache; no collection, IPC, or UI calls on its worker.
#![allow(
    unsafe_code,
    reason = "audited owned HICON/process-handle/COM boundary"
)]
use crate::process_monitor::ProcessIdentity;
use std::{
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE},
        Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES,
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            Threading::{
                GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::{
            Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW},
            WindowsAndMessaging::{DestroyIcon, HICON},
        },
    },
    core::{PCWSTR, PWSTR},
};

// This integer is an exclusively owned GDI resource, transferred once through the
// channel. It is never shared with the worker after sending, or cloned.
struct OwnedIcon(usize);
impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: SHGFI_ICON returns a caller-owned icon; this is its sole owner.
        let _ = unsafe { DestroyIcon(HICON(self.0 as *mut _)) };
    }
}
struct ProcessHandle(HANDLE);
impl Drop for ProcessHandle {
    fn drop(&mut self) {
        // SAFETY: OpenProcess returned this owned, non-pseudohandle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
type Reply = (ProcessIdentity, Option<OwnedIcon>);

pub struct ProcessIconCache {
    request: SyncSender<ProcessIdentity>,
    replies: Receiver<Reply>,
    pending: BTreeSet<ProcessIdentity>,
    icons: BTreeMap<ProcessIdentity, Option<OwnedIcon>>,
}
impl ProcessIconCache {
    /// # Errors
    /// Reports a worker-thread allocation failure; callers may display a shared default icon.
    pub fn start() -> std::io::Result<Self> {
        let (request, requests) = mpsc::sync_channel::<ProcessIdentity>(16);
        let (reply, replies) = mpsc::sync_channel(16);
        thread::Builder::new()
            .name("process-icons".into())
            .spawn(move || {
                // SAFETY: COM is initialized/uninitialized exclusively on this worker thread.
                let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
                if initialized {
                    while let Ok(identity) = requests.recv() {
                        let icon = load(&identity);
                        if reply.send((identity, icon)).is_err() {
                            break;
                        }
                    }
                    // SAFETY: balances this thread's successful CoInitializeEx.
                    unsafe { CoUninitialize() };
                }
            })?;
        Ok(Self {
            request,
            replies,
            pending: BTreeSet::new(),
            icons: BTreeMap::new(),
        })
    }
    /// Enqueues without blocking input. Failed identity checks are cached as the generic icon.
    pub fn request(&mut self, identity: &ProcessIdentity) {
        if self.pending.contains(identity) || self.icons.contains_key(identity) {
            return;
        }
        if self.request.try_send(identity.clone()).is_ok() {
            self.pending.insert(identity.clone());
        }
    }
    pub fn poll(&mut self) {
        while let Ok((identity, icon)) = self.replies.try_recv() {
            self.pending.remove(&identity);
            if self.icons.len() >= 64 {
                if let Some(key) = self.icons.keys().next().cloned() {
                    self.icons.remove(&key);
                }
            }
            self.icons.insert(identity, icon);
        }
    }
    #[must_use]
    pub fn resolved(&self, identity: &ProcessIdentity) -> bool {
        self.icons.contains_key(identity)
    }
    /// Borrowed handle stays valid until the next mutable cache call or cache destruction.
    #[must_use]
    pub fn icon(&self, identity: &ProcessIdentity) -> Option<HICON> {
        self.icons
            .get(identity)?
            .as_ref()
            .map(|icon| HICON(icon.0 as *mut _))
    }
}

fn load(identity: &ProcessIdentity) -> Option<OwnedIcon> {
    let expected_birth = identity.started_at_100ns?;
    // SAFETY: query-only access; handles and output buffers are owned in this call.
    unsafe {
        let process = ProcessHandle(
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, identity.pid).ok()?,
        );
        let mut birth = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetProcessTimes(
            process.0,
            &raw mut birth,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
        .ok()?;
        let actual = u64::from(birth.dwLowDateTime) | u64::from(birth.dwHighDateTime) << 32;
        if actual != expected_birth {
            return None;
        }
        let mut path = vec![0_u16; 32768];
        let mut size = u32::try_from(path.len()).ok()?;
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &raw mut size,
        )
        .ok()?;
        path.truncate(usize::try_from(size).ok()?);
        path.push(0);
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            PCWSTR(path.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&raw mut info),
            u32::try_from(size_of::<SHFILEINFOW>()).ok()?,
            SHGFI_ICON | SHGFI_SMALLICON,
        ) == 0
            || info.hIcon.is_invalid()
        {
            return None;
        }
        Some(OwnedIcon(info.hIcon.0 as usize))
    }
}
