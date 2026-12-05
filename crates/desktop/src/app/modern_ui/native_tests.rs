//! Opt-in lifecycle fixture. All windows belong to a private desktop and use in-memory settings.
#![allow(unsafe_code, reason = "isolated WinUI lifecycle fixture")]
use std::fmt::Write as _;

use super::super::ui_protocol::Reply;
use super::{Action, DeviceChoice, HoverAction, ModernUi, Snapshot, dialogs, native};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use traffic_monitor_rs::{
    display_settings::DisplaySettings,
    floating::FloatingSettings,
    localization::{LanguageStore, text as tr},
    monitor::{CpuUsageMethod, NetworkSelection},
    ranking_interactions::RankingTarget,
};
use windows::Win32::{
    Foundation::HWND,
    System::StationsAndDesktops::{
        CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, HDESK, SetThreadDesktop,
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, FindWindowW, IsWindowVisible, PostMessageW,
        WINDOW_EX_STYLE, WM_CLOSE, WS_OVERLAPPEDWINDOW,
    },
};
use windows_strings::w;

fn process_fixture() -> Arc<traffic_monitor_rs::process_monitor::ProcessMonitorView> {
    use traffic_monitor_rs::{
        process_details::ProcessDetailsModel, process_monitor::*, process_ranking::ProcessRanking,
    };
    let identities = [
        ProcessIdentity {
            pid: 900_001,
            started_at_100ns: Some(134_000_000_000_000_000),
            name: "worker.exe".into(),
        },
        ProcessIdentity {
            pid: 900_002,
            started_at_100ns: Some(134_000_001_000_000_000),
            name: "worker.exe".into(),
        },
        ProcessIdentity {
            pid: 900_003,
            started_at_100ns: Some(134_000_002_000_000_000),
            name: "monitor.exe".into(),
        },
        ProcessIdentity {
            pid: 900_004,
            started_at_100ns: Some(134_000_003_000_000_000),
            name: "EasyCLIProxyAPI.exe".into(),
        },
        ProcessIdentity {
            pid: 900_005,
            started_at_100ns: Some(134_000_004_000_000_000),
            name: "msedgewebview2.exe".into(),
        },
    ];
    let sample = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: identities
            .iter()
            .enumerate()
            .map(|(i, identity)| ProcessTraffic {
                identity: identity.clone(),
                upload_bytes: (i as u64 + 1) * 32768,
                download_bytes: (i as u64 + 1) * 1_048_576,
            })
            .collect(),
        connections: Some(Arc::new(ConnectionSnapshot {
            session_id: 7,
            sequence: 1,
            sampled_at_unix_ms: 0,
            processes: identities
                .iter()
                .map(|identity| ProcessConnections {
                    identity: identity.clone(),
                    path: Some("C:/fixtures/worker.exe".into()),
                    path_error: None,
                    rows: vec![
                        ConnectionRow {
                            protocol: Protocol::Udp,
                            local: "127.0.0.1:52001".parse().unwrap(),
                            remote: None,
                            tcp_state: None,
                        },
                        ConnectionRow {
                            protocol: Protocol::Tcp,
                            local: "[::1]:52002".parse().unwrap(),
                            remote: Some("[::1]:52003".parse().unwrap()),
                            tcp_state: Some(5),
                        },
                    ],
                    rows_complete: true,
                })
                .collect(),
            errors: Vec::new(),
            truncated: false,
        })),
        ..ProcessSnapshot::idle()
    };
    let mut details = ProcessDetailsModel::default();
    details.update(Some(&sample));
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&sample));
    Arc::new(ProcessMonitorView {
        revision: 1,
        text: "Isolated retained activity fixture".into(),
        operation: "fixture",
        windows_error: None,
        tcp: Some(Arc::new(sample)),
        requested: false,
        details: Arc::new(details),
        ranking: Arc::new(ranking),
        refresh: ProcessRefreshStatus {
            settings: None,
            effective_ms: None,
            error: None,
            lost_intervals: 0,
        },
    })
}

pub(super) fn snapshot() -> Snapshot {
    Snapshot {
        local_date: traffic_monitor_rs::history::LocalDate::now(),
        display: DisplaySettings::default(),
        silent_startup: true,
        root: None,
        monitor: None,
        base: None,
        history: Some(Arc::new(traffic_monitor_rs::monitor::HistorySnapshot {
            rows: vec![
                traffic_monitor_rs::history::DailyTraffic {
                    date: {
                        let today = traffic_monitor_rs::history::LocalDate::now();
                        traffic_monitor_rs::history::LocalDate::new(today.year(), today.month(), 2)
                            .unwrap()
                    },
                    upload_bytes: 1_048_576_000,
                    download_bytes: 2_097_152_000,
                    unknown_direction_bytes: 0,
                },
                traffic_monitor_rs::history::DailyTraffic {
                    date: {
                        let today = traffic_monitor_rs::history::LocalDate::now();
                        traffic_monitor_rs::history::LocalDate::new(today.year(), today.month(), 1)
                            .unwrap()
                    },
                    upload_bytes: 1_048_576,
                    download_bytes: 2_097_152,
                    unknown_direction_bytes: 0,
                },
            ],
            status: String::new(),
            error: None,
        })),
        geo: None,
        geo_enabled: false,
        geo_database_revision: 0,
        diagnostics: "Isolated WinUI fixture".into(),
        process: Some(process_fixture()),
        process_settings: None,
        process_theme: traffic_monitor_rs::process_ranking::RankingColorMode::default(),
        ranking_settings: traffic_monitor_rs::process_ranking::ProcessRankingSettings::default(),
        floating: FloatingSettings::default(),
        metrics: vec![
            (tr("ui.upload").into(), "12.4 KiB/s".into()),
            (tr("ui.download").into(), "3.8 MiB/s".into()),
            (tr("ui.cpu").into(), "8.2%".into()),
            (tr("ui.memory").into(), "42%".into()),
        ],
        networks: vec![(
            NetworkSelection::Automatic,
            tr("ui.automatic_prefer_the_ipv4_external_route").into(),
        )],
        network: NetworkSelection::Automatic,
        gpus: vec![DeviceChoice {
            key: None,
            session: None,
            label: tr("ui.automatic_all_hardware_gpus").into(),
        }]
        .into(),
        disks: vec![DeviceChoice {
            key: None,
            session: None,
            label: tr("ui.all_physical_disks").into(),
        }]
        .into(),
        collection: false,
        debug: false,
        gpu_session: None,
        taskbars: vec![(
            traffic_monitor_rs::taskbar_target::TaskbarTargetPreference::Primary,
            tr("ui.primary_display").into(),
        )],
    }
}

#[track_caller]
fn wait_until(ui: &ModernUi, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        for action in ui.actions() {
            match action {
                Action::Close => ui.hide(),
                Action::Failed(error) => panic!("WinUI startup failed: {error}"),
                Action::Save(..) => panic!("opening or navigating settings must never save"),
                Action::Dialog(..) => {
                    panic!("opening or navigating features must never submit a command")
                }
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
#[expect(
    clippy::too_many_lines,
    reason = "one opt-in lifecycle scenario verifies all pages on the same private desktop"
)]
fn close_to_tray_reopen_and_shutdown() {
    use traffic_monitor_rs::{history_browser::Unit, taskbar_appearance::Appearance};
    use windows::Win32::{
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
        UI::Accessibility::{
            CUIAutomation, IUIAutomation, IUIAutomationExpandCollapsePattern,
            IUIAutomationInvokePattern, IUIAutomationRangeValuePattern,
            IUIAutomationScrollItemPattern, IUIAutomationScrollPattern, IUIAutomationTogglePattern,
            IUIAutomationValuePattern, TreeScope_Descendants, UIA_ExpandCollapsePatternId,
            UIA_InvokePatternId, UIA_RangeValuePatternId, UIA_ScrollItemPatternId,
            UIA_ScrollPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
        },
    };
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
                "app::modern_ui::native_tests::close_to_tray_reopen_and_shutdown",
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
            windows_strings::PCWSTR(name.as_ptr()),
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
        let feature_root =
            std::env::temp_dir().join(format!("tm-winui-features-{}", std::process::id()));
        assert!(!feature_root.exists());
        let feature_data = traffic_monitor_rs::user_data::UserData::open_at(&feature_root).unwrap();
        let launch = traffic_monitor_rs::login::LoginSettings {
            silent_startup: true,
            ..Default::default()
        };
        launch.save(&feature_root).unwrap();
        let history_source = feature_root.join("original-history.dat");
        std::fs::write(&history_source, b"lines: \"1\"\n2026/10/14 1/2\n").unwrap();
        let host_source = feature_root.join("original.ini");
        std::fs::write(&host_source, b"[config]\nshow_tool_tip=false\n").unwrap();
        let process_source = feature_root.join("settings.json");
        std::fs::write(&process_source, br#"{"color_mode":1}"#).unwrap();
        let mut initial = snapshot();
        initial.root = Some(feature_root.clone());
        let visible = launch.show_settings_on_start(false, true);
        assert!(!visible);
        let ui = ModernUi::start(initial, controller.0 as isize, visible).unwrap();
        assert!(ui.select_page("general"));
        let find = || FindWindowW(None, w!("TrafficMonitor")).unwrap_or_default();
        wait_until(&ui, || {
            let hwnd = find();
            hwnd != HWND::default() && !IsWindowVisible(hwnd).as_bool()
        });
        assert!(ui.show());
        wait_until(&ui, || {
            let hwnd = find();
            hwnd != HWND::default() && IsWindowVisible(hwnd).as_bool()
        });
        let window = find();
        wait_for_window_icons(&ui, window);
        verify_window_icons(window, windows::Win32::UI::HiDpi::GetDpiForWindow(window));
        verify_icon_lifetime();
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        let automation: IUIAutomation = windows_core::create_instance(&CUIAutomation).unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "debug-logging").is_some()
        });
        verify_debug_feedback(&ui, &automation, window);
        verify_hover_card(&ui, &automation, window);
        verify_hover_switches(&ui, &automation, window, &feature_root);
        ui.show_general();
        wait_until(&ui, || {
            find_automation(&automation, window, "silent-startup").is_some()
        });
        let silent_toggle = find_automation(&automation, window, "silent-startup")
            .unwrap()
            .GetCurrentPatternAs::<windows::Win32::UI::Accessibility::IUIAutomationTogglePattern>(
                windows::Win32::UI::Accessibility::UIA_TogglePatternId,
            )
            .unwrap();
        assert!(
            !find_automation(&automation, window, "apply-settings")
                .unwrap()
                .CurrentIsEnabled()
                .unwrap()
                .as_bool()
        );
        silent_toggle.Toggle().unwrap();
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .unwrap()
                .CurrentIsEnabled()
                .unwrap()
                .as_bool()
        });
        silent_toggle.Toggle().unwrap();
        wait_until(&ui, || {
            !find_automation(&automation, window, "apply-settings")
                .unwrap()
                .CurrentIsEnabled()
                .unwrap()
                .as_bool()
        });
        assert!(
            traffic_monitor_rs::login::LoginSettings::load(&feature_root)
                .unwrap()
                .silent_startup
        );
        if std::env::var_os("TM_WINUI_FEATURE").is_none() {
            verify_setting_control_alignment(&ui, &automation, window);
            verify_monitor_check_alignment(&ui, &automation, window);
        }
        let mut feature_windows = Vec::new();
        for feature in dialogs::Feature::ALL {
            if std::env::var("TM_WINUI_FEATURE").is_ok_and(|key| key != feature.key()) {
                continue;
            }
            ui.open(feature);
            let title: Vec<_> = feature.title().encode_utf16().chain(Some(0)).collect();
            let find_feature =
                || FindWindowW(None, windows_strings::PCWSTR(title.as_ptr())).unwrap_or_default();
            wait_until(&ui, || {
                let handle = find_feature();
                handle != HWND::default() && IsWindowVisible(handle).as_bool()
            });
            let handle = find_feature();
            wait_for_window_icons(&ui, handle);
            verify_window_icons(handle, windows::Win32::UI::HiDpi::GetDpiForWindow(handle));
            ui.open(feature);
            thread::sleep(Duration::from_millis(250));
            assert_eq!(find_feature(), handle, "named windows must deduplicate");
            if std::env::var_os("TM_WINUI_NARROW").is_some() {
                use windows::Win32::{
                    Foundation::RECT,
                    UI::WindowsAndMessaging::{
                        GetClientRect, GetWindowRect, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
                    },
                };
                let mut client = RECT::default();
                let mut outer = RECT::default();
                GetClientRect(handle, &raw mut client).unwrap();
                GetWindowRect(handle, &raw mut outer).unwrap();
                let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(handle);
                let width = if feature == dialogs::Feature::Details {
                    1000
                } else {
                    720
                };
                SetWindowPos(
                    handle,
                    None,
                    0,
                    0,
                    width * i32::try_from(dpi).unwrap() / 96 + outer.right
                        - outer.left
                        - client.right,
                    600 * i32::try_from(dpi).unwrap() / 96 + outer.bottom
                        - outer.top
                        - client.bottom,
                    SWP_NOMOVE | SWP_NOZORDER,
                )
                .unwrap();
                thread::sleep(Duration::from_millis(300));
            }
            let root = automation.ElementFromHandle(handle).unwrap();
            let elements = root
                .FindAll(
                    TreeScope_Descendants,
                    &automation.CreateTrueCondition().unwrap(),
                )
                .unwrap();
            assert!(
                elements.Length().unwrap() > 5,
                "feature must contain real controls: {feature:?}"
            );
            for i in 0..elements.Length().unwrap() {
                let element = elements.GetElement(i).unwrap();
                let name = element.CurrentName().unwrap().display().to_string();
                assert!(!name.contains("正在迁移"), "placeholder in {feature:?}");
                assert!(
                    !name.contains("缺少界面文字"),
                    "missing translation in {feature:?}: {name}"
                );
                assert!(
                    !name.starts_with("ui."),
                    "message ID leaked into {feature:?}: {name}"
                );
                let framework = element.CurrentFrameworkId().unwrap().display().to_string();
                if !traffic_monitor_rs::localization::is_chinese()
                    && name != "简体中文"
                    && !framework.is_empty()
                    && framework != "Win32"
                {
                    // Native WinUI parts (for example scrollbars) use the Windows UI language.
                    // Check application-owned phrases; provider text and OS parts remain raw.
                    let known = traffic_monitor_rs::localization::legacy_status(&name);
                    assert!(
                        !name.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c))
                            || known.fallback.is_some()
                            || known.text == name,
                        "untranslated builtin in {feature:?}: {name}; id={}; framework={}",
                        element.CurrentAutomationId().unwrap().display(),
                        element.CurrentFrameworkId().unwrap().display()
                    );
                }
            }
            let invoke = |id: &str| {
                let element = find_automation(&automation, handle, id)
                    .unwrap_or_else(|| panic!("missing {feature:?}/{id}"));
                let pattern: IUIAutomationInvokePattern =
                    element.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
                pattern.Invoke().unwrap();
            };
            let set_text = |id: &str, value: &str| {
                let element = find_automation(&automation, handle, id).unwrap();
                let pattern: IUIAutomationValuePattern =
                    element.GetCurrentPatternAs(UIA_ValuePatternId).unwrap();
                pattern
                    .SetValue(&windows_strings::BSTR::from(value))
                    .unwrap();
            };
            match feature {
                dialogs::Feature::Skin => {
                    use traffic_monitor_rs::{
                        display_settings::MonitorItem, skins::SkinSettingsStore,
                    };
                    for id in [
                        "skin-browse-Directory",
                        "skin-browse-DarkDirectory",
                        "skin-browse-LightDirectory",
                    ] {
                        assert!(
                            find_automation(&automation, handle, id).is_some(),
                            "missing {id}"
                        );
                    }
                    let skin_a = seed_fixture_skin(&feature_root, "skin-a");
                    let skin_b = seed_fixture_skin(&feature_root, "skin-b");
                    let read = |directory: &std::path::Path| {
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "skin-read")
                                .unwrap()
                                .CurrentIsEnabled()
                                .unwrap()
                                .as_bool()
                        });
                        set_text("appearance-Directory", &directory.to_string_lossy());
                        invoke("skin-read");
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "dialog-apply")
                                .unwrap()
                                .CurrentIsEnabled()
                                .unwrap()
                                .as_bool()
                        });
                    };
                    let toggle = |id: &str| {
                        let pattern: IUIAutomationTogglePattern =
                            find_automation(&automation, handle, id)
                                .unwrap()
                                .GetCurrentPatternAs(UIA_TogglePatternId)
                                .unwrap();
                        pattern.Toggle().unwrap();
                    };
                    let value = |id: &str| {
                        let pattern: IUIAutomationValuePattern =
                            find_automation(&automation, handle, id)
                                .unwrap()
                                .GetCurrentPatternAs(UIA_ValuePatternId)
                                .unwrap();
                        pattern.CurrentValue().unwrap().display().to_string()
                    };
                    let store = SkinSettingsStore::new(&feature_root);
                    read(&skin_a);
                    toggle("appearance-FontOverride");
                    toggle("appearance-LabelsOverride");
                    toggle("appearance-ColorsOverride");
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "appearance-Label(5)").is_some()
                    });
                    set_text("appearance-Font", "Consolas");
                    for index in [0, 1, 2, 3, 4, 5, 6, 9, 10] {
                        assert!(
                            find_automation(
                                &automation,
                                handle,
                                &format!("appearance-Label({index})")
                            )
                            .is_some()
                        );
                        assert!(
                            find_automation(
                                &automation,
                                handle,
                                &format!("appearance-color-Item({index}, 0)")
                            )
                            .is_some()
                        );
                    }
                    set_text("appearance-Label(5)", "GPU A");
                    set_text("appearance-Label(10)", "Today A");
                    assert!(
                        !store.path().exists(),
                        "reading/editing a skin must not write settings"
                    );
                    invoke("dialog-apply");
                    let saved = commit_fixture_skin(&ui, &feature_root);
                    assert_eq!(saved.label_override(MonitorItem::Gpu), Some("GPU A"));
                    assert_eq!(saved.color_override(MonitorItem::Gpu), Some(5));
                    assert_eq!(saved.font.as_ref().unwrap().name, "Consolas");
                    read(&skin_b);
                    assert_eq!(store.load().unwrap().directory.as_ref(), Some(&skin_a));
                    toggle("appearance-FontOverride");
                    toggle("appearance-LabelsOverride");
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "appearance-Label(5)").is_some()
                    });
                    set_text("appearance-Font", "Segoe UI");
                    set_text("appearance-Label(5)", "GPU B");
                    invoke("dialog-apply");
                    commit_fixture_skin(&ui, &feature_root);
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "skin-saved")
                            .unwrap()
                            .CurrentIsEnabled()
                            .unwrap()
                            .as_bool()
                    });
                    let choice = skin_a.to_string_lossy();
                    select_combo(
                        &ui,
                        &automation,
                        handle,
                        "skin-saved",
                        choice.strip_prefix(r"\\?\").unwrap_or(&choice),
                    );
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "appearance-Label(5)").is_some()
                            && value("appearance-Label(5)") == "GPU A"
                    });
                    assert_eq!(value("appearance-Label(10)"), "Today A");
                    assert_eq!(value("appearance-Font"), "Consolas");
                    assert_eq!(
                        store.load().unwrap().directory.as_ref(),
                        Some(&skin_b),
                        "selecting a saved skin remains a draft"
                    );
                    invoke("dialog-apply");
                    let saved = commit_fixture_skin(&ui, &feature_root);
                    assert_eq!(store.load().unwrap(), saved);
                    let mut other = saved;
                    other.select_directory(Some(skin_b)).unwrap();
                    assert_eq!(other.label_override(MonitorItem::Gpu), Some("GPU B"));
                    toggle("appearance-Large");
                    invoke("appearance-reset");
                    let large: IUIAutomationTogglePattern =
                        find_automation(&automation, handle, "appearance-Large")
                            .unwrap()
                            .GetCurrentPatternAs(UIA_TogglePatternId)
                            .unwrap();
                    assert_eq!(
                        large.CurrentToggleState().unwrap(),
                        windows::Win32::UI::Accessibility::ToggleState_Off
                    );
                    select_combo(
                        &ui,
                        &automation,
                        handle,
                        "skin-saved",
                        choice.strip_prefix(r"\\?\").unwrap_or(&choice),
                    );
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "appearance-Label(5)").is_some()
                            && value("appearance-Label(5)") == "GPU A"
                    });
                    println!(
                        "WinUI nine-item skin overrides, multi-skin drafts and save/readback passed"
                    );
                    let bundled = traffic_monitor_rs::skins::bundled_skins().unwrap();
                    assert_eq!(bundled.len(), 15);
                    for name in ["0默认皮肤", "皮肤10（竖排）"] {
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "skin-saved")
                                .unwrap()
                                .CurrentIsEnabled()
                                .unwrap()
                                .as_bool()
                        });
                        let previous = std::fs::read(store.path()).unwrap();
                        select_combo(&ui, &automation, handle, "skin-saved", name);
                        let directory = bundled
                            .iter()
                            .find(|directory| directory.file_name().unwrap() == name)
                            .unwrap();
                        let expected = directory.to_string_lossy();
                        let expected = expected.strip_prefix(r"\\?\").unwrap_or(&expected);
                        wait_until(&ui, || {
                            value("appearance-Directory") == expected
                                && find_automation(&automation, handle, "dialog-apply")
                                    .unwrap()
                                    .CurrentIsEnabled()
                                    .unwrap()
                                    .as_bool()
                        });
                        assert_eq!(
                            std::fs::read(store.path()).unwrap(),
                            previous,
                            "selecting a bundled skin must only change the draft"
                        );
                        invoke("dialog-apply");
                        let saved = commit_fixture_skin(&ui, &feature_root);
                        assert_eq!(saved.directory.as_ref(), Some(directory));
                        assert_eq!(store.load().unwrap(), saved);
                    }
                    println!(
                        "WinUI bundled PNG/BMP skin selection, explicit apply and readback passed"
                    );
                }
                dialogs::Feature::Ranking => {
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "ranking-0-900001-name").is_some()
                    });
                    let viewport = find_automation(&automation, handle, "feature-scroller")
                        .unwrap()
                        .CurrentBoundingRectangle()
                        .unwrap();
                    for column in 0..2 {
                        for pid in 900_001..=900_005 {
                            for field in ["name", "rate", "pid"] {
                                let id = format!("ranking-{column}-{pid}-{field}");
                                let element = find_automation(&automation, handle, &id).unwrap();
                                let bounds = element.CurrentBoundingRectangle().unwrap();
                                assert!(
                                    !element.CurrentIsOffscreen().unwrap().as_bool()
                                        && bounds.right > bounds.left
                                        && bounds.bottom > bounds.top
                                        && bounds.top >= viewport.top
                                        && bounds.bottom <= viewport.bottom
                                        && bounds.left >= viewport.left
                                        && bounds.right <= viewport.right,
                                    "all five ranking entries must fit without scrolling: {id}; {bounds:?}, viewport {viewport:?}"
                                );
                            }
                        }
                    }
                    println!(
                        "WinUI all five upload/download ranking entries visible without scrolling"
                    );
                }
                dialogs::Feature::History => {
                    use windows::Win32::UI::Accessibility::{
                        IUIAutomationRangeValuePattern, UIA_RangeValuePatternId,
                    };
                    let today = traffic_monitor_rs::history::LocalDate::now();
                    let first_day =
                        traffic_monitor_rs::history::LocalDate::new(today.year(), today.month(), 1)
                            .unwrap();
                    let id = format!("history-bar-{first_day}");
                    wait_until(&ui, || find_automation(&automation, handle, &id).is_some());
                    assert!(window_text_contains(&automation, handle, "1000.00 MiB"));
                    assert!(window_text_contains(&automation, handle, "1.95 GiB"));
                    for unit in [Unit::Bytes, Unit::Automatic] {
                        select_combo(&ui, &automation, handle, "history-unit", unit.label());
                        let (command, reply) = next_dialog_command(&ui);
                        let dialogs::Command::HistoryView(settings) = command else {
                            panic!("wrong history unit preference command");
                        };
                        assert_eq!(settings.unit, unit);
                        settings.save(&feature_root).unwrap();
                        reply.send(Ok("Fixture saved".into())).unwrap();
                        let expected = unit.format(Some(1_048_576_000));
                        wait_until(&ui, || window_text_contains(&automation, handle, &expected));
                        assert_eq!(
                            traffic_monitor_rs::history_browser::BrowserSettings::load(
                                &feature_root
                            )
                            .unwrap()
                            .unit,
                            unit
                        );
                        assert!(window_text_contains(&automation, handle, &expected));
                    }
                    let bar: IUIAutomationRangeValuePattern =
                        find_automation(&automation, handle, &id)
                            .unwrap()
                            .GetCurrentPatternAs(UIA_RangeValuePatternId)
                            .unwrap();
                    assert!((bar.CurrentValue().unwrap() - 0.001).abs() < 1e-6);
                    select_combo(
                        &ui,
                        &automation,
                        handle,
                        "history-scale",
                        tr("ui.logarithmic"),
                    );
                    let (command, reply) = next_dialog_command(&ui);
                    let dialogs::Command::HistoryView(settings) = command else {
                        panic!("wrong graph preference command")
                    };
                    assert_eq!(
                        settings.scale,
                        traffic_monitor_rs::history_browser::BarScale::Logarithmic
                    );
                    settings.save(&feature_root).unwrap();
                    reply.send(Ok("Fixture saved".into())).unwrap();
                    wait_until(&ui, || {
                        let Some(element) = find_automation(&automation, handle, &id) else {
                            return false;
                        };
                        let pattern: IUIAutomationRangeValuePattern = element
                            .GetCurrentPatternAs(UIA_RangeValuePatternId)
                            .unwrap();
                        pattern.CurrentValue().unwrap() > 0.6
                    });
                    assert!(!feature_root.join("host-traffic.json").exists());
                    if let Some(directory) = std::env::var_os("TM_WINUI_CAPTURE_DIR") {
                        let directory = std::path::PathBuf::from(directory);
                        std::fs::create_dir_all(&directory).unwrap();
                        scroll_to_bottom(&ui, &automation, handle, "feature-scroller");
                        assert!(
                            !find_automation(&automation, handle, &id)
                                .unwrap()
                                .CurrentIsOffscreen()
                                .unwrap()
                                .as_bool(),
                            "the graph must actually be in the capture"
                        );
                        capture(handle, &directory.join("dialog-history-bars.bmp"));
                    }
                    let toggle: IUIAutomationTogglePattern =
                        find_automation(&automation, handle, "history-calendar")
                            .unwrap()
                            .GetCurrentPatternAs(UIA_TogglePatternId)
                            .unwrap();
                    toggle.Toggle().unwrap();
                    let (command, reply) = next_dialog_command(&ui);
                    let dialogs::Command::HistoryView(settings) = command else {
                        panic!("wrong history settings command");
                    };
                    assert!(settings.calendar);
                    settings.save(&feature_root).unwrap();
                    reply.send(Ok("Fixture saved".into())).unwrap();
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "history-calendar-month").is_some()
                    });
                    let expected = format!("↑ {}", settings.unit.format(Some(1_048_576)));
                    assert!(window_text_contains(&automation, handle, &expected));
                    assert!(window_text_contains(
                        &automation,
                        handle,
                        tr("ui.no_records")
                    ));
                    println!(
                        "WinUI linear/logarithmic graph values, saved preference and calendar passed"
                    );
                }
                dialogs::Feature::RankingOptions => {
                    use traffic_monitor_rs::process_ranking::ProcessRankingSettings;
                    scroll_to_bottom(&ui, &automation, handle, "feature-scroller");
                    for (label, hover_enabled) in [
                        ("ui.open_top_five_on_click", false),
                        ("ui.open_top_five_on_hover", true),
                    ] {
                        let previous = ProcessRankingSettings::load(&feature_root).unwrap();
                        select_combo(&ui, &automation, handle, "form-TaskbarTooltip", tr(label));
                        assert_eq!(
                            ProcessRankingSettings::load(&feature_root).unwrap(),
                            previous,
                            "changing the opening method must remain a draft until Apply"
                        );
                        invoke("dialog-apply");
                        let (command, reply) = next_dialog_command(&ui);
                        let dialogs::Command::Ranking(settings) = command else {
                            panic!("wrong Top 5 settings command");
                        };
                        assert_eq!(settings.taskbar_tooltip_enabled, hover_enabled);
                        assert!(settings.popup_enabled && settings.floating_tooltip_enabled);
                        settings.save(&feature_root).unwrap();
                        assert_eq!(
                            ProcessRankingSettings::load(&feature_root).unwrap(),
                            settings
                        );
                        reply.send(Ok("Fixture saved".into())).unwrap();
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "dialog-apply")
                                .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
                        });
                    }
                    println!(
                        "WinUI Top 5 hover/click selection, draft and saved preference passed"
                    );
                }
                dialogs::Feature::Login => {
                    let toggle: IUIAutomationTogglePattern =
                        find_automation(&automation, handle, "form-Startup")
                            .unwrap()
                            .GetCurrentPatternAs(UIA_TogglePatternId)
                            .unwrap();
                    toggle.Toggle().unwrap();
                    invoke("dialog-apply");
                    let (command, reply) = next_dialog_command(&ui);
                    let dialogs::Command::Login(settings) = command else {
                        panic!("wrong login command");
                    };
                    assert!(settings.login_startup_enabled);
                    // Save the isolated preference only. The fixture never registers login startup.
                    settings.save(&feature_root).unwrap();
                    assert_eq!(
                        traffic_monitor_rs::login::LoginSettings::load(&feature_root).unwrap(),
                        settings
                    );
                    reply.send(Ok("Fixture saved".into())).unwrap();
                }
                dialogs::Feature::Appearance => {
                    set_text("appearance-Font", "Consolas");
                    let transparency = || {
                        find_automation(&automation, handle, "appearance-TransparentBackground")
                            .unwrap()
                            .GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                            .unwrap()
                    };
                    assert_eq!(
                        transparency().CurrentToggleState().unwrap(),
                        windows::Win32::UI::Accessibility::ToggleState_On
                    );
                    transparency().Toggle().unwrap();
                    invoke("dialog-apply");
                    let (command, reply) = next_dialog_command(&ui);
                    let dialogs::Command::Appearance(settings) = command else {
                        panic!("wrong appearance command");
                    };
                    assert_eq!(settings.font.face, "Consolas");
                    assert!(!settings.colors.is_background_transparent());
                    let store =
                        traffic_monitor_rs::taskbar_appearance::AppearanceStore::new(&feature_root);
                    store.save(&settings).unwrap();
                    assert_eq!(store.load().unwrap(), *settings);
                    reply.send(Ok("Fixture saved".into())).unwrap();
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "dialog-apply")
                            .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
                    });
                    transparency().Toggle().unwrap();
                    invoke("dialog-apply");
                    let (command, reply) = next_dialog_command(&ui);
                    let dialogs::Command::Appearance(settings) = command else {
                        panic!("wrong appearance command");
                    };
                    assert!(settings.colors.is_background_transparent());
                    store.save(&settings).unwrap();
                    assert_eq!(store.load().unwrap(), *settings);
                    reply.send(Ok("Fixture saved".into())).unwrap();
                    for index in [0, 1, 2, 3, 2, 1, 0, 3] {
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "dialog-apply")
                                .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
                        });
                        let preset = find_automation(
                            &automation,
                            handle,
                            &format!("appearance-load-preset-{index}"),
                        )
                        .unwrap();
                        let scroll: IUIAutomationScrollItemPattern =
                            preset.GetCurrentPatternAs(UIA_ScrollItemPatternId).unwrap();
                        scroll.ScrollIntoView().unwrap();
                        invoke(&format!("appearance-load-preset-{index}"));
                        invoke("dialog-apply");
                        let (command, reply) = next_dialog_command(&ui);
                        let dialogs::Command::Appearance(settings) = command else {
                            panic!("wrong preset command");
                        };
                        assert_eq!(
                            usize::from(settings.selected_preset),
                            index,
                            "preset selection reverted; direct button"
                        );
                        assert_eq!(
                            settings.colors,
                            Appearance::default().presets[index],
                            "loaded preset colors reverted; preset={index}; direct button"
                        );
                        store.save(&settings).unwrap();
                        assert_eq!(store.load().unwrap(), *settings);
                        reply.send(Ok("Fixture saved".into())).unwrap();
                    }
                }
                dialogs::Feature::Details => {
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "process-group:worker.exe").is_some()
                    });
                    invoke("process-group:worker.exe");
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "process-expand").is_some()
                    });
                    invoke("process-expand");
                    let member = "process-900001:Some(134000000000000000):worker.exe";
                    wait_until(&ui, || {
                        find_automation(&automation, handle, member).is_some()
                    });
                    invoke(member);
                    wait_until(&ui, || {
                        window_text_contains(&automation, handle, "127.0.0.1:52001 → *:*")
                    });
                    assert!(window_text_contains(&automation, handle, "TCP/IPv6"));
                }
                dialogs::Feature::HistoryImport
                | dialogs::Feature::HostImport
                | dialogs::Feature::ProcessImport => {
                    assert!(find_automation(&automation, handle, "import-browse").is_some());
                    let source = match feature {
                        dialogs::Feature::HistoryImport => history_source.clone(),
                        dialogs::Feature::HostImport => host_source.clone(),
                        _ => feature_root.clone(),
                    };
                    set_text("import-source", &source.to_string_lossy());
                    invoke("import-preview");
                    wait_until(&ui, || {
                        find_automation(&automation, handle, "import-confirm")
                            .is_some_and(|e| e.CurrentIsEnabled().unwrap().as_bool())
                    });
                    if feature == dialogs::Feature::HistoryImport {
                        std::fs::write(&history_source, b"changed after preview").unwrap();
                        invoke("import-confirm");
                        let (command, reply) = next_dialog_command(&ui);
                        let dialogs::Command::HistoryImport(import) = command else {
                            panic!("wrong history command");
                        };
                        let mut recorder =
                            traffic_monitor_rs::history::HistoryRecorder::open(&feature_root)
                                .unwrap();
                        let result = recorder.import_legacy(&import).unwrap();
                        assert_eq!(recorder.rows()[0].upload_bytes, 1024);
                        assert_eq!(recorder.rows()[0].download_bytes, 2048);
                        reply.send(Ok(result.summary)).unwrap();
                    } else {
                        invoke("import-cancel");
                        wait_until(&ui, || {
                            find_automation(&automation, handle, "import-confirm")
                                .is_some_and(|e| !e.CurrentIsEnabled().unwrap().as_bool())
                        });
                    }
                    assert_eq!(
                        std::fs::read(&host_source).unwrap(),
                        b"[config]\nshow_tool_tip=false\n"
                    );
                    assert_eq!(
                        std::fs::read(&process_source).unwrap(),
                        br#"{"color_mode":1}"#
                    );
                }
                _ => {}
            }
            if let Some(directory) = std::env::var_os("TM_WINUI_CAPTURE_DIR") {
                let directory = std::path::PathBuf::from(directory);
                std::fs::create_dir_all(&directory).unwrap();
                capture(
                    handle,
                    &directory.join(format!("dialog-{}.bmp", feature.key())),
                );
                for id in ["feature-scroller", "selection-scroller"] {
                    if let Some(scroller) = find_automation(&automation, handle, id) {
                        let pattern: IUIAutomationScrollPattern =
                            scroller.GetCurrentPatternAs(UIA_ScrollPatternId).unwrap();
                        if pattern.CurrentVerticallyScrollable().unwrap().as_bool() {
                            scroll_to_bottom(&ui, &automation, handle, id);
                            capture(
                                handle,
                                &directory.join(format!("dialog-{}-bottom.bmp", feature.key())),
                            );
                            if feature == dialogs::Feature::History {
                                capture(handle, &directory.join("dialog-history-calendar.bmp"));
                            }
                            println!("WinUI feature content bottom reached: {feature:?}/{id}");
                        }
                    }
                }
            }
            PostMessageW(
                Some(handle),
                WM_CLOSE,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            )
            .unwrap();
            wait_until(&ui, || find_feature() == HWND::default());
            ui.open(feature);
            wait_until(&ui, || find_feature() != HWND::default());
            feature_windows.push((feature, find_feature()));
            println!("WinUI feature open/deduplicate/close/reopen passed: {feature:?}");
        }
        if let Some(directory) = std::env::var_os("TM_WINUI_CAPTURE_DIR") {
            let directory = std::path::PathBuf::from(directory);
            std::fs::create_dir_all(&directory).unwrap();
            for page in [
                "overview", "floating", "taskbar", "general", "process", "about",
            ] {
                assert!(ui.select_page(page));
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
                            .is_ok_and(|id| id == "settings-scroller")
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
            assert!(ui.select_page("general"));
            thread::sleep(Duration::from_millis(500));
            capture(window, &directory.join("general-narrow.bmp"));
        }
        // Exercise actual WinUI automation -> typed messages -> persisted settings -> acknowledgment.
        assert!(ui.select_page("taskbar"));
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
                .display()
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
        assert!(ui.select_page("general"));
        wait_until(&ui, || {
            find_automation(&automation, window, "refresh-interval").is_some()
        });
        let toggle = find_automation(&automation, window, "silent-startup").unwrap();
        let toggle: IUIAutomationTogglePattern =
            toggle.GetCurrentPatternAs(UIA_TogglePatternId).unwrap();
        toggle.Toggle().unwrap();
        assert!(
            traffic_monitor_rs::login::LoginSettings::load(&feature_root)
                .unwrap()
                .silent_startup,
            "toggling the draft must not save before Apply"
        );
        select_combo(&ui, &automation, window, "cpu-usage-method", "PDH");
        let interval = find_automation(&automation, window, "refresh-interval").unwrap();
        let range: IUIAutomationRangeValuePattern = interval
            .GetCurrentPatternAs(UIA_RangeValuePatternId)
            .unwrap();
        range.SetValue(750.0).unwrap();
        let language_before = traffic_monitor_rs::localization::active_language();
        let language_store = LanguageStore::new(&feature_root);
        let language_baseline = language_store.load().unwrap();
        select_combo(&ui, &automation, window, "interface-language", "English");
        assert!(ui.select_page("about"));
        wait_until(&ui, || {
            find_automation(&automation, window, "interface-language").is_none()
        });
        ui.show_general();
        wait_until(&ui, || {
            find_automation(&automation, window, "interface-language").is_some()
        });
        assert_eq!(
            language_store.load().unwrap(),
            language_baseline,
            "selection and navigation must not save before Apply"
        );
        let language_title: Vec<_> = tr("ui.interface_language")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        assert!(
            FindWindowW(None, windows_strings::PCWSTR(language_title.as_ptr())).is_err(),
            "language selection must stay in the existing settings window"
        );
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .is_some_and(|button| button.CurrentIsEnabled().unwrap().as_bool())
        });
        let button = find_automation(&automation, window, "apply-settings").unwrap();
        let invoke: IUIAutomationInvokePattern =
            button.GetCurrentPatternAs(UIA_InvokePatternId).unwrap();
        invoke.Invoke().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let (candidate, session, language, silent_startup) = 'saved: loop {
            for action in ui.actions() {
                match action {
                    Action::Save(request) => {
                        let current = snapshot();
                        break 'saved request
                            .resolve(&current.display, current.gpu_session.as_deref())
                            .unwrap();
                    }
                    Action::Failed(error) => panic!("WinUI failed: {error}"),
                    _ => {}
                }
            }
            assert!(Instant::now() < deadline, "no save command from WinUI");
            thread::sleep(Duration::from_millis(50));
        };
        assert_eq!(candidate.refresh_ms(), 750);
        assert_eq!(silent_startup, Some(false));
        assert_eq!(candidate.cpu_usage_method(), CpuUsageMethod::Pdh);
        assert_eq!(language.as_ref().unwrap().requested(), "en-US");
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
        language_store.save(language.as_ref().unwrap()).unwrap();
        assert_eq!(
            traffic_monitor_rs::localization::LanguageSession::start(&language_store, "zh-CN")
                .unwrap()
                .language(),
            "en-US"
        );
        assert_eq!(
            traffic_monitor_rs::localization::active_language(),
            language_before
        );
        let saved_startup = traffic_monitor_rs::login::LoginSettings::save_silent_startup(
            &feature_root,
            silent_startup.unwrap(),
        )
        .unwrap();
        assert!(!saved_startup.silent_startup);
        assert!(saved_startup.show_settings_on_start(false, true));
        assert!(
            IsWindowVisible(window).as_bool(),
            "changing next-launch preference must not hide the current settings window"
        );
        let mut updated = snapshot();
        updated.silent_startup = saved_startup.silent_startup;
        updated.root = Some(feature_root.clone());
        updated.display = candidate.clone();
        updated.gpu_session = session.clone();
        ui.publish(updated);
        ui.saved(Ok((candidate, session, language, silent_startup)));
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
        wait_until(&ui, || {
            find_automation(&automation, window, "apply-settings")
                .is_some_and(|button| !button.CurrentIsEnabled().unwrap().as_bool())
        });
        if std::env::var_os("TM_WINUI_CLOSE_FEATURES").is_some() {
            for (_, handle) in &feature_windows {
                PostMessageW(
                    Some(*handle),
                    WM_CLOSE,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                )
                .unwrap();
                wait_until(&ui, || {
                    !windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(*handle)).as_bool()
                });
            }
        }
        let hover_window = HWND(ui.hover_card().window() as *mut _);
        drop(ui);
        assert!(
            !windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(hover_window)).as_bool(),
            "shutdown must close the retained hover surface"
        );
        for (feature, handle) in feature_windows {
            assert!(
                !windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(handle)).as_bool(),
                "shutdown left {feature:?} alive"
            );
        }
        assert_eq!(
            find(),
            HWND::default(),
            "shutdown must close the WinUI window"
        );
        DestroyWindow(controller).unwrap();
        SetThreadDesktop(previous).unwrap();
        CloseDesktop(desktop).unwrap();
        drop(feature_data);
        for directory in ["skin-a", "skin-b"] {
            let path = feature_root.join(directory);
            if path.exists() {
                std::fs::remove_dir_all(path).unwrap();
            }
        }
        for entry in std::fs::read_dir(&feature_root).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_file() {
                std::fs::remove_file(entry.path()).unwrap();
            }
        }
        std::fs::remove_dir(feature_root.join("logs")).unwrap();
        std::fs::remove_dir(feature_root).unwrap();
        std::fs::remove_file(store.path()).unwrap();
        std::fs::remove_dir(data_root.join("logs")).unwrap();
        std::fs::remove_dir(data_root).unwrap();
        drop(automation);
        CoUninitialize();
    }
}

unsafe fn verify_debug_feedback(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
) {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationTogglePattern, ToggleState_Off, ToggleState_On, UIA_TogglePatternId,
    };
    // SAFETY: all controls and snapshots belong to this fixture's private desktop.
    unsafe {
        for fail_save in [true, false] {
            let toggle: IUIAutomationTogglePattern =
                find_automation(automation, window, "debug-logging")
                    .unwrap()
                    .GetCurrentPatternAs(UIA_TogglePatternId)
                    .unwrap();
            assert_eq!(toggle.CurrentToggleState().unwrap(), ToggleState_Off);
            toggle.Toggle().unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            let enabled = loop {
                if let Some(action) = ui.actions().into_iter().next() {
                    match action {
                        Action::Debug(enabled) => break enabled,
                        Action::Failed(error) => panic!("WinUI failed: {error}"),
                        _ => panic!("unexpected command while saving debug logging"),
                    }
                }
                assert!(Instant::now() < deadline, "no debug command from WinUI");
                thread::sleep(Duration::from_millis(50));
            };
            assert!(enabled);
            let error = "fixture: debug settings could not be saved";
            let mut snapshot = ui.snapshot();
            snapshot.debug = !fail_save;
            ui.publish(snapshot);
            ui.debug_saved(if fail_save { Err(error.into()) } else { Ok(()) });
            wait_until(ui, || {
                find_automation(automation, window, "settings-feedback").is_some()
                    && window_text_contains(
                        automation,
                        window,
                        if fail_save {
                            error
                        } else {
                            tr("ui.detailed_debugging_settings_saved")
                        },
                    )
                    && toggle.CurrentToggleState().unwrap()
                        == if fail_save {
                            ToggleState_Off
                        } else {
                            ToggleState_On
                        }
            });
        }
        println!("WinUI debug-save failure, retry and snapshot feedback passed");
    }
}

fn next_dialog_command(ui: &ModernUi) -> (dialogs::Command, Reply) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        for action in ui.actions() {
            match action {
                Action::Dialog(command, reply) => return (*command, reply),
                Action::Failed(error) => panic!("WinUI failed: {error}"),
                _ => {}
            }
        }
        assert!(Instant::now() < deadline, "no typed feature command");
        thread::sleep(Duration::from_millis(25));
    }
}

fn seed_fixture_skin(root: &std::path::Path, name: &str) -> std::path::PathBuf {
    let directory = root.join(name);
    std::fs::create_dir(&directory).unwrap();
    for file in ["background.png", "background_l.png"] {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/skins/xml_test")
                .join(file),
            directory.join(file),
        )
        .unwrap();
    }
    let placements = [
        "up",
        "down",
        "cpu",
        "memory",
        "gpu",
        "hdd",
        "cpu_freq",
        "total_speed",
        "today_traffic",
    ]
    .iter()
    .enumerate()
    .fold(String::new(), |mut placements, (i, key)| {
        write!(
            placements,
            "<{key} x=\"5\" y=\"{}\" width=\"310\" show=\"1\"/>",
            i * 22
        )
        .unwrap();
        placements
    });
    std::fs::write(directory.join("skin.xml"),format!("<root><skin><font name=\"Segoe UI\" size=\"10\"/><text_color>1,2,3,4,5,6,7,8,9</text_color><specify_each_item_color>1</specify_each_item_color></skin><layout text_height=\"20\"><layout_l width=\"320\" height=\"210\">{placements}</layout_l><layout_s width=\"320\" height=\"210\">{placements}</layout_s></layout></root>")).unwrap();
    std::fs::canonicalize(directory).unwrap()
}

fn commit_fixture_skin(
    ui: &ModernUi,
    root: &std::path::Path,
) -> traffic_monitor_rs::skins::SkinSettings {
    let (command, reply) = next_dialog_command(ui);
    let dialogs::Command::Skin(settings, theme) = command else {
        panic!("wrong skin command")
    };
    let store = traffic_monitor_rs::skins::SkinSettingsStore::new(root);
    store.save(&settings).unwrap();
    traffic_monitor_rs::skins::SkinThemeStore::new(root)
        .save(&theme)
        .unwrap();
    assert_eq!(store.load().unwrap(), settings);
    reply.send(Ok("Fixture saved".into())).unwrap();
    settings
}
unsafe fn scroll_to_bottom(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
    id: &str,
) {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationScrollPattern, ScrollAmount_LargeIncrement, ScrollAmount_NoAmount,
        UIA_ScrollPatternId,
    };
    // SAFETY: all handles and automation elements belong to the private fixture desktop.
    unsafe {
        let pattern: IUIAutomationScrollPattern = find_automation(automation, window, id)
            .unwrap()
            .GetCurrentPatternAs(UIA_ScrollPatternId)
            .unwrap();
        find_automation(automation, window, "feature-close")
            .unwrap()
            .SetFocus()
            .unwrap();
        let pages = (100.0 / pattern.CurrentVerticalViewSize().unwrap().max(1.0)).ceil();
        let deadline = Instant::now() + Duration::from_secs_f64(15.0 + pages * 4.0);
        loop {
            if !pattern.CurrentVerticallyScrollable().unwrap().as_bool()
                || pattern.CurrentVerticalScrollPercent().unwrap() >= 99.0
            {
                thread::sleep(Duration::from_millis(800));
                if !pattern.CurrentVerticallyScrollable().unwrap().as_bool()
                    || pattern.CurrentVerticalScrollPercent().unwrap() >= 99.0
                {
                    break;
                }
            }
            let previous = pattern.CurrentVerticalScrollPercent().unwrap();
            pattern
                .Scroll(ScrollAmount_NoAmount, ScrollAmount_LargeIncrement)
                .unwrap();
            wait_until(ui, || {
                !pattern.CurrentVerticallyScrollable().unwrap().as_bool()
                    || pattern.CurrentVerticalScrollPercent().unwrap() > previous + 0.01
            });
            assert!(
                Instant::now() < deadline,
                "content bottom unreachable: {id}"
            );
        }
    }
}

unsafe fn verify_monitor_check_alignment(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
) {
    use traffic_monitor_rs::display_settings::MonitorItem;
    // SAFETY: this test navigates only its private settings window.
    unsafe {
        assert!(ui.select_page("taskbar"));
        wait_until(ui, || {
            (0..MonitorItem::ALL.len()).all(|index| {
                find_automation(automation, window, &format!("monitor-item-{index}"))
                    .is_some_and(|element| !element.CurrentIsOffscreen().unwrap().as_bool())
            })
        });
        let column_lefts = [0, 1].map(|index| {
            find_automation(automation, window, &format!("monitor-item-{index}"))
                .unwrap()
                .CurrentBoundingRectangle()
                .unwrap()
                .left
        });
        for index in 0..MonitorItem::ALL.len() {
            let bounds = find_automation(automation, window, &format!("monitor-item-{index}"))
                .unwrap()
                .CurrentBoundingRectangle()
                .unwrap();
            assert!(
                (bounds.left - column_lefts[index % 2]).abs() <= 2,
                "monitor item {index} must align its check box with its column"
            );
        }
    }
}

unsafe fn verify_hover_switches(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
    root: &std::path::Path,
) {
    use traffic_monitor_rs::process_ranking::ProcessRankingSettings;
    use windows::Win32::UI::Accessibility::{
        IUIAutomationTogglePattern, ToggleState_Off, ToggleState_On, UIA_TogglePatternId,
    };
    // SAFETY: automation only addresses the fixture's private desktop windows and temporary data.
    unsafe {
        for (page, id, target) in [
            (
                "floating",
                "floating-hover-top-five",
                RankingTarget::Floating,
            ),
            ("taskbar", "taskbar-hover-top-five", RankingTarget::Taskbar),
        ] {
            assert!(ui.select_page(page));
            wait_until(ui, || find_automation(automation, window, id).is_some());
            for enabled in [false, true] {
                let toggle: IUIAutomationTogglePattern = find_automation(automation, window, id)
                    .unwrap()
                    .GetCurrentPatternAs(UIA_TogglePatternId)
                    .unwrap();
                toggle.Toggle().unwrap();
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    let mut handled = false;
                    for action in ui.actions() {
                        match action {
                            Action::Dialog(command, reply) => {
                                let dialogs::Command::HoverEnabled(actual, value) = *command else {
                                    continue;
                                };
                                assert_eq!((actual, value), (target, enabled));
                                let mut settings = ProcessRankingSettings::load(root).unwrap();
                                match target {
                                    RankingTarget::Floating => {
                                        settings.floating_tooltip_enabled = value;
                                    }
                                    RankingTarget::Taskbar => {
                                        settings.taskbar_tooltip_enabled = value;
                                    }
                                }
                                settings.save(root).unwrap();
                                let mut next = ui.snapshot();
                                next.ranking_settings = ProcessRankingSettings::load(root).unwrap();
                                ui.publish(next);
                                reply
                                    .send(Ok(tr("ui.settings_applied_and_saved").into()))
                                    .unwrap();
                                handled = true;
                            }
                            Action::Failed(error) => panic!("hover switch failed: {error}"),
                            _ => panic!(
                                "hover switches must only submit the targeted hover preference"
                            ),
                        }
                    }
                    if handled {
                        break;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "no hover preference command from {id}"
                    );
                    thread::sleep(Duration::from_millis(25));
                }
                wait_until(ui, || {
                    find_automation(automation, window, id).is_some_and(|element| {
                        element.CurrentIsEnabled().unwrap().as_bool()
                            && element
                                .GetCurrentPatternAs::<IUIAutomationTogglePattern>(
                                    UIA_TogglePatternId,
                                )
                                .unwrap()
                                .CurrentToggleState()
                                .unwrap()
                                == if enabled {
                                    ToggleState_On
                                } else {
                                    ToggleState_Off
                                }
                    })
                });
                let saved = ProcessRankingSettings::load(root).unwrap();
                assert_eq!(
                    saved.floating_tooltip_enabled,
                    target != RankingTarget::Floating || enabled
                );
                assert_eq!(
                    saved.taskbar_tooltip_enabled,
                    target != RankingTarget::Taskbar || enabled
                );
                assert!(
                    saved.popup_enabled,
                    "the explicit Top 5 entry remains enabled"
                );
            }
        }
    }
}

unsafe fn wait_for_window_icons(ui: &ModernUi, window: HWND) {
    use windows::Win32::UI::WindowsAndMessaging::{ICON_BIG, ICON_SMALL, SendMessageW, WM_GETICON};
    // SAFETY: the fixture owns this window. Reactor installs native policies asynchronously.
    unsafe {
        wait_until(ui, || {
            [ICON_BIG, ICON_SMALL].into_iter().all(|kind| {
                SendMessageW(
                    window,
                    WM_GETICON,
                    Some(windows::Win32::Foundation::WPARAM(kind as usize)),
                    None,
                )
                .0 != 0
            })
        });
    }
}

unsafe fn verify_setting_control_alignment(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
) {
    use windows::Win32::UI::Accessibility::{IUIAutomationScrollPattern, UIA_ScrollPatternId};
    // ComboBox peers include their focus-visual outset; other control peers do not.
    const FOCUS_VISUAL_BOUNDS_ALLOWANCE_DIP: f64 = 8.0;
    const MAX_COMPACT_SWITCH_WIDTH_DIP: f64 = 120.0;
    // SAFETY: all elements belong to this fixture's window on the private desktop.
    unsafe {
        let dpi_scale = f64::from(windows::Win32::UI::HiDpi::GetDpiForWindow(window)) / 96.0;
        let scroller = find_automation(automation, window, "settings-scroller").unwrap();
        let scroll: IUIAutomationScrollPattern =
            scroller.GetCurrentPatternAs(UIA_ScrollPatternId).unwrap();
        scroll.SetScrollPercent(-1.0, 0.0).unwrap();
        wait_until(ui, || {
            find_automation(automation, window, "cpu-usage-method")
                .is_some_and(|e| !e.CurrentIsOffscreen().unwrap().as_bool())
        });
        let cpu = find_automation(automation, window, "cpu-usage-method")
            .unwrap()
            .CurrentBoundingRectangle()
            .unwrap();
        let right = cpu.right;
        for id in ["refresh-interval", "gpu-device", "disk-device"] {
            let bounds = find_automation(automation, window, id)
                .unwrap()
                .CurrentBoundingRectangle()
                .unwrap();
            assert!(
                f64::from((bounds.right - right).abs()) / dpi_scale
                    <= FOCUS_VISUAL_BOUNDS_ALLOWANCE_DIP,
                "{id} must share the right edge: {bounds:?}, reference {cpu:?}"
            );
        }
        for (id, percent) in [("silent-startup", 50.0), ("debug-logging", 100.0)] {
            scroll.SetScrollPercent(-1.0, percent).unwrap();
            wait_until(ui, || {
                find_automation(automation, window, id)
                    .is_some_and(|e| !e.CurrentIsOffscreen().unwrap().as_bool())
            });
            let bounds = find_automation(automation, window, id)
                .unwrap()
                .CurrentBoundingRectangle()
                .unwrap();
            let width_dip = f64::from(bounds.right - bounds.left) / dpi_scale;
            assert!(
                width_dip < MAX_COMPACT_SWITCH_WIDTH_DIP,
                "{id} retains empty template width: {width_dip} DIP"
            );
            assert!(
                f64::from((bounds.right - right).abs()) / dpi_scale
                    <= FOCUS_VISUAL_BOUNDS_ALLOWANCE_DIP,
                "{id} must share the right edge: {bounds:?}, reference {cpu:?}"
            );
        }
        scroll.SetScrollPercent(-1.0, 50.0).unwrap();
        for feature in [
            dialogs::Feature::Login,
            dialogs::Feature::Notifications,
            dialogs::Feature::Shortcuts,
        ] {
            let id = format!("settings-action-{}", feature.key());
            let bounds = find_automation(automation, window, &id)
                .unwrap()
                .CurrentBoundingRectangle()
                .unwrap();
            assert!(
                f64::from((bounds.right - right).abs()) / dpi_scale
                    <= FOCUS_VISUAL_BOUNDS_ALLOWANCE_DIP,
                "{id} must share the right edge"
            );
        }
        scroll.SetScrollPercent(-1.0, 0.0).unwrap();
    }
}

unsafe fn verify_window_icons(
    window: HWND,
    dpi: u32,
) -> [windows::Win32::UI::WindowsAndMessaging::HICON; 2] {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HGDIOBJ},
        UI::{
            HiDpi::GetSystemMetricsForDpi,
            WindowsAndMessaging::{
                GetIconInfo, HICON, ICON_BIG, ICON_SMALL, ICONINFO, SM_CXICON, SM_CXSMICON,
                SM_CYICON, SM_CYSMICON, SendMessageW, WM_GETICON,
            },
        },
    };
    // SAFETY: fixture-owned live windows and icon metadata on the private non-input desktop.
    unsafe {
        let mut icons = [HICON::default(); 2];
        for (icon, (kind, width, height)) in icons.iter_mut().zip([
            (ICON_BIG, SM_CXICON, SM_CYICON),
            (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
        ]) {
            *icon = HICON(
                SendMessageW(
                    window,
                    WM_GETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(0)),
                )
                .0 as *mut _,
            );
            let mut info = ICONINFO::default();
            GetIconInfo(*icon, &raw mut info).expect("window must have a real application icon");
            let mut bitmap = BITMAP::default();
            assert_ne!(
                GetObjectW(
                    HGDIOBJ(info.hbmColor.0),
                    i32::try_from(std::mem::size_of::<BITMAP>()).unwrap(),
                    Some((&raw mut bitmap).cast())
                ),
                0
            );
            assert_eq!(bitmap.bmWidth, GetSystemMetricsForDpi(width, dpi));
            assert_eq!(bitmap.bmHeight, GetSystemMetricsForDpi(height, dpi));
            let _ = DeleteObject(HGDIOBJ(info.hbmColor.0));
            let _ = DeleteObject(HGDIOBJ(info.hbmMask.0));
        }
        icons
    }
}

unsafe fn verify_icon_lifetime() {
    use windows::Win32::{
        Foundation::{LPARAM, RECT, WPARAM},
        UI::WindowsAndMessaging::{GetIconInfo, ICONINFO, SendMessageW, WM_DPICHANGED},
    };
    // SAFETY: this thread owns the hidden STATIC fixture on the already-private desktop.
    unsafe {
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Icon lifetime fixture"),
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
        traffic_monitor_rs::application_icon::install(window).unwrap();
        let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(window);
        verify_window_icons(window, dpi);
        for dpi in [144_u32, 288] {
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 200,
                bottom: 200,
            };
            SendMessageW(
                window,
                WM_DPICHANGED,
                Some(WPARAM(((dpi << 16) | dpi) as usize)),
                Some(LPARAM((&raw const bounds) as isize)),
            );
            verify_window_icons(window, dpi);
        }
        let final_icons = verify_window_icons(window, 288);
        DestroyWindow(window).unwrap();
        for icon in final_icons {
            let mut info = ICONINFO::default();
            assert!(
                GetIconInfo(icon, &raw mut info).is_err(),
                "window destruction must release its non-shared icons"
            );
        }
        println!("Embedded window icons, DPI-specific dimensions and owned-handle teardown passed");
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "one real WinUI fixture verifies both five-row columns, focus and retained presentation"
)]
unsafe fn verify_hover_card(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    settings: HWND,
) {
    use windows::Win32::UI::Accessibility::{IUIAutomationInvokePattern, UIA_InvokePatternId};
    use windows::Win32::{
        Foundation::RECT,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    };
    // SAFETY: all reads and messages target fixture-owned windows on its private non-input desktop.
    unsafe {
        let bridge = ui.hover_card();
        wait_until(ui, || bridge.window() != 0);
        let card = HWND(bridge.window() as *mut _);
        assert!(
            !IsWindowVisible(card).as_bool(),
            "startup must keep the hover surface hidden"
        );
        let thread = GetWindowThreadProcessId(settings, None);
        let mut before = GUITHREADINFO {
            cbSize: u32::try_from(std::mem::size_of::<GUITHREADINFO>()).unwrap(),
            ..Default::default()
        };
        GetGUIThreadInfo(thread, &raw mut before).unwrap();
        let context = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut monitor = windows::Win32::Graphics::Gdi::MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<
                windows::Win32::Graphics::Gdi::MONITORINFO,
            >())
            .unwrap(),
            ..Default::default()
        };
        windows::Win32::Graphics::Gdi::GetMonitorInfoW(
            windows::Win32::Graphics::Gdi::MonitorFromWindow(
                settings,
                windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
            ),
            &raw mut monitor,
        )
        .ok()
        .unwrap();
        let anchor = RECT {
            left: monitor.rcWork.left + 100,
            top: monitor.rcWork.bottom,
            right: monitor.rcWork.left + 220,
            bottom: monitor.rcWork.bottom + 40,
        };
        bridge.show(anchor, false);
        wait_until(ui, || {
            IsWindowVisible(card).as_bool()
                && find_automation(automation, card, "hover-download-rate-4").is_some()
        });
        let mut bounds = RECT::default();
        GetWindowRect(card, &raw mut bounds).unwrap();
        assert!(
            bounds.left >= monitor.rcWork.left
                && bounds.top >= monitor.rcWork.top
                && bounds.right <= monitor.rcWork.right
                && bounds.bottom <= monitor.rcWork.bottom
        );
        assert_ne!(
            GetWindowLongPtrW(card, GWL_EXSTYLE) & isize::try_from(WS_EX_NOACTIVATE.0).unwrap(),
            0
        );
        assert_ne!(
            GetWindowLongPtrW(card, GWL_EXSTYLE) & isize::try_from(WS_EX_TOOLWINDOW.0).unwrap(),
            0
        );
        assert_eq!(
            GetWindowLongPtrW(card, GWL_STYLE) & isize::try_from(WS_CAPTION.0).unwrap(),
            0
        );
        assert_eq!(
            SendMessageW(card, WM_MOUSEACTIVATE, None, None).0,
            isize::try_from(MA_NOACTIVATE).unwrap()
        );
        for direction in ["upload", "download"] {
            for index in 0..5 {
                for column in ["name", "rate"] {
                    let cell = find_automation(
                        automation,
                        card,
                        &format!("hover-{direction}-{column}-{index}"),
                    )
                    .unwrap();
                    assert!(
                        !cell.CurrentIsOffscreen().unwrap().as_bool(),
                        "all ten Top 5 entries must be visible"
                    );
                    let rect = cell.CurrentBoundingRectangle().unwrap();
                    assert!(
                        rect.top >= bounds.top && rect.bottom <= bounds.bottom,
                        "clipped row: {direction}/{column}/{index}: {rect:?}/{bounds:?}"
                    );
                    assert!(
                        !cell.CurrentName().unwrap().is_empty(),
                        "each seeded process must have text"
                    );
                }
            }
        }
        let mut after = GUITHREADINFO {
            cbSize: before.cbSize,
            ..Default::default()
        };
        GetGUIThreadInfo(thread, &raw mut after).unwrap();
        assert_eq!(
            before.hwndActive, after.hwndActive,
            "hover must not activate a different window"
        );
        assert_ne!(after.hwndActive, card);
        ui.open(dialogs::Feature::Hover); // Even Reactor's explicit activation path stays passive.
        thread::sleep(Duration::from_millis(400));
        GetGUIThreadInfo(thread, &raw mut after).unwrap();
        assert_eq!(before.hwndActive, after.hwndActive);
        let pin = find_automation(automation, card, "hover-pin").unwrap();
        pin.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .unwrap()
            .Invoke()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let action = loop {
            if let Some(action) = ui.actions().into_iter().find_map(|action| match action {
                Action::Hover(action) => Some(action),
                Action::Failed(error) => panic!("hover failed: {error}"),
                _ => None,
            }) {
                break action;
            }
            assert!(Instant::now() < deadline, "no pin request from hover card");
            thread::sleep(Duration::from_millis(50));
        };
        assert!(matches!(action, HoverAction::Pin(true)));
        bridge.show(anchor, true);
        wait_until(ui, || {
            window_text_contains(automation, card, tr("ui.unpin_hover_card"))
        });
        let mut updated = ui.snapshot();
        updated.metrics[0].1 = "13.4 KiB/s".into();
        ui.publish(updated);
        wait_until(ui, || window_text_contains(automation, card, "13.4 KiB/s"));
        let original = ui.snapshot();
        let mut partial = original.clone();
        let view = partial.process.as_ref().unwrap();
        let mut sample = (**view.tcp.as_ref().unwrap()).clone();
        sample.sequence += 1;
        sample.state = traffic_monitor_rs::process_monitor::CaptureState::Partial;
        let mut ranking = (*view.ranking).clone();
        ranking.observe(Some(&sample));
        let mut view = (**view).clone();
        view.ranking = Arc::new(ranking);
        partial.process = Some(Arc::new(view));
        ui.publish(partial);
        wait_until(ui, || {
            window_text_contains(automation, card, tr("ui.partial_network_attribution"))
                && window_text_contains(automation, card, "msedgewebview2.exe")
        });
        assert!(!window_text_contains(
            automation,
            card,
            tr("ui.hover_sampling_interrupted")
        ));
        ui.publish(original);
        let mut updated_bounds = RECT::default();
        GetWindowRect(card, &raw mut updated_bounds).unwrap();
        assert_eq!(
            bounds, updated_bounds,
            "sampling updates must keep the card's bounds stable"
        );
        if let Some(directory) = std::env::var_os("TM_HOVER_CAPTURE_DIR") {
            let directory = std::path::PathBuf::from(directory);
            std::fs::create_dir_all(&directory).unwrap();
            capture(card, &directory.join("hover-card.bmp"));
            let original = ui.snapshot();
            for (mode, name) in [
                (
                    traffic_monitor_rs::process_ranking::RankingColorMode::Light,
                    "hover-light.bmp",
                ),
                (
                    traffic_monitor_rs::process_ranking::RankingColorMode::Dark,
                    "hover-dark.bmp",
                ),
            ] {
                let mut themed = original.clone();
                themed.process_theme = mode;
                ui.publish(themed);
                thread::sleep(Duration::from_millis(400));
                capture(card, &directory.join(name));
            }
            ui.publish(original);
        }
        bridge.hide();
        wait_until(ui, || !IsWindowVisible(card).as_bool());
        bridge.show(
            RECT {
                left: monitor.rcWork.left,
                top: monitor.rcWork.top + 100,
                right: monitor.rcWork.left + 60,
                bottom: monitor.rcWork.top + 160,
            },
            false,
        );
        wait_until(ui, || IsWindowVisible(card).as_bool());
        assert_eq!(
            bridge.window(),
            card.0 as isize,
            "both anchors reuse the same surface"
        );
        bridge.hide();
        wait_until(ui, || !IsWindowVisible(card).as_bool());
        SetThreadDpiAwarenessContext(context);
    }
}

unsafe fn select_combo(
    ui: &ModernUi,
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
    id: &str,
    name: &str,
) {
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, IUIAutomationSelectionItemPattern,
        TreeScope_Descendants, UIA_ExpandCollapsePatternId, UIA_SelectionItemPatternId,
    };
    // SAFETY: only the fixture's private-desktop controls are queried and invoked.
    unsafe {
        let element = find_automation(automation, window, id).unwrap();
        let expand: IUIAutomationExpandCollapsePattern = element
            .GetCurrentPatternAs(UIA_ExpandCollapsePatternId)
            .unwrap();
        expand.Expand().unwrap();
        let find = || {
            let root = automation.ElementFromHandle(window).unwrap();
            let elements = root
                .FindAll(
                    TreeScope_Descendants,
                    &automation.CreateTrueCondition().unwrap(),
                )
                .unwrap();
            (0..elements.Length().unwrap())
                .filter_map(|i| elements.GetElement(i).ok())
                .find_map(|item| {
                    (item.CurrentName().ok()? == name)
                        .then(|| {
                            item.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(
                                UIA_SelectionItemPatternId,
                            )
                            .ok()
                        })
                        .flatten()
                })
        };
        wait_until(ui, || find().is_some());
        find().unwrap().Select().unwrap();
    }
}

unsafe fn window_text_contains(
    automation: &windows::Win32::UI::Accessibility::IUIAutomation,
    window: HWND,
    text: &str,
) -> bool {
    // SAFETY: the fixture queries only its own private-desktop tree.
    unsafe {
        let root = automation.ElementFromHandle(window).unwrap();
        let elements = root
            .FindAll(
                windows::Win32::UI::Accessibility::TreeScope_Descendants,
                &automation.CreateTrueCondition().unwrap(),
            )
            .unwrap();
        (0..elements.Length().unwrap()).any(|i| {
            elements
                .GetElement(i)
                .unwrap()
                .CurrentName()
                .unwrap()
                .display()
                .to_string()
                .contains(text)
        })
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
            .find(|element| element.CurrentAutomationId().is_ok_and(|value| value == id))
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
