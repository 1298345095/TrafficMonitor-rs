#[path = "../src/test_support.rs"]
mod test_support;

use std::fs;
use traffic_monitor_rs::{
    display_settings::{DisplaySettings, SettingsStore},
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    taskbar_target::{TaskbarTarget, TaskbarTargetPreference as Choice},
    user_data::UserData,
};

#[test]
fn legacy_target_import_binds_current_device_and_retains_raw_keys_without_rereading_source() {
    let root = std::env::temp_dir().join(format!("tm-target-import35-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    fs::write(&source,"[task_bar]\nshow_taskbar_wnd_in_secondary_display=true\nsecondary_display_index=1\nunknown_future_key=keep-me\n").unwrap();
    let importer = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    importer
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    let store = SettingsStore::new(&data);
    assert_eq!(
        store.load().unwrap().settings.taskbar_target(),
        Some(&Choice::LegacySecondary(1))
    );
    fs::remove_file(source).unwrap();
    let targets = [
        TaskbarTarget {
            device: "A".into(),
            label: "Display 2".into(),
        },
        TaskbarTarget {
            device: "B".into(),
            label: "Display 3".into(),
        },
    ];
    assert!(importer.bind_taskbar_target(&targets).unwrap().is_some());
    assert_eq!(
        store.load().unwrap().settings.taskbar_target(),
        Some(&Choice::Device("B".into()))
    );
    assert!(
        importer
            .bind_taskbar_target(&targets[..1])
            .unwrap()
            .is_none()
    );
    let retained = importer.retained().unwrap().unwrap().report();
    assert!(retained.contains("unknown_future_key = keep-me"));
    assert!(retained.contains("show_taskbar_wnd_in_secondary_display = true — 已应用"));
    let native = store
        .load()
        .unwrap()
        .settings
        .with_taskbar_target(Some(Choice::Primary));
    store.save(&native).unwrap();
    let source = root.join("reimport.ini");
    let bytes =
        "[task_bar]\nshow_taskbar_wnd_in_secondary_display=true\nsecondary_display_index=0\n";
    fs::write(&source, bytes).unwrap();
    let again = HostSettingsImport::read(&source).unwrap();
    importer
        .commit(&again, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(store.load().unwrap().settings, native);
    importer
        .commit(&again, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert_eq!(
        store.load().unwrap().settings.taskbar_target(),
        Some(&Choice::LegacySecondary(0))
    );
    importer.bind_taskbar_target(&[]).unwrap();
    assert_eq!(
        store.load().unwrap().settings.taskbar_target(),
        Some(&Choice::LegacyUnavailable(0))
    );
    assert!(importer.bind_taskbar_target(&targets).unwrap().is_none());
    assert_eq!(fs::read_to_string(source).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn newly_supported_retained_target_does_not_override_explicit_native_choice() {
    let root = std::env::temp_dir().join(format!("tm-target-promote35-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    fs::write(
        &source,
        "[task_bar]\nshow_taskbar_wnd_in_secondary_display=true\nsecondary_display_index=0\n",
    )
    .unwrap();
    let importer = HostSettingsStore::new(&data);
    importer
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    let store = SettingsStore::new(&data);
    // Emulate a pre-35 file paired with its confirmed retained snapshot.
    store.save(&DisplaySettings::default()).unwrap();
    fs::remove_file(source).unwrap();
    assert!(importer.promote_retained_taskbar_target().unwrap());
    let selected = store
        .load()
        .unwrap()
        .settings
        .with_taskbar_target(Some(Choice::Primary));
    store.save(&selected).unwrap();
    assert!(!importer.promote_retained_taskbar_target().unwrap());
    assert_eq!(store.load().unwrap().settings, selected);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_target_receipt_write_rolls_back_promotion_and_binding_for_retry() {
    let root = std::env::temp_dir().join(format!("tm-target-receipt35-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    fs::write(
        &source,
        "[task_bar]\nshow_taskbar_wnd_in_secondary_display=true\nsecondary_display_index=0\n",
    )
    .unwrap();
    let importer = HostSettingsStore::new(&data);
    importer
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    fs::remove_file(source).unwrap();
    let native = SettingsStore::new(&data);
    native.save(&DisplaySettings::default()).unwrap();
    let blocked = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    fs::write(&blocked, "owned interrupted receipt fixture").unwrap();
    let lock = test_support::block_replace(&root.join("host-settings-import.json"));
    assert!(importer.promote_retained_taskbar_target().is_err());
    assert_eq!(native.load().unwrap().settings.taskbar_target(), None);
    drop(lock);
    fs::remove_file(&blocked).unwrap();
    assert!(importer.promote_retained_taskbar_target().unwrap());
    let pending = native.load().unwrap().settings;
    let candidates = [TaskbarTarget {
        device: "only-monitor".into(),
        label: "Display 2".into(),
    }];
    fs::write(&blocked, "owned interrupted receipt fixture").unwrap();
    let lock = test_support::block_replace(&root.join("host-settings-import.json"));
    assert!(importer.bind_taskbar_target(&candidates).is_err());
    assert_eq!(native.load().unwrap().settings, pending);
    drop(lock);
    fs::remove_file(blocked).unwrap();
    importer.bind_taskbar_target(&candidates).unwrap();
    assert_eq!(
        native.load().unwrap().settings.taskbar_target(),
        Some(&Choice::Device("only-monitor".into()))
    );
    fs::remove_dir_all(root).unwrap();
}
