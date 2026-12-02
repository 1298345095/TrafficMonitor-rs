#![allow(
    unsafe_code,
    reason = "native settings fixture uses an isolated non-input desktop"
)]
#[path = "../src/taskbar_appearance_window.rs"]
#[allow(
    dead_code,
    reason = "isolated editor fixture constructs directly; desktop owns open/navigation/refresh integration"
)]
mod taskbar_appearance_window;
use std::{cell::RefCell, fs, rc::Rc};
use traffic_monitor_rs::taskbar_appearance::{Appearance, AppearanceStore};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        System::StationsAndDesktops::{CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop},
        UI::WindowsAndMessaging::*,
    },
    core::{PCWSTR, w},
};
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private native dialog exercises preview, validation, save failure and retry before cleanup"
)]
fn native_appearance_applies_and_reopens_without_resetting_other_preferences() {
    if std::env::var_os("TM_APPEARANCE_CHILD").is_none() {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "native_appearance_applies_and_reopens_without_resetting_other_preferences",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("TM_APPEARANCE_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-appearance-window-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let model = Rc::new(RefCell::new(Appearance::default()));
    model.borrow_mut().colors.items[0] = [0x11_22_33, 0x33_44_55];
    // SAFETY: private desktop and all HWNDs are owned by this disposable child process.
    unsafe {
        let name: Vec<_> = format!("TrafficMonitor.Appearance.Test.{}", std::process::id())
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
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("private appearance owner"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            1100,
            800,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let window = taskbar_appearance_window::AppearanceWindow::create(
            owner,
            root.clone(),
            Rc::clone(&model),
        )
        .unwrap();
        assert_eq!(
            window.preview_commits_for_test(),
            0,
            "hidden editor must defer GPU work"
        );
        window.show();
        assert!(
            window.preview_commits_for_test() > 0,
            "show must prepare a GPU frame"
        );
        let hwnd = FindWindowW(w!("TrafficMonitorRs.TaskbarAppearance.v1"), None).unwrap();
        let preview = GetDlgItem(Some(hwnd), 32093).unwrap();
        let mut class = [0u16; 80];
        let class_len = GetClassNameW(preview, &mut class);
        assert_eq!(
            String::from_utf16_lossy(&class[..usize::try_from(class_len).unwrap()]),
            "TrafficMonitorRs.TaskbarPreview.v1"
        );
        assert!(
            GetWindowLongPtrW(preview, GWL_STYLE) & isize::try_from(WS_DISABLED.0).unwrap() != 0,
            "the preview must not intercept settings input"
        );
        assert_ne!(
            GetWindowLongPtrW(preview, GWL_EXSTYLE)
                & isize::try_from(WS_EX_NOREDIRECTIONBITMAP.0).unwrap(),
            0
        );
        assert_eq!(
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE)
                & isize::try_from(WS_EX_NOREDIRECTIONBITMAP.0).unwrap(),
            0
        );
        assert_ne!(
            GetWindowLongPtrW(hwnd, GWL_STYLE) & isize::try_from(WS_CLIPCHILDREN.0).unwrap(),
            0
        );
        let previous = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let dpi = i32::try_from(windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96)).unwrap();
        let mut bounds = windows::Win32::Foundation::RECT::default();
        GetWindowRect(preview, &raw mut bounds).unwrap();
        let mut points = [
            windows::Win32::Foundation::POINT {
                x: bounds.left,
                y: bounds.top,
            },
            windows::Win32::Foundation::POINT {
                x: bounds.right,
                y: bounds.bottom,
            },
        ];
        windows::Win32::Graphics::Gdi::MapWindowPoints(None, Some(hwnd), &mut points);
        assert_eq!(
            (points[0].x, points[0].y, points[1].x, points[1].y),
            (
                12 * dpi / 96,
                466 * dpi / 96,
                970 * dpi / 96,
                590 * dpi / 96
            )
        );
        windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(previous);
        let first_commit = window.preview_commits_for_test();
        SetWindowTextW(GetDlgItem(Some(hwnd), 32000).unwrap(), w!("Consolas")).unwrap();
        SetWindowTextW(GetDlgItem(Some(hwnd), 32001).unwrap(), w!("14")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(32090)), Some(LPARAM(0)));
        assert_eq!(
            (
                model.borrow().font.face.as_str(),
                model.borrow().font.points
            ),
            ("Consolas", 14)
        );
        assert_eq!(AppearanceStore::new(&root).load().unwrap(), *model.borrow());
        assert_eq!(model.borrow().colors.items[0], [0x11_22_33, 0x33_44_55]);
        assert!(
            window.preview_commits_for_test() > first_commit,
            "valid font edits must reach the GPU child"
        );
        SetWindowTextW(GetDlgItem(Some(hwnd), 32001).unwrap(), w!("4")).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(32090)), Some(LPARAM(0)));
        assert_eq!(model.borrow().font.points, 14);
        SetWindowTextW(GetDlgItem(Some(hwnd), 32001).unwrap(), w!("16")).unwrap();
        assert_eq!(
            model.borrow().font.points,
            14,
            "editing only previews until Apply"
        );
        let temporary = AppearanceStore::new(&root)
            .path()
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temporary, b"foreign temp must be retained").unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(32090)), Some(LPARAM(0)));
        assert_eq!(model.borrow().font.points, 14);
        assert_eq!(AppearanceStore::new(&root).load().unwrap().font.points, 14);
        assert_eq!(
            fs::read(&temporary).unwrap(),
            b"foreign temp must be retained"
        );
        fs::remove_file(temporary).unwrap();
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(32090)), Some(LPARAM(0)));
        assert_eq!(model.borrow().font.points, 16);
        let saved_before_preset = model.borrow().clone();
        let before_preset = window.preview_commits_for_test();
        SendMessageW(
            GetDlgItem(Some(hwnd), 32020).unwrap(),
            CB_SETCURSEL,
            Some(WPARAM(3)),
            None,
        );
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(32021)), None);
        assert!(
            window.preview_commits_for_test() > before_preset,
            "loading a preset must repaint the GPU preview"
        );
        assert_eq!(
            *model.borrow(),
            saved_before_preset,
            "preset preview must not publish saved settings"
        );
        assert_eq!(
            AppearanceStore::new(&root).load().unwrap(),
            saved_before_preset
        );
        window.set_settings();
        SendMessageW(hwnd, WM_CLOSE, None, None);
        let hidden_commits = window.preview_commits_for_test();
        window.refresh(
            &traffic_monitor_rs::display_settings::DisplaySettings::default(),
            None,
            Some(1024),
            2,
            traffic_monitor_rs::taskbar_appearance::ThemeState::default(),
        );
        assert_eq!(window.preview_commits_for_test(), hidden_commits);
        window.show();
        assert!(window.preview_commits_for_test() > hidden_commits);
        assert_eq!(
            GetDlgItem(Some(hwnd), 32093).unwrap(),
            preview,
            "reopening must retain the same preview owner"
        );
        assert_eq!(AppearanceStore::new(&root).load().unwrap().font.points, 16);
        drop(window);
        assert!(
            !IsWindow(Some(preview)).as_bool(),
            "editor teardown destroys the GPU child"
        );
        DestroyWindow(owner).unwrap();
    }
    fs::remove_dir_all(root).unwrap();
}
