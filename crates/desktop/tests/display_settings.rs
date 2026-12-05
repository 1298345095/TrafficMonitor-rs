#[path = "../src/test_support.rs"]
mod test_support;

use std::{fs, time::Duration};
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
    user_data::UserData,
};

#[test]
fn the_full_monitor_item_set_preserves_settings_and_saved_order() {
    let root = tempfile::tempdir().unwrap();
    let data = UserData::open_at(root.path()).unwrap();
    let settings = DisplaySettings::new(
        MonitorItem::ALL.to_vec(),
        NetworkUnit::AutomaticBits,
        MemoryUnit::Gibibytes,
        500,
    )
    .unwrap();
    let store = SettingsStore::new(&data);
    store.save(&settings).unwrap();
    let loaded = store.load().unwrap().settings;
    assert_eq!(loaded, settings);
    assert_eq!(loaded.items(), MonitorItem::ALL);
    root.close().unwrap();
}

#[test]
fn native_taskbar_position_is_backward_compatible_and_survives_item_edits() {
    use traffic_monitor_rs::display_settings::NativeTaskbarPosition as Position;
    let root = std::env::temp_dir().join(format!("tm-native-position-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    store.save(&DisplaySettings::default()).unwrap();
    let mut old: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    old.as_object_mut()
        .unwrap()
        .remove("native_taskbar_position");
    fs::write(store.path(), serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(
        store.load().unwrap().settings.native_taskbar_position(),
        Position::Left
    );
    for position in Position::ALL {
        let settings = DisplaySettings::default().with_native_taskbar_position(position);
        store.save(&settings).unwrap();
        let reopened = store
            .load()
            .unwrap()
            .settings
            .with_items(vec![MonitorItem::Cpu])
            .unwrap();
        store.save(&reopened).unwrap();
        let saved = store.load().unwrap().settings;
        assert_eq!(saved.native_taskbar_position(), position);
        assert_eq!(saved.content(None).native_taskbar_position(), position);
    }
    old["native_taskbar_position"] = serde_json::json!("unsupported");
    let bytes = serde_json::to_vec(&old).unwrap();
    fs::write(store.path(), &bytes).unwrap();
    assert!(store.load().is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn cpu_usage_method_survives_restart_and_unrelated_item_edits() {
    use traffic_monitor_rs::monitor::CpuUsageMethod;
    let root = std::env::temp_dir().join(format!("tm-cpu-settings-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    for method in CpuUsageMethod::ALL {
        let settings = DisplaySettings::default().with_cpu_usage_method(method);
        store.save(&settings).unwrap();
        let restarted = store.load().unwrap().settings;
        assert_eq!(restarted, settings);
        let edited = restarted.with_items(vec![MonitorItem::Cpu]).unwrap();
        store.save(&edited).unwrap();
        assert_eq!(store.load().unwrap().settings.cpu_usage_method(), method);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn old_display_settings_keep_cpu_time_and_invalid_method_preserves_the_file() {
    use traffic_monitor_rs::monitor::CpuUsageMethod;
    let root = std::env::temp_dir().join(format!("tm-cpu-compat-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    store.save(&DisplaySettings::default()).unwrap();
    let mut document: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    document.as_object_mut().unwrap().remove("cpu_usage_method");
    fs::write(store.path(), serde_json::to_vec(&document).unwrap()).unwrap();
    let loaded = store.load().unwrap();
    assert!(!loaded.used_defaults);
    assert_eq!(loaded.settings.cpu_usage_method(), CpuUsageMethod::CpuTime);
    for invalid in [
        serde_json::json!("unknown"),
        serde_json::json!(1),
        serde_json::Value::Null,
    ] {
        document["cpu_usage_method"] = invalid;
        let bytes = serde_json::to_vec(&document).unwrap();
        fs::write(store.path(), &bytes).unwrap();
        assert!(store.load().err().unwrap().to_string().contains("CPU"));
        assert_eq!(fs::read(store.path()).unwrap(), bytes);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn selected_taskbar_device_survives_reopen_and_unrelated_settings_save() {
    let root =
        std::env::temp_dir().join(format!("traffic-monitor-target35-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    store.save(&DisplaySettings::default()).unwrap();
    let mut document: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    document["taskbar_target"] = serde_json::json!({"device":"monitor-interface-B"});
    fs::write(store.path(), serde_json::to_vec(&document).unwrap()).unwrap();
    let reopened = store.load().unwrap().settings;
    store
        .save(&reopened.with_items(vec![MonitorItem::Cpu]).unwrap())
        .unwrap();
    let saved: serde_json::Value =
        serde_json::from_slice(&fs::read(store.path()).unwrap()).unwrap();
    assert_eq!(
        saved["taskbar_target"],
        serde_json::json!({"device":"monitor-interface-B"})
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn chosen_items_order_units_and_interval_survive_restart() {
    let root =
        std::env::temp_dir().join(format!("traffic-monitor-settings-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let settings = DisplaySettings::new(
        vec![MonitorItem::Memory, MonitorItem::Upload, MonitorItem::Cpu],
        NetworkUnit::Mibibytes,
        MemoryUnit::Gibibytes,
        750,
    )
    .unwrap();
    let store = SettingsStore::new(&data);
    store.save(&settings).unwrap();
    let restarted = SettingsStore::new(&UserData::open_at(&root).unwrap())
        .load()
        .unwrap();
    assert_eq!(restarted.settings, settings);
    assert!(!restarted.used_defaults);
    assert_eq!(
        restarted.settings.refresh_interval(),
        Duration::from_millis(750)
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn selected_content_uses_order_units_and_real_unavailable_states() {
    let settings = DisplaySettings::new(
        vec![
            MonitorItem::Memory,
            MonitorItem::Download,
            MonitorItem::Cpu,
            MonitorItem::Upload,
        ],
        NetworkUnit::AutomaticBits,
        MemoryUnit::Gibibytes,
        1000,
    )
    .unwrap();
    let snapshot = BaseSnapshot {
        measured_traffic: None,
        interface_session_traffic: vec![],
        network: Reading::Available(NetworkRate {
            download_bytes_per_second: 125_000.0,
            upload_bytes_per_second: 250_000.0,
        }),
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Available {
            used_bytes: 2 * 1024 * 1024 * 1024,
            total_bytes: 8 * 1024 * 1024 * 1024,
        },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    };
    assert_eq!(
        settings.content(Some(&snapshot)).lines(),
        [
            "内存 2.0/8.0 GiB",
            "下载 1.0 Mbit/s",
            "CPU 采样中",
            "上传 2.0 Mbit/s"
        ]
    );
    assert_eq!(
        settings.content(None).lines(),
        ["内存 不可用", "下载 采样中", "CPU 采样中", "上传 采样中"]
    );
}

#[test]
fn invalid_settings_are_rejected_and_failed_save_remains_visible() {
    assert!(
        DisplaySettings::new(vec![], NetworkUnit::Kibibytes, MemoryUnit::Percent, 1000)
            .unwrap_err()
            .contains("至少")
    );
    assert!(
        DisplaySettings::new(
            vec![MonitorItem::Cpu, MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            1000
        )
        .unwrap_err()
        .contains("重复")
    );
    assert!(
        DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            249
        )
        .unwrap_err()
        .contains("250–3000")
    );
    assert!(
        DisplaySettings::new(
            vec![MonitorItem::Cpu],
            NetworkUnit::Kibibytes,
            MemoryUnit::Percent,
            3001
        )
        .is_err()
    );
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-settings-failure-{}",
        std::process::id()
    ));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    assert!(store.load().unwrap().used_defaults);
    store.save(&DisplaySettings::default()).unwrap();
    let blocked = root.join(format!("display-settings.{}.tmp", std::process::id()));
    fs::write(&blocked, "previous interrupted write").unwrap();
    let lock = test_support::block_replace(store.path());
    let error = store
        .save(
            &DisplaySettings::new(
                vec![MonitorItem::Cpu],
                NetworkUnit::AutomaticBytes,
                MemoryUnit::Percent,
                500,
            )
            .unwrap(),
        )
        .unwrap_err();
    assert!(
        error
            .to_string()
            .contains(&store.path().display().to_string())
    );
    assert!(error.windows_error.is_some());
    assert_eq!(
        fs::read_to_string(&blocked).unwrap(),
        "previous interrupted write"
    );
    assert_eq!(store.load().unwrap().settings, DisplaySettings::default());
    drop(lock);
    fs::remove_dir_all(root).unwrap();
}
