//! Bounded acceptance-binary compatibility check; never switches the input desktop.
#![allow(unsafe_code, reason = "owned windows on a new non-input desktop")]

use traffic_monitor_rs::{display_settings::DisplaySettings, taskbar::TaskbarDisplay};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE,
            WNDCLASSW, WS_CHILD, WS_POPUP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};

unsafe extern "system" fn fixture_proc(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: forward the native callback arguments unchanged.
    unsafe { DefWindowProcW(window, message, wp, lp) }
}

pub fn run() -> Result<(), String> {
    // A fresh thread has no windows/hooks before SetThreadDesktop. The entire probe process exits
    // after this thread completes, releasing its desktop association and handle even on failure.
    std::thread::spawn(|| {
        // SAFETY: the unique desktop is never made the input desktop. Every created HWND is ours;
        // TaskbarDisplay discovers only the fixture hierarchy on this thread's private desktop.
        unsafe {
            let name: Vec<u16> =
                format!("TrafficMonitorRs.AcceptancePrivate.{}", std::process::id())
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
            let desktop = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .map_err(|error| error.to_string())?;
            SetThreadDesktop(desktop).map_err(|error| error.to_string())?;
            let instance = HINSTANCE(GetModuleHandleW(None).map_err(|error| error.to_string())?.0);
            for name in [
                w!("Shell_TrayWnd"),
                w!("ReBarWindow32"),
                w!("MSTaskSwWClass"),
            ] {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(fixture_proc),
                    hInstance: instance,
                    lpszClassName: name,
                    ..Default::default()
                };
                if RegisterClassW(&raw const class) == 0 {
                    return Err("private class registration failed".to_owned());
                }
            }
            let root = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                w!("owned private root"),
                WS_POPUP | WS_VISIBLE,
                100,
                200,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .map_err(|error| error.to_string())?;
            let result = (|| {
                let parent = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("ReBarWindow32"),
                    w!("owned private host"),
                    WS_CHILD | WS_VISIBLE,
                    40,
                    0,
                    800,
                    60,
                    Some(root),
                    None,
                    Some(instance),
                    None,
                )
                .map_err(|error| error.to_string())?;
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("MSTaskSwWClass"),
                    w!("owned private buttons"),
                    WS_CHILD | WS_VISIBLE,
                    2,
                    0,
                    798,
                    60,
                    Some(parent),
                    None,
                    Some(instance),
                    None,
                )
                .map_err(|error| error.to_string())?;
                let display =
                    TaskbarDisplay::attach(root, DisplaySettings::default().content(None))?;
                let status = display.status()?;
                if status.parent != parent {
                    return Err("attached outside private host".to_owned());
                }
                display.detach()?;
                Ok(())
            })();
            DestroyWindow(root).map_err(|error| error.to_string())?;
            result
        }
    })
    .join()
    .map_err(|_| "private taskbar probe panicked".to_owned())??;
    println!("PASS: acceptance executable layered taskbar child on owned non-input desktop");
    Ok(())
}
