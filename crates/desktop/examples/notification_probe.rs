//! Explicit opt-in, one-message local tray probe. Never opens the real user store.
#![allow(unsafe_code, reason = "audited temporary tray probe")]
use std::time::{Duration, Instant};
use traffic_monitor_rs::notifications::{Notification, submit_to_tray};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NOTIFYICON_VERSION_4,
                NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, IDI_APPLICATION,
                LoadIconW, MSG, PM_REMOVE, PeekMessageW, RegisterClassW, TranslateMessage,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WNDCLASSW,
            },
        },
    },
    core::w,
};
const CALLBACK: u32 = WM_APP + 45;
unsafe extern "system" fn proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == CALLBACK {
        println!("tray_callback={}", lp.0 & 0xffff);
        return LRESULT(0);
    }
    // SAFETY: unchanged native parameters are forwarded to the system window procedure.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if !std::env::args().any(|arg| arg == "--visible-local-test") {
        return Err("requires --visible-local-test".into());
    }
    // SAFETY: this probe owns a temporary window and icon on one thread; it destroys
    // both before exit and does not alter the taskbar, settings, or notification policy.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            lpszClassName: w!("TrafficMonitorRs.NotificationProbe"),
            ..Default::default()
        };
        if RegisterClassW(&raw const class) == 0 {
            return Err(windows::core::Error::from_thread().into());
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("TrafficMonitor-rs 测试提醒"),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?;
        let mut data = NOTIFYICONDATAW {
            cbSize: u32::try_from(std::mem::size_of::<NOTIFYICONDATAW>())?,
            hWnd: hwnd,
            uID: 45,
            uFlags: NIF_ICON | NIF_MESSAGE,
            uCallbackMessage: CALLBACK,
            hIcon: LoadIconW(None, IDI_APPLICATION)?,
            ..Default::default()
        };
        if !Shell_NotifyIconW(NIM_ADD, &raw const data).as_bool() {
            DestroyWindow(hwnd)?;
            return Err("add test icon failed".into());
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &raw const data);
        let result = submit_to_tray(
            hwnd,
            45,
            &Notification {
                title: "TrafficMonitor-rs 测试提醒".into(),
                message:
                    "这是一次受控本地测试通知。测试不修改日常提醒设置，临时托盘图标会自动移除。"
                        .into(),
            },
        );
        println!("submission={result:?}");
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(12) {
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        println!(
            "icon_removed={}",
            Shell_NotifyIconW(NIM_DELETE, &raw const data).as_bool()
        );
        DestroyWindow(hwnd)?;
        result?;
    }
    Ok(())
}
