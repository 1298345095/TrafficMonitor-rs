use traffic_monitor_rs::floating::{FloatingSettings, FloatingSettingsStore, fit_position};

#[test]
fn floating_preferences_survive_restart_and_removed_monitor_positions_are_reachable() {
    let root = std::env::temp_dir().join(format!("tm-floating-settings-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = FloatingSettingsStore::new(&root);
    let settings = FloatingSettings {
        visible: false,
        locked: true,
        click_through: true,
        hide_fullscreen: true,
        position: Some((9000, -4000)),
        ..Default::default()
    };
    store.save(&settings).unwrap();
    assert_eq!(store.load().unwrap(), settings);
    assert_eq!(
        fit_position((9000, -4000), (300, 100), (0, 0, 1920, 1040)),
        (1620, 0)
    );
    assert_eq!(
        fit_position((-1800, 500), (300, 100), (-1920, 0, 0, 1040)),
        (-1800, 500)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[allow(
    unsafe_code,
    clippy::too_many_lines,
    reason = "private invisible desktop exercises the native user boundary"
)]
fn native_floating_view_preserves_content_and_recovers_from_hidden_and_mouse_through() {
    use traffic_monitor_rs::{display_settings::DisplaySettings, floating::FloatingWindow};
    use windows::{
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
            UI::WindowsAndMessaging::*,
        },
        core::{PCWSTR, w},
    };
    if std::env::var_os("TM_FLOATING_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_floating_view_preserves_content_and_recovers_from_hidden_and_mouse_through",
                "--test-threads=1",
            ])
            .env("TM_FLOATING_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    // SAFETY: the fresh child has no windows, and never switches the input desktop.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Floating.Test.{}", std::process::id())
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
        let parent = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("floating fixture"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let content = DisplaySettings::default().content(None);
        let view =
            FloatingWindow::create(parent, FloatingSettings::default(), content.clone()).unwrap();
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        let mut text = [0u16; 512];
        let count = GetWindowTextW(view.hwnd(), &mut text);
        assert_eq!(
            String::from_utf16_lossy(&text[..usize::try_from(count).unwrap()]),
            content.text()
        );
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTCAPTION).unwrap()
        );
        let mut settings = view.settings();
        settings.locked = true;
        settings.click_through = true;
        settings.hide_fullscreen = true;
        view.apply(settings).unwrap();
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTCLIENT).unwrap()
        );
        assert_ne!(
            u32::from_ne_bytes(GetWindowLongW(view.hwnd(), GWL_EXSTYLE).to_ne_bytes())
                & WS_EX_TRANSPARENT.0,
            0
        );
        view.observe_fullscreen(true);
        assert!(!IsWindowVisible(view.hwnd()).as_bool());
        view.observe_fullscreen(false);
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        let mut settings = view.settings();
        settings.visible = false;
        view.apply(settings).unwrap();
        view.observe_fullscreen(false);
        assert!(!IsWindowVisible(view.hwnd()).as_bool());
        view.recover().unwrap();
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        assert!(!view.settings().click_through);
        assert!(!view.settings().locked);
        SetWindowPos(
            view.hwnd(),
            None,
            180,
            240,
            0,
            0,
            SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .unwrap();
        SendMessageW(view.hwnd(), WM_EXITSIZEMOVE, None, None);
        assert_eq!(view.settings().position, Some((180, 240)));
        let mut s = view.settings();
        s.always_on_top = false;
        view.apply(s).unwrap();
        view.observe_fullscreen(true);
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        assert_eq!(
            u32::from_ne_bytes(GetWindowLongW(view.hwnd(), GWL_EXSTYLE).to_ne_bytes())
                & WS_EX_TOPMOST.0,
            0
        );
        assert_eq!(
            SendMessageW(view.hwnd(), WM_NCHITTEST, None, None).0,
            isize::try_from(HTCAPTION).unwrap()
        );
        let suggested = windows::Win32::Foundation::RECT {
            left: 90000,
            top: -90000,
            right: 90500,
            bottom: -89700,
        };
        SendMessageW(
            view.hwnd(),
            WM_DPICHANGED,
            Some(WPARAM(144)),
            Some(LPARAM((&raw const suggested) as isize)),
        );
        assert_eq!(view.settings().dpi, 144);
        let mut rect = windows::Win32::Foundation::RECT::default();
        GetWindowRect(view.hwnd(), &raw mut rect).unwrap();
        assert!(rect.left < 90000 && rect.top >= 0);
        SendMessageW(view.hwnd(), WM_CLOSE, None, None);
        assert!(IsWindow(view.hwnd().into()).as_bool());
        assert!(IsWindow(parent.into()).as_bool());
        drop(view);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
    }
}

#[test]
fn maximized_work_area_and_other_monitor_do_not_count_as_fullscreen() {
    use traffic_monitor_rs::floating::foreground_covers_monitor;
    use windows::Win32::Foundation::RECT;
    let monitor = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    assert!(foreground_covers_monitor(monitor, monitor));
    assert!(!foreground_covers_monitor(
        RECT {
            bottom: 1040,
            ..monitor
        },
        monitor
    ));
    assert!(!foreground_covers_monitor(
        RECT {
            left: 1920,
            right: 3840,
            ..monitor
        },
        monitor
    ));
}
