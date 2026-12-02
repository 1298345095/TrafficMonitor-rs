//! Desktop service commands and explicit elevation consent.
#![allow(unsafe_code, reason = "owned elevated maintenance process handle")]
use std::io;
pub use traffic_monitor_core::service::*;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::{
            Shell::{
                SEE_MASK_FLAG_NO_UI, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
            },
            WindowsAndMessaging::SW_HIDE,
        },
    },
    core::{PCWSTR, w},
};
struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: ShellExecuteExW returned this uniquely owned process handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
/// Runs the distribution's maintenance helper after explicit administrator consent.
/// # Errors
/// Returns consent cancellation, process launch failure or the helper's nonzero exit.
pub fn request_elevation(action: ServiceAction) -> io::Result<()> {
    let argument = match action {
        ServiceAction::Install => w!("--install"),
        ServiceAction::Update => w!("--update"),
        ServiceAction::Uninstall => w!("--uninstall"),
        _ => return manage(action),
    };
    let executable = std::env::current_exe()?.with_file_name("traffic-monitor-service.exe");
    let name: Vec<u16> = executable
        .to_string_lossy()
        .encode_utf16()
        .chain(Some(0))
        .collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: u32::try_from(size_of::<SHELLEXECUTEINFOW>()).unwrap_or(0),
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(name.as_ptr()),
        lpParameters: argument,
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: all strings live through the shell call; returned process handle is owned below.
    unsafe { ShellExecuteExW(&raw mut info) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    let process = Process(info.hProcess);
    // SAFETY: waiting on our explicit helper off the UI thread; retain handle until exit-code query.
    unsafe {
        WaitForSingleObject(process.0, INFINITE);
    }
    let mut code = 0;
    // SAFETY: owned process handle and writable DWORD.
    unsafe { GetExitCodeProcess(process.0, &raw mut code) }
        .map_err(|error| io::Error::from_raw_os_error(error.code().0 & 0xffff))?;
    if code != 0 {
        return Err(io::Error::from_raw_os_error(
            i32::try_from(code).unwrap_or(1),
        ));
    }
    Ok(())
}
