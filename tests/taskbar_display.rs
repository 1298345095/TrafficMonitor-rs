#![allow(
    unsafe_code,
    reason = "native test fixture on an isolated, invisible desktop"
)]

use traffic_monitor_rs::{
    monitor::MemoryReading,
    taskbar::{TASKBAR_MENU_MESSAGE, TASKBAR_OPEN_MESSAGE, TaskbarDisplay},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop, HDESK,
                SetThreadDesktop,
            },
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

struct Host {
    previous: HDESK,
    desktop: HDESK,
    root: HWND,
    buttons: HWND,
}

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: forward the OS-supplied arguments unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

impl Host {
    fn new() -> Self {
        // SAFETY: test threads have no windows before switching to their own desktop.
        // No SwitchDesktop call is made; the user's input desktop remains untouched.
        unsafe {
            let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<u16> = format!(
                "TrafficMonitorRs.Test.{}.{}",
                std::process::id(),
                GetCurrentThreadId()
            )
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
            .unwrap();
            SetThreadDesktop(desktop).unwrap();
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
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
                RegisterClassW(&raw const class);
            }
            let root = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                w!("fixture"),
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
            .unwrap();
            let rebar = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("ReBarWindow32"),
                w!("fixture"),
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
            .unwrap();
            let buttons = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("MSTaskSwWClass"),
                w!("fixture"),
                WS_CHILD | WS_VISIBLE,
                2,
                0,
                798,
                60,
                Some(rebar),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            Self {
                previous,
                desktop,
                root,
                buttons,
            }
        }
    }

    fn buttons_rect(&self) -> RECT {
        let mut rect = RECT::default();
        // SAFETY: the fixture owns this live child window and the output rectangle.
        unsafe {
            GetWindowRect(self.buttons, &raw mut rect).unwrap();
        }
        rect
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // SAFETY: every fixture window is a descendant of root and is destroyed before switching back.
        unsafe {
            DestroyWindow(self.root).unwrap();
            SetThreadDesktop(self.previous).unwrap();
        }
    }
}

fn on_host(test: impl FnOnce(&Host)) {
    // Desktop association and registered classes are process-wide Win32 resources. Each behavior
    // runs in its own process so the Rust test runner's other threads cannot retain the fixture.
    if std::env::var_os("TM_TASKBAR_FIXTURE_CHILD").is_none() {
        let current = std::thread::current();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                current.name().unwrap(),
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_TASKBAR_FIXTURE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let host = Host::new();
    let desktop = host.desktop;
    test(&host);
    drop(host);
    // SAFETY: our windows are gone; if the test runner still holds a desktop association, process
    // termination immediately after this single test releases that last reference as well.
    let _ = unsafe { CloseDesktop(desktop) };
}

#[test]
fn live_memory_is_a_child_inside_the_taskbar_reserved_region() {
    on_host(|host| {
        let before = host.buttons_rect();
        let display = TaskbarDisplay::attach(
            host.root,
            MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            },
        )
        .unwrap();
        let status = display.status().unwrap();
        assert_eq!(status.text, "内存 40%");
        assert_eq!(status.view.top, before.top);
        assert_eq!(status.view.bottom, before.bottom);
        assert_eq!(status.view.right, before.right);
        assert!(status.view.left > before.left);
        assert_eq!(host.buttons_rect().right, status.view.left);
        assert!(status.is_child);
    });
}

#[test]
fn updated_memory_and_unavailability_replace_content_without_another_reservation() {
    on_host(|host| {
        let display = TaskbarDisplay::attach(
            host.root,
            MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            },
        )
        .unwrap();
        let reserved = host.buttons_rect();
        let original_view = display.status().unwrap().view;
        display
            .update(MemoryReading::Available {
                used_bytes: 63,
                total_bytes: 100,
            })
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 63%");
        display
            .update(MemoryReading::Unavailable { error_code: 5 })
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 不可用");
        assert_eq!(host.buttons_rect(), reserved);
        assert_eq!(display.status().unwrap().view, original_view);
    });
}

#[test]
fn taskbar_mouse_actions_reach_the_existing_desktop_controller() {
    on_host(|host| {
        let display = TaskbarDisplay::attach(host.root, MemoryReading::sample()).unwrap();
        let view = display.status().unwrap().window;
        // SAFETY: both windows belong to this fixture thread. The test exercises native message dispatch.
        unsafe {
            SendMessageW(view, WM_LBUTTONDBLCLK, Some(WPARAM(0)), Some(LPARAM(0)));
            let mut message = MSG::default();
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_OPEN_MESSAGE,
                    TASKBAR_OPEN_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            SendMessageW(
                view,
                WM_CONTEXTMENU,
                Some(WPARAM(0)),
                Some(LPARAM(0x0010_0020)),
            );
            assert!(
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_MENU_MESSAGE,
                    TASKBAR_MENU_MESSAGE,
                    PM_REMOVE
                )
                .as_bool()
            );
            assert_eq!(message.lParam.0, 0x0010_0020);
        }
    });
}

#[test]
fn another_visible_taskbar_occupant_prevents_a_competing_reservation() {
    on_host(|host| {
        let before = host.buttons_rect();
        // SAFETY: the sibling is created under our fixture parent, never under real Explorer.
        unsafe {
            let parent = GetParent(host.buttons).unwrap();
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("another monitor"),
                WS_CHILD | WS_VISIBLE,
                600,
                0,
                200,
                60,
                Some(parent),
                None,
                None,
                None,
            )
            .unwrap();
        }
        let result = TaskbarDisplay::attach(host.root, MemoryReading::sample());
        assert!(
            result
                .as_ref()
                .err()
                .is_some_and(|error| error.contains("occupied"))
        );
        assert_eq!(host.buttons_rect(), before);
    });
}

#[test]
fn normal_detach_removes_its_child_and_restores_the_original_task_button_area() {
    on_host(|host| {
        let before = host.buttons_rect();
        let display = TaskbarDisplay::attach(host.root, MemoryReading::sample()).unwrap();
        let view = display.status().unwrap().window;
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), before);
        // SAFETY: IsWindow only queries existence of the handle formerly owned by the display.
        assert!(!unsafe { IsWindow(Some(view)).as_bool() });
    });
}
