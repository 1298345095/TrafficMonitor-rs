use std::path::Path;
use traffic_monitor_rs::skins::{SkinSettings, SkinThemeSettings, SkinThemeStore};

#[path = "../src/skin_window.rs"]
#[allow(dead_code)]
mod skin_window;

#[test]
fn theme_selection_preserves_manual_directory_layout_and_overrides_across_restart() {
    let root = std::env::temp_dir().join(format!("tm-theme-skins-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let manual = SkinSettings {
        directory: Some("tests/fixtures/skins/legacy11".into()),
        large: true,
        colors: Some([255; 4]),
        ..Default::default()
    };
    let preferences = SkinThemeSettings {
        auto_adapt: true,
        dark_directory: Some("tests/fixtures/skins/legacy03".into()),
        light_directory: manual.directory.clone(),
    };
    let store = SkinThemeStore::new(&root);
    store.save(&preferences).unwrap();
    let restored = store.load().unwrap();
    for light in [false, true, false] {
        let selected = restored.selection(&manual, light).unwrap();
        assert!(selected.large);
        assert_eq!(selected.colors, Some([255; 4]));
        assert!(
            selected
                .directory
                .unwrap()
                .ends_with(if light { "legacy11" } else { "legacy03" })
        );
    }
    let mut disabled = restored;
    disabled.auto_adapt = false;
    assert_eq!(disabled.selection(&manual, false).unwrap(), manual);
    assert_eq!(
        manual.directory.as_deref(),
        Some(Path::new("tests/fixtures/skins/legacy11"))
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[allow(
    unsafe_code,
    clippy::too_many_lines,
    reason = "native user boundary on an owned invisible desktop"
)]
fn native_skin_settings_and_synthetic_theme_targets_use_existing_bmp_and_png_renderers() {
    use traffic_monitor_rs::{
        display_settings::DisplaySettings,
        floating::{FloatingSettings, FloatingWindow},
        localization::{LanguageSession, LanguageStore, initialize},
        skins::LegacySkin,
    };
    use windows::{
        Win32::{
            Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            },
            System::{StationsAndDesktops::*, Threading::GetCurrentThreadId},
            UI::{
                HiDpi::{
                    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                    SetThreadDpiAwarenessContext,
                },
                WindowsAndMessaging::*,
            },
        },
        core::{PCWSTR, w},
    };
    fn trace_thread_windows(stage: &str) {
        use windows::{
            Win32::{
                Foundation::{HWND, LPARAM},
                System::Com::{APTTYPE, APTTYPEQUALIFIER, CoGetApartmentType},
            },
            core::BOOL,
        };

        unsafe extern "system" fn collect(hwnd: HWND, context: LPARAM) -> BOOL {
            // SAFETY: EnumThreadWindows invokes this callback synchronously with
            // the live Vec pointer supplied immediately below.
            unsafe { (&mut *(context.0 as *mut Vec<HWND>)).push(hwnd) };
            BOOL(1)
        }

        // SAFETY: diagnostics inspect only this test thread's windows and COM
        // apartment. They create no windows and do not initialize an apartment.
        unsafe {
            let thread = GetCurrentThreadId();
            let mut windows = Vec::<HWND>::new();
            let _ = EnumThreadWindows(
                thread,
                Some(collect),
                LPARAM((&raw mut windows) as isize),
            );
            let mut previous = None;
            while let Ok(hwnd) = FindWindowExW(
                Some(HWND_MESSAGE),
                previous,
                PCWSTR::null(),
                PCWSTR::null(),
            ) {
                previous = Some(hwnd);
                if GetWindowThreadProcessId(hwnd, None) == thread && !windows.contains(&hwnd) {
                    windows.push(hwnd);
                }
            }
            let mut kind = APTTYPE::default();
            let mut qualifier = APTTYPEQUALIFIER::default();
            let apartment = CoGetApartmentType(&mut kind, &mut qualifier)
                .map(|()| (kind, qualifier));
            println!("graphics cleanup [{stage}]: thread={thread}; apartment={apartment:?}");
            for hwnd in windows {
                let mut class = [0_u16; 256];
                let class_len = GetClassNameW(hwnd, &mut class);
                let mut title = [0_u16; 256];
                let title_len = GetWindowTextW(hwnd, &mut title);
                println!(
                    "graphics cleanup [{stage}]: hwnd={hwnd:?}; class={:?}; title={:?}",
                    String::from_utf16_lossy(&class[..class_len as usize]),
                    String::from_utf16_lossy(&title[..title_len as usize]),
                );
            }
        }
    }
    if std::env::var_os("TM_THEME_SKIN_CHILD").is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "native_skin_settings_and_synthetic_theme_targets_use_existing_bmp_and_png_renderers", "--test-threads=1", "--nocapture"]).env("TM_THEME_SKIN_CHILD", "1").output().unwrap();
        println!("{}", String::from_utf8_lossy(&output.stdout));
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    let language_root =
        std::env::temp_dir().join(format!("tm-theme-locale-{}", std::process::id()));
    initialize(LanguageSession::start(&LanguageStore::new(&language_root), "en-US").unwrap())
        .unwrap();
    // SAFETY: fresh child owns every HWND and desktop; the input desktop is never switched.
    unsafe {
        let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.ThemeSkins.{}", std::process::id())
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
            w!("theme skin fixture parent"),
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
        let manual = SkinSettings {
            directory: Some("tests/fixtures/skins/legacy11".into()),
            large: true,
            colors: Some([255; 4]),
            ..Default::default()
        };
        let preferences = SkinThemeSettings {
            auto_adapt: true,
            dark_directory: manual.directory.clone(),
            light_directory: Some("tests/fixtures/skins/xml_test".into()),
        };
        let settings_window = skin_window::SkinWindow::create(parent).unwrap();
        settings_window.show(&manual);
        settings_window.set_theme(&preferences);
        let hwnd = FindWindowW(w!("TrafficMonitorRs.SkinSettings.v1"), None).unwrap();
        let read_text = |window| {
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(window)).unwrap() + 1];
            let length = GetWindowTextW(window, &mut text);
            String::from_utf16_lossy(&text[..usize::try_from(length).unwrap()])
        };
        assert_eq!(
            read_text(GetDlgItem(Some(hwnd), 3408).unwrap()),
            "Follow system light/dark theme (apply the current theme immediately)"
        );
        for caption in [
            "Dark theme skin folder",
            "Light theme skin folder",
            "The folder above is the manual choice; turning off automatic adaptation restores it. Theme changes preserve the layout and overrides.",
        ] {
            let caption: Vec<_> = caption.encode_utf16().chain(Some(0)).collect();
            assert!(
                FindWindowExW(Some(hwnd), None, w!("STATIC"), PCWSTR(caption.as_ptr())).is_ok()
            );
        }
        let literal = SkinSettings {
            directory: Some(r"C:\用户\皮肤{0}\manual".into()),
            ..manual.clone()
        };
        settings_window.show(&literal);
        assert_eq!(
            settings_window.candidate().unwrap().directory,
            literal.directory
        );
        settings_window.show(&manual);
        for (source, expected) in [
            (
                "ui.theme_skin_choices_were_not_saved_or_applied",
                "Theme skin choices were not saved or applied: C:\\用户\\皮肤{0}\\missing.bmp",
            ),
            (
                "ui.the_theme_target_could_not_be_loaded_the_current_appearance_is_retained_edit_the_folder",
                "The theme target could not be loaded; the current appearance is retained: C:\\用户\\皮肤{0}\\missing.bmp. Edit the folder or turn off automatic adaptation.",
            ),
            (
                "ui.the_skin_operation_did_not_complete_you_can_edit_the_path_or_restore_the_default_appeara",
                "The skin operation did not complete: C:\\用户\\皮肤{0}\\missing.bmp\r\nYou can edit the path or restore the default appearance.",
            ),
            (
                "ui.theme_skin_settings_could_not_be_read_or_activated",
                "Theme skin settings could not be read or activated: C:\\用户\\皮肤{0}\\missing.bmp",
            ),
        ] {
            settings_window.result(&traffic_monitor_rs::localization::format(
                source,
                &[r"C:\用户\皮肤{0}\missing.bmp"],
            ));
            assert_eq!(read_text(GetDlgItem(Some(hwnd), 3404).unwrap()), expected);
        }
        settings_window.result(traffic_monitor_rs::localization::text(
            "ui.theme_skin_choices_were_saved_independently_see_skin_settings_for_the_loading_result",
        ));
        assert_eq!(
            read_text(GetDlgItem(Some(hwnd), 3404).unwrap()),
            "\r\nTheme skin choices were saved independently; see skin settings for the loading result."
        );
        assert_eq!(settings_window.candidate().unwrap(), manual);
        assert_eq!(settings_window.theme_candidate(), preferences);
        settings_window.result("synthetic theme fixture");
        let content = DisplaySettings::default().content(None);
        let view =
            FloatingWindow::create(parent, FloatingSettings::default(), content.clone()).unwrap();
        let dpi = GetDpiForWindow(view.hwnd());
        let source_png = std::fs::read("tests/fixtures/skins/xml_test/background.png").unwrap();
        for light in [false, true, false, true] {
            let selected = preferences.selection(&manual, light).unwrap();
            let model = LegacySkin::read(selected.directory.as_ref().unwrap()).unwrap();
            let expected = if light { (232, 107) } else { (174, 41) };
            assert_eq!((model.large.width, model.large.height), expected);
            assert_eq!(model.png, light);
            view.set_skin(Some(model), selected).unwrap();
            view.update(content.clone()).unwrap();
            let bounds = view.bounds().unwrap();
            assert_eq!(
                bounds.right - bounds.left,
                expected.0 * i32::try_from(dpi).unwrap() / 96
            );
            println!(
                "synthetic light={light}; native renderer={}; dpi={dpi}; bounds={bounds:?}",
                if light { "XML/PNG" } else { "INI/BMP" }
            );
        }
        let before = view.bounds().unwrap();
        let mut invalid = LegacySkin::read(Path::new("tests/fixtures/skins/legacy11")).unwrap();
        invalid.background_large = Path::new("missing-theme-background.bmp").into();
        assert!(view.set_skin(Some(invalid), manual.clone()).is_err());
        assert_eq!(view.bounds().unwrap(), before);
        let mut invalid_render =
            LegacySkin::read(Path::new("tests/fixtures/skins/xml_test")).unwrap();
        invalid_render.large.width = 0;
        assert!(view.set_skin(Some(invalid_render), manual.clone()).is_err());
        assert_eq!(view.bounds().unwrap(), before);
        let missing = SkinThemeSettings {
            auto_adapt: true,
            ..Default::default()
        };
        assert!(
            missing
                .selection(&manual, false)
                .unwrap_err()
                .to_string()
                .contains("深色")
        );
        let disabled = SkinThemeSettings {
            auto_adapt: false,
            ..preferences.clone()
        };
        let selected = disabled.selection(&manual, true).unwrap();
        view.set_skin(
            Some(LegacySkin::read(selected.directory.as_ref().unwrap()).unwrap()),
            selected,
        )
        .unwrap();
        // Integration verification of the composed preferences and renderer rollback.
        // The owned HWND stays on this invisible desktop; no OS DPI/theme value is changed.
        let caller_dpi = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut choices = view.settings();
        choices.opacity = Some(60);
        choices.allow_outside = Some(true);
        choices.position = Some((-9000, -4000));
        view.apply(choices).unwrap();
        let choices = view.settings();
        for light in [false, true, false] {
            let selected = preferences.selection(&manual, light).unwrap();
            view.set_skin(
                Some(LegacySkin::read(selected.directory.as_ref().unwrap()).unwrap()),
                selected,
            )
            .unwrap();
            assert_eq!(view.settings(), choices);
            let bounds = view.bounds().unwrap();
            assert_eq!((bounds.left, bounds.top), (-9000, -4000));
            println!(
                "joint rollback setup: light={light}; dpi={dpi}; settings={choices:?}; bounds={bounds:?}"
            );
        }
        let before = view.bounds().unwrap();
        let alpha = view.presentation_alpha();
        assert_eq!(alpha, 153);
        let mut invalid_render =
            LegacySkin::read(Path::new("tests/fixtures/skins/xml_test")).unwrap();
        invalid_render.large.width = 0;
        let failure = view
            .set_skin(Some(invalid_render), manual.clone())
            .unwrap_err();
        assert_eq!(view.settings(), choices);
        assert_eq!(view.bounds().unwrap(), before);
        let alpha = view.presentation_alpha();
        assert_eq!(alpha, 153);
        println!(
            "joint rollback failure: {failure}; restored alpha={alpha}; settings={:?}; bounds={before:?}",
            view.settings()
        );
        view.recover().unwrap();
        let recovered = view.bounds().unwrap();
        let mut expected = choices;
        expected.position = Some((recovered.left, recovered.top));
        assert_eq!(view.settings(), expected);
        assert!(IsWindowVisible(view.hwnd()).as_bool());
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap(),
            ..Default::default()
        };
        assert!(
            GetMonitorInfoW(
                MonitorFromWindow(view.hwnd(), MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .as_bool()
        );
        assert!(recovered.left >= monitor.rcWork.left && recovered.top >= monitor.rcWork.top);
        assert!(
            recovered.right <= monitor.rcWork.right && recovered.bottom <= monitor.rcWork.bottom
        );
        let alpha = view.presentation_alpha();
        assert_eq!(alpha, 153);
        println!(
            "joint rollback recovered: dpi={dpi}; alpha={alpha}; settings={:?}; bounds={recovered:?}; work={:?}",
            view.settings(),
            monitor.rcWork
        );
        SetThreadDpiAwarenessContext(caller_dpi);
        assert_eq!(
            std::fs::read("tests/fixtures/skins/xml_test/background.png").unwrap(),
            source_png
        );
        trace_thread_windows("before view drop");
        drop(view);
        trace_thread_windows("after view drop");
        drop(settings_window);
        DestroyWindow(parent).unwrap();
        SetThreadDesktop(previous).unwrap_or_else(|error| {
            trace_thread_windows("desktop restore failed");
            panic!("restore isolated theme-test desktop: {error}");
        });
        CloseDesktop(desktop).unwrap();
    }
}

#[test]
fn failed_theme_preference_save_retains_the_previous_file_and_missing_targets_are_explicit() {
    let root = std::env::temp_dir().join(format!("tm-theme-save-failure-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = SkinThemeStore::new(&root);
    store.save(&SkinThemeSettings::default()).unwrap();
    let before = std::fs::read(store.path()).unwrap();
    let temporary = store
        .path()
        .with_extension(format!("{}.tmp", std::process::id()));
    std::fs::create_dir(&temporary).unwrap();
    let preferences = SkinThemeSettings {
        auto_adapt: true,
        ..Default::default()
    };
    assert!(store.save(&preferences).is_err());
    assert_eq!(std::fs::read(store.path()).unwrap(), before);
    assert!(
        preferences
            .selection(&SkinSettings::default(), true)
            .unwrap_err()
            .to_string()
            .contains("浅色")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn retained_theme_names_activate_without_reopening_source_and_native_choices_win() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("tm-theme-import-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("config.ini");
    let bytes = b"[skins]\nskin_auto_adapt=true\nskin_name_dark_mode=\\legacy03\nskin_name_light_mode=../wrong\n";
    std::fs::write(&source, bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let data = UserData::open_at(root.join("new")).unwrap();
    let host = HostSettingsStore::new(&data);
    host.commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    std::fs::remove_file(&source).unwrap();
    assert!(host.promote_retained_skin_themes().unwrap());
    let store = SkinThemeStore::new(data.root());
    let mut settings = store.load().unwrap();
    assert!(settings.auto_adapt);
    assert_eq!(
        settings.dark_directory,
        Some(import.source.parent().unwrap().join("skins/legacy03"))
    );
    assert!(settings.light_directory.is_none());
    assert!(
        host.retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .any(|e| e.key == "skin_name_light_mode" && e.status.contains("原名称已保留"))
    );
    settings.auto_adapt = false;
    store.save(&settings).unwrap();
    assert!(!host.promote_retained_skin_themes().unwrap());
    assert_eq!(store.load().unwrap(), settings);
    assert_eq!(host.retained().unwrap().unwrap().source_bytes, bytes);
    std::fs::remove_dir_all(root).unwrap();
}
