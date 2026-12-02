use traffic_monitor_rs::monitor::{DiskCounters, DiskDevice, DiskIdleCounter, Reading};

#[test]
fn retained_pre_disk_receipt_promotes_only_without_newer_native_choices() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
        host_settings::HostSettingsStore,
        user_data::UserData,
    };
    for changed in [false, true] {
        let root =
            std::env::temp_dir().join(format!("disk-promotion-{}-{changed}", std::process::id()));
        let data = UserData::open_at(&root).unwrap();
        let initial = DisplaySettings::new(
            vec![MonitorItem::Download],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000,
        )
        .unwrap();
        let store = SettingsStore::new(&data);
        store
            .save(&if changed {
                initial.with_disk_device(Some("new-native-disk".into()))
            } else {
                initial
            })
            .unwrap();
        // Version-1 receipt produced before disk support: disk bit9 was retained as partially applied.
        // The original source path deliberately does not exist; promotion must use retained bytes.
        let source =
            "[task_bar]\ntbar_display_item=514\nitem_order=5,1\n[general]\nhard_disk_name=_Total\n";
        let receipt = serde_json::json!({"version":1,"source":"X:/missing-original/config.ini","encoding":"ASCII (ACP compatible)","source_bytes":source.as_bytes(),"display_baseline":{"items":["download"],"network":"kibibytes","memory":"percent","refresh_ms":1000},"entries":[
            {"section":"task_bar","key":"tbar_display_item","value":"514","status":"部分应用：其余项目未生效，原值保留"},
            {"section":"task_bar","key":"item_order","value":"5,1","status":"部分应用：其余序号未生效，原值保留"},
            {"section":"general","key":"hard_disk_name","value":"_Total","status":"未生效：此值或格式尚未映射；原值已保留"}
        ]});
        std::fs::write(
            root.join("host-settings-import.json"),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
        let importer = HostSettingsStore::new(&data);
        assert_eq!(importer.promote_retained_disk_display().unwrap(), !changed);
        let loaded = store.load().unwrap().settings;
        if changed {
            assert_eq!(loaded.items(), [MonitorItem::Download]);
            assert_eq!(loaded.disk_device(), Some("new-native-disk"));
        } else {
            assert_eq!(loaded.items(), [MonitorItem::Disk, MonitorItem::Download]);
            assert_eq!(loaded.disk_device(), None);
            assert!(!importer.promote_retained_disk_display().unwrap());
        }
        assert_eq!(
            importer.retained().unwrap().unwrap().source_bytes,
            source.as_bytes()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

fn counters() -> DiskCounters {
    DiskCounters {
        devices: vec![DiskDevice {
            instance: "0 C:".into(),
            key: Some("serial-A".into()),
            identity_error: None,
        }],
        idle: Reading::Available(vec![
            DiskIdleCounter {
                instance: "_Total".into(),
                idle_percent: Reading::Available(81.7),
            },
            DiskIdleCounter {
                instance: "0 C:".into(),
                idle_percent: Reading::Available(36.2),
            },
        ]),
    }
}

#[test]
fn disk_display_matches_lite_idle_complement_rounding_and_total_counter() {
    assert_eq!(counters().snapshot(None).percent, Reading::Available(18.0));
    assert_eq!(
        counters().snapshot(Some("serial-A")).percent,
        Reading::Available(64.0)
    );
    let mut idle = counters();
    idle.idle = Reading::Available(vec![DiskIdleCounter {
        instance: "_Total".into(),
        idle_percent: Reading::Available(400.0),
    }]);
    assert_eq!(idle.snapshot(None).percent, Reading::Available(0.0));
}

#[test]
fn named_disk_choice_survives_restart_and_never_follows_reused_disk_number() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("disk-choice-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let settings = DisplaySettings::new(
        vec![MonitorItem::Disk],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        750,
    )
    .unwrap()
    .with_disk_device(Some("serial-A".into()));
    let store = SettingsStore::new(&data);
    store.save(&settings).unwrap();
    let saved = store.load().unwrap().settings;
    assert_eq!(saved.disk_device(), Some("serial-A"));
    assert_eq!(saved.items(), [MonitorItem::Disk]);
    let mut replacement = counters();
    replacement.devices[0].key = Some("serial-B".into());
    assert!(matches!(
        replacement.snapshot(saved.disk_device()).percent,
        Reading::Unavailable(_)
    ));
    let mut returned = counters();
    returned.devices[0].instance = "2 D:".into();
    if let Reading::Available(values) = &mut returned.idle {
        values[1].instance = "2 D:".into();
    }
    assert_eq!(
        returned.snapshot(saved.disk_device()).percent,
        Reading::Available(64.0)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn disk_failure_missing_ambiguous_and_real_zero_are_distinct() {
    let mut observation = counters();
    observation.idle = Reading::Unavailable("PDH test error 123".into());
    let failed = observation.snapshot(Some("serial-A"));
    assert!(matches!(failed.percent, Reading::Unavailable(_)));
    assert!(failed.status_text().contains("PDH test error 123"));
    observation.idle = Reading::Sampling;
    assert_eq!(
        observation.snapshot(Some("serial-A")).percent,
        Reading::Sampling
    );
    observation.idle = Reading::Available(vec![]);
    assert!(matches!(
        observation.snapshot(None).percent,
        Reading::Unavailable(_)
    ));
    observation = counters();
    let mut duplicate = observation.devices[0].clone();
    duplicate.instance = "1 D:".into();
    observation.devices.push(duplicate);
    assert!(matches!(
        observation.snapshot(Some("serial-A")).percent,
        Reading::Unavailable(_)
    ));
    observation.devices[0].key = None;
    observation.devices[1].key = None;
    assert!(matches!(
        observation.snapshot(Some("serial-A")).percent,
        Reading::Unavailable(_)
    ));
}

#[test]
fn system_disk_reset_requires_new_rate_baseline_without_inventing_zero() {
    use traffic_monitor_rs::monitor::SystemDiskCounters;
    let mut source = SystemDiskCounters::new();
    let first = source.sample();
    assert!(!matches!(
        first.snapshot(None).percent,
        Reading::Available(_)
    ));
    source.reset();
    assert!(!matches!(
        source.sample().snapshot(None).percent,
        Reading::Available(_)
    ));
}

#[test]
fn legacy_disk_mask_order_and_total_choice_apply_without_guessing_named_identity() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MonitorItem, SettingsStore},
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("disk-import-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("legacy-config.ini");
    let text =
        "[task_bar]\ntbar_display_item=514\nitem_order=5,1\n[general]\nhard_disk_name=0 C:\n";
    std::fs::write(&source, text).unwrap();
    let store = SettingsStore::new(&data);
    store
        .save(&DisplaySettings::default().with_disk_device(Some("serial-A".into())))
        .unwrap();
    let importer = HostSettingsStore::new(&data);
    let result = importer
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(!result.has_failures);
    let loaded_settings = store.load().unwrap().settings;
    assert_eq!(
        loaded_settings.items(),
        [MonitorItem::Disk, MonitorItem::Download]
    );
    assert_eq!(loaded_settings.disk_device(), Some("serial-A"));
    let retained = importer.retained().unwrap().unwrap();
    assert_eq!(retained.source_bytes, text.as_bytes());
    assert!(
        retained
            .entries
            .iter()
            .find(|e| e.key == "hard_disk_name")
            .unwrap()
            .status
            .starts_with("未生效")
    );
    // A later native choice protects the whole loaded_settings display group on default reimport.
    store
        .save(&loaded_settings.with_disk_device(Some("serial-B".into())))
        .unwrap();
    std::fs::write(&source, "[general]\nhard_disk_name=_Total\n").unwrap();
    let total = HostSettingsImport::read(&source).unwrap();
    let preview = importer
        .preview(&total, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(preview.contains("保留新版修改"));
    importer
        .commit(&total, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(
        store.load().unwrap().settings.disk_device(),
        Some("serial-B")
    );
    importer
        .commit(&total, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert_eq!(store.load().unwrap().settings.disk_device(), None);
    std::fs::remove_dir_all(root).unwrap();
}
