#[path = "../src/test_support.rs"]
mod test_support;

use serde_json::json;
use traffic_monitor_rs::{
    floating::{FloatingSettings, FloatingSettingsStore},
    host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
    user_data::UserData,
};

#[test]
fn preferences_import_save_failure_keeps_the_actual_windows_error_in_public_outcome() {
    let root =
        std::env::temp_dir().join(format!("tm-floating-import-error-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("source.ini");
    std::fs::write(
        &source,
        b"[config]\ntransparency=60\nalow_out_of_border=true\n",
    )
    .unwrap();
    let native = FloatingSettingsStore::new(&root);
    let blocker = native
        .path()
        .with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&blocker, b"blocked native save").unwrap();
    native.save(&FloatingSettings::default()).unwrap();
    let lock = test_support::block_replace(native.path());
    let expected = std::fs::rename(&blocker, native.path())
        .unwrap_err()
        .raw_os_error();
    assert!(expected.is_some());
    let report = HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::ReplaceChanges,
        )
        .unwrap();
    assert!(report.has_failures && !report.floating_applied);
    assert_eq!(report.windows_error, expected);
    assert!(report.summary.contains("floating-settings.json"));
    assert_eq!(native.load().unwrap(), FloatingSettings::default());
    drop(lock);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn retained_opacity_and_bounds_activate_over_pre50_native_file_and_protect_explicit_choices() {
    let root =
        std::env::temp_dir().join(format!("tm-floating-new-retained-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("source.ini");
    let bytes = b"[config]\ntransparency=60\nalow_out_of_border=true\n";
    std::fs::write(&source, bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let receipt = json!({"version":1,"source":source,"source_bytes":bytes.as_slice(),"encoding":"ASCII (ACP compatible)",
        "entries":import.entries.iter().map(|e|json!({"section":e.section,"key":e.key,"value":e.value,"status":e.status})).collect::<Vec<_>>()});
    std::fs::write(
        root.join("host-settings-import.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    std::fs::remove_file(source).unwrap();
    let native = FloatingSettingsStore::new(&root);
    native
        .save(&FloatingSettings {
            locked: true,
            position: Some((-200, 50)),
            ..Default::default()
        })
        .unwrap();
    let host = HostSettingsStore::new(&data);
    let temporary = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    std::fs::write(&temporary, b"blocked receipt").unwrap();
    let lock = test_support::block_replace(&root.join("host-settings-import.json"));
    assert!(host.promote_retained_floating().is_err());
    assert_eq!(native.load().unwrap().opacity, None);
    drop(lock);
    std::fs::remove_file(temporary).unwrap();
    assert!(host.promote_retained_floating().unwrap());
    let loaded = native.load().unwrap();
    assert_eq!(loaded.opacity, Some(60));
    assert_eq!(loaded.allow_outside, Some(true));
    assert!(loaded.locked);
    assert_eq!(loaded.position, Some((-200, 50)));
    native
        .save(&FloatingSettings {
            opacity: Some(100),
            allow_outside: Some(false),
            ..loaded
        })
        .unwrap();
    assert!(!host.promote_retained_floating().unwrap());
    assert_eq!(native.load().unwrap().opacity, Some(100));
    assert_eq!(native.load().unwrap().allow_outside, Some(false));
    assert_eq!(host.retained().unwrap().unwrap().source_bytes, bytes);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fresh_preferences_import_reports_invalid_values_and_never_replaces_native_choices() {
    let root = std::env::temp_dir().join(format!("tm-floating-new-import-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("source.ini");
    std::fs::write(
        &source,
        b"[config]\ntransparency=60\nalow_out_of_border=true\n",
    )
    .unwrap();
    let native = FloatingSettingsStore::new(&root);
    let host = HostSettingsStore::new(&data);
    let preview = host
        .preview(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(preview.contains("悬浮窗不透明度：当前 100% → 确认后 60%"));
    assert!(!native.path().exists());
    let report = host
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(report.floating_applied && !report.has_failures);
    assert_eq!(native.load().unwrap().opacity, Some(60));
    native
        .save(&FloatingSettings {
            opacity: Some(100),
            allow_outside: Some(false),
            ..native.load().unwrap()
        })
        .unwrap();
    let report = host
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::ReplaceChanges,
        )
        .unwrap();
    assert!(report.summary.contains("保留新版悬浮窗明确选择"));
    assert_eq!(native.load().unwrap().opacity, Some(100));
    std::fs::write(
        &source,
        b"[config]\ntransparency=256\nalow_out_of_border=wrong\n",
    )
    .unwrap();
    let report = host
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(report.has_failures);
    assert!(report.summary.contains("100、80、60、40%"));
    assert_eq!(native.load().unwrap().allow_outside, Some(false));
    assert!(
        host.retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .all(|entry| entry.status.contains("原值"))
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn preview_and_commit_agree_on_floating_choices_predating_the_receipt_baseline() {
    for native_choice in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("config.ini");
        let bytes = b"[config]\nlock_window_pos=true\n";
        std::fs::write(&source, bytes).unwrap();
        let import = HostSettingsImport::read(&source).unwrap();
        let data = UserData::open_at(temp.path().join("user")).unwrap();
        let store = HostSettingsStore::new(&data);
        let receipt = json!({
            "version": 1, "source": source, "source_bytes": bytes.as_slice(),
            "encoding": import.encoding, "entries": []
        });
        std::fs::write(
            data.root().join("host-settings-import.json"),
            serde_json::to_vec(&receipt).unwrap(),
        )
        .unwrap();

        let native = FloatingSettingsStore::new(data.root());
        if native_choice {
            native.save(&FloatingSettings::default()).unwrap();
        }
        let policy = ReimportPolicy::PreserveChanges;
        let preview = store.preview(&import, policy).unwrap();
        assert!(
            preview.contains(if native_choice {
                "主悬浮窗：保留新版修改"
            } else {
                "主悬浮窗：当前"
            }),
            "{preview}"
        );
        let result = store.commit(&import, policy).unwrap();
        assert_eq!(result.floating_applied, !native_choice);
        assert_eq!(native.load().unwrap().locked, !native_choice);
    }
}

#[test]
fn retained_ticket16_preferences_activate_once_and_retry_without_reopening_the_source() {
    let root = std::env::temp_dir().join(format!("tm-floating-retained-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    let bytes=b"[config]\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nshow_task_bar_wnd=false\nhide_main_wnd_when_fullscreen=false\nposition_x=120\nposition_y=240\n";
    std::fs::write(&source, bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    // A representative ticket16 receipt has the original snapshot, pending entries,
    // and no floating baseline or native floating preferences yet.
    let receipt = json!({"version":1,"source":source,"source_bytes":bytes.as_slice(),"encoding":"ASCII (ACP compatible)",
        "entries":import.entries.iter().map(|e|json!({"section":e.section,"key":e.key,"value":e.value,"status":e.status})).collect::<Vec<_>>(),
        "display_baseline":[["upload","download","cpu","memory"],"kibibytes","percent",1000],
        "notifications_baseline":[false,100,0,false,80],"updates_baseline":true});
    std::fs::write(
        root.join("host-settings-import.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    std::fs::remove_file(&source).unwrap();
    let store = HostSettingsStore::new(&data);
    let native = FloatingSettingsStore::new(&root);
    let blocked_destination = native.path();
    std::fs::create_dir(blocked_destination).unwrap();
    assert!(store.promote_retained_floating().is_err());
    assert!(!native.path().is_file());
    std::fs::remove_dir(blocked_destination).unwrap();
    let receipt_temporary = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    std::fs::write(&receipt_temporary, b"blocked receipt save").unwrap();
    let lock = test_support::block_replace(&root.join("host-settings-import.json"));
    assert!(store.promote_retained_floating().is_err());
    assert!(
        !native.path().exists(),
        "failed activation must remain retryable when its receipt cannot be committed"
    );
    drop(lock);
    std::fs::remove_file(receipt_temporary).unwrap();
    assert!(store.promote_retained_floating().unwrap());
    assert_eq!(
        native.load().unwrap(),
        FloatingSettings {
            visible: false,
            always_on_top: false,
            locked: true,
            click_through: true,
            hide_fullscreen: false,
            taskbar_visible: false,
            position: Some((120, 240)),
            dpi: 96,
            ..FloatingSettings::default()
        }
    );
    assert_eq!(store.retained().unwrap().unwrap().source_bytes, bytes);
    assert!(
        store
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .all(|e| e.status.starts_with("已应用"))
    );
    let chosen = FloatingSettings {
        position: Some((400, 300)),
        ..FloatingSettings::default()
    };
    native.save(&chosen).unwrap();
    assert!(!store.promote_retained_floating().unwrap());
    assert_eq!(native.load().unwrap(), chosen);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fresh_import_applies_only_mapped_preferences_and_reimport_preserves_newer_native_choices() {
    let root = std::env::temp_dir().join(format!("tm-floating-fresh-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    let bytes=b"[config]\nalways_on_top=false\nlock_window_pos=true\nmouse_penetrate=true\nhide_main_window=true\nhide_main_wnd_when_fullscreen=false\nskin_selected=keep-for-25\n";
    std::fs::write(&source, bytes).unwrap();
    let native = FloatingSettingsStore::new(&root);
    native
        .save(&FloatingSettings {
            taskbar_visible: false,
            position: Some((140, 160)),
            dpi: 144,
            ..FloatingSettings::default()
        })
        .unwrap();
    let store = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    assert!(
        store
            .preview(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("主悬浮窗")
    );
    let result = store
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(result.floating_applied && !result.has_failures);
    assert_eq!(
        native.load().unwrap(),
        FloatingSettings {
            visible: false,
            always_on_top: false,
            locked: true,
            click_through: true,
            hide_fullscreen: false,
            taskbar_visible: false,
            position: Some((140, 160)),
            dpi: 144,
            ..FloatingSettings::default()
        }
    );
    let chosen = FloatingSettings {
        position: Some((420, 320)),
        dpi: 144,
        ..FloatingSettings::default()
    };
    native.save(&chosen).unwrap();
    assert!(
        store
            .preview(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("保留新版修改")
    );
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .floating_applied
    );
    assert_eq!(native.load().unwrap(), chosen);
    assert!(
        store
            .commit(&import, ReimportPolicy::ReplaceChanges)
            .unwrap()
            .floating_applied
    );
    let applied = native.load().unwrap();
    assert!(!applied.visible && applied.locked && applied.click_through);
    assert_eq!(applied.position, Some((420, 320)));
    assert_eq!(applied.dpi, 144);
    assert_eq!(std::fs::read(&source).unwrap(), bytes);
    assert!(
        store
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .find(|e| e.key == "skin_selected")
            .unwrap()
            .status
            .starts_with("已保存")
    );
    // An old receipt has no knowledge of already-existing native floating edits.
    let receipt_path = root.join("host-settings-import.json");
    let mut receipt: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
    receipt.as_object_mut().unwrap().remove("floating_baseline");
    std::fs::write(&receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
    native.save(&chosen).unwrap();
    assert!(!store.promote_retained_floating().unwrap());
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .floating_applied
    );
    assert_eq!(native.load().unwrap(), chosen);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_previously_unmapped_group_protects_later_edits_and_failed_replacement_does_not_advance_it() {
    let root = std::env::temp_dir().join(format!("tm-floating-unmapped-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    std::fs::write(&source, b"[general]\nmonitor_time_span=1000\n").unwrap();
    let native = FloatingSettingsStore::new(&root);
    let store = HostSettingsStore::new(&data);
    assert!(
        !store
            .commit(
                &HostSettingsImport::read(&source).unwrap(),
                ReimportPolicy::PreserveChanges
            )
            .unwrap()
            .floating_applied
    );
    let chosen = FloatingSettings {
        locked: true,
        position: Some((360, 280)),
        ..FloatingSettings::default()
    };
    native.save(&chosen).unwrap();
    std::fs::write(&source, b"[config]\nlock_window_pos=false\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .floating_applied
    );
    let temporary = native
        .path()
        .with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, b"blocked native replacement").unwrap();
    let lock = test_support::block_replace(native.path());
    let failed = store
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert!(failed.has_failures && !failed.floating_applied);
    assert!(failed.windows_error.is_some());
    assert!(failed.summary.contains("floating-settings.json"));
    assert_eq!(native.load().unwrap(), chosen);
    drop(lock);
    std::fs::remove_file(temporary).unwrap();
    assert!(
        !store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .floating_applied
    );
    assert_eq!(native.load().unwrap(), chosen);
    assert!(
        store
            .commit(&import, ReimportPolicy::ReplaceChanges)
            .unwrap()
            .floating_applied
    );
    let replaced = native.load().unwrap();
    assert!(!replaced.locked);
    assert_eq!(replaced.position, chosen.position);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn invalid_floating_values_report_partial_failure_and_preserve_valid_native_preferences() {
    let root = std::env::temp_dir().join(format!("tm-floating-invalid-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    std::fs::write(&source,b"[config]\nalways_on_top=false\nmouse_penetrate=invalid\nposition_x=999999999999999\nposition_y=100\n").unwrap();
    let native = FloatingSettingsStore::new(&root);
    native
        .save(&FloatingSettings {
            click_through: true,
            position: Some((300, 300)),
            ..FloatingSettings::default()
        })
        .unwrap();
    let result = HostSettingsStore::new(&data)
        .commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
    assert!(result.floating_applied && result.has_failures);
    let current = native.load().unwrap();
    assert!(!current.always_on_top && current.click_through);
    assert_eq!(current.position, Some((300, 300)));
    std::fs::remove_dir_all(root).unwrap();
}
