#![allow(unsafe_code, reason = "private-desktop native control regression")]

use std::{cell::Cell, thread};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{GetUpdateRect, UpdateWindow},
        System::StationsAndDesktops::{
            CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop, SetThreadDesktop,
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

unsafe extern "system" fn count_text(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: the stack-owned counter outlives this same-thread control and its subclass.
    unsafe {
        if message == WM_SETTEXT {
            let counter = &*(data as *const Cell<usize>);
            counter.set(counter.get() + 1);
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private desktop keeps native controls, counters and cleanup in the same scope"
)]
fn system_dialog_setup_stabilizes_all_native_text_controls() {
    thread::spawn(|| {
        // SAFETY: this fresh thread owns every HWND on a new invisible desktop. It never switches
        // the user's input desktop. Counters remain live until all their controls are destroyed.
        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<_> = format!("TrafficMonitor.AllDialogText.{}", std::process::id())
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let private = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            SetThreadDesktop(private).unwrap();
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!(""),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                480,
                240,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let counters = [Cell::new(0_usize), Cell::new(0_usize), Cell::new(0_usize)];
            let controls = [
                (w!("STATIC"), WINDOW_STYLE::default()),
                (
                    w!("EDIT"),
                    WINDOW_STYLE((ES_MULTILINE | ES_READONLY) as u32),
                ),
                (w!("EDIT"), WINDOW_STYLE(ES_AUTOHSCROLL as u32)),
            ]
            .map(|(class, style)| {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    class,
                    w!("历史记录正常"),
                    WS_CHILD | WS_VISIBLE | style,
                    10,
                    10,
                    440,
                    70,
                    Some(parent),
                    None,
                    None,
                    None,
                )
                .unwrap()
            });
            for (control, counter) in controls.iter().zip(&counters) {
                SetWindowSubclass(
                    *control,
                    Some(count_text),
                    77,
                    std::ptr::from_ref(counter) as usize,
                )
                .ok()
                .unwrap();
            }
            // This is the common setup actually called by every native dialog, including network,
            // history, service, import and help. Individual callers continue using SetWindowTextW.
            traffic_monitor_rs::native_ui_font::apply(parent).unwrap();
            for _ in 0..3 {
                traffic_monitor_rs::native_ui_font::apply(parent).unwrap();
            }
            for control in controls {
                UpdateWindow(control).ok().unwrap();
            }
            for control in &controls[..2] {
                for _ in 0..100 {
                    SetWindowTextW(*control, w!("历史记录正常")).unwrap();
                }
            }
            let repeated = [counters[0].get(), counters[1].get()];
            let dirty: Vec<_> = controls[..2]
                .iter()
                .map(|control| GetUpdateRect(*control, None, false).as_bool())
                .collect();
            for (index, control) in controls[..2].iter().enumerate() {
                SetWindowTextW(*control, w!("历史记录正常：1")).unwrap();
                assert_eq!(counters[index].get(), repeated[index] + 1);
                let _ = ShowWindow(*control, SW_HIDE);
                SetWindowTextW(*control, w!("历史记录正常：2")).unwrap();
                assert_eq!(
                    GetWindowLongPtrW(*control, GWL_STYLE) & isize::try_from(WS_VISIBLE.0).unwrap(),
                    0,
                    "text updates revealed a hidden page control"
                );
            }
            // Writable edits retain their ordinary editing behavior and notifications.
            SetWindowTextW(controls[2], w!("历史记录正常")).unwrap();
            assert_eq!(counters[2].get(), 1);
            DestroyWindow(parent).unwrap();
            SetThreadDesktop(original).unwrap();
            CloseDesktop(private).unwrap();
            assert_eq!(
                repeated,
                [0, 0],
                "unchanged dialog text reached the native repaint path"
            );
            assert_eq!(
                dirty,
                [false, false],
                "unchanged dialog text invalidated retained pixels"
            );
        }
    })
    .join()
    .unwrap();
}
