use std::path::Path;
use traffic_monitor_rs::{display_settings::MonitorItem, skins::LegacySkin};

#[test]
fn reads_original_ini_layouts_and_resources_without_conversion() {
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/legacy11")).unwrap();
    assert_eq!((skin.large.width, skin.large.height), (174, 41));
    assert_eq!((skin.small.width, skin.small.height), (90, 41));
    assert_eq!(skin.font.name, "Segoe UI Semibold");
    assert_eq!(skin.font.points, 10);
    assert!(skin.no_label);
    let upload = &skin.large.items[0];
    assert_eq!(upload.item, Some(MonitorItem::Upload));
    assert_eq!(
        (upload.x, upload.y, upload.width, upload.align),
        (16, 1, 69, 1)
    );
    assert_eq!(
        skin.background_large.file_name().unwrap(),
        "background_l.bmp"
    );
    assert_eq!(skin.colors, [16_777_215; 4]);
}

#[test]
fn retained_skin_selection_and_overrides_activate_once_and_protect_native_changes() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        skins::SkinSettingsStore,
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("tm-legacy-skin-import-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("config.ini");
    std::fs::write(&source,b"[config]\nskin_selected=legacy11\nshow_cpu_memory=true\n[skin_legacy11]\nfont_name=Segoe UI\nfont_size=12\ntext_color=255,65280,16711680,0\nspecify_each_item_color=true\nup_string=TX: \n").unwrap();
    let data = UserData::open_at(root.join("new")).unwrap();
    let host = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    host.commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    let store = SkinSettingsStore::new(data.root());
    let mut settings = store.load().unwrap();
    assert!(settings.large);
    assert_eq!(
        settings.directory.as_ref().unwrap(),
        &import.source.parent().unwrap().join("skins/legacy11")
    );
    assert_eq!(settings.colors, Some([255, 65_280, 16_711_680, 0]));
    assert_eq!(settings.font.as_ref().unwrap().points, 12);
    settings.large = false;
    store.save(&settings).unwrap();
    host.commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(store.load().unwrap(), settings);
    assert!(!host.promote_retained_skins().unwrap());
    assert_eq!(std::fs::read(&source).unwrap(), import.source_bytes);
    // Simulate a retained receipt created before skins became available. Its source can disappear.
    std::fs::remove_file(store.path()).unwrap();
    std::fs::remove_file(&source).unwrap();
    assert!(host.promote_retained_skins().unwrap());
    assert_eq!(store.load().unwrap().font.unwrap().points, 12);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn original_ini_spacing_precedence_defaults_and_unknown_items_have_explicit_results() {
    let root = std::env::temp_dir().join(format!("tm-legacy-skin-parser-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for name in ["background.bmp", "background_l.bmp"] {
        std::fs::copy(
            Path::new("tests/fixtures/skins/legacy03").join(name),
            root.join(name),
        )
        .unwrap();
    }
    std::fs::write(root.join("skin.ini"),b"[skin]\ntext_color=255\ntext_color = 65280\n[layout]\nwidth_l=220\nwidth_l = 300\nshow_gpu_l=true\n").unwrap();
    let skin = LegacySkin::read(&root).unwrap();
    assert_eq!(skin.large.width, 300);
    assert_eq!(skin.colors, [65280; 4]);
    assert_eq!((skin.small.items[2].x, skin.small.items[2].width), (0, 0));
    assert!(skin.warnings[0].contains("show_gpu_l"));
    std::fs::write(root.join("skin.ini"), b"[layout]\nwidth_l=oops\n").unwrap();
    assert!(
        LegacySkin::read(&root)
            .unwrap_err()
            .to_string()
            .contains("width_l")
    );
    std::fs::write(root.join("skin.ini"), b"[skin]\ntext_color=255\n").unwrap();
    std::fs::remove_file(root.join("background.bmp")).unwrap();
    assert!(
        LegacySkin::read(&root)
            .unwrap_err()
            .to_string()
            .contains("background.bmp")
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn skin_metrics_are_identified_independently_of_taskbar_selection() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, NetworkUnit},
        skins::{SKIN_ITEMS, SkinSettings},
    };
    let settings = DisplaySettings::new(
        vec![MonitorItem::Cpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let skin = LegacySkin::read(Path::new("tests/fixtures/skins/legacy03")).unwrap();
    let content = settings.content_for_items(None, &SKIN_ITEMS);
    let text = skin.text(
        &content,
        &SkinSettings {
            large: true,
            ..Default::default()
        },
    );
    assert_eq!(text.len(), 4);
    assert_eq!(text[0].placement.item, Some(MonitorItem::Upload));
    assert_eq!(text[0].value, "采样中");
    assert_eq!(text[3].placement.item, Some(MonitorItem::Memory));
    assert_eq!(text[3].value, "不可用");
    assert_eq!(settings.content(None).lines(), ["CPU 采样中"]);
}

#[test]
fn invalid_imported_skin_override_preserves_source_and_other_applicable_groups() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        skins::SkinSettingsStore,
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!(
        "tm-legacy-skin-invalid-import-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("config.ini");
    let bytes=b"[general]\nmonitor_time_span=500\n[config]\nskin_selected=custom\n[skin_custom]\nfont_size=oops\n";
    std::fs::write(&source, bytes).unwrap();
    let data = UserData::open_at(root.join("new")).unwrap();
    let host = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    let result = host
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(result.has_failures);
    assert!(result.summary.contains("字号"));
    assert_eq!(result.display.unwrap().refresh_ms(), 500);
    assert!(
        SkinSettingsStore::new(data.root())
            .load()
            .unwrap()
            .font
            .is_none()
    );
    assert_eq!(host.retained().unwrap().unwrap().source_bytes, bytes);
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn relative_skin_choice_loads_after_restart_from_a_different_working_directory() {
    use traffic_monitor_rs::skins::{SkinSettings, SkinSettingsStore};
    if let Some(root) = std::env::var_os("TM_SKIN_RELATIVE_STORE") {
        let selected = SkinSettingsStore::new(Path::new(&root)).load().unwrap();
        let restored = LegacySkin::read(selected.directory.as_ref().unwrap()).unwrap();
        assert_eq!((restored.large.width, restored.large.height), (174, 41));
        return;
    }
    let root = std::env::temp_dir().join(format!("tm-skin-cwd-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let settings = SkinSettings {
        directory: Some("tests/fixtures/skins/legacy11".into()),
        ..Default::default()
    };
    SkinSettingsStore::new(&root).save(&settings).unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "relative_skin_choice_loads_after_restart_from_a_different_working_directory",
            "--test-threads=1",
        ])
        .env("TM_SKIN_RELATIVE_STORE", &root)
        .current_dir(&root)
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    assert!(
        child.status.success(),
        "{}{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
}
