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
        window.show();
        let hwnd = FindWindowW(w!("TrafficMonitorRs.TaskbarAppearance.v1"), None).unwrap();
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
        SendMessageW(hwnd, WM_CLOSE, None, None);
        window.show();
        assert_eq!(AppearanceStore::new(&root).load().unwrap().font.points, 16);
        drop(window);
        DestroyWindow(owner).unwrap();
    }
    fs::remove_dir_all(root).unwrap();
}
