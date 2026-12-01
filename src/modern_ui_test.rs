//! Opt-in lifecycle fixture. All windows belong to a private desktop and use in-memory settings.
#![allow(unsafe_code, reason = "isolated WinUI lifecycle fixture")]
use super::*;
use std::time::Instant;
use windows::{
    Win32::{
        Foundation::HWND,
        System::StationsAndDesktops::{
            CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop,
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, FindWindowW, IsWindowVisible, PostMessageW,
            WINDOW_EX_STYLE, WM_CLOSE, WS_OVERLAPPEDWINDOW,
        },
    },
    core::w,
};

pub(super) fn snapshot() -> Snapshot {
    Snapshot {
        display: DisplaySettings::default(),
        floating: FloatingSettings::default(),
        metrics: vec![
            (tr("上传").into(), "12.4 KiB/s".into()),
            (tr("下载").into(), "3.8 MiB/s".into()),
            (tr("CPU").into(), "8.2%".into()),
            (tr("内存").into(), "42%".into()),
        ],
        networks: vec![(
            NetworkSelection::Automatic,
            tr("自动选择（优先 IPv4 外网路由）").into(),
        )],
        network: NetworkSelection::Automatic,
        gpus: vec![DeviceChoice {
            key: None,
            session: None,
            label: tr("自动：全部硬件 GPU").into(),
        }],
        disks: vec![DeviceChoice {
            key: None,
            session: None,
            label: tr("全部物理磁盘").into(),
        }],
        collection: false,
        debug: false,
        gpu_session: None,
        taskbars: vec![(
            traffic_monitor_rs::taskbar_target::TaskbarTargetPreference::Primary,
            tr("主显示器").into(),
        )],
    }
}

fn wait_until(ui: &ModernUi, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        for action in ui.actions() {
            match action {
                Action::Close => ui.hide(),
                Action::Failed(error) => panic!("WinUI startup failed: {error}"),
                Action::Save(..) => panic!("opening or navigating settings must never save"),
                _ => {}
            }
        }
        if condition() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "WinUI lifecycle deadline exceeded"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "explicit native WinUI fixture on an invisible private desktop"]
fn close_to_tray_reopen_and_shutdown() {
    // Self-contained harnesses need their staged DLLs beside the executable. Default builds
    // deliberately run here without private DLLs and bootstrap the installed framework.
    let executable = std::env::current_exe().unwrap();
    if cfg!(feature = "self-contained")
        && !executable
            .parent()
            .unwrap()
            .join("Microsoft.WindowsAppRuntime.dll")
            .is_file()
    {
        let runtime = executable
            .ancestors()
            .find(|path| path.join("Microsoft.WindowsAppRuntime.dll").is_file())
            .expect("staged Reactor runtime");
        let staged = runtime.join(format!("winui-lifecycle-{}.exe", std::process::id()));
        std::fs::copy(&executable, &staged).unwrap();
        let result = std::process::Command::new(&staged)
            .args([
                "--exact",
                "desktop::modern_ui::native_tests::close_to_tray_reopen_and_shutdown",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .output()
            .unwrap();
        std::fs::remove_file(staged).unwrap();
        println!("{}", String::from_utf8_lossy(&result.stdout));
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        return;
    }
    // SAFETY: the test thread has no windows; the private desktop is never made interactive.
    unsafe {
        let previous = HDESK(native::test_desktop() as *mut _);
        let name: Vec<_> = format!("TrafficMonitor.WinUI.{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let desktop = CreateDesktopW(
            windows::core::PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x1ff,
            None,
        )
        .unwrap();
        SetThreadDesktop(desktop).unwrap();
        let controller = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("WinUI fixture controller"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            100,
            100,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        if let Ok(language) = std::env::var("TM_WINUI_SMOKE_LANGUAGE") {
            use traffic_monitor_rs::localization::{Catalog, LanguageSession, LanguageStore};
            let root =
                std::env::temp_dir().join(format!("tm-winui-language-{}", std::process::id()));
            assert!(!root.exists());
            let session = LanguageSession::start(&LanguageStore::new(&root), &language).unwrap();
            assert!(Catalog::new(&language).lookup("概览").fallback.is_none());
            traffic_monitor_rs::localization::initialize(session).unwrap();
        }
        let ui = ModernUi::start(snapshot(), controller.0 as isize, true).unwrap();
        let find = || FindWindowW(None, w!("TrafficMonitor")).unwrap_or_default();
        wait_until(&ui, || {
            let hwnd = find();
            hwnd != HWND::default() && IsWindowVisible(hwnd).as_bool()
        });
        let window = find();
        use windows::Win32::{
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoUninitialize,
            },
            UI::Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationScrollPattern, TreeScope_Descendants,
                UIA_ScrollPatternId,
            },
        };
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).unwrap();
        if let Some(directory) = std::env::var_os("TM_WINUI_CAPTURE_DIR") {
            let directory = std::path::PathBuf::from(directory);
            std::fs::create_dir_all(&directory).unwrap();
            for page in [
                "overview", "floating", "taskbar", "general", "process", "about",
            ] {
                ui.events.send(Event::Page(page.into())).unwrap();
                thread::sleep(Duration::from_millis(500));
                wait_until(&ui, || IsWindowVisible(window).as_bool());
                capture(window, &directory.join(format!("{page}.bmp")));
                let root = automation.ElementFromHandle(window).unwrap();
                let descendants = root
                    .FindAll(
                        TreeScope_Descendants,
                        &automation.CreateTrueCondition().unwrap(),
                    )
                    .unwrap();
                let scroller = (0..descendants.Length().unwrap())
                    .map(|index| descendants.GetElement(index).unwrap())
                    .find(|element| {
                        element
                            .CurrentAutomationId()
                            .is_ok_and(|id| id.to_string() == "settings-scroller")
                    })
                    .expect("settings scroll viewer is accessible");
                let pattern: IUIAutomationScrollPattern =
                    scroller.GetCurrentPatternAs(UIA_ScrollPatternId).unwrap();
                if pattern.CurrentVerticallyScrollable().unwrap().as_bool() {
                    pattern.SetScrollPercent(-1.0, 100.0).unwrap();
                    wait_until(&ui, || {
                        pattern.CurrentVerticalScrollPercent().unwrap() > 99.0
                    });
                    println!("{page}: reached bottom of settings content");
                    capture(window, &directory.join(format!("{page}-bottom.bmp")));
                }
            }
            windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
                window,
                None,
                0,
                0,
                840,
                620,
                windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                    | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            )
            .unwrap();
            ui.events.send(Event::Page("general".into())).unwrap();
            thread::sleep(Duration::from_millis(500));
            capture(window, &directory.join("general-narrow.bmp"));
        }
        // Exercise actual WinUI automation -> typed messages -> persisted settings -> acknowledgment.
        use windows::Win32::UI::Accessibility::{
            IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
            IUIAutomationRangeValuePattern, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
            UIA_RangeValuePatternId,
        };
        ui.events.send(Event::Page("taskbar".into())).unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "display-order").is_some()
        });
        let expander = find_automation(&automation, window, "display-order").unwrap();
        let expand: IUIAutomationExpandCollapsePattern = expander
            .GetCurrentPatternAs(UIA_ExpandCollapsePatternId)
            .unwrap();
        expand.Expand().unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "move-down-0").is_some()
        });
        let root = automation.ElementFromHandle(window).unwrap();
        let elements = root
            .FindAll(
                TreeScope_Descendants,
                &automation.CreateTrueCondition().unwrap(),
            )
            .unwrap();
        for index in 0..elements.Length().unwrap() {
            let label = elements
                .GetElement(index)
                .unwrap()
                .CurrentName()
                .unwrap()
                .to_string();
            assert!(
                !label.contains("缺少界面文字"),
                "empty optional row description must not become fallback text"
            );
        }
        if let Some(directory) = std::env::var_os("TM_WINUI_CAPTURE_DIR") {
            let scroller = find_automation(&automation, window, "settings-scroller").unwrap();
            let pattern: IUIAutomationScrollPattern =
                scroller.GetCurrentPatternAs(UIA_ScrollPatternId).unwrap();
            pattern.SetScrollPercent(-1.0, 45.0).unwrap();
            thread::sleep(Duration::from_millis(800));
            capture(
                window,
                &std::path::PathBuf::from(directory).join("taskbar-order-expanded.bmp"),
            );
        }
        let down = find_automation(&automation, window, "move-down-0").unwrap();
        let invoke: IUIAutomationInvokePattern =
            down.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
        invoke.Invoke().unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
        });
        ui.events.send(Event::Page("general".into())).unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "refresh-interval").is_some()
        });
        let interval = find_automation(&automation, window, "refresh-interval").unwrap();
        let range: IUIAutomationRangeValuePattern = interval
            .GetCurrentPatternAs(UIA_RangeValuePatternId)
            .unwrap();
        range.SetValue(750.0).unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
        });
        let button = find_automation(&automation, window, "apply-settings").unwrap();
        let invoke: IUIAutomationInvokePattern =
            button.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
        invoke.Invoke().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let (candidate, session) = 'saved: loop {
            for action in ui.actions() {
                match action {
                    Action::Save(candidate, session) => break 'saved (candidate, session),
                    Action::Failed(error) => panic!("WinUI failed: {error}"),
                    _ => {}
                }
            }
            assert!(Instant::now() < deadline, "no save command from WinUI");
            thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(candidate.refresh_ms(), 750);
        let mut expected_items = snapshot().display.items().to_vec();
        expected_items.swap(0, 1);
        assert_eq!(candidate.items(), expected_items);
        let data_root =
            std::env::temp_dir().join(format!("tm-winui-settings-{}", std::process::id()));
        assert!(!data_root.exists());
        let data = traffic_monitor_rs::user_data::UserData::open_at(&data_root).unwrap();
        let store = traffic_monitor_rs::display_settings::SettingsStore::new(&data);
        store.save(&candidate).unwrap();
        assert_eq!(store.load().unwrap().settings, candidate);
        let mut updated = snapshot();
        updated.display = candidate.clone();
        updated.gpu_session = session.clone();
        ui.publish(updated);
        ui.saved(Ok((candidate, session)));
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .is_some_and(|button| !button.CurrentIsEnabled().unwrap().as_bool())
        });
        println!("WinUI edit/apply/save/readback acknowledgment passed");
        PostMessageW(
            Some(window),
            WM_CLOSE,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        )
        .unwrap();
        wait_until(&ui, || !IsWindowVisible(window).as_bool());
        assert!(ui.show());
        wait_until(&ui, || IsWindowVisible(window).as_bool());
        assert_eq!(find(), window, "reopen must reuse the WinUI window");
        assert!(
            !find_automation(&automation, window, "apply-settings")
                .unwrap()
                .CurrentIsEnabled()
                .unwrap()
                .as_bool()
        );
        drop(ui);
        assert_eq!(
            find(),
            HWND::default(),
            "shutdown must close the WinUI window"
        );
        DestroyWindow(controller).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
        std::fs::remove_file(store.path()).unwrap();
        std::fs::remove_dir(data_root.join("logs")).unwrap();
        std::fs::remove_dir(data_root).unwrap();
        drop(automation);
        CoUninitialize();
    }
}

unsafe fn find_automation(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
    id: &str,
) -> Option<windows::Win32::UI::Accessibility::IUIAutomationElement> {
    // SAFETY: only queries the fixture's own live private-desktop WinUI tree.
    unsafe {
        let root = automation.ElementFromHandle(window).ok()?;
        let elements = root
            .FindAll(
                windows::Win32::UI::Accessibility::TreeScope_Descendants,
                &automation.CreateTrueCondition().ok()?,
            )
            .ok()?;
        (0..elements.Length().ok()?)
            .filter_map(|index| elements.GetElement(index).ok())
            .find(|element| {
                element
                    .CurrentAutomationId()
                    .is_ok_and(|value| value.to_string() == id)
            })
    }
}

unsafe fn capture(window: HWND, path: &std::path::Path) {
    use windows::Win32::{
        Foundation::RECT,
        Graphics::Gdi::*,
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        UI::WindowsAndMessaging::GetClientRect,
    };
    // SAFETY: the fixture owns the live private-desktop window. The DIB has exactly width*height
    // initialized 32-bit pixels; bytes are copied before selecting out and releasing GDI objects.
    unsafe {
        let mut bounds = RECT::default();
        GetClientRect(window, &raw mut bounds).unwrap();
        let screen = GetDC(Some(window));
        let dc = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: bounds.right,
                biHeight: -bounds.bottom,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let bitmap = CreateDIBSection(
            Some(screen),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        )
        .unwrap();
        let previous = SelectObject(dc, bitmap.into());
        let printed = PrintWindow(window, dc, PRINT_WINDOW_FLAGS(3)).as_bool();
        let length = usize::try_from(bounds.right * bounds.bottom * 4).unwrap();
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec();
        SelectObject(dc, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(Some(window), screen);
        assert!(printed, "PrintWindow failed");
        let mut bmp = Vec::from(*b"BM");
        bmp.extend(u32::try_from(54 + length).unwrap().to_le_bytes());
        bmp.extend([0; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(bounds.right.to_le_bytes());
        bmp.extend((-bounds.bottom).to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(32u16.to_le_bytes());
        bmp.extend([0; 24]);
        bmp.extend(pixels);
        std::fs::write(path, bmp).unwrap();
    }
}
