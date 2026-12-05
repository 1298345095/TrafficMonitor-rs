#[path = "../src/test_support.rs"]
mod test_support;

use std::path::Path;
use traffic_monitor_rs::skins::{SkinSettings, SkinThemeSettings, SkinThemeStore};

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
    let lock = test_support::block_replace(store.path());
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
    drop(lock);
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
