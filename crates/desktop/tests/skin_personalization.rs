use std::fmt::Write as _;

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MonitorItem},
    skins::{LegacySkin, SkinFont, SkinSettings, SkinSettingsStore, SkinThemeSettings},
};

fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-skin-personalization-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    path
}
fn skin(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir(&path).unwrap();
    for file in ["background.png", "background_l.png"] {
        fs::copy(
            Path::new("tests/fixtures/skins/xml_test").join(file),
            path.join(file),
        )
        .unwrap();
    }
    let items = [
        "up",
        "down",
        "cpu",
        "memory",
        "gpu",
        "hdd",
        "cpu_freq",
        "total_speed",
        "today_traffic",
    ];
    let placements = items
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
    fs::write(path.join("skin.xml"),format!("<root><skin><font name=\"Segoe UI\" size=\"10\"/><text_color>1,2,3,4,5,6,7,8,9</text_color><specify_each_item_color>1</specify_each_item_color></skin><layout text_height=\"20\"><layout_l width=\"320\" height=\"210\">{placements}</layout_l><layout_s width=\"320\" height=\"210\">{placements}</layout_s></layout></root>")).unwrap();
    fs::canonicalize(path).unwrap()
}

#[test]
fn every_declared_metric_uses_its_own_user_label_and_color_in_the_existing_png_renderer() {
    let root = root();
    let path = skin(&root, "nine");
    let model = LegacySkin::read(&path).unwrap();
    let original = fs::read(path.join("skin.xml")).unwrap();
    assert_eq!(model.monitor_items().len(), 9);
    let content = DisplaySettings::default().content_for_items(None, &model.monitor_items());
    let mut settings = SkinSettings {
        directory: Some(path.clone()),
        large: true,
        ..Default::default()
    };
    let before = model.render_png(&content, &settings, 144).unwrap();
    for (i, item) in model.monitor_items().into_iter().enumerate() {
        settings.set_label_override(item, format!("Custom {i}: "));
        settings.set_color_override(item, 0x0022_44aa + u32::try_from(i).unwrap());
    }
    let texts = model.text(&content, &settings);
    for (i, text) in texts.iter().enumerate() {
        assert_eq!(text.label, format!("Custom {i}: "));
        assert_eq!(text.color, 0x0022_44aa + u32::try_from(i).unwrap());
    }
    let after = model.render_png(&content, &settings, 144).unwrap();
    assert_ne!(before.pixels, after.pixels);
    assert_eq!(fs::read(path.join("skin.xml")).unwrap(), original);
    settings.clear_labels();
    settings.clear_colors();
    assert!(!settings.has_label_overrides());
    assert!(!settings.has_color_overrides());
    for item in model.monitor_items() {
        assert_eq!(settings.label_override(item), None);
        assert_eq!(settings.color_override(item), None);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn two_skin_drafts_restore_fonts_labels_and_colors_and_survive_restart_and_theme_selection() {
    let root = root();
    let a = skin(&root, "a");
    let b = skin(&root, "b");
    let store = SkinSettingsStore::new(&root);
    let mut settings = SkinSettings::default();
    settings.select_directory(Some(a.clone())).unwrap();
    settings.font = Some(SkinFont {
        name: "Segoe UI".into(),
        points: 11,
        style: 1,
    });
    settings.set_label_override(MonitorItem::Gpu, "GPU A".into());
    settings.set_color_override(MonitorItem::Gpu, 0x0000_00ff);
    settings.select_directory(Some(b.clone())).unwrap();
    assert_eq!(settings.label_override(MonitorItem::Gpu), None);
    settings.font = Some(SkinFont {
        name: "Consolas".into(),
        points: 13,
        style: 2,
    });
    settings.set_label_override(MonitorItem::Gpu, "GPU B".into());
    settings.set_color_override(MonitorItem::Gpu, 0x00ff_0000);
    assert!(!store.path().exists(), "draft switching must not persist");
    settings.select_directory(Some(a.clone())).unwrap();
    assert_eq!(settings.font.as_ref().unwrap().points, 11);
    assert_eq!(settings.label_override(MonitorItem::Gpu), Some("GPU A"));
    assert_eq!(settings.color_override(MonitorItem::Gpu), Some(0x0000_00ff));
    store.save(&settings).unwrap();
    let restored = store.load().unwrap();
    assert_eq!(restored, settings);
    let version: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    assert_eq!(
        version["version"], 2,
        "extended profiles use a format old binaries cannot overwrite"
    );
    let theme = SkinThemeSettings {
        auto_adapt: true,
        dark_directory: Some(b),
        light_directory: Some(a),
    };
    let dark = theme.selection(&restored, false).unwrap();
    assert_eq!(dark.font.as_ref().unwrap().points, 13);
    assert_eq!(dark.label_override(MonitorItem::Gpu), Some("GPU B"));
    assert_eq!(dark.color_override(MonitorItem::Gpu), Some(0x00ff_0000));
    let light = theme.selection(&restored, true).unwrap();
    assert_eq!(light.label_override(MonitorItem::Gpu), Some("GPU A"));
    assert_eq!(
        store.load().unwrap(),
        restored,
        "effective theme must not change the manual profile"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn existing_four_item_settings_load_without_migration_or_resource_writes() {
    let root = root();
    let path = skin(&root, "legacy");
    let store = SkinSettingsStore::new(&root);
    let old = serde_json::json!({"version":1,"settings":{"directory":path,"large":true,"font":null,"colors":[1,2,3,4],"labels":["TX","RX","CPU","RAM"]}});
    fs::write(store.path(), serde_json::to_vec(&old).unwrap()).unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.label_override(MonitorItem::Upload), Some("TX"));
    assert_eq!(loaded.color_override(MonitorItem::Memory), Some(4));
    assert!(loaded.profiles.is_empty());
    assert!(loaded.item_overrides.is_empty());
    store.save(&loaded).unwrap();
    let current: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    assert_eq!(current, old);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_current_or_cached_skin_preferences_do_not_replace_the_saved_file() {
    let root = root();
    let a = skin(&root, "a");
    let b = skin(&root, "b");
    let store = SkinSettingsStore::new(&root);
    let mut settings = SkinSettings::default();
    settings.select_directory(Some(a)).unwrap();
    settings.set_label_override(MonitorItem::Gpu, "A".into());
    store.save(&settings).unwrap();
    let before = fs::read(store.path()).unwrap();
    let mut invalid = settings.clone();
    invalid.set_color_override(MonitorItem::Gpu, 0x0100_0000);
    assert!(store.save(&invalid).is_err());
    invalid.select_directory(Some(b)).unwrap();
    assert!(
        store.save(&invalid).is_err(),
        "cached profiles must also be validated"
    );
    assert_eq!(fs::read(store.path()).unwrap(), before);
    fs::remove_dir_all(root).unwrap();
}
