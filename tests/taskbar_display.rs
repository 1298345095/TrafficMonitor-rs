#![allow(
    unsafe_code,
    reason = "native test fixture on an isolated, invisible desktop"
)]

use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    taskbar::{
        TASKBAR_MENU_MESSAGE, TASKBAR_OPEN_MESSAGE, TASKBAR_PROCESS_MESSAGE, TaskbarDisplay,
    },
};

fn memory_content(memory: MemoryReading) -> traffic_monitor_rs::display_settings::DisplayContent {
    let settings = DisplaySettings::new(
        vec![MonitorItem::Memory],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    settings.content(Some(&BaseSnapshot {
        measured_traffic: None,
        interface_session_traffic: vec![],
        network: Reading::Sampling,
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory,
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    }))
}

#[test]
fn process_rows_and_ranking_area_double_clicks_never_post_a_host_shortcut() {
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display =
            TaskbarDisplay::attach(host.root, settings.content(None).with_ranking_area(100))
                .unwrap();
        let status = display.status().unwrap();
        // SAFETY: these messages target only fixture-owned windows on the invisible desktop.
        unsafe {
            for view in [status.window, display.ranking_area().unwrap()] {
                SendMessageW(
                    view,
                    WM_LBUTTONDBLCLK,
                    Some(WPARAM(0)),
                    Some(LPARAM(1 | (1 << 16))),
                );
                let mut message = MSG::default();
                assert!(
                    !PeekMessageW(
                        &raw mut message,
                        Some(host.root),
                        TASKBAR_OPEN_MESSAGE,
                        TASKBAR_OPEN_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
            }
        }
        display.detach().unwrap();
    });
}

#[test]
fn all_monitor_items_fit_without_panicking_when_frequency_adds_a_third_column() {
    on_host(|host| {
        let original = host.buttons_rect();
        let four =
            TaskbarDisplay::attach(host.root, DisplaySettings::default().content(None)).unwrap();
        let four_bounds = four.status().unwrap().view;
        four.detach().unwrap();
        let settings = DisplaySettings::new(
            vec![
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
                MonitorItem::CpuFrequency,
            ],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let display = TaskbarDisplay::attach(host.root, settings.content(None)).unwrap();
        let status = display.status().unwrap();
        assert_eq!(
            status.text,
            "上传 采样中    下载 采样中    CPU 采样中    内存 不可用    CPU频率 采样中"
        );
        assert!(status.view.left >= original.left);
        assert!(status.view.right - status.view.left > four_bounds.right - four_bounds.left + 80);
        assert_eq!(status.view.right, original.right);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn appearance_font_is_used_for_native_measurement_update_and_recovery() {
    use traffic_monitor_rs::taskbar_appearance::{Appearance, ThemeState};
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        appearance.font.face = "Consolas".into();
        let small = appearance.content(settings.content(None), None, 1, ThemeState::default());
        let mut display = TaskbarDisplay::attach(host.root, small.clone()).unwrap();
        let small_width =
            display.status().unwrap().view.right - display.status().unwrap().view.left;
        appearance.font.points = 18;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let large = display.status().unwrap();
        assert!(
            large.view.right - large.view.left > small_width + 30,
            "same-DPI font changes must use the new font when measuring the reservation"
        );
        // SAFETY: destroy only the fixture's own monitor child, never Explorer.
        unsafe {
            DestroyWindow(large.window).unwrap();
        }
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view, large.view);
        display.update(small).unwrap();
        display.reconcile().unwrap();
        assert_eq!(
            display.status().unwrap().view.right - display.status().unwrap().view.left,
            small_width
        );
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn appearance_reflows_long_labels_and_digits_without_reserving_runtime_process_names() {
    use traffic_monitor_rs::{
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::Cpu, MonitorItem::Memory],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut appearance = Appearance::default();
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(settings.content(None), None, 1, ThemeState::default()),
        )
        .unwrap();
        let first = display.status().unwrap().view;
        appearance.item_mut(MonitorItem::Cpu).label = Some("long custom CPU label: ".repeat(2));
        appearance.layout.horizontal = true;
        appearance.layout.digits = 7;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let wide = display.status().unwrap().view;
        let text = display.status().unwrap().text;
        assert!(wide.right - wide.left > first.right - first.left + 100);
        assert_eq!(
            display.reconcile().unwrap(),
            traffic_monitor_rs::taskbar::ReconcileOutcome::Unchanged
        );
        appearance.layout.digits = 3;
        display
            .update(appearance.content(settings.content(None), None, 1, ThemeState::default()))
            .unwrap();
        display.reconcile().unwrap();
        let narrow = display.status().unwrap().view;
        assert!(narrow.right - narrow.left <= wide.right - wide.left);
        assert_eq!(display.status().unwrap().text, text);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let appearance = Appearance::default();
        let mut ranking = ProcessRanking::default();
        let mut snapshot = ProcessSnapshot {
            session_id: 320,
            sequence: 1,
            interval_ns: 1_000_000_000,
            state: CaptureState::Available,
            processes: vec![ProcessTraffic {
                identity: ProcessIdentity {
                    pid: 42,
                    started_at_100ns: Some(100),
                    name: "short.exe".into(),
                },
                upload_bytes: 1024,
                download_bytes: 0,
            }],
            ..ProcessSnapshot::idle()
        };
        ranking.observe(Some(&snapshot));
        let mut display = TaskbarDisplay::attach(
            host.root,
            appearance.content(
                settings.content_with_processes(None, &ranking, true),
                None,
                2,
                ThemeState::default(),
            ),
        )
        .unwrap();
        let before = display.status().unwrap().view;
        snapshot.sequence = 2;
        snapshot.processes[0].identity.name = "long-runtime-name-without-spaces-".repeat(20);
        ranking.observe(Some(&snapshot));
        display
            .update(appearance.content(
                settings.content_with_processes(None, &ranking, true),
                None,
                3,
                ThemeState::default(),
            ))
            .unwrap();
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view, before);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}

#[test]
fn total_and_today_reach_both_native_views_without_sampling_or_owning_history() {
    use traffic_monitor_rs::{
        floating::{FloatingSettings, FloatingWindow},
        monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
        taskbar_appearance::{Appearance, ThemeState},
    };
    on_host(|host| {
        let original = host.buttons_rect();
        let settings = DisplaySettings::new(
            vec![MonitorItem::TotalSpeed, MonitorItem::TodayTraffic],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut snapshot = BaseSnapshot {
            network: Reading::Available(NetworkRate {
                upload_bytes_per_second: 1024.0,
                download_bytes_per_second: 3072.0,
            }),
            measured_traffic: None,
            interface_session_traffic: vec![],
            cpu_percent: Reading::Sampling,
            gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
            disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
            cpu_frequency_ghz: Reading::Sampling,
            memory: MemoryReading::Unavailable { error_code: 0 },
            interfaces: vec![],
            selection: NetworkSelection::Automatic,
            effective_interfaces: vec![],
            interval: None,
        };
        let content = Appearance::default().content(
            settings
                .content(Some(&snapshot))
                .with_today_traffic(Some(1_048_576)),
            Some(&snapshot),
            1,
            ThemeState::default(),
        );
        let expected = content.text();
        let taskbar = TaskbarDisplay::attach(host.root, content.clone()).unwrap();
        let floating =
            FloatingWindow::create(host.root, FloatingSettings::default(), content).unwrap();
        let window_text = |hwnd| {
            let mut buffer = [0u16; 512];
            // SAFETY: the fixture owns this live HWND on this thread and supplies an
            // initialized, bounded UTF-16 buffer for the synchronous copy.
            let length = unsafe {
                windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buffer)
            };
            String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap()])
        };
        assert_eq!(taskbar.status().unwrap().text, expected);
        assert_eq!(window_text(floating.hwnd()), expected);
        snapshot.network = Reading::Unavailable("fixture gap".into());
        let gap = settings.content(Some(&snapshot)).with_today_traffic(None);
        taskbar.update(gap.clone()).unwrap();
        floating.update(gap).unwrap();
        assert_eq!(
            taskbar.status().unwrap().text,
            "总网速 不可用    今日流量 不可用"
        );
        assert_eq!(
            window_text(floating.hwnd()),
            "总网速 不可用    今日流量 不可用"
        );
        taskbar.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
        drop(floating);
    });
}

#[test]
fn transparent_entry_reserves_configured_width_and_remains_clickable_without_process_rows() {
    on_host(|host| {
        let content = DisplaySettings::default().content(None);
        let display = TaskbarDisplay::attach(host.root, content.clone()).unwrap();
        let before = display.status().unwrap().view;
        display.detach().unwrap();
        let display = TaskbarDisplay::attach(host.root, content.with_ranking_area(100)).unwrap();
        let status = display.status().unwrap();
        let area = display.ranking_area().unwrap();
        let mut bounds = RECT::default();
        // SAFETY: both windows belong to this private desktop's fixture.
        unsafe {
            GetWindowRect(area, &raw mut bounds).unwrap();
        }
        assert_eq!(
            bounds.right - bounds.left,
            i32::try_from(status.dpi).unwrap() * 100 / 96
        );
        assert_eq!(bounds.left, status.view.right);
        assert_eq!(bounds.right, before.right);
        assert_eq!(host.buttons_rect().right, status.view.left);
        // Alpha 1 is visually transparent while retaining native layered hit testing.
        unsafe {
            let mut alpha = 0;
            GetLayeredWindowAttributes(area, None, Some(&raw mut alpha), None).unwrap();
            assert_eq!(alpha, 1);
            SendMessageW(area, WM_LBUTTONUP, None, Some(LPARAM(1)));
        }
        let mut message = MSG::default();
        assert!(
            unsafe {
                PeekMessageW(
                    &raw mut message,
                    Some(host.root),
                    TASKBAR_PROCESS_MESSAGE,
                    TASKBAR_PROCESS_MESSAGE,
                    PM_REMOVE,
                )
            }
            .as_bool()
        );
        assert_eq!(message.wParam.0, 2);
        display.detach().unwrap();
        assert!(!unsafe { IsWindow(Some(area)) }.as_bool());
    });
}

#[test]
fn chosen_content_changes_reserved_width_once_and_survives_child_recovery() {
    on_host(|host| {
        let original = host.buttons_rect();
        let cpu = DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut display = TaskbarDisplay::attach(host.root, cpu.content(None)).unwrap();
        let narrow = display.status().unwrap().view;
        let all = DisplaySettings::default();
        display.update(all.content(None)).unwrap();
        display.reconcile().unwrap();
        let wide = display.status().unwrap();
        assert!(wide.view.right - wide.view.left > narrow.right - narrow.left);
        assert_eq!(host.buttons_rect().right, wide.view.left);
        assert_eq!(wide.view.right, original.right);
        // SAFETY: this fixture owns the child window on its own invisible desktop.
        unsafe {
            DestroyWindow(wide.window).unwrap();
        }
        assert!(display.update(cpu.content(None)).is_err());
        display.reconcile().unwrap();
        let recovered = display.status().unwrap();
        assert_eq!(recovered.text, "CPU 采样中");
        assert_eq!(recovered.view, narrow);
        assert_eq!(host.buttons_rect().right, narrow.left);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), original);
    });
}
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop,
            },
            Threading::GetCurrentThreadId,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};

struct Host {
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
        // SAFETY: every fixture-owned window is destroyed here. The one-test child process then
        // exits; do not switch its thread back while native controls may retain helper windows.
        unsafe {
            if IsWindow(Some(self.root)).as_bool() {
                DestroyWindow(self.root).unwrap();
            }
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

fn rebuilt_windows() -> (HWND, HWND) {
    // SAFETY: these classes were registered by Host; all windows stay on its invisible desktop.
    unsafe {
        let root = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("Shell_TrayWnd"),
            w!("rebuilt"),
            WS_POPUP | WS_VISIBLE,
            100,
            200,
            1000,
            60,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("ReBarWindow32"),
            w!("rebuilt"),
            WS_CHILD | WS_VISIBLE,
            40,
            0,
            800,
            60,
            Some(root),
            None,
            None,
            None,
        )
        .unwrap();
        let buttons = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("MSTaskSwWClass"),
            w!("rebuilt"),
            WS_CHILD | WS_VISIBLE,
            2,
            0,
            798,
            60,
            Some(parent),
            None,
            None,
            None,
        )
        .unwrap();
        (root, buttons)
    }
}

#[test]
fn live_memory_is_a_child_inside_the_taskbar_reserved_region() {
    on_host(|host| {
        let before = host.buttons_rect();
        let display = TaskbarDisplay::attach(
            host.root,
            memory_content(MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            }),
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
            memory_content(MemoryReading::Available {
                used_bytes: 40,
                total_bytes: 100,
            }),
        )
        .unwrap();
        let reserved = host.buttons_rect();
        let original_view = display.status().unwrap().view;
        display
            .update(memory_content(MemoryReading::Available {
                used_bytes: 63,
                total_bytes: 100,
            }))
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 63%");
        display
            .update(memory_content(MemoryReading::Unavailable { error_code: 5 }))
            .unwrap();
        assert_eq!(display.status().unwrap().text, "内存 不可用");
        assert_eq!(host.buttons_rect(), reserved);
        assert_eq!(display.status().unwrap().view, original_view);
    });
}

#[test]
fn taskbar_mouse_actions_reach_the_existing_desktop_controller() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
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
fn process_rows_keep_width_for_long_names_and_post_the_clicked_direction() {
    use traffic_monitor_rs::{
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
    };
    on_host(|host| {
        let settings = DisplaySettings::new(
            vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let mut ranking = ProcessRanking::default();
        let mut snapshot = ProcessSnapshot::idle();
        snapshot.session_id = 1;
        snapshot.sequence = 1;
        snapshot.interval_ns = 1_000_000_000;
        snapshot.state = CaptureState::Available;
        snapshot.processes.push(ProcessTraffic {
            identity: ProcessIdentity {
                pid: 10,
                started_at_100ns: Some(1),
                name: "short.exe".into(),
            },
            upload_bytes: 4096,
            download_bytes: 8192,
        });
        ranking.observe(Some(&snapshot));
        let mut display = TaskbarDisplay::attach(
            host.root,
            settings.content_with_processes(None, &ranking, true),
        )
        .unwrap();
        let before = display.status().unwrap();
        snapshot.sequence = 2;
        snapshot.processes[0].identity.name =
            "非常长的进程名称-long-name-with-no-spaces-".repeat(15);
        ranking.observe(Some(&snapshot));
        display
            .update(settings.content_with_processes(None, &ranking, true))
            .unwrap();
        display.reconcile().unwrap();
        let after = display.status().unwrap();
        assert_eq!(
            before.view, after.view,
            "process names must not resize the taskbar"
        );
        // SAFETY: private desktop windows and stack message storage belong to this thread.
        unsafe {
            for (y, direction) in [(1, 0), ((after.view.bottom - after.view.top) / 2 + 1, 1)] {
                SendMessageW(
                    after.window,
                    WM_LBUTTONUP,
                    Some(WPARAM(0)),
                    Some(LPARAM((y << 16 | 1) as isize)),
                );
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(
                        &raw mut message,
                        Some(host.root),
                        TASKBAR_PROCESS_MESSAGE,
                        TASKBAR_PROCESS_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
                assert_eq!(message.wParam.0, direction);
            }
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
        let result = TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample()));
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
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), before);
        // SAFETY: IsWindow only queries existence of the handle formerly owned by the display.
        assert!(!unsafe { IsWindow(Some(view)).as_bool() });
    });
}

#[test]
fn layout_changes_keep_one_visible_region_without_repeated_width_loss() {
    on_host(|host| {
        let mut display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let initial = display.status().unwrap();
        // SAFETY: only the invisible fixture's parent and button windows are resized.
        unsafe {
            SetWindowPos(initial.parent, None, 40, 0, 600, 60, SWP_NOZORDER).unwrap();
            SetWindowPos(host.buttons, None, 2, 0, 598, 60, SWP_NOZORDER).unwrap();
        }
        display.reconcile().unwrap();
        let resized = display.status().unwrap();
        assert_eq!(resized.window, initial.window);
        assert_eq!(resized.view.right, 740);
        assert_eq!(host.buttons_rect().right, resized.view.left);
        for _ in 0..10 {
            display.reconcile().unwrap();
        }
        assert_eq!(display.status().unwrap().view, resized.view);
        // SAFETY: emulate a host move and notification-area shrink, with the button host still
        // carrying the previous reservation. Reconciliation must use the new parent bounds.
        unsafe {
            SetWindowPos(host.root, None, 500, 300, 1200, 60, SWP_NOZORDER).unwrap();
            SetWindowPos(initial.parent, None, 40, 0, 1000, 60, SWP_NOZORDER).unwrap();
        }
        display.reconcile().unwrap();
        assert_eq!(display.status().unwrap().view.right, 1540);
        assert_eq!(display.status().unwrap().view.top, 300);
        display.detach().unwrap();
        assert_eq!(host.buttons_rect().right, 1540);
    });
}

#[test]
fn repeated_taskbar_reconstruction_recovers_latest_contents_and_mouse_actions_once() {
    on_host(|host| {
        // SAFETY: a persistent controller, independent of the disposable shell hierarchy.
        let controller = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                w!("controller"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
            .unwrap()
        };
        let mut display =
            TaskbarDisplay::attach(controller, memory_content(MemoryReading::sample())).unwrap();
        let mut root = host.root;
        for (used, expected) in [(73, "内存 73%"), (42, "内存 42%"), (18, "内存 18%")] {
            // SAFETY: this destroys the isolated fixture hierarchy, including the owned child view.
            unsafe { DestroyWindow(root).unwrap() };
            assert!(display.reconcile().is_err());
            assert!(
                display
                    .update(memory_content(MemoryReading::Available {
                        used_bytes: used,
                        total_bytes: 100,
                    }))
                    .is_err()
            );
            let (rebuilt, buttons) = rebuilt_windows();
            display.reconcile().unwrap();
            let status = display.status().unwrap();
            assert_eq!(status.text, expected);
            assert_eq!(status.root, rebuilt);
            let mut reserved = RECT::default();
            // SAFETY: this is the new fixture-owned button window.
            unsafe { GetWindowRect(buttons, &raw mut reserved).unwrap() };
            for _ in 0..10 {
                display.reconcile().unwrap();
            }
            assert_eq!(display.status().unwrap().window, status.window);
            assert_eq!(display.status().unwrap().view.left, reserved.right);
            let mut views = 0;
            // SAFETY: enumerate only this fixture's real native children to detect duplicate views.
            unsafe {
                let mut child = GetWindow(status.parent, GW_CHILD).ok();
                while let Some(window) = child {
                    let mut name = [0_u16; 128];
                    let count = usize::try_from(GetClassNameW(window, &mut name)).unwrap();
                    if String::from_utf16_lossy(&name[..count]) == "TrafficMonitorRs.Taskbar.v1" {
                        views += 1;
                    }
                    child = GetWindow(window, GW_HWNDNEXT).ok();
                }
            }
            assert_eq!(views, 1);
            // SAFETY: the recovered child posts its native action to the still-live controller.
            unsafe {
                SendMessageW(
                    status.window,
                    WM_CONTEXTMENU,
                    Some(WPARAM(0)),
                    Some(LPARAM(0x0010_0020)),
                );
                let mut message = MSG::default();
                assert!(
                    PeekMessageW(
                        &raw mut message,
                        Some(controller),
                        TASKBAR_MENU_MESSAGE,
                        TASKBAR_MENU_MESSAGE,
                        PM_REMOVE
                    )
                    .as_bool()
                );
                assert_eq!(message.lParam.0, 0x0010_0020);
            }
            root = rebuilt;
        }
        display.detach().unwrap();
        // SAFETY: the display has released its controller reference and this fixture owns it.
        unsafe { DestroyWindow(controller).unwrap() };
        // SAFETY: only the reconstructed fixture hierarchy is destroyed.
        unsafe { DestroyWindow(root).unwrap() };
    });
}

#[test]
fn cleanup_does_not_restore_a_reservation_after_its_child_was_destroyed() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let status = display.status().unwrap();
        let reserved = host.buttons_rect();
        // SAFETY: emulate external destruction of just the owned view in the isolated fixture.
        unsafe { DestroyWindow(status.window).unwrap() };
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), reserved);
    });
}

#[test]
fn destroyed_view_reuses_the_existing_strip_and_latest_snapshot() {
    on_host(|host| {
        let before = host.buttons_rect();
        let mut display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        let reserved = host.buttons_rect();
        // SAFETY: destroy only this display's native child; its shell fixture stays alive.
        unsafe { DestroyWindow(view).unwrap() };
        assert!(
            display
                .update(memory_content(MemoryReading::Available {
                    used_bytes: 81,
                    total_bytes: 100,
                }))
                .is_err()
        );
        display.reconcile().unwrap();
        assert_eq!(host.buttons_rect(), reserved);
        assert_eq!(display.status().unwrap().text, "内存 81%");
        display.detach().unwrap();
        assert_eq!(host.buttons_rect(), before);
    });
}

#[test]
fn stale_generation_cleanup_leaves_a_rebuilt_hosts_buttons_untouched() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        // SAFETY: only the invisible fixture hierarchy is destroyed and rebuilt.
        unsafe { DestroyWindow(host.root).unwrap() };
        let (rebuilt, buttons) = rebuilt_windows();
        display.detach().unwrap();
        let mut actual = RECT::default();
        // SAFETY: read the newly created fixture's button host, then destroy that hierarchy.
        unsafe {
            GetWindowRect(buttons, &raw mut actual).unwrap();
            DestroyWindow(rebuilt).unwrap();
        }
        assert_eq!(actual.left, 142);
        assert_eq!(actual.right, 940);
    });
}

#[test]
fn reparented_owned_child_is_destroyed_without_restoring_its_previous_host() {
    on_host(|host| {
        let display =
            TaskbarDisplay::attach(host.root, memory_content(MemoryReading::sample())).unwrap();
        let view = display.status().unwrap().window;
        let reserved = host.buttons_rect();
        // SAFETY: both parents are on this fixture desktop; no real Explorer state is changed.
        unsafe { SetParent(view, Some(host.root)).unwrap() };
        display.detach().unwrap();
        // SAFETY: query existence only, without dispatching messages to the former child.
        assert!(!unsafe { IsWindow(Some(view)).as_bool() });
        assert_eq!(host.buttons_rect(), reserved);
    });
}
