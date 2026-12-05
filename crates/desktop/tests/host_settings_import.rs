#[path = "../src/test_support.rs"]
mod test_support;

use std::fs;
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    user_data::UserData,
};

struct Fixture(tempfile::TempDir);

#[test]
fn refresh_import_respects_native_taskbar_position_and_its_reimport_baseline() {
    use traffic_monitor_rs::display_settings::NativeTaskbarPosition as Position;

    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source, "[general]\nmonitor_time_span=750\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("user")).unwrap();
    let importer = HostSettingsStore::new(&data);
    let native = SettingsStore::new(&data);
    native
        .save(
            &DisplaySettings::default()
                .with_native_taskbar_position(Position::BeforeNotificationArea),
        )
        .unwrap();
    importer
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let first = native.load().unwrap().settings;
    assert_eq!(first.refresh_ms(), 750);
    assert_eq!(
        first.native_taskbar_position(),
        Position::BeforeNotificationArea
    );

    let moved = first.with_native_taskbar_position(Position::Left);
    native.save(&moved).unwrap();
    fs::write(&source, "[general]\nmonitor_time_span=500\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let preview = importer
        .preview(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(preview.contains("保留新版修改"), "{preview}");
    let preserved = importer
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(preserved.display.is_none());
    assert_eq!(native.load().unwrap().settings, moved);
    importer
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    let replaced = native.load().unwrap().settings;
    assert_eq!(replaced.refresh_ms(), 500);
    assert_eq!(replaced.native_taskbar_position(), Position::Left);
}

#[test]
fn imported_display_changes_preserve_the_native_cpu_method_and_protect_new_choices() {
    use traffic_monitor_rs::monitor::CpuUsageMethod;
    let fixture = Fixture::new();
    let source = fixture.0.path().join("cpu-compat.ini");
    fs::write(&source, "[general]\nmonitor_time_span=750\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("cpu-compat-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let native = SettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let chosen = native
        .load()
        .unwrap()
        .settings
        .with_cpu_usage_method(CpuUsageMethod::Pdh);
    native.save(&chosen).unwrap();
    fs::write(&source, "[general]\nmonitor_time_span=1000\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(native.load().unwrap().settings, chosen);
    store
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    let replaced = native.load().unwrap().settings;
    assert_eq!(replaced.refresh_ms(), 1000);
    assert_eq!(replaced.cpu_usage_method(), CpuUsageMethod::Pdh);
}

#[test]
fn host_native_tooltip_switches_apply_and_old_retained_switches_activate_without_plugin_receipts() {
    use traffic_monitor_rs::process_ranking::ProcessRankingSettings;
    let fixture = Fixture::new();
    let source = fixture.0.path().join("tips.ini");
    fs::write(
        &source,
        "[config]\nshow_tool_tip=false\n[task_bar]\nshow_tool_tip=false\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.path().join("tips-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let saved = ProcessRankingSettings::load(data.root()).unwrap();
    assert!(!saved.floating_tooltip_enabled && !saved.taskbar_tooltip_enabled);
    let receipt_path = data.root().join("host-settings-import.json");
    let mut old: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    old.as_object_mut()
        .unwrap()
        .remove("ranking_options_baseline");
    fs::write(&receipt_path, serde_json::to_vec(&old).unwrap()).unwrap();
    fs::write(
        data.root().join("process-ranking-settings.json"),
        r#"{"version":1,"show_process_name":false}"#,
    )
    .unwrap();
    fs::remove_file(source).unwrap();
    assert!(store.promote_retained_ranking_options().unwrap());
    let saved = ProcessRankingSettings::load(data.root()).unwrap();
    assert!(
        !saved.floating_tooltip_enabled
            && !saved.taskbar_tooltip_enabled
            && !saved.show_process_name
    );
    assert!(!store.promote_retained_ranking_options().unwrap());
}
#[test]
fn exact_transparent_area_import_preserves_newer_choices_and_unrelated_ranking_options() {
    use traffic_monitor_rs::process_ranking::ProcessRankingSettings;
    let fixture = Fixture::new();
    let source = fixture.0.path().join("ranking-config.ini");
    let original = b"[task_bar]\nplugin_display_item=TransparentArea,UnknownId\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.path().join("ranking-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    assert!(
        store
            .preview(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("透明排行区域")
    );
    assert!(
        store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .ranking_options_applied
    );
    let mut chosen = ProcessRankingSettings::load(data.root()).unwrap();
    assert!(chosen.transparent_area);
    chosen.transparent_area = false;
    chosen.transparent_width = 246;
    chosen.show_process_name = false;
    chosen.save(data.root()).unwrap();
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .ranking_options_applied
    );
    assert_eq!(ProcessRankingSettings::load(data.root()).unwrap(), chosen);
    assert!(
        store
            .commit(&import, ReimportPolicy::ReplaceChanges)
            .unwrap()
            .ranking_options_applied
    );
    let applied = ProcessRankingSettings::load(data.root()).unwrap();
    assert!(applied.transparent_area && !applied.show_process_name);
    assert_eq!(applied.transparent_width, 246);
    assert!(
        store.retained().unwrap().unwrap().entries[0]
            .status
            .contains("未生效")
    );
    assert_eq!(fs::read(source).unwrap(), original);
}

#[test]
fn retained_transparent_area_activates_once_but_never_overwrites_a_new_native_choice() {
    use traffic_monitor_rs::process_ranking::ProcessRankingSettings;
    for newer in [false, true] {
        let fixture = Fixture::new();
        let data = UserData::open_at(fixture.0.path().join("retained-ranking")).unwrap();
        old_process_receipt(&data);
        let path = data.root().join("host-settings-import.json");
        let mut receipt: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        receipt["entries"][1]["value"] = "SpdUp01,TransparentArea,UnknownId".into();
        receipt["source_bytes"] = serde_json::json!(b"[task_bar]\ntbar_display_item=15\nplugin_display_item=SpdUp01,TransparentArea,UnknownId\n".as_slice());
        fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
        fs::write(
            data.root().join("process-ranking-settings.json"),
            r#"{"version":1,"show_process_name":false}"#,
        )
        .unwrap();
        if newer {
            ProcessRankingSettings::load(data.root())
                .unwrap()
                .save(data.root())
                .unwrap();
        }
        let store = HostSettingsStore::new(&data);
        assert_eq!(store.promote_retained_ranking_options().unwrap(), !newer);
        let saved = ProcessRankingSettings::load(data.root()).unwrap();
        assert_eq!(saved.transparent_area, !newer);
        assert!(!saved.show_process_name);
        assert!(!store.promote_retained_ranking_options().unwrap());
    }
}

#[test]
fn retained_transparent_area_receipt_failure_restores_exact_old_preferences_for_retry() {
    let fixture = Fixture::new();
    let data = UserData::open_at(fixture.0.path().join("ranking-retry")).unwrap();
    old_process_receipt(&data);
    let receipt_path = data.root().join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
    receipt["entries"][1]["value"] = "TransparentArea".into();
    receipt["source_bytes"] = serde_json::json!(
        b"[task_bar]\ntbar_display_item=15\nplugin_display_item=TransparentArea\n".as_slice()
    );
    fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    let native = data.root().join("process-ranking-settings.json");
    let original = br#"{"version":1,"show_process_name":false}"#;
    fs::write(&native, original).unwrap();
    let before = fs::read(&receipt_path).unwrap();
    let block = data
        .root()
        .join(format!("host-settings-import.{}.tmp", std::process::id()));
    fs::write(&block, "pre-existing receipt temporary").unwrap();
    let lock = test_support::block_replace(&receipt_path);
    let store = HostSettingsStore::new(&data);
    assert!(store.promote_retained_ranking_options().is_err());
    assert_eq!(fs::read(&native).unwrap(), original);
    assert_eq!(fs::read(&receipt_path).unwrap(), before);
    drop(lock);
    fs::remove_file(block).unwrap();
    assert!(store.promote_retained_ranking_options().unwrap());
}
fn old_process_receipt(data: &UserData) {
    SettingsStore::new(data)
        .save(&traffic_monitor_rs::display_settings::DisplaySettings::default())
        .unwrap();
    let source =
        b"[task_bar]\ntbar_display_item=15\nplugin_display_item=SpdUp01,SpdDn01,OtherPlugin\n";
    let receipt = serde_json::json!({
        "version":1, "source":"removed-original/config.ini", "encoding":"ASCII (ACP compatible)", "source_bytes":source.as_slice(),
        "display_baseline":{"items":["upload","download","cpu","memory"],"network":"kibibytes","memory":"percent","refresh_ms":1000},
        "entries":[
            {"section":"task_bar","key":"tbar_display_item","value":"15","status":"已应用：显示设置"},
            {"section":"task_bar","key":"plugin_display_item","value":"SpdUp01,SpdDn01,OtherPlugin","status":"未生效：此值或格式尚未映射；原值已保留"}
        ]
    });
    fs::write(
        data.root().join("host-settings-import.json"),
        serde_json::to_vec_pretty(&receipt).unwrap(),
    )
    .unwrap();
}

#[test]
fn retained_process_selection_promotes_once_and_preserves_newer_native_choices() {
    for newer in [false, true] {
        let fixture = Fixture::new();
        let data = UserData::open_at(fixture.0.path().join("old-process-user")).unwrap();
        old_process_receipt(&data);
        let native = traffic_monitor_rs::display_settings::DisplaySettings::new(
            vec![MonitorItem::ProcessDownload],
            NetworkUnit::AutomaticBytes,
            MemoryUnit::Percent,
            750,
        )
        .unwrap();
        if newer {
            SettingsStore::new(&data).save(&native).unwrap();
        }
        let store = HostSettingsStore::new(&data);
        assert_eq!(store.promote_retained_process_display().unwrap(), !newer);
        let settings = SettingsStore::new(&data).load().unwrap().settings;
        if newer {
            assert_eq!(settings, native);
        } else {
            assert_eq!(
                settings.items(),
                [
                    MonitorItem::Upload,
                    MonitorItem::Download,
                    MonitorItem::Cpu,
                    MonitorItem::Memory,
                    MonitorItem::ProcessUpload,
                    MonitorItem::ProcessDownload
                ]
            );
            assert!(
                store.retained().unwrap().unwrap().entries[1]
                    .status
                    .starts_with("部分应用")
            );
        }
        assert!(!store.promote_retained_process_display().unwrap());
    }
}

#[test]
fn retained_process_promotion_restores_native_choices_if_its_receipt_cannot_save() {
    let fixture = Fixture::new();
    let data = UserData::open_at(fixture.0.path().join("promotion-retry-user")).unwrap();
    old_process_receipt(&data);
    let receipt = data.root().join("host-settings-import.json");
    let before = fs::read(&receipt).unwrap();
    let blocked = data
        .root()
        .join(format!("host-settings-import.{}.tmp", std::process::id()));
    fs::write(&blocked, "previous interrupted receipt").unwrap();
    let lock = test_support::block_replace(&receipt);
    let store = HostSettingsStore::new(&data);
    assert!(store.promote_retained_process_display().is_err());
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings,
        traffic_monitor_rs::display_settings::DisplaySettings::default()
    );
    assert_eq!(fs::read(&receipt).unwrap(), before);
    assert_eq!(
        fs::read_to_string(&blocked).unwrap(),
        "previous interrupted receipt"
    );
    drop(lock);
    fs::remove_file(blocked).unwrap();
    assert!(store.promote_retained_process_display().unwrap());
}
#[test]
fn exact_process_plugin_ids_map_without_claiming_unknown_plugins_or_runtime_ordinals() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("process-config.ini");
    fs::write(&source, "[task_bar]\ntbar_display_item=0\nplugin_display_item=SpdDn01,SpdUp01,TransparentArea,OtherPlugin\nitem_order=10,11,12\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("process-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings.items(),
        [MonitorItem::ProcessUpload, MonitorItem::ProcessDownload]
    );
    let retained = store.retained().unwrap().unwrap();
    assert!(
        retained
            .entries
            .iter()
            .find(|entry| entry.key == "plugin_display_item")
            .unwrap()
            .status
            .starts_with("部分应用")
    );
    assert!(
        retained
            .entries
            .iter()
            .find(|entry| entry.key == "item_order")
            .unwrap()
            .status
            .contains("未生效")
    );
    let native = traffic_monitor_rs::display_settings::DisplaySettings::new(
        vec![MonitorItem::ProcessDownload],
        NetworkUnit::AutomaticBytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    SettingsStore::new(&data).save(&native).unwrap();
    store
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(SettingsStore::new(&data).load().unwrap().settings, native);
}
#[test]
fn gpu_import_uses_legacy_bit_four_and_ordinal_four_without_guessing_adapter_names() {
    for (mask, order, expected, partial) in [
        (16, "4", vec![MonitorItem::Gpu], false),
        (
            19,
            "4,1,0",
            vec![MonitorItem::Gpu, MonitorItem::Download, MonitorItem::Upload],
            false,
        ),
        (1_073_741_840, "4,999", vec![MonitorItem::Gpu], true),
    ] {
        let fixture = Fixture::new();
        let source = fixture.0.path().join("config.ini");
        // gpu_device is deliberately an unrecognized legacy preference: an
        // arbitrary/ambiguous source name must never replace a native descriptor.
        let text = format!(
            "[task_bar]\ntbar_display_item={mask}\nitem_order={order}\n[general]\ngpu_device=Identical GPU\n"
        );
        fs::write(&source, &text).unwrap();
        let root = fixture.0.path().join("rust-user");
        let data = UserData::open_at(&root).unwrap();
        SettingsStore::new(&data)
            .save(
                &DisplaySettings::default()
                    .with_gpu_device(Some("native-selected-descriptor".into())),
            )
            .unwrap();
        let importer = HostSettingsStore::new(&data);
        let result = importer
            .commit(
                &HostSettingsImport::read(&source).unwrap(),
                ReimportPolicy::PreserveChanges,
            )
            .unwrap();
        assert!(!result.has_failures);
        let reopened = UserData::open_at(&root).unwrap();
        let settings = SettingsStore::new(&reopened).load().unwrap().settings;
        assert_eq!(settings.items(), expected);
        assert_eq!(settings.gpu_device(), Some("native-selected-descriptor"));
        assert!(settings.content(None).text().contains("GPU"));
        let retained = HostSettingsStore::new(&reopened)
            .retained()
            .unwrap()
            .unwrap();
        assert_eq!(retained.source_bytes, text.as_bytes());
        assert!(
            retained
                .entries
                .iter()
                .filter(|entry| entry.section == "task_bar")
                .all(|entry| entry.status.starts_with(if partial {
                    "部分应用"
                } else {
                    "已应用"
                }))
        );
        assert!(
            retained
                .entries
                .iter()
                .any(|entry| entry.key == "gpu_device"
                    && entry.value == "Identical GPU"
                    && entry.status.starts_with("未生效"))
        );
        assert_eq!(fs::read(&source).unwrap(), text.as_bytes());
    }
}
#[test]
fn newer_gpu_choice_preserves_the_display_group_until_explicit_reimport_override() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source, "[general]\nmonitor_time_span=500\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let settings = SettingsStore::new(&data);
    settings
        .save(&DisplaySettings::default().with_gpu_device(Some("descriptor-A".into())))
        .unwrap();
    let importer = HostSettingsStore::new(&data);
    importer
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let changed = settings
        .load()
        .unwrap()
        .settings
        .with_gpu_device(Some("descriptor-B".into()));
    settings.save(&changed).unwrap();
    fs::write(&source, "[general]\nmonitor_time_span=1500\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let preserved = importer
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(
        preserved.display.is_none(),
        "a new native GPU choice is a display-group change"
    );
    let reopened = SettingsStore::new(&UserData::open_at(data.root()).unwrap())
        .load()
        .unwrap()
        .settings;
    assert_eq!(reopened.refresh_ms(), 500);
    assert_eq!(reopened.gpu_device(), Some("descriptor-B"));
    let preview = importer
        .preview(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(
        preview.contains("保留新版修改") && preview.contains("descriptor-B"),
        "{preview}"
    );
    importer
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    let overridden = settings.load().unwrap().settings;
    assert_eq!(overridden.refresh_ms(), 1500);
    assert_eq!(
        overridden.gpu_device(),
        Some("descriptor-B"),
        "an unrelated source setting never changes the GPU choice"
    );
}
#[test]
fn cpu_frequency_uses_legacy_bit_eleven_and_lite_ordinal_seven_after_restart() {
    for (mask, order, expected) in [
        (2048, "7", vec![MonitorItem::CpuFrequency]),
        (
            2051,
            "7,1,0",
            vec![
                MonitorItem::CpuFrequency,
                MonitorItem::Download,
                MonitorItem::Upload,
            ],
        ),
    ] {
        let fixture = Fixture::new();
        let source = fixture.0.path().join("config.ini");
        fs::write(
            &source,
            format!("[task_bar]\ntbar_display_item={mask}\nitem_order={order}\n"),
        )
        .unwrap();
        let user_root = fixture.0.path().join("rust-user");
        {
            let data = UserData::open_at(&user_root).unwrap();
            let result = HostSettingsStore::new(&data)
                .commit(
                    &HostSettingsImport::read(&source).unwrap(),
                    ReimportPolicy::PreserveChanges,
                )
                .unwrap();
            assert!(!result.has_failures);
        }
        let reopened = UserData::open_at(&user_root).unwrap();
        let loaded = SettingsStore::new(&reopened).load().unwrap();
        assert!(!loaded.used_defaults);
        assert_eq!(loaded.settings.items(), expected);
        assert!(loaded.settings.content(None).text().contains("CPU频率"));
    }
}
#[test]
fn duplicate_key_spacing_uses_lites_space_before_equals_search_precedence() {
    // Independent expected values from fixed IniHelper.cpp::_GetString lines374–414:
    // search newline+key+' ' throughout the first section before newline+key+'='.
    for (text, expected) in [
        (
            "[general]\nmonitor_time_span=500\nmonitor_time_span = 2000\n",
            2000,
        ),
        (
            "[general]\nmonitor_time_span = 500\nmonitor_time_span=2000\n",
            500,
        ),
        (
            "[general]\nmonitor_time_span=500\nmonitor_time_span=2000\n",
            500,
        ),
        (
            "[general]\nmonitor_time_span\t=2000\nmonitor_time_span=500\n",
            500,
        ),
        (
            "[general]\n monitor_time_span = 2000\nmonitor_time_span=500\n",
            500,
        ),
        (
            "[general]\nmonitor_time_span=500\n[general]\nmonitor_time_span = 2000\n",
            500,
        ),
    ] {
        let fixture = Fixture::new();
        let source = fixture.0.path().join("config.ini");
        fs::write(&source, text).unwrap();
        let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
        let store = HostSettingsStore::new(&data);
        store
            .commit(
                &HostSettingsImport::read(&source).unwrap(),
                ReimportPolicy::PreserveChanges,
            )
            .unwrap();
        assert_eq!(
            SettingsStore::new(&data)
                .load()
                .unwrap()
                .settings
                .refresh_ms(),
            expected,
            "{text}"
        );
        let retained = store.retained().unwrap().unwrap();
        assert_eq!(retained.source_bytes, text.as_bytes());
        assert_eq!(
            retained
                .entries
                .iter()
                .filter(|e| e.status.starts_with("已应用"))
                .count(),
            1
        );
    }
}

#[test]
fn import_selection_survives_status_changes_and_old_receipt_migration() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(
        &source,
        "[general]\nmonitor_time_span=500\nmonitor_time_span = 2000\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.path().join("user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let mut import = HostSettingsImport::read(&source).unwrap();
    fs::remove_file(source).unwrap();
    let duplicate_message = import.entries[0].status.clone();
    let ignored_status = "失败：示例诊断";
    import.entries[0].status = ignored_status.into();
    import.entries[1].status.clone_from(&duplicate_message);

    let commit = |snapshot: &HostSettingsImport| {
        let result = store
            .commit(snapshot, ReimportPolicy::ReplaceChanges)
            .unwrap();
        assert!(!result.has_failures);
        assert_eq!(result.display.unwrap().refresh_ms(), 2000);
    };
    commit(&import);
    let path = data.root().join("host-settings-import.json");
    let mut receipt: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(receipt["entries"][0]["effective"], false);
    assert_eq!(receipt["entries"][1]["effective"], true);
    assert_eq!(receipt["entries"][0]["status"], ignored_status);
    receipt["entries"][1]["status"] = serde_json::json!(duplicate_message);
    fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    commit(&store.retained().unwrap().unwrap());

    // Old receipts used the original duplicate message as the only precedence marker.
    for entry in receipt["entries"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().remove("effective");
    }
    receipt["entries"][0]["status"] = serde_json::json!(duplicate_message);
    receipt["entries"][1]["status"] = serde_json::json!("已应用：显示设置");
    fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    commit(&store.retained().unwrap().unwrap());
    let migrated: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(migrated["entries"][0]["effective"], false);
    assert_eq!(migrated["entries"][1]["effective"], true);
}
#[test]
fn partial_save_failure_keeps_its_os_reason_and_can_be_retried_without_losing_native_settings() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(
        &source,
        "[general]\nmonitor_time_span=500\n[notify_tip]\nmemory_usage_tip_enable=true\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let notification_path = data.root().join("notifications.json");
    traffic_monitor_rs::notifications::NotificationSettings::default()
        .save(data.root())
        .unwrap();
    let lock = test_support::block_replace(&notification_path);
    let probe = data.root().join("replacement-probe");
    fs::write(&probe, b"probe").unwrap();
    let expected_error = fs::rename(&probe, &notification_path)
        .unwrap_err()
        .raw_os_error();
    assert!(expected_error.is_some());
    let import = HostSettingsImport::read(&source).unwrap();
    let store = HostSettingsStore::new(&data);
    let result = store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(result.has_failures);
    assert!(result.summary.contains("有失败项"), "{}", result.summary);
    assert_eq!(result.windows_error, expected_error);
    assert_eq!(
        SettingsStore::new(&data)
            .load()
            .unwrap()
            .settings
            .refresh_ms(),
        500
    );
    assert!(
        !traffic_monitor_rs::notifications::NotificationSettings::load(data.root())
            .unwrap()
            .memory_usage_tip_enable
    );
    drop(lock);
    store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(
        traffic_monitor_rs::notifications::NotificationSettings::load(data.root())
            .unwrap()
            .memory_usage_tip_enable
    );
}
#[test]
fn invalid_supported_values_report_failure_and_keep_current_values() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source,"[general]\nmonitor_time_span=wrong\n[task_bar]\nunit_byte=wrong\n[config]\nskin_selected=Future\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let result = HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(result.has_failures);
    assert!(
        result.summary.contains("有失败项") && result.summary.contains("250–3000"),
        "{}",
        result.summary
    );
    assert!(SettingsStore::new(&data).load().unwrap().used_defaults);
    let retained = HostSettingsStore::new(&data).retained().unwrap().unwrap();
    assert_eq!(
        retained
            .entries
            .iter()
            .filter(|entry| entry.status.starts_with("失败"))
            .count(),
        2
    );
    assert!(
        retained
            .entries
            .iter()
            .any(|entry| entry.key == "skin_selected" && entry.status.starts_with("已保存"))
    );
}
#[test]
fn duplicate_sections_and_keys_keep_the_original_readers_first_occurrence_rule() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source,"[general]\nmonitor_time_span=500\nmonitor_time_span=2000\n[general]\ncheck_update_when_start=false\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(
        SettingsStore::new(&data)
            .load()
            .unwrap()
            .settings
            .refresh_ms(),
        500
    );
    assert!(
        traffic_monitor_rs::updates::UpdateSettings::load(data.root())
            .unwrap()
            .check_at_startup
    );
    let retained = HostSettingsStore::new(&data).retained().unwrap().unwrap();
    assert_eq!(
        retained
            .entries
            .iter()
            .filter(|entry| entry.status.contains("重复"))
            .count(),
        2
    );
}
impl Fixture {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
}

#[test]
fn repeated_import_keeps_later_rust_changes_unless_replacement_is_explicit() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source, "[general]\nmonitor_time_span=500\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let store = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    let native = traffic_monitor_rs::display_settings::DisplaySettings::new(
        vec![MonitorItem::Cpu],
        NetworkUnit::AutomaticBytes,
        MemoryUnit::Gibibytes,
        750,
    )
    .unwrap();
    SettingsStore::new(&data).save(&native).unwrap();
    let result = store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(
        result.summary.contains("保留新版修改"),
        "{}",
        result.summary
    );
    assert_eq!(SettingsStore::new(&data).load().unwrap().settings, native);
    let result = store
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert!(result.summary.contains("再次导入"));
    assert_eq!(
        SettingsStore::new(&data)
            .load()
            .unwrap()
            .settings
            .refresh_ms(),
        500
    );
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings.items(),
        &[MonitorItem::Cpu]
    );
}

#[test]
fn notifications_and_startup_update_choice_apply_without_using_old_project_release_source() {
    use traffic_monitor_rs::{
        notifications::{NotificationSettings, TrafficUnit},
        updates::UpdateSettings,
    };
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(&source,"[general]\ncheck_update_when_start=false\nupdate_source=1\n[notify_tip]\ntraffic_tip_enable=true\ntraffic_tip_value=3\ntraffic_tip_unit=1\nmemory_usage_tip_enable=true\nmemory_tip_value=90\n").unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let update = UpdateSettings {
        check_at_startup: true,
        source: "https://example.invalid/rust-release".into(),
    };
    update.save(data.root()).unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(
        NotificationSettings::load(data.root()).unwrap(),
        NotificationSettings {
            traffic_tip_enable: true,
            traffic_tip_value: 3,
            traffic_tip_unit: TrafficUnit::Gb,
            memory_usage_tip_enable: true,
            memory_tip_value: 90
        }
    );
    assert_eq!(
        UpdateSettings::load(data.root()).unwrap(),
        UpdateSettings {
            check_at_startup: false,
            ..update
        }
    );
    let retained = HostSettingsStore::new(&data).retained().unwrap().unwrap();
    assert!(
        retained
            .entries
            .iter()
            .any(|e| e.key == "update_source" && e.status.contains("未生效"))
    );
}

#[test]
fn bomless_config_uses_windows_ansi_codepage_and_preserves_original_bytes() {
    #[allow(unsafe_code, reason = "read-only OS codepage query")]
    let codepage = unsafe { windows::Win32::Globalization::GetACP() };
    let (literal, expected): (&[u8], &str) = match codepage {
        936 => (b"\xd6\xd0\xce\xc4", "中文"),
        1252 => (b"\xe9", "é"),
        65001 => (b"\xc3\xa9", "é"),
        _ => return,
    };
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    let mut bytes = b"[config]\nskin_selected=".to_vec();
    bytes.extend(literal);
    bytes.push(b'\n');
    fs::write(&source, &bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    assert_eq!(import.entries[0].value, expected);
    assert!(import.encoding.contains(&codepage.to_string()));
    assert_eq!(import.source_bytes, bytes);
}

#[test]
fn unsupported_monitor_items_are_pending_while_available_items_apply() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(
        &source,
        "[task_bar]\ntbar_display_item=1073741827\nitem_order=999,1,0,9999\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert_eq!(
        SettingsStore::new(&data).load().unwrap().settings.items(),
        &[MonitorItem::Download, MonitorItem::Upload]
    );
    let retained = HostSettingsStore::new(&data).retained().unwrap().unwrap();
    assert!(
        retained
            .entries
            .iter()
            .all(|entry| entry.status.contains("部分") && entry.status.contains("未生效"))
    );
}

#[test]
fn preview_names_the_actual_source_changes_and_repeat_policy_without_writing() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    fs::write(
        &source,
        "[general]\nmonitor_time_span=500\n[config]\nskin_selected=Future\n",
    )
    .unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let preview = HostSettingsStore::new(&data)
        .preview(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(
        preview.contains("config.ini") && preview.contains("1000") && preview.contains("500"),
        "{preview}"
    );
    assert!(
        preview.contains("皮肤") && preview.contains("skin_selected"),
        "{preview}"
    );
    assert!(SettingsStore::new(&data).load().unwrap().used_defaults);
    assert!(HostSettingsStore::new(&data).retained().unwrap().is_none());
}

#[test]
fn unreadable_sources_and_unwritable_destination_report_paths_without_applying_settings() {
    let fixture = Fixture::new();
    let missing = fixture.0.path().join("missing-config.ini");
    let error = HostSettingsImport::read(&missing).err().unwrap();
    assert!(error.to_string().contains("missing-config.ini"));
    assert_eq!(
        traffic_monitor_rs::host_settings::windows_error(&error),
        fs::read(&missing).unwrap_err().raw_os_error()
    );
    let source = fixture.0.path().join("config.ini");
    let original = b"[general]\nmonitor_time_span=500\n";
    fs::write(&source, original).unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    fs::create_dir(data.root().join("host-settings-import.json")).unwrap();
    let error = HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("config.ini")
            && error.to_string().contains("host-settings-import.json"),
        "{error}"
    );
    assert!(SettingsStore::new(&data).load().unwrap().used_defaults);
    assert_eq!(fs::read(&source).unwrap(), original);
    fs::write(&source, "[general]\nthis line is not ini\n").unwrap();
    let error = HostSettingsImport::read(&source).err().unwrap();
    assert!(error.to_string().contains("第 2 行"));
}

#[test]
fn explicit_import_applies_display_and_preserves_future_preferences_after_restart() {
    let fixture = Fixture::new();
    let source = fixture.0.path().join("config.ini");
    let bytes = b"\xef\xbb\xbf[general]\r\nmonitor_time_span = 500\r\n[task_bar]\r\ntbar_display_item = 15\r\nitem_order = 1,0,2,3,5\r\nunit_byte = true\r\ntask_bar_speed_unit = 2\r\nmemory_display = 0\r\n[config]\r\nskin_selected = FutureSkin\r\n";
    fs::write(&source, bytes).unwrap();
    let data = UserData::open_at(fixture.0.path().join("rust-user")).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    assert!(import.summary().contains("config.ini"));
    let result = HostSettingsStore::new(&data)
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(result.summary.contains("导入完成"), "{}", result.summary);
    let loaded = SettingsStore::new(&data).load().unwrap().settings;
    assert_eq!(
        loaded.items(),
        &[
            MonitorItem::Download,
            MonitorItem::Upload,
            MonitorItem::Cpu,
            MonitorItem::Memory
        ]
    );
    assert_eq!(loaded.refresh_ms(), 500);
    assert_eq!(loaded.network_unit(), NetworkUnit::Mibibytes);
    assert_eq!(loaded.memory_unit(), MemoryUnit::Percent);
    let retained = HostSettingsStore::new(&data).retained().unwrap().unwrap();
    assert_eq!(retained.source_bytes, bytes);
    assert!(
        retained
            .entries
            .iter()
            .any(|entry| entry.section == "config"
                && entry.key == "skin_selected"
                && entry.value == "FutureSkin"
                && entry.status.contains("已保存"))
    );
    assert_eq!(fs::read(&source).unwrap(), bytes);
}
