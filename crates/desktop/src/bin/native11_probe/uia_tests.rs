//! Regression exercises only an owned HWND on a private, non-input desktop.
use super::*;
use std::{sync::mpsc, time::Duration};
use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0},
    System::{
        StationsAndDesktops::*,
        Threading::{GetCurrentThreadId, OpenThread, THREAD_SYNCHRONIZE, WaitForSingleObject},
    },
    UI::WindowsAndMessaging::*,
};
use windows_core::Owned;

#[test]
fn uia_worker_reports_private_window_in_physical_screen_pixels() {
    // A child confines UIA's process-lifetime helper windows and desktop assignment.
    if std::env::var_os("TM_NATIVE11_DPI_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native::uia_tests::uia_worker_reports_private_window_in_physical_screen_pixels",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_NATIVE11_DPI_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        return;
    }
    let desktop = std::thread::spawn(private_fixture).join().unwrap();
    // SAFETY: all fixture threads have ended; this is the handle created by the fixture.
    unsafe { CloseDesktop(HDESK(desktop as *mut _)).unwrap() };
}

#[allow(
    clippy::too_many_lines,
    reason = "keep private desktop, owned HWND, worker completion and teardown in lifetime order"
)]
fn private_fixture() -> usize {
    // SAFETY: fresh GUI thread owns this private desktop and its sole fixture window.
    // The input desktop is never switched, and no external windows are enumerated.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Native11.Dpi.{}", std::process::id())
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
        let _dpi = DpiContext::enter();
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("owned coordinate fixture"),
            WS_POPUP | WS_VISIBLE,
            300,
            240,
            600,
            180,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let expected = read_window(hwnd, Class::Root).unwrap();
        let identity = Identity {
            hwnd: hwnd.0 as u64,
            pid: std::process::id(),
            created_filetime: 0,
        };
        let desktop_value = desktop.0 as usize;
        let (send, receive) = mpsc::channel();
        let coordinator = std::thread::spawn(move || {
            let limits = Limits {
                budget: Duration::from_secs(5),
                ..Limits::default()
            };
            let (finished, completion) = mpsc::channel();
            let result = model::collect(limits, move |sender, cancel| {
                // Fresh worker uses the owned desktop before creating any COM helper window.
                SetThreadDesktop(HDESK(desktop_value as *mut _)).unwrap();
                SetThreadDpiAwarenessContext(
                    windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE,
                );
                uia::capture(identity, limits, &sender, &cancel);
                assert!(
                    AreDpiAwarenessContextsEqual(
                        GetThreadDpiAwarenessContext(),
                        windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_UNAWARE,
                    )
                    .as_bool(),
                    "observer must restore its worker's prior context"
                );
                // Transfer a wait handle so teardown waits for this exact worker to exit.
                let thread = OpenThread(THREAD_SYNCHRONIZE, false, GetCurrentThreadId()).unwrap();
                finished.send(thread.0 as usize).unwrap();
            });
            let thread = Owned::new(HANDLE(
                completion.recv_timeout(Duration::from_secs(5)).unwrap() as *mut _,
            ));
            let wait = WaitForSingleObject(*thread, 5000);
            drop(thread);
            assert_eq!(
                wait, WAIT_OBJECT_0,
                "owned UIA worker must exit before desktop teardown"
            );
            send.send(result).unwrap();
        });
        let started = Instant::now();
        let report = loop {
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
            if let Ok(report) = receive.try_recv() {
                break report.unwrap();
            }
            assert!(
                started.elapsed() < Duration::from_secs(8),
                "private fixture deadline"
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        coordinator.join().unwrap();
        DestroyWindow(hwnd).unwrap();
        assert_eq!(report.state, State::Observed, "{report:?}");
        assert!(report.coordinate_space_verified);
        let root = report.nodes.first().expect("owned UIA root");
        eprintln!(
            "private_desktop=true; dpi={}; win32={:?}; uia={:?}; fixture_thread={}",
            expected.dpi,
            expected.bounds,
            root.bounds,
            GetCurrentThreadId()
        );
        assert_eq!(root.hwnd, identity.hwnd);
        assert_eq!(
            root.bounds, expected.bounds,
            "UIA and Win32 must share physical screen pixels"
        );
        desktop.0 as usize
    }
}
