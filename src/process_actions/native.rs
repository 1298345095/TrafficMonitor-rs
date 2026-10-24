//! Owned ordinary-permission process handle pins the instance from verification through effect.
#![allow(
    unsafe_code,
    reason = "owned Win32 handle and initialized creation-time outputs"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use super::{Action, ActionOutcome, ActionRequest, ActionTarget};
use std::{fs::File, mem::size_of, os::windows::ffi::OsStrExt};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
        Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
        },
    },
    UI::{
        Shell::{
            Common::ITEMIDLIST, SEE_MASK_FLAG_NO_UI, SEE_MASK_INVOKEIDLIST, SEE_MASK_NOASYNC,
            SHELLEXECUTEINFOW, SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteExW,
        },
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};
use windows::core::{PCWSTR, w};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: this wrapper uniquely owns the valid process handle returned by OpenProcess.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn failure(operation: &str, error: &windows::core::Error) -> ActionOutcome {
    ActionOutcome::Failed {
        operation: operation.into(),
        windows_error: Some(error.code().0 & 0xffff),
        message: error.to_string(),
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this guard is created only after successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() };
    }
}
struct Pidl(*mut ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        // SAFETY: SHParseDisplayName allocated this uniquely owned PIDL with the COM allocator.
        unsafe { CoTaskMemFree(Some(self.0.cast())) };
    }
}
pub(super) fn file_action(request: &ActionRequest) -> ActionOutcome {
    let Some(path) = request.target.path.as_ref() else {
        if let Some(error) = &request.target.path_error {
            return ActionOutcome::Failed {
                operation: format!("程序文件路径：{}", error.operation),
                windows_error: error.windows_error,
                message: error.message.clone(),
            };
        }
        return ActionOutcome::PathUnavailable(
            crate::localization::text("快照未提供可确认的路径；请等待新快照或重新选择成员。")
                .into(),
        );
    };
    let mut wide: Vec<_> = path.as_os_str().encode_wide().collect();
    if !path.is_absolute() || wide.contains(&0) {
        return ActionOutcome::PathUnavailable(
            crate::localization::text("不是有效的绝对文件路径。").into(),
        );
    }
    let check = File::open(path).and_then(|file| {
        if file.metadata()?.is_file() {
            Ok(())
        } else {
            Err(std::io::Error::other(crate::localization::text(
                "所选路径不是程序文件。",
            )))
        }
    });
    if let Err(error) = check {
        return ActionOutcome::Failed {
            operation: "打开程序文件".into(),
            windows_error: error.raw_os_error(),
            message: error.to_string(),
        };
    }
    wide.push(0);
    // SAFETY: background thread initializes its own STA; guard balances success including S_FALSE.
    if let Err(error) = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok() {
        return failure("CoInitializeEx", &error);
    }
    let _apartment = Apartment;
    let result = match request.action {
        Action::LocateFile => {
            let mut pidl = std::ptr::null_mut();
            // SAFETY: owned NUL-terminated absolute path and writable PIDL pointer live through call.
            match unsafe { SHParseDisplayName(PCWSTR(wide.as_ptr()), None, &raw mut pidl, 0, None) }
            {
                Ok(()) => {
                    let pidl = Pidl(pidl);
                    // SAFETY: valid owned absolute item PIDL; cidl=0 selects this exact item in its parent.
                    unsafe { SHOpenFolderAndSelectItems(pidl.0, None, 0) }
                        .map_err(|error| ("SHOpenFolderAndSelectItems", error))
                }
                Err(error) => Err(("SHParseDisplayName", error)),
            }
        }
        Action::Properties => {
            let mut info = SHELLEXECUTEINFOW {
                cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).expect("native struct size"),
                fMask: SEE_MASK_INVOKEIDLIST | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
                lpVerb: w!("properties"),
                lpFile: PCWSTR(wide.as_ptr()),
                nShow: SW_SHOWNORMAL.0,
                ..Default::default()
            };
            // SAFETY: info and path remain alive through synchronous Shell handoff on this STA thread.
            unsafe { ShellExecuteExW(&raw mut info) }
                .map_err(|error| ("ShellExecuteExW(properties)", error))
        }
        Action::Terminate { .. } => unreachable!("file actions only"),
    };
    match result {
        Ok(()) => ActionOutcome::Dispatched,
        Err((operation, error)) => failure(operation, &error),
    }
}
pub(super) fn terminate(target: &ActionTarget) -> ActionOutcome {
    let Some(expected) = target.identity.started_at_100ns else {
        return ActionOutcome::IdentityUnavailable;
    };
    // SAFETY: minimal query/terminate/synchronize access, without inherited handles or elevation.
    let handle = match unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
            false,
            target.identity.pid,
        )
    } {
        Ok(handle) => Handle(handle),
        Err(error) if error.code().0 & 0xffff == 87 => return ActionOutcome::AlreadyExited,
        Err(error) => return failure("OpenProcess", &error),
    };
    let mut created = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: owned query handle and initialized writable FILETIMEs live through the call.
    if let Err(error) = unsafe {
        GetProcessTimes(
            handle.0,
            &raw mut created,
            &raw mut exit,
            &raw mut kernel,
            &raw mut user,
        )
    } {
        return failure("GetProcessTimes", &error);
    }
    let actual = u64::from(created.dwLowDateTime) | u64::from(created.dwHighDateTime) << 32;
    if actual != expected {
        return ActionOutcome::IdentityChanged;
    }
    // SAFETY: same owned synchronize handle; zero timeout never waits on the UI.
    match unsafe { WaitForSingleObject(handle.0, 0) } {
        WAIT_OBJECT_0 => return ActionOutcome::AlreadyExited,
        WAIT_TIMEOUT => {}
        _ => return failure("WaitForSingleObject", &windows::core::Error::from_thread()),
    }
    // SAFETY: same owned handle whose birth was checked, with PROCESS_TERMINATE access.
    if let Err(error) = unsafe { TerminateProcess(handle.0, 1) } {
        // SAFETY: check this pinned object's concurrent exit, including post-exit access-denied.
        if unsafe { WaitForSingleObject(handle.0, 0) } == WAIT_OBJECT_0 {
            return ActionOutcome::AlreadyExited;
        }
        return failure("TerminateProcess", &error);
    }
    // SAFETY: bounded background wait on the same pinned instance, never an arbitrary PID reopen.
    match unsafe { WaitForSingleObject(handle.0, 3000) } {
        WAIT_OBJECT_0 => ActionOutcome::Terminated,
        WAIT_FAILED => failure("WaitForSingleObject", &windows::core::Error::from_thread()),
        _ => ActionOutcome::TerminationRequested,
    }
}
