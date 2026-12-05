#[path = "../src/test_support.rs"]
mod test_support;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    display_settings::{MonitorItem, SettingsStore},
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    taskbar_appearance::AppearanceStore,
    user_data::UserData,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "tm-total-today-import-{}-{}",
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
fn confirmed_total_today_mask_labels_and_colors_follow_the_fixed_lite_ids() {
    let fixture = Fixture::new();
    let source = fixture.0.join("source.ini");
    // Bits are enum IDs 10/11/12; Lite order is total/frequency/today = 6/7/8.
    let original = b"[task_bar]\ntbar_display_item=7168\nitem_order=8,6,7\ntotal_speed_string=$Total raw: $\ntoday_traffic_string=$Today raw: $\nspecify_each_item_color=true\ntask_bar_text_color=1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,\n[taskbar_default_style]\ndefault2_specify_each_item_color=true\ndefault2_text_color=101,102,103,104,105,106,107,108,109,110,111,112,113,114,115,116,117,118,\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings.items(),
        &[
            MonitorItem::TodayTraffic,
            MonitorItem::TotalSpeed,
            MonitorItem::CpuFrequency,
        ]
    );
    let saved = AppearanceStore::new(data.root()).load().unwrap();
    assert_eq!(saved.label(MonitorItem::TotalSpeed), "Total raw: ");
    assert_eq!(saved.label(MonitorItem::TodayTraffic), "Today raw: ");
    assert_eq!(saved.colors.for_item(MonitorItem::TotalSpeed), [13, 14]);
    assert_eq!(saved.colors.for_item(MonitorItem::CpuFrequency), [15, 16]);
    assert_eq!(saved.colors.for_item(MonitorItem::TodayTraffic), [17, 18]);
    assert_eq!(
        saved.presets[1].for_item(MonitorItem::TotalSpeed),
        [113, 114]
    );
    assert_eq!(
        saved.presets[1].for_item(MonitorItem::TodayTraffic),
        [117, 118]
    );
    for entry in store.retained().unwrap().unwrap().entries {
        assert!(
            entry.status.starts_with("已应用"),
            "{}: {}",
            entry.key,
            entry.status
        );
    }
    assert_eq!(fs::read(source).unwrap(), original);
}

fn retained_v32_fixture(fixture: &Fixture) -> (UserData, Vec<u8>) {
    let source = fixture.0.join("retained.ini");
    let original = b"[task_bar]\ntbar_display_item=5121\nitem_order=8,0,6\nfont_name=Consolas\ntotal_speed_string=$Total retained: $\ntoday_traffic_string=$Today retained: $\nspecify_each_item_color=true\ntask_bar_text_color=1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,\n[taskbar_default_style]\ndefault2_specify_each_item_color=true\ndefault2_text_color=101,102,103,104,105,106,107,108,109,110,111,112,113,114,115,116,117,118,\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    // Recreate the persisted v32 state: the confirmed source was retained in full,
    // but only Upload and the first nine native appearance slots were supported.
    let display_store = SettingsStore::new(&data);
    let current = display_store.load().unwrap().settings;
    display_store
        .save(&current.with_items(vec![MonitorItem::Upload]).unwrap())
        .unwrap();
    let native = AppearanceStore::new(data.root());
    let mut old_appearance = serde_json::to_value(native.load().unwrap()).unwrap();
    old_appearance["items"].as_array_mut().unwrap().truncate(9);
    old_appearance["colors"]["items"]
        .as_array_mut()
        .unwrap()
        .truncate(9);
    for preset in old_appearance["presets"].as_array_mut().unwrap() {
        preset["items"].as_array_mut().unwrap().truncate(9);
    }
    fs::write(native.path(), serde_json::to_vec(&old_appearance).unwrap()).unwrap();
    let receipt_path = data.root().join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt["display_baseline"]["items"] = serde_json::json!(["upload"]);
    receipt["appearance_baseline"] = old_appearance;
    for entry in receipt["entries"].as_array_mut().unwrap() {
        match entry["key"].as_str().unwrap() {
            "tbar_display_item" | "item_order" => {
                entry["status"] =
                    "部分应用：可用监控项已应用；其余项目或序号未生效，原值已保留".into();
            }
            "total_speed_string" | "today_traffic_string" => {
                entry["status"] = "未生效：此值或格式尚未映射；原值已保留".into();
            }
            key if key.ends_with("text_color") => {
                entry["status"] = "部分应用：任务栏内建颜色已保存；其余颜色原值保留".into();
            }
            _ => {}
        }
    }
    fs::write(receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    fs::remove_file(source).unwrap();
    (data, original.to_vec())
}

#[test]
fn retained_v32_values_activate_once_without_the_source_and_preserve_existing_appearance() {
    let fixture = Fixture::new();
    let (data, original) = retained_v32_fixture(&fixture);
    let store = HostSettingsStore::new(&data);
    let native = AppearanceStore::new(data.root());
    let before = native.load().unwrap();
    assert!(store.promote_retained_total_today_display().unwrap());
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings.items(),
        &[
            MonitorItem::TodayTraffic,
            MonitorItem::Upload,
            MonitorItem::TotalSpeed,
        ]
    );
    assert!(store.promote_retained_total_today_appearance().unwrap());
    let saved = native.load().unwrap();
    assert_eq!(saved.font, before.font);
    assert_eq!(saved.layout, before.layout);
    assert_eq!(
        saved.colors.for_item(MonitorItem::Upload),
        before.colors.for_item(MonitorItem::Upload)
    );
    assert_eq!(saved.label(MonitorItem::TotalSpeed), "Total retained: ");
    assert_eq!(saved.label(MonitorItem::TodayTraffic), "Today retained: ");
    assert_eq!(saved.colors.for_item(MonitorItem::TotalSpeed), [13, 14]);
    assert_eq!(saved.colors.for_item(MonitorItem::TodayTraffic), [17, 18]);
    assert_eq!(
        saved.presets[1].for_item(MonitorItem::TotalSpeed),
        [113, 114]
    );
    assert_eq!(
        saved.presets[1].for_item(MonitorItem::TodayTraffic),
        [117, 118]
    );
    assert!(!store.promote_retained_total_today_display().unwrap());
    assert!(!store.promote_retained_total_today_appearance().unwrap());
    let retained = store.retained().unwrap().unwrap();
    assert_eq!(retained.source_bytes, original);
    assert!(!retained.source.exists());
    for entry in retained.entries {
        assert!(
            entry.status.starts_with("已应用"),
            "{}: {}",
            entry.key,
            entry.status
        );
    }
}

#[test]
fn preserving_an_unknown_receipt_never_authorizes_later_activation_but_replace_does() {
    let fixture = Fixture::new();
    let (data, _) = retained_v32_fixture(&fixture);
    let store = HostSettingsStore::new(&data);
    let display_store = SettingsStore::new(&data);
    let chosen_display = display_store
        .load()
        .unwrap()
        .settings
        .with_items(vec![MonitorItem::Cpu])
        .unwrap();
    display_store.save(&chosen_display).unwrap();
    let native = AppearanceStore::new(data.root());
    let mut chosen_appearance = native.load().unwrap();
    chosen_appearance.font.face = "Native chosen font".into();
    chosen_appearance.layout.item_space = 23;
    native.save(&chosen_appearance).unwrap();
    let receipt_path = data.root().join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt.as_object_mut().unwrap().remove("display_baseline");
    receipt
        .as_object_mut()
        .unwrap()
        .remove("appearance_baseline");
    fs::write(receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let retained = store.retained().unwrap().unwrap();
    let preserved = store
        .commit(&retained, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(preserved.display.is_none() && !preserved.appearance_applied);
    assert!(
        !store.promote_retained_total_today_display().unwrap(),
        "a Preserve reimport must not manufacture the missing display baseline"
    );
    assert!(!store.promote_retained_total_today_appearance().unwrap());
    assert_eq!(display_store.load().unwrap().settings, chosen_display);
    assert_eq!(native.load().unwrap(), chosen_appearance);
    let replaced = store
        .commit(&retained, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert!(replaced.display.is_some() && replaced.appearance_applied);
    assert_eq!(
        display_store.load().unwrap().settings.items(),
        &[
            MonitorItem::TodayTraffic,
            MonitorItem::Upload,
            MonitorItem::TotalSpeed,
        ]
    );
    let appearance = native.load().unwrap();
    assert_eq!(appearance.font.face, "Consolas");
    assert_eq!(appearance.layout.item_space, 23);
    assert_eq!(
        appearance.label(MonitorItem::TotalSpeed),
        "Total retained: "
    );
    assert_eq!(
        appearance.colors.for_item(MonitorItem::TodayTraffic),
        [17, 18]
    );
}

#[test]
fn known_receipts_keep_later_native_display_and_appearance_choices() {
    let fixture = Fixture::new();
    let (data, _) = retained_v32_fixture(&fixture);
    let store = HostSettingsStore::new(&data);
    let display_store = SettingsStore::new(&data);
    let chosen_display = display_store
        .load()
        .unwrap()
        .settings
        .with_items(vec![MonitorItem::Cpu])
        .unwrap();
    display_store.save(&chosen_display).unwrap();
    let native = AppearanceStore::new(data.root());
    let mut chosen_appearance = native.load().unwrap();
    chosen_appearance.font.points = 17;
    chosen_appearance.item_mut(MonitorItem::TotalSpeed).label = Some("Native total".into());
    native.save(&chosen_appearance).unwrap();
    assert!(!store.promote_retained_total_today_display().unwrap());
    assert!(!store.promote_retained_total_today_appearance().unwrap());
    let retained = store.retained().unwrap().unwrap();
    assert!(
        store
            .preview(&retained, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("保留新版修改")
    );
    let preserved = store
        .commit(&retained, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(preserved.display.is_none() && !preserved.appearance_applied);
    assert_eq!(display_store.load().unwrap().settings, chosen_display);
    assert_eq!(native.load().unwrap(), chosen_appearance);
}

#[test]
fn retained_activation_restores_native_choices_on_receipt_failure_and_can_retry() {
    for appearance in [false, true] {
        let fixture = Fixture::new();
        let (data, _) = retained_v32_fixture(&fixture);
        let store = HostSettingsStore::new(&data);
        let display_store = SettingsStore::new(&data);
        let native = AppearanceStore::new(data.root());
        let display_before = display_store.load().unwrap().settings;
        let appearance_before = native.load().unwrap();
        let receipt_path = data.root().join("host-settings-import.json");
        let receipt_before = fs::read(&receipt_path).unwrap();
        let blocker = data
            .root()
            .join(format!("host-settings-import.{}.tmp", std::process::id()));
        fs::write(&blocker, b"owned receipt blocker").unwrap();
        let lock = test_support::block_replace(&receipt_path);
        let error = if appearance {
            store.promote_retained_total_today_appearance()
        } else {
            store.promote_retained_total_today_display()
        }
        .unwrap_err();
        assert!(error.to_string().contains("host-settings-import.json"));
        assert_eq!(display_store.load().unwrap().settings, display_before);
        assert_eq!(native.load().unwrap(), appearance_before);
        assert_eq!(fs::read(&receipt_path).unwrap(), receipt_before);
        assert_eq!(fs::read(&blocker).unwrap(), b"owned receipt blocker");
        drop(lock);
        fs::remove_file(blocker).unwrap();
        assert!(
            if appearance {
                store.promote_retained_total_today_appearance()
            } else {
                store.promote_retained_total_today_display()
            }
            .unwrap()
        );
    }
}
