#![allow(unsafe_code, reason = "native fixture on a private invisible desktop")]

#[allow(
    dead_code,
    reason = "production entry point and error dialog are not used by this runner"
)]
#[path = "../src/desktop.rs"]
mod desktop;
#[path = "../src/geolocation_settings_window.rs"]
mod geolocation_settings_window;
#[path = "../src/help_window.rs"]
mod help_window;
#[path = "../src/history_import_window.rs"]
mod history_import_window;
#[path = "../src/history_window.rs"]
mod history_window;
#[path = "../src/host_settings_window.rs"]
mod host_settings_window;
#[path = "../src/language_window.rs"]
mod language_window;
#[path = "../src/login_window.rs"]
mod login_window;
#[path = "../src/network_details_window.rs"]
mod network_details_window;
#[path = "../src/notification_window.rs"]
mod notification_window;
#[path = "../src/process_details_window.rs"]
mod process_details_window;
#[path = "../src/process_import_window.rs"]
mod process_import_window;
#[path = "../src/process_ranking_window.rs"]
mod process_ranking_window;
#[path = "../src/service_panel.rs"]
mod service_panel;
#[path = "../src/settings_controls.rs"]
mod settings_controls;
#[path = "../src/shortcut_window.rs"]
mod shortcut_window;
#[path = "../src/skin_window.rs"]
mod skin_window;

use std::{
    fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::user_data::UserData;
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop},
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

static REJECT_NOTIFICATION: AtomicBool = AtomicBool::new(false);
static REENTER_TASKBAR_CREATED: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED_REENTERED: AtomicBool = AtomicBool::new(false);

static DETAILS_PREVIOUS: [std::sync::atomic::AtomicIsize; 3] =
    [const { std::sync::atomic::AtomicIsize::new(0) }; 3];
static DETAILS_MESSAGES: [std::sync::atomic::AtomicUsize; 8] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; 8];

unsafe extern "system" fn details_refresh_probe(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    // SAFETY: the fixture replaces only its own three private process HWND procedures.
    // Original procedures are stored before installing this callback and restored before exit.
    unsafe {
        let role = match GetDlgCtrlID(hwnd) {
            2800 => 0,
            2801 => 2,
            _ => 1,
        };
        let index = match (role, message) {
            (0, windows::Win32::UI::Controls::LVM_SETITEMCOUNT) => Some(0),
            (0, WM_ERASEBKGND) => Some(1),
            (0, WM_PAINT) => Some(2),
            (1, WM_ERASEBKGND) => Some(3),
            (1, WM_PAINT) => Some(4),
            (2, WM_SETTEXT) => Some(5),
            (2, WM_ERASEBKGND) => Some(6),
            (2, WM_PAINT) => Some(7),
            _ => None,
        };
        if let Some(index) = index {
            DETAILS_MESSAGES[index].fetch_add(1, Ordering::SeqCst);
        }
        if role == 1 && message == WM_APP + 49 {
            let status = GetDlgItem(Some(hwnd), 2801).unwrap();
            let text = PCWSTR(lp.0 as *const u16).to_string().unwrap();
            process_details_window::metric_label::update(status, &text).unwrap();
            windows::Win32::Graphics::Gdi::UpdateWindow(status)
                .ok()
                .unwrap();
            return LRESULT(0);
        }
        CallWindowProcW(
            std::mem::transmute::<isize, WNDPROC>(DETAILS_PREVIOUS[role].load(Ordering::SeqCst)),
            hwnd,
            message,
            wp,
            lp,
        )
    }
}

#[test]
fn full_controller_details_refresh_preserves_unchanged_live_and_history_frames() {
    run_exit_scenario(false, false, false, false, false, true);
}

#[allow(
    clippy::too_many_lines,
    reason = "one private full-controller lifetime includes unchanged and changed retained-pixel probes"
)]
unsafe fn probe_full_controller_details(controller: HWND) {
    use windows::Win32::{Graphics::Gdi::UpdateWindow, UI::Controls::*};
    // SAFETY: the caller's full production controller and driver share only their private desktop.
    // SendMessage synchronizes each UI command; pixel reads never request repaint.
    unsafe {
        SendMessageW(controller, WM_COMMAND, Some(WPARAM(41700)), None);
        let hwnd = FindWindowW(w!("TrafficMonitorRs.ProcessDetails.v1"), None).unwrap();
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let status = GetDlgItem(Some(hwnd), 2801).unwrap();
        let controls = [list, hwnd, status];
        for (role, control) in controls.iter().copied().enumerate() {
            DETAILS_PREVIOUS[role]
                .store(GetWindowLongPtrW(control, GWLP_WNDPROC), Ordering::SeqCst);
            SetWindowLongPtrW(
                control,
                GWLP_WNDPROC,
                details_refresh_probe as *const () as isize,
            );
        }
        let range = GetDlgItem(Some(hwnd), 2809).unwrap();
        let mut observations = Vec::new();
        for mode in [0, 5] {
            if mode != 0 {
                SendMessageW(range, CB_SETCURSEL, Some(WPARAM(mode)), None);
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(0x0af9 | ((CBN_SELCHANGE as usize) << 16))),
                    Some(LPARAM(range.0 as isize)),
                );
                wait_until(|| SendMessageW(list, LVM_GETITEMCOUNT, None, None).0 == 1);
                let selected = LVITEMW {
                    stateMask: LVIS_SELECTED,
                    state: LVIS_SELECTED,
                    ..Default::default()
                };
                SendMessageW(
                    list,
                    LVM_SETITEMSTATE,
                    Some(WPARAM(0)),
                    Some(LPARAM((&raw const selected) as isize)),
                );
            }
            thread::sleep(Duration::from_millis(350));
            for control in controls {
                let _ = UpdateWindow(control);
            }
            let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
            let anchors: Vec<_> = retained_label_pixels(status)
                .into_iter()
                .map(dark)
                .collect();
            let anchor_count = anchors.iter().filter(|&&value| value).count();
            assert!(
                anchor_count > 20,
                "full-controller status requires actual retained glyph pixels"
            );
            for count in &DETAILS_MESSAGES {
                count.store(0, Ordering::SeqCst);
            }
            let start = Instant::now();
            let mut samples = 0;
            let mut missing = 0;
            while start.elapsed() < Duration::from_secs(2) {
                let pixels = retained_label_pixels(status);
                let retained = pixels
                    .iter()
                    .zip(&anchors)
                    .filter(|(pixel, anchor)| **anchor && dark(**pixel))
                    .count();
                samples += 1;
                missing += usize::from(retained < anchor_count / 3);
                thread::sleep(Duration::from_millis(1));
            }
            let counts: Vec<_> = DETAILS_MESSAGES
                .iter()
                .map(|count| count.load(Ordering::SeqCst))
                .collect();
            eprintln!(
                "FULL CONTROLLER mode={mode} native={counts:?} status_samples={samples} missing_glyphs={missing} anchors={anchor_count}"
            );
            observations.push((mode, counts, missing));
        }
        let mut original = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap() + 1];
        let length = usize::try_from(GetWindowTextW(status, &mut original)).unwrap();
        let original = String::from_utf16_lossy(&original[..length]);
        let set_status = |value| {
            let text: Vec<_> = format!("{original} {value}%")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            SendMessageW(
                hwnd,
                WM_APP + 49,
                None,
                Some(LPARAM(text.as_ptr() as isize)),
            );
            let mut current = vec![0; text.len()];
            GetWindowTextW(status, &mut current);
            assert_eq!(
                current, text,
                "changed status must reach its native control"
            );
        };
        let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
        set_status(40);
        let mut anchors: Vec<_> = retained_label_pixels(status)
            .into_iter()
            .map(dark)
            .collect();
        for value in 40..50 {
            set_status(value);
            for (anchor, pixel) in anchors.iter_mut().zip(retained_label_pixels(status)) {
                *anchor &= dark(pixel);
            }
        }
        let anchor_count = anchors.iter().filter(|&&anchor| anchor).count();
        assert!(anchor_count > 20);
        let private =
            windows::Win32::System::StationsAndDesktops::GetThreadDesktop(GetCurrentThreadId())
                .unwrap()
                .0 as usize;
        let status_handle = status.0 as usize;
        let (ready_tx, ready_rx) = mpsc::channel();
        let sampler = thread::spawn(move || {
            SetThreadDesktop(HDESK(private as *mut _)).unwrap();
            ready_tx.send(()).unwrap();
            let start = Instant::now();
            let mut samples = 0;
            let mut missing = 0;
            while start.elapsed() < Duration::from_secs(2) {
                let pixels = retained_label_pixels(HWND(status_handle as *mut _));
                let retained = pixels
                    .iter()
                    .zip(&anchors)
                    .filter(|(pixel, anchor)| **anchor && dark(**pixel))
                    .count();
                samples += 1;
                missing += usize::from(retained < anchor_count / 3);
                thread::yield_now();
            }
            (samples, missing)
        });
        ready_rx.recv().unwrap();
        for value in 0..200 {
            set_status(40 + value % 10);
            thread::sleep(Duration::from_millis(5));
        }
        let (changed_samples, changed_missing) = sampler.join().unwrap();
        eprintln!(
            "FULL CONTROLLER changed status samples={changed_samples} missing_glyphs={changed_missing} anchors={anchor_count}"
        );
        for (role, control) in controls.iter().copied().enumerate() {
            SetWindowLongPtrW(
                control,
                GWLP_WNDPROC,
                DETAILS_PREVIOUS[role].load(Ordering::SeqCst),
            );
        }
        assert!(
            observations.iter().all(
                |(_, counts, missing)| counts.iter().all(|&count| count == 0) && *missing == 0
            ),
            "unchanged full-controller details must preserve its existing frame: {observations:?}"
        );
        assert!(changed_samples >= 100);
        assert_eq!(
            changed_missing, 0,
            "changed details status must retain stable glyph pixels"
        );
    }
}

fn retained_label_pixels(window: HWND) -> Vec<u32> {
    use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};
    // SAFETY: read only the fixture's live private HWND; restore and release temporary GDI objects.
    unsafe {
        let mut client = RECT::default();
        GetClientRect(window, &raw mut client).unwrap();
        let (width, height) = (client.right, client.bottom);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap(),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            None,
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        )
        .unwrap();
        let memory = CreateCompatibleDC(None);
        let source = GetDC(Some(window));
        let previous = SelectObject(memory, bitmap.into());
        BitBlt(memory, 0, 0, width, height, Some(source), 0, 0, SRCCOPY).unwrap();
        GdiFlush().ok().unwrap();
        let pixels = std::slice::from_raw_parts(
            bits.cast::<u32>(),
            usize::try_from(width * height).unwrap(),
        )
        .to_vec();
        SelectObject(memory, previous);
        DeleteObject(bitmap.into()).ok().unwrap();
        DeleteDC(memory).ok().unwrap();
        ReleaseDC(Some(window), source);
        pixels
    }
}

#[test]
fn changing_controller_readings_retain_rendered_label_pixels() {
    thread::spawn(|| {
        use windows::Win32::{Graphics::Gdi::UpdateWindow, System::StationsAndDesktops::{CloseDesktop, GetThreadDesktop}};
        // SAFETY: this fresh worker creates all windows on its own invisible private desktop.
        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<_> = format!("TrafficMonitor.MetricPixels.{}", std::process::id()).encode_utf16().chain(Some(0)).collect();
            let private = CreateDesktopW(PCWSTR(name.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), 0x01ff, None).unwrap();
            SetThreadDesktop(private).unwrap();
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                lpszClassName: w!("TrafficMonitor.MetricPixels.Parent"),
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH((windows::Win32::Graphics::Gdi::COLOR_WINDOW.0 + 1) as usize as *mut _),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&raw const class), 0);
            let parent = CreateWindowExW(WINDOW_EX_STYLE::default(), class.lpszClassName, w!(""), WS_POPUP | WS_VISIBLE, 0, 0, 320, 80, None, None, None, None).unwrap();
            let label = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("STATIC"), w!("Memory: 40%"), WS_CHILD | WS_VISIBLE, 10, 10, 300, 40, Some(parent), None, None, None).unwrap();
            desktop::metric_label::install(label).unwrap();
            UpdateWindow(parent).ok().unwrap();
            UpdateWindow(label).ok().unwrap();
            let dark = |pixel: u32| pixel & 0x00ff_ffff < 0x0040_4040;
            let mut anchors: Vec<_> = retained_label_pixels(label).into_iter().map(dark).collect();
            for value in 40..50 {
                desktop::update_metric_label(label, &format!("Memory: {value}%")).unwrap();
                UpdateWindow(label).ok().unwrap();
                for (anchor, pixel) in anchors.iter_mut().zip(retained_label_pixels(label)) { *anchor &= dark(pixel); }
            }
            let anchor_count = anchors.iter().filter(|&&anchor| anchor).count();
            assert!(anchor_count > 20, "private native STATIC cannot expose a valid stable glyph baseline");
            let desktop_handle = private.0 as usize;
            let label_handle = label.0 as usize;
            let (ready_tx, ready_rx) = mpsc::channel();
            let raster_worker = thread::spawn(move || {
                SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap();
                ready_tx.send(()).unwrap();
                let started = Instant::now();
                let mut samples = 0;
                let mut missing = 0;
                while started.elapsed() < Duration::from_secs(2) {
                    let pixels = retained_label_pixels(HWND(label_handle as *mut _));
                    let retained = pixels.iter().zip(&anchors).filter(|(pixel, anchor)| **anchor && dark(**pixel)).count();
                    samples += 1;
                    missing += usize::from(retained < anchor_count / 3);
                    thread::yield_now();
                }
                (samples, missing)
            });
            ready_rx.recv().unwrap();
            for value in 0..200 {
                desktop::update_metric_label(label, &format!("Memory: {}%", 40 + value % 10)).unwrap();
                UpdateWindow(label).ok().unwrap();
                thread::sleep(Duration::from_millis(5));
            }
            let (samples, missing) = raster_worker.join().unwrap();
            println!("CONTROLLER TEMPORAL samples={samples} missing_glyphs={missing} anchors={anchor_count}");
            DestroyWindow(parent).unwrap();
            SetThreadDesktop(original).unwrap();
            CloseDesktop(private).unwrap();
            assert!(samples >= 100, "insufficient temporal native STATIC coverage");
            assert_eq!(missing, 0, "actual controller label glyphs disappeared during changed readings");
        }
    }).join().unwrap();
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private fixture keeps native subclass, visibility and desktop lifetimes together"
)]
fn repeated_controller_metric_text_does_not_repaint_native_labels() {
    thread::spawn(|| {
        use std::cell::Cell;
        use windows::Win32::System::StationsAndDesktops::{CloseDesktop, GetThreadDesktop};
        thread_local! {
            static PREVIOUS: Cell<isize> = const { Cell::new(0) };
            static TEXT_MESSAGES: Cell<usize> = const { Cell::new(0) };
        }
        unsafe extern "system" fn count(
            hwnd: HWND,
            message: u32,
            wp: WPARAM,
            lp: LPARAM,
        ) -> LRESULT {
            if message == WM_SETTEXT {
                TEXT_MESSAGES.with(|messages| messages.set(messages.get() + 1));
            }
            // SAFETY: saved same-thread STATIC procedure remains live for the fixture HWND.
            unsafe {
                CallWindowProcW(
                    std::mem::transmute::<isize, WNDPROC>(PREVIOUS.with(Cell::get)),
                    hwnd,
                    message,
                    wp,
                    lp,
                )
            }
        }
        // SAFETY: this new thread owns only its private desktop windows; input desktop is untouched.
        unsafe {
            let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let name: Vec<_> = format!("TrafficMonitor.MetricUpdates.{}", std::process::id())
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
            let label = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("采样中"),
                WS_POPUP,
                0,
                0,
                300,
                40,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            desktop::metric_label::install(label).unwrap();
            PREVIOUS.with(|previous| {
                previous.set(SetWindowLongPtrW(
                    label,
                    GWLP_WNDPROC,
                    count as *const () as isize,
                ));
            });
            desktop::update_metric_label(label, "内存：42%").unwrap();
            for _ in 0..8 {
                desktop::update_metric_label(label, "内存：42%").unwrap();
            }
            assert_eq!(
                TEXT_MESSAGES.with(Cell::get),
                1,
                "identical controller observations must preserve the current native text"
            );
            desktop::update_metric_label(label, "内存：43%").unwrap();
            assert_eq!(
                TEXT_MESSAGES.with(Cell::get),
                2,
                "changed readings still update immediately"
            );
            let mut text = [0; 64];
            let length = GetWindowTextW(label, &mut text);
            assert_eq!(
                String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()]),
                "内存：43%"
            );
            let _ = ShowWindow(label, SW_HIDE);
            desktop::update_metric_label(label, "Memory: 44%").unwrap();
            assert_eq!(
                GetWindowLongPtrW(label, GWL_STYLE) & isize::try_from(WS_VISIBLE.0).unwrap(),
                0,
                "a changed reading must not reveal a hidden control"
            );
            let _ = ShowWindow(label, SW_SHOWNOACTIVATE);
            desktop::update_metric_label(label, "Memory: 45%").unwrap();
            assert!(
                IsWindowVisible(label).as_bool(),
                "changed readings preserve a visible control"
            );
            DestroyWindow(label).unwrap();
            SetThreadDesktop(original).unwrap();
            CloseDesktop(private).unwrap();
        }
    })
    .join()
    .unwrap();
}
struct ExitOnDrop(HWND);
impl Drop for ExitOnDrop {
    fn drop(&mut self) {
        // SAFETY: the private controller receives an exit command even if driver assertions fail.
        unsafe {
            let _ = PostMessageW(Some(self.0), WM_COMMAND, WPARAM(40002), LPARAM(0));
        }
    }
}

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    if message == WM_COPYDATA {
        return LRESULT(isize::from(!REJECT_NOTIFICATION.load(Ordering::SeqCst)));
    }
    let mut class = [0; 32];
    // SAFETY: class names are copied into the bounded local buffer.
    let buttons = message == WM_WINDOWPOSCHANGING
        && unsafe { GetClassNameW(hwnd, &mut class) } > 0
        && String::from_utf16_lossy(&class).trim_end_matches('\0') == "MSTaskSwWClass";
    if buttons && REENTER_TASKBAR_CREATED.swap(false, Ordering::SeqCst) {
        // SAFETY: the armed fixture window and controller exist only on this private desktop.
        // SetWindowPos is waiting for this foreign-thread callback, so SendMessage re-enters
        // the production controller while its taskbar reconciliation is still on the stack.
        unsafe {
            let controller = FindWindowW(w!("TrafficMonitorRs.Desktop.v1"), None).unwrap();
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            TASKBAR_CREATED_REENTERED.store(true, Ordering::SeqCst);
            eprintln!("private native SetWindowPos callback -> production TaskbarCreated");
            SendMessageW(controller, created, None, None);
        }
    }
    // SAFETY: forwards unchanged OS-supplied arguments.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "private desktop fixture timed out"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn log_text(directory: &std::path::Path) -> String {
    fs::read_dir(directory)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "log")
        })
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .contains(&format!("-{}-", std::process::id()))
        })
        .map(|entry| fs::read_to_string(entry.path()).unwrap())
        .collect()
}

#[test]
fn menu_exit_succeeds_after_notification_icon_recovers() {
    run_exit_scenario(false, false, false, false, false, false);
}

#[test]
fn tray_submenu_attachment_failure_releases_its_native_menu_resource() {
    use windows::Win32::System::{
        StationsAndDesktops::{CloseDesktop, GetThreadDesktop},
        Threading::{GR_USEROBJECTS, GetCurrentProcess, GetGuiResources},
    };
    // SAFETY: this fresh test thread owns no HWND. It joins only its own invisible desktop,
    // restores its original desktop, and never registers an icon or displays a popup.
    let (before, after, failed) = unsafe {
        let original = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.TrayMenu.Test.{}", std::process::id())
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
        // Initialize USER menu allocation before measuring this call's ownership boundary.
        let warmup = CreatePopupMenu().unwrap();
        DestroyMenu(warmup).unwrap();
        let before = GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS);
        let failed = desktop::create_tray_menu(HMENU::default()).is_err();
        let after = GetGuiResources(GetCurrentProcess(), GR_USEROBJECTS);
        SetThreadDesktop(original).unwrap();
        CloseDesktop(private).unwrap();
        (before, after, failed)
    };
    assert!(
        failed,
        "invalid parent must fail the real AppendMenuW attachment"
    );
    assert_eq!(
        after, before,
        "failed attachment must release the created submenu"
    );
}

#[test]
fn menu_exit_reports_failure_when_the_normal_exit_marker_cannot_be_written() {
    run_exit_scenario(true, false, false, false, false, false);
}

#[test]
fn floating_and_taskbar_commands_preserve_collection_and_tray_recovery() {
    run_exit_scenario(false, true, false, false, false, false);
}

#[test]
fn taskbar_created_during_native_reservation_change_recovers_and_exits() {
    run_exit_scenario(false, false, false, false, true, false);
}

#[allow(
    clippy::too_many_lines,
    reason = "hidden child, inherited stdio and failure capture share one scoped lifetime"
)]
fn run_hidden_fixture(name: &str) {
    use std::os::windows::{ffi::OsStrExt, io::AsRawHandle};
    use windows::{
        Win32::{
            Foundation::{
                CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation,
                WAIT_OBJECT_0,
            },
            System::Threading::{
                CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, GetExitCodeProcess,
                PROCESS_INFORMATION, STARTF_USESHOWWINDOW, STARTF_USESTDHANDLES, STARTUPINFOW,
                TerminateProcess, WaitForSingleObject,
            },
        },
        core::PWSTR,
    };
    let output_directory = std::env::var_os("TM_HIDDEN_FIXTURE_LOG_DIR")
        .map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let output_path = output_directory.join(format!(
        "tm-hidden-child-{}-{}.log",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let output = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&output_path)
        .unwrap();
    let input = fs::File::open("NUL").unwrap();
    let output_handle = HANDLE(output.as_raw_handle());
    let input_handle = HANDLE(input.as_raw_handle());
    let executable = std::env::current_exe().unwrap();
    let mut command: Vec<u16> = format!(
        "\"{}\" --exact {name} --nocapture --test-threads=1",
        executable.display()
    )
    .encode_utf16()
    .chain(Some(0))
    .collect();
    let mut variables: Vec<_> = std::env::vars_os()
        .filter(|(key, _)| !key.eq_ignore_ascii_case("TM_EXIT_CHILD"))
        .collect();
    variables.push(("TM_EXIT_CHILD".into(), "1".into()));
    variables.sort_by_key(|(key, _)| key.to_string_lossy().to_lowercase());
    let mut environment = Vec::<u16>::new();
    for (key, value) in variables {
        environment.extend(key.encode_wide());
        environment.push(u16::from(b'='));
        environment.extend(value.encode_wide());
        environment.push(0);
    }
    environment.push(0);
    let startup = STARTUPINFOW {
        cb: u32::try_from(std::mem::size_of::<STARTUPINFOW>()).unwrap(),
        dwFlags: STARTF_USESHOWWINDOW | STARTF_USESTDHANDLES,
        wShowWindow: u16::try_from(SW_HIDE.0).unwrap(),
        hStdInput: input_handle,
        hStdOutput: output_handle,
        hStdError: output_handle,
        ..Default::default()
    };
    let mut process = PROCESS_INFORMATION::default();
    // SAFETY: buffers live through CreateProcess; only this newly-created fixture is waited/killed.
    unsafe {
        // SAFETY: these owned stdio handles remain live through child exit; STARTUPINFO borrows them.
        SetHandleInformation(input_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).unwrap();
        SetHandleInformation(output_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT).unwrap();
        CreateProcessW(
            None,
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            true,
            CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
            Some(environment.as_ptr().cast()),
            None,
            &raw const startup,
            &raw mut process,
        )
        .unwrap();
        SetHandleInformation(input_handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS::default()).unwrap();
        SetHandleInformation(
            output_handle,
            HANDLE_FLAG_INHERIT.0,
            HANDLE_FLAGS::default(),
        )
        .unwrap();
        let wait = WaitForSingleObject(process.hProcess, 30_000);
        if wait != WAIT_OBJECT_0 {
            let _ = TerminateProcess(process.hProcess, 1);
        }
        let mut exit = 1;
        GetExitCodeProcess(process.hProcess, &raw mut exit).unwrap();
        CloseHandle(process.hThread).unwrap();
        CloseHandle(process.hProcess).unwrap();
        drop(output);
        let child_output = fs::read_to_string(&output_path).unwrap();
        assert_eq!(
            wait,
            WAIT_OBJECT_0,
            "hidden fixture timed out; output={}\n{child_output}",
            output_path.display()
        );
        assert_eq!(
            exit,
            0,
            "hidden-start controller fixture failed; output={}\n{child_output}",
            output_path.display()
        );
        fs::remove_file(output_path).unwrap();
    }
}

#[test]
fn successful_import_logs_completed_when_source_and_value_contain_failure_word() {
    run_exit_scenario(false, false, true, false, false, false);
}

#[test]
fn committed_session_message_stops_desktop_after_cancelled_query_kept_it_running() {
    run_exit_scenario(false, false, false, true, false, false);
}

#[test]
fn failed_retained_activation_survives_shutdown_and_applies_on_next_start() {
    use traffic_monitor_rs::{
        floating::FloatingSettingsStore,
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    };
    if std::env::var_os("TM_EXIT_CHILD").is_some() {
        run_exit_scenario(false, false, false, false, false, false);
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-floating-restart-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }
        .save(data.root())
        .unwrap();
    let source = root.join("legacy.ini");
    fs::write(&source,b"[config]\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nshow_task_bar_wnd=false\nposition_x=120\nposition_y=200\n").unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    fs::remove_file(FloatingSettingsStore::new(&root).path()).unwrap();
    let receipt_path = root.join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt.as_object_mut().unwrap().remove("floating_baseline");
    for entry in receipt["entries"].as_array_mut().unwrap() {
        entry["status"] = "未生效：窗口功能待实现".into();
    }
    fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    fs::remove_file(source).unwrap();
    for phase in ["failed", "retry", "choice", "preserve"] {
        if phase == "choice" {
            fs::remove_file(FloatingSettingsStore::new(&root).path()).unwrap();
            fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "failed_retained_activation_survives_shutdown_and_applies_on_next_start",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_EXIT_CHILD", "1")
            .env("TM_FLOATING_RETRY_ROOT", &root)
            .env("TM_FLOATING_RETRY_PHASE", phase)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "phase={phase}\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[allow(
    clippy::too_many_lines,
    reason = "keep native desktop, shell and UI lifetimes together"
)]
#[allow(
    clippy::fn_params_excessive_bools,
    reason = "private fixture selects independent UI scenarios"
)]
fn run_exit_scenario(
    fail_exit_marker: bool,
    exercise_floating: bool,
    exercise_import: bool,
    session_ending: bool,
    exercise_reentrant_taskbar: bool,
    exercise_details: bool,
) {
    if std::env::var_os("TM_EXIT_CHILD").is_none() {
        let current = thread::current();
        if exercise_floating {
            run_hidden_fixture(current.name().unwrap());
            return;
        }
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                current.name().unwrap(),
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_EXIT_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if exercise_details {
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
        }
        return;
    }
    let retry_phase = std::env::var("TM_FLOATING_RETRY_PHASE").ok();
    let root = std::env::var_os("TM_FLOATING_RETRY_ROOT").map_or_else(
        || {
            std::env::temp_dir().join(format!(
                "tm-desktop-exit-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
        },
        std::path::PathBuf::from,
    );
    let data = UserData::open_at(&root).unwrap();
    if exercise_details {
        use traffic_monitor_rs::{
            process_history::{HistoryTime, ProcessHistory},
            process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        };
        let mut history = ProcessHistory::open(data.root()).unwrap();
        history
            .observe(
                &ProcessSnapshot {
                    session_id: 900,
                    sequence: 1,
                    interval_ns: 1_000_000_000,
                    state: CaptureState::Available,
                    processes: vec![ProcessTraffic {
                        identity: ProcessIdentity {
                            pid: 42,
                            started_at_100ns: Some(100),
                            name: "worker.exe".into(),
                        },
                        upload_bytes: 120,
                        download_bytes: 240,
                    }],
                    ..ProcessSnapshot::idle()
                },
                HistoryTime::now().unwrap(),
            )
            .unwrap();
    }
    // This existing driver identifies its own confirmation by Chinese caption. Its independent
    // preferences must pin that fixture locale instead of inheriting the machine's System choice.
    traffic_monitor_rs::localization::LanguageStore::new(data.root())
        .save(&traffic_monitor_rs::localization::LanguageSettings::for_language("zh-CN").unwrap())
        .unwrap();
    let receipt_blocker = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    traffic_monitor_rs::geolocation::GeoSettings { enabled: false }
        .save(data.root())
        .unwrap();
    if matches!(retry_phase.as_deref(), Some("failed" | "choice")) {
        fs::write(&receipt_blocker, b"blocked receipt commit").unwrap();
    }
    let source = root.join("失败来源.ini");
    let source_bytes =
        "\u{feff}[general]\nmonitor_time_span=500\n[config]\nskin_selected=失败皮肤\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nshow_task_bar_wnd=false\n".as_bytes();
    if exercise_import {
        fs::write(&source, source_bytes).unwrap();
        // The value deliberately contains “失败”, but now names a supported, valid INI skin.
        let skin = root.join("skins/失败皮肤");
        fs::create_dir_all(&skin).unwrap();
        for file in ["skin.ini", "background.bmp", "background_l.bmp"] {
            fs::copy(
                std::path::Path::new("tests/fixtures/skins/legacy03").join(file),
                skin.join(file),
            )
            .unwrap();
        }
    }
    let driver_source = source.clone();
    let driver_retry_phase = retry_phase.clone();
    let (ready_tx, ready_rx) = mpsc::channel();
    let shell = thread::spawn(move || {
        // SAFETY: fresh fixture thread has no windows; the input desktop is never switched.
        unsafe {
            let name: Vec<_> = format!("TrafficMonitor.Exit.Test.{}", std::process::id())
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
            let class = WNDCLASSW {
                lpfnWndProc: Some(fixture_proc),
                hInstance: instance,
                lpszClassName: w!("Shell_TrayWnd"),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&raw const class), 0);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                w!("fixture"),
                WS_POPUP,
                0,
                0,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .unwrap();
            if exercise_floating || exercise_import || exercise_reentrant_taskbar {
                SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
                .unwrap();
                for name in [w!("ReBarWindow32"), w!("MSTaskSwWClass")] {
                    let class = WNDCLASSW {
                        lpfnWndProc: Some(fixture_proc),
                        hInstance: instance,
                        lpszClassName: name,
                        ..Default::default()
                    };
                    RegisterClassW(&raw const class);
                }
                let rebar = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("ReBarWindow32"),
                    w!(""),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1000,
                    60,
                    Some(hwnd),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("MSTaskSwWClass"),
                    w!(""),
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1000,
                    60,
                    Some(rebar),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
            }
            ready_tx
                .send((desktop.0 as usize, GetCurrentThreadId()))
                .unwrap();
            let mut message = MSG::default();
            while GetMessageW(&raw mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&raw const message);
            }
            DestroyWindow(hwnd).unwrap();
        }
    });
    let (desktop_handle, shell_thread) = ready_rx.recv().unwrap();
    // SAFETY: this fresh child test thread owns no windows and joins the private desktop only.
    unsafe { SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap() };
    let log_root = root.join("logs");
    let driver = thread::spawn(move || {
        // SAFETY: the driver creates no windows and joins the private desktop to locate its own UI.
        unsafe { SetThreadDesktop(HDESK(desktop_handle as *mut _)).unwrap() };
        wait_until(|| log_text(&log_root).contains("operation=ready "));
        // SAFETY: the desktop is private; this exact class is the runner's controller window.
        let hwnd = unsafe { FindWindowW(w!("TrafficMonitorRs.Desktop.v1"), None).unwrap() };
        let _exit = ExitOnDrop(hwnd);
        if exercise_details {
            // SAFETY: only the private full-controller fixture is driven and sampled.
            unsafe {
                probe_full_controller_details(hwnd);
            }
        }
        if exercise_reentrant_taskbar {
            // Keep this aborting regression's verdict bounded: an in-process dump can suspend
            // the fake shell that synchronously waits for the UI. Do not catch either panic.
            std::panic::set_hook(Box::new(|info| eprintln!("{info}")));
            // SAFETY: changes only the private fixture's native taskbar parent. The buttons
            // callback synchronously re-enters production during the reservation adjustment.
            unsafe {
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                REENTER_TASKBAR_CREATED.store(true, Ordering::SeqCst);
                SetWindowPos(
                    rebar,
                    None,
                    0,
                    0,
                    900,
                    60,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                )
                .unwrap();
                SendMessageW(hwnd, WM_TIMER, Some(WPARAM(2)), None);
                assert!(TASKBAR_CREATED_REENTERED.load(Ordering::SeqCst));
                wait_until(|| log_text(&log_root).contains("operation=tray_recovery "));
                assert!(IsWindow(Some(hwnd)).as_bool());
                let view =
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .unwrap();
                assert!(IsWindowVisible(view).as_bool());
                assert!(
                    FindWindowExW(
                        Some(rebar),
                        Some(view),
                        w!("TrafficMonitorRs.Taskbar.v1"),
                        None
                    )
                    .is_err()
                );
                let buttons = FindWindowExW(Some(rebar), None, w!("MSTaskSwWClass"), None).unwrap();
                let mut parent_rect = windows::Win32::Foundation::RECT::default();
                let mut buttons_rect = windows::Win32::Foundation::RECT::default();
                let mut view_rect = windows::Win32::Foundation::RECT::default();
                GetWindowRect(rebar, &raw mut parent_rect).unwrap();
                GetWindowRect(buttons, &raw mut buttons_rect).unwrap();
                GetWindowRect(view, &raw mut view_rect).unwrap();
                assert_eq!(buttons_rect.right, view_rect.left);
                assert!(view_rect.right <= parent_rect.right);
                eprintln!(
                    "private reentrant taskbar recovery retained one visible, non-overlapping view"
                );
            }
        }
        if let Some(phase) = driver_retry_phase.as_deref() {
            // SAFETY: exercise DPI metadata on this private controller's floating HWND only.
            unsafe {
                let dpi_context = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                    windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                );
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                if matches!(phase, "failed" | "choice") {
                    assert!(log_text(&log_root).contains("operation=activate_retained_floating event=activate_retained_floating result=failed"));
                    let mut rect = windows::Win32::Foundation::RECT::default();
                    GetWindowRect(floating, &raw mut rect).unwrap();
                    SendMessageW(
                        floating,
                        WM_DPICHANGED,
                        Some(WPARAM(144)),
                        Some(LPARAM((&raw const rect) as isize)),
                    );
                    if phase == "choice" {
                        SetWindowPos(
                            floating,
                            None,
                            300,
                            400,
                            0,
                            0,
                            SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
                        )
                        .unwrap();
                        SendMessageW(floating, WM_EXITSIZEMOVE, None, None);
                    }
                } else if phase == "retry" {
                    assert!(!IsWindowVisible(floating).as_bool());
                    assert_ne!(
                        u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                            & WS_EX_TRANSPARENT.0,
                        0
                    );
                } else {
                    wait_until(|| IsWindowVisible(floating).as_bool());
                    assert_eq!(
                        u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                            & WS_EX_TRANSPARENT.0,
                        0
                    );
                }
                windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(dpi_context);
            }
        }
        if exercise_floating {
            use traffic_monitor_rs::floating::*;
            // SAFETY: all handles and commands are on this test's invisible desktop.
            unsafe {
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                let taskbar_present = || {
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .is_ok()
                };
                // Production's 250-ms reconcile tick restores visibility even if STARTUPINFO
                // overrides its first ShowWindow call with SW_HIDE.
                wait_until(|| IsWindowVisible(floating).as_bool());
                assert!(
                    !IsWindowVisible(hwnd).as_bool(),
                    "hidden startup keeps the settings controller hidden"
                );
                assert!(taskbar_present());
                for (offset, expected) in [(0, 255), (1, 204), (2, 153), (3, 102)] {
                    SendMessageW(
                        hwnd,
                        WM_COMMAND,
                        Some(WPARAM(usize::from(OPACITY_FLOATING + offset))),
                        None,
                    );
                    let mut alpha = 0;
                    GetLayeredWindowAttributes(floating, None, Some(&raw mut alpha), None).unwrap();
                    assert_eq!(alpha, expected);
                    let saved = FloatingSettingsStore::new(log_root.parent().unwrap())
                        .load()
                        .unwrap();
                    assert_eq!(saved.alpha(), expected);
                }
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(ALLOW_OUTSIDE_FLOATING))),
                    None,
                );
                assert_eq!(
                    FloatingSettingsStore::new(log_root.parent().unwrap())
                        .load()
                        .unwrap()
                        .allow_outside,
                    Some(true)
                );
                let store = FloatingSettingsStore::new(log_root.parent().unwrap());
                let temporary = store
                    .path()
                    .with_extension(format!("{}.tmp", std::process::id()));
                // The controller runs on another thread in this process; block only its private store.
                fs::write(&temporary, b"blocked preference save").unwrap();
                PostMessageW(
                    Some(hwnd),
                    WM_COMMAND,
                    WPARAM(usize::from(OPACITY_FLOATING + 1)),
                    LPARAM(0),
                )
                .unwrap();
                wait_until(|| FindWindowW(w!("#32770"), None).is_ok());
                let dialog = FindWindowW(w!("#32770"), None).unwrap();
                let mut message = String::new();
                // A dialog HWND is discoverable before its Static children are initialized.
                // Wait for any body text, then keep the exact semantic assertions below.
                wait_until(|| {
                    let mut control = HWND::default();
                    message.clear();
                    while let Ok(next) =
                        FindWindowExW(Some(dialog), Some(control), w!("Static"), None)
                    {
                        control = next;
                        let mut text = [0u16; 2048];
                        let n = GetWindowTextW(control, &mut text);
                        message.push_str(&String::from_utf16_lossy(
                            &text[..usize::try_from(n).unwrap()],
                        ));
                    }
                    !message.is_empty()
                });
                assert!(
                    message.contains("当前悬浮窗已生效，但未能保存到"),
                    "{message}"
                );
                assert!(message.contains("floating-settings.json"));
                assert_eq!(store.load().unwrap().opacity, Some(40));
                SendMessageW(dialog, WM_COMMAND, Some(WPARAM(1)), None);
                fs::remove_file(temporary).unwrap();
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(OPACITY_FLOATING + 1))),
                    None,
                );
                assert_eq!(store.load().unwrap().opacity, Some(80));
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(MOUSE_THROUGH_FLOATING))),
                    None,
                );
                assert_ne!(
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                        & WS_EX_TRANSPARENT.0,
                    0
                );
                SendMessageW(floating, WM_CLOSE, None, None);
                wait_until(|| !IsWindowVisible(floating).as_bool());
                assert!(IsWindow(hwnd.into()).as_bool());
                assert!(taskbar_present());
                SendMessageW(hwnd, WM_CLOSE, None, None);
                assert!(!IsWindowVisible(hwnd).as_bool());
                // Existing tray OPEN command always restores settings even while floating is hidden.
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40001)), None);
                assert!(IsWindowVisible(hwnd).as_bool());
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(RECOVER_FLOATING))),
                    None,
                );
                assert!(IsWindowVisible(floating).as_bool());
                assert_eq!(
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes())
                        & WS_EX_TRANSPARENT.0,
                    0
                );
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(SHOW_TASKBAR))),
                    None,
                );
                assert!(!taskbar_present());
                assert!(IsWindowVisible(floating).as_bool());
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(SHOW_TASKBAR))),
                    None,
                );
                assert!(taskbar_present());
                assert!(IsWindowVisible(floating).as_bool());
                let stored = FloatingSettingsStore::new(log_root.parent().unwrap())
                    .load()
                    .unwrap();
                assert!(stored.visible && stored.taskbar_visible && !stored.click_through);
            }
        }
        if exercise_import {
            // SAFETY: all controls and the modal confirmation are on this private desktop.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    Some(WPARAM(usize::from(
                        host_settings_window::OPEN_HOST_SETTINGS_IMPORT,
                    ))),
                    None,
                );
                let import =
                    FindWindowW(w!("TrafficMonitorRs.HostSettingsImport.v1"), None).unwrap();
                let text: Vec<_> = driver_source
                    .to_string_lossy()
                    .encode_utf16()
                    .chain(Some(0))
                    .collect();
                SetWindowTextW(
                    GetDlgItem(Some(import), 2200).unwrap(),
                    PCWSTR(text.as_ptr()),
                )
                .unwrap();
                PostMessageW(
                    Some(import),
                    WM_COMMAND,
                    WPARAM(usize::from(
                        host_settings_window::PREVIEW_HOST_SETTINGS_IMPORT,
                    )),
                    LPARAM(0),
                )
                .unwrap();
                wait_until(|| FindWindowW(w!("#32770"), w!("确认原版配置来源与覆盖规则")).is_ok());
                let confirmation =
                    FindWindowW(w!("#32770"), w!("确认原版配置来源与覆盖规则")).unwrap();
                PostMessageW(
                    Some(confirmation),
                    WM_COMMAND,
                    WPARAM(usize::try_from(IDYES.0).unwrap()),
                    LPARAM(0),
                )
                .unwrap();
            }
            wait_until(|| log_text(&log_root).contains("module=host_settings operation=import "));
            // SAFETY: the exact floating class belongs to this private desktop's controller.
            unsafe {
                let floating = FindWindowW(w!("TrafficMonitorRs.Floating.v1"), None).unwrap();
                assert!(
                    !IsWindowVisible(floating).as_bool(),
                    "confirmed import hides the current floating view immediately"
                );
                let styles =
                    u32::from_ne_bytes(GetWindowLongW(floating, GWL_EXSTYLE).to_ne_bytes());
                assert_ne!(styles & WS_EX_TRANSPARENT.0, 0);
                assert_eq!(styles & WS_EX_TOPMOST.0, 0);
                let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
                let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
                assert!(
                    FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                        .is_err(),
                    "confirmed import detaches the prior taskbar view"
                );
            }
        }
        REJECT_NOTIFICATION.store(true, Ordering::SeqCst);
        wait_until(|| log_text(&log_root).contains("Shell_NotifyIconW(NIM_MODIFY) returned false"));
        REJECT_NOTIFICATION.store(false, Ordering::SeqCst);
        // SAFETY: sends the real shell reconstruction notification to the private runner.
        unsafe {
            let created = RegisterWindowMessageW(w!("TaskbarCreated"));
            SendMessageW(hwnd, created, None, None);
        }
        wait_until(|| log_text(&log_root).contains("operation=tray_recovery "));
        // SAFETY: synthetic messages exercise only the runner's invisible desktop.
        // This verifies cancellation semantics; it is not evidence of a real logout.
        unsafe {
            assert_eq!(SendMessageW(hwnd, WM_QUERYENDSESSION, None, None).0, 1);
            SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(0)), None);
            assert!(IsWindow(Some(hwnd)).as_bool());
        }
        assert!(!log_text(&log_root).contains("result=stop_requested "));
        if fail_exit_marker {
            let marker = log_root.parent().unwrap().join("last-desktop-run");
            fs::remove_file(&marker).unwrap();
            fs::create_dir(marker).unwrap();
        }
        // SAFETY: this menu command destroys only the runner's private controller.
        unsafe {
            if session_ending {
                SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), None)
            } else {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(40002)), None)
            }
        };
    });
    let result = desktop::run_with_data(&data);
    driver.join().unwrap();
    if exercise_reentrant_taskbar {
        // SAFETY: the production controller exited, but the private shell still owns these
        // windows until its message loop is stopped below. This never queries the input desktop.
        unsafe {
            let shell = FindWindowW(w!("Shell_TrayWnd"), None).unwrap();
            let rebar = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None).unwrap();
            let buttons = FindWindowExW(Some(rebar), None, w!("MSTaskSwWClass"), None).unwrap();
            assert!(
                FindWindowExW(Some(rebar), None, w!("TrafficMonitorRs.Taskbar.v1"), None).is_err()
            );
            let mut parent_rect = windows::Win32::Foundation::RECT::default();
            let mut buttons_rect = windows::Win32::Foundation::RECT::default();
            GetWindowRect(rebar, &raw mut parent_rect).unwrap();
            GetWindowRect(buttons, &raw mut buttons_rect).unwrap();
            assert_eq!(buttons_rect.right, parent_rect.right);
        }
    }
    // SAFETY: the thread ID belongs to the live fixture; this stops only its message loop.
    unsafe { PostThreadMessageW(shell_thread, WM_QUIT, WPARAM(0), LPARAM(0)).unwrap() };
    shell.join().unwrap();
    let log = log_text(&root.join("logs"));
    if exercise_import {
        let imported = log
            .lines()
            .find(|line| line.contains("module=host_settings operation=import "))
            .unwrap();
        assert!(
            imported.contains("level=INFO") && imported.contains("result=completed "),
            "{imported}"
        );
        assert_eq!(
            traffic_monitor_rs::display_settings::SettingsStore::new(&data)
                .load()
                .unwrap()
                .settings
                .refresh_ms(),
            500
        );
        assert_eq!(fs::read(source).unwrap(), source_bytes);
    }
    if fail_exit_marker {
        assert!(
            result
                .as_ref()
                .err()
                .is_some_and(|error| error.downcast_ref::<std::io::Error>().is_some()),
            "failed exit persistence must remain an error: {result:?}\n{log}"
        );
        assert!(root.join("last-desktop-run").is_dir());
    } else {
        if exercise_floating {
            assert!(
                result.as_ref().err().is_some_and(|error| error
                    .to_string()
                    .contains("floating_settings: 当前悬浮窗已生效，但未能保存到")),
                "{result:?}\n{log}"
            );
            assert!(
                log.contains("operation=floating_settings event=floating_settings result=failed")
            );
        } else {
            assert!(
                result.is_ok(),
                "Menu Exit after recovery returned {result:?}\n{log}"
            );
        }
        if !exercise_floating {
            assert!(
                fs::read_to_string(root.join("last-desktop-run"))
                    .unwrap()
                    .starts_with("normal ")
            );
        }
    }
    assert!(log.contains("operation=tray_tooltip "), "{log}");
    assert!(log.contains("operation=tray_recovery "), "{log}");
    assert!(
        log.contains(if session_ending {
            "operation=session_ending "
        } else {
            "operation=exit_requested "
        }),
        "{log}"
    );
    assert!(log.contains("result=stop_requested "), "{log}");
    if exercise_floating {
        assert!(
            log.contains("operation=run event=run result=failed"),
            "{log}"
        );
    } else {
        assert!(log.contains("operation=normal_exit "), "{log}");
    }
    if retry_phase.as_deref() == Some("failed") {
        assert!(
            !traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
                .path()
                .exists(),
            "DPI and normal shutdown must not persist defaults over a pending retained activation"
        );
        fs::remove_file(receipt_blocker).unwrap();
    } else if retry_phase.as_deref() == Some("retry") {
        let settings = traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
            .load()
            .unwrap();
        assert!(
            !settings.visible
                && settings.locked
                && settings.click_through
                && !settings.taskbar_visible
        );
    } else if matches!(retry_phase.as_deref(), Some("choice" | "preserve")) {
        let settings = traffic_monitor_rs::floating::FloatingSettingsStore::new(&root)
            .load()
            .unwrap();
        assert!(
            settings.visible
                && !settings.locked
                && !settings.click_through
                && settings.taskbar_visible
        );
        assert_eq!(settings.position, Some((300, 400)));
        if retry_phase.as_deref() == Some("choice") {
            fs::remove_file(receipt_blocker).unwrap();
        }
    } else {
        fs::remove_dir_all(root).unwrap();
    }
}
