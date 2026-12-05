#[path = "../src/test_support.rs"]
mod test_support;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    display_settings::MonitorItem,
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    taskbar_appearance::{Appearance, AppearanceStore},
    user_data::UserData,
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "tm-appearance-import-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn confirmed_host_appearance_import_uses_lite_item_order_and_keeps_the_source() {
    let fixture = Fixture::new();
    let source = fixture.0.join("source.ini");
    let original = b"[task_bar]\nfont_name=Consolas\nfont_size=14\nfont_style=3\nup_string=$Send: $\nspecify_each_item_color=true\ntask_bar_text_color=1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    let saved = AppearanceStore::new(data.root()).load().unwrap();
    assert_eq!(
        (
            saved.font.face.as_str(),
            saved.font.points,
            saved.font.style
        ),
        ("Consolas", 14, 3)
    );
    assert_eq!(saved.label(MonitorItem::Upload), "Send: ");
    assert_eq!(saved.colors.for_item(MonitorItem::CpuFrequency), [15, 16]);
    assert_eq!(saved.colors.for_item(MonitorItem::Gpu), [9, 10]);
    assert_eq!(saved.colors.for_item(MonitorItem::Disk), [11, 12]);
    assert_eq!(fs::read(&source).unwrap(), original);
    assert!(
        store
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .filter(|entry| entry.key == "font_name")
            .all(|entry| entry.status.starts_with("已应用"))
    );
}

#[test]
fn confirmed_layout_units_graphs_and_color_presets_use_the_retained_source_choices() {
    use traffic_monitor_rs::taskbar_appearance::{MemoryFormat, SpeedUnit};
    let fixture = Fixture::new();
    let source = fixture.0.join("formats.ini");
    fs::write(&source, "[task_bar]\nunit_byte=false\ntask_bar_speed_unit=2\ntask_bar_speed_short_mode=true\ntask_bar_hide_unit=true\ntask_bar_hide_percent=true\nseparate_value_unit_with_space=true\nmemory_display=2\nvalue_right_align=false\nhorizontal_arrange=true\ndigits_number=7\nitem_space=19\nvertical_margin=-4\nwindow_offset_left=-3\nwindow_offset_top=2\nshow_status_bar=true\nshow_netspeed_figure=true\ncm_graph_type=true\nshow_graph_dashed_box=true\nnetspeed_figure_max_value=73\nnetspeed_figure_max_value_unit=1\nauto_adapt_light_theme=true\ndark_default_style=1\nlight_default_style=2\nauto_save_taskbar_color_settings_to_preset=true\ngraph_color_following_system=true\n[taskbar_default_style]\ndefault3_back_color=13158600\ndefault3_status_bar_color=32768\ndefault3_specify_each_item_color=true\ndefault3_text_color=100,101,102,103,104,105,106,107,108,109,110,111,112,113,114,115,\n").unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let saved = AppearanceStore::new(data.root()).load().unwrap();
    assert_eq!(saved.format.speed, Some(SpeedUnit::MiBBits));
    assert_eq!(saved.format.memory, MemoryFormat::Available);
    assert!(
        saved.format.short
            && saved.format.hide_unit
            && saved.format.hide_percent
            && saved.format.space
    );
    assert!(saved.layout.horizontal && !saved.layout.right_align);
    assert_eq!(
        (
            saved.layout.digits,
            saved.layout.item_space,
            saved.layout.vertical_margin,
            saved.layout.offset_left,
            saved.layout.offset_top
        ),
        (7, 19, -4, -3, 2)
    );
    assert!(
        saved.graph.utilization
            && saved.graph.network
            && saved.graph.scrolling
            && saved.graph.dashed_box
            && saved.graph.network_mib
    );
    assert_eq!(saved.graph.network_max, 73);
    assert!(saved.follow_system && saved.auto_save_preset && saved.graph_follow_system);
    assert_eq!((saved.dark_preset, saved.light_preset), (1, 2));
    assert_eq!(
        (saved.presets[2].background, saved.presets[2].graph),
        (13_158_600, 32_768)
    );
    assert_eq!(
        saved.presets[2].for_item(MonitorItem::CpuFrequency),
        [114, 115]
    );
}

#[test]
fn frequency_color_comes_after_total_speed_in_the_fixed_lite_set_order() {
    let fixture = Fixture::new();
    let source = fixture.0.join("color-order.ini");
    fs::write(&source, "[task_bar]\nspecify_each_item_color=true\ntask_bar_text_color=1,2,3,4,5,6,7,8,9,10,11,12,1300,1400,15,16,\n").unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let saved = AppearanceStore::new(data.root()).load().unwrap();
    assert_eq!(saved.colors.for_item(MonitorItem::CpuFrequency), [15, 16]);
    assert_ne!(
        saved.colors.for_item(MonitorItem::CpuFrequency),
        [1300, 1400]
    );
    let retained = store.retained().unwrap().unwrap();
    assert!(
        retained
            .entries
            .iter()
            .find(|entry| entry.key == "task_bar_text_color")
            .unwrap()
            .status
            .starts_with("已应用")
    );
}

#[test]
fn short_color_lists_fill_each_missing_slot_with_the_lite_context_default() {
    let fixture = Fixture::new();
    let source = fixture.0.join("short-colors.ini");
    fs::write(&source, "[task_bar]\nspecify_each_item_color=true\ntask_bar_text_color=255\n[taskbar_default_style]\ndefault1_specify_each_item_color=true\ndefault1_text_color=11,12\ndefault2_specify_each_item_color=true\ndefault2_text_color=21,22,23\ndefault3_specify_each_item_color=true\ndefault3_text_color=31\ndefault4_specify_each_item_color=true\ndefault4_text_color=41\n").unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let saved = AppearanceStore::new(data.root()).load().unwrap();
    // Lite SettingsHelper uses the first integer of this setting's default string,
    // independently for missing label and value slots, not the previous native color.
    assert_eq!(
        saved.colors.for_item(MonitorItem::Upload),
        [255, 16_777_215]
    );
    assert_eq!(
        saved.colors.for_item(MonitorItem::CpuFrequency),
        [16_777_215; 2]
    );
    for (index, upload, download, missing) in [
        (0, [11, 12], [16_777_215; 2], 16_777_215),
        (1, [21, 22], [23, 4_574_711], 4_574_711),
        (2, [31, 31_957], [31_957; 2], 31_957),
        (3, [41, 0], [0; 2], 0),
    ] {
        let preset = &saved.presets[index];
        assert_eq!(preset.for_item(MonitorItem::Upload), upload);
        assert_eq!(preset.for_item(MonitorItem::Download), download);
        assert_eq!(preset.for_item(MonitorItem::CpuFrequency), [missing; 2]);
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one old-receipt workflow verifies inherited-unit protection, native changes and explicit replacement"
)]
fn old_receipt_never_replaces_new_native_appearance_or_inherited_shared_units_by_default() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, NetworkUnit, SettingsStore},
        taskbar_appearance::SpeedUnit,
    };
    let fixture = Fixture::new();
    let source = fixture.0.join("old.ini");
    fs::write(
        &source,
        "[task_bar]\nfont_name=Consolas\nfont_size=14\nunit_byte=false\ntask_bar_speed_unit=0\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    let native = AppearanceStore::new(data.root());
    fs::remove_file(native.path()).unwrap();
    let receipt = data.root().join("host-settings-import.json");
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    legacy
        .as_object_mut()
        .unwrap()
        .remove("appearance_baseline");
    fs::write(&receipt, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let display_store = SettingsStore::new(&data);
    let current = display_store.load().unwrap().settings;
    let chosen = DisplaySettings::new(
        current.items().to_vec(),
        NetworkUnit::Mibibytes,
        current.memory_unit(),
        current.refresh_ms(),
    )
    .unwrap();
    display_store.save(&chosen).unwrap();
    assert!(
        store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .appearance_applied
    );
    let mut saved = native.load().unwrap();
    assert_eq!(saved.font.face, "Consolas");
    assert_eq!(
        saved.format.speed, None,
        "newly supported taskbar formatting must keep later inherited native units"
    );
    assert_eq!(
        display_store.load().unwrap().settings.network_unit(),
        NetworkUnit::Mibibytes
    );
    saved.font.points = 17;
    native.save(&saved).unwrap();
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    legacy
        .as_object_mut()
        .unwrap()
        .remove("appearance_baseline");
    fs::write(&receipt, serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .appearance_applied
    );
    assert_eq!(native.load().unwrap(), saved);
    assert!(
        store
            .preview(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("保留新版修改")
    );
    assert!(
        store
            .commit(&import, ReimportPolicy::ReplaceChanges)
            .unwrap()
            .appearance_applied
    );
    let replaced = native.load().unwrap();
    assert_eq!(replaced.font.points, 14);
    assert_eq!(replaced.format.speed, Some(SpeedUnit::AutoBits1024));
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one retained-snapshot workflow proves no source reopen and native-choice protection"
)]
fn retained_appearance_activates_without_reopening_source_and_keeps_newer_unit_choices() {
    use traffic_monitor_rs::display_settings::{DisplaySettings, NetworkUnit, SettingsStore};
    let fixture = Fixture::new();
    let source = fixture.0.join("retained.ini");
    fs::write(
        &source,
        "[task_bar]\nfont_name=Consolas\nfont_size=14\nunit_byte=false\ntask_bar_speed_unit=0\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let native = AppearanceStore::new(data.root());
    fs::remove_file(native.path()).unwrap();
    let receipt = data.root().join("host-settings-import.json");
    let mut legacy: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt).unwrap()).unwrap();
    legacy
        .as_object_mut()
        .unwrap()
        .remove("appearance_baseline");
    fs::write(&receipt, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let display_store = SettingsStore::new(&data);
    let current = display_store.load().unwrap().settings;
    display_store
        .save(
            &DisplaySettings::new(
                current.items().to_vec(),
                NetworkUnit::Mibibytes,
                current.memory_unit(),
                current.refresh_ms(),
            )
            .unwrap(),
        )
        .unwrap();
    fs::remove_file(source).unwrap();
    assert!(store.promote_retained_appearance().unwrap());
    let mut saved = native.load().unwrap();
    assert_eq!(
        (saved.font.face.as_str(), saved.font.points),
        ("Consolas", 14)
    );
    assert_eq!(saved.format.speed, None);
    assert!(
        store
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .find(|entry| entry.key == "unit_byte")
            .unwrap()
            .status
            .contains("保留新版共享单位")
    );
    saved.font.points = 17;
    native.save(&saved).unwrap();
    assert!(!store.promote_retained_appearance().unwrap());
    assert_eq!(native.load().unwrap(), saved);
}

#[test]
fn appearance_save_failure_keeps_the_os_code_and_can_retry_without_changing_the_source() {
    let fixture = Fixture::new();
    let source = fixture.0.join("failure.ini");
    let original = b"[task_bar]\nfont_size=14\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let native = AppearanceStore::new(data.root());
    let blocker = native
        .path()
        .with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&blocker, b"owned fixture blocker").unwrap();
    native.save(&Appearance::default()).unwrap();
    let lock = test_support::block_replace(native.path());
    let import = HostSettingsImport::read(&source).unwrap();
    let failed = store
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert!(failed.has_failures && !failed.appearance_applied);
    assert!(
        failed.windows_error.is_some(),
        "appearance filesystem errors must retain their Windows error code through the path wrapper"
    );
    assert!(failed.summary.contains("taskbar-appearance.json"));
    assert_eq!(native.load().unwrap(), Appearance::default());
    assert_eq!(fs::read(&blocker).unwrap(), b"owned fixture blocker");
    drop(lock);
    fs::remove_file(blocker).unwrap();
    assert!(
        store
            .commit(&import, ReimportPolicy::ReplaceChanges)
            .unwrap()
            .appearance_applied
    );
    assert_eq!(native.load().unwrap().font.points, 14);
    assert_eq!(fs::read(source).unwrap(), original);
}
