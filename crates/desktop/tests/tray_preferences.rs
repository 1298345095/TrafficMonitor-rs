#[path = "../src/test_support.rs"]
mod test_support;

use traffic_monitor_rs::tray::{RecoveryAccess, TraySettings, TrayStore};

#[test]
fn six_fixed_ordinals_adapt_only_the_two_white_black_pairs() {
    for (selected, light, dark) in [
        (0, 4, 0),
        (1, 5, 1),
        (2, 2, 2),
        (3, 3, 3),
        (4, 4, 0),
        (5, 5, 1),
    ] {
        let mut settings = TraySettings::new(selected, true, true).unwrap();
        assert_eq!(settings.effective_icon(true), light);
        assert_eq!(settings.effective_icon(false), dark);
        settings.auto_adapt = false;
        assert_eq!(settings.effective_icon(true), selected);
        assert_eq!(settings.effective_icon(false), selected);
    }
    assert!(TraySettings::new(6, true, true).is_err());
}

#[test]
fn hidden_choice_remains_saved_while_unavailable_recovery_forces_an_icon() {
    let root = std::env::temp_dir().join(format!("tm-tray-choice-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = TrayStore::new(&root);
    let choice = TraySettings::new(5, false, false).unwrap();
    store.save(choice).unwrap();
    let reopened = store.load().unwrap();
    assert_eq!(reopened, choice);
    assert!(reopened.effective_visible(RecoveryAccess {
        taskbar_operable: false,
        floating_operable: false
    }));
    assert!(!reopened.effective_visible(RecoveryAccess {
        taskbar_operable: true,
        floating_operable: false
    }));
    assert!(!reopened.effective_visible(RecoveryAccess {
        taskbar_operable: false,
        floating_operable: true
    }));
    assert_eq!(store.load().unwrap(), choice);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn shell_failures_keep_observed_registration_and_reconstruction_never_duplicates() {
    use traffic_monitor_rs::tray::{TrayOperation, TrayRegistration};
    let mut tray = TrayRegistration::default();
    assert!(
        tray.reconcile(4, true, |_| Err("add failed".into()))
            .is_err()
    );
    assert!(!tray.present());
    let mut observed = Vec::new();
    tray.reconcile(4, true, |operation| {
        observed.push(operation);
        Ok(())
    })
    .unwrap();
    assert_eq!(observed, [TrayOperation::Add(4), TrayOperation::SetVersion]);
    observed.clear();
    tray.reconcile(4, true, |operation| {
        observed.push(operation);
        Ok(())
    })
    .unwrap();
    assert_eq!(observed, [] as [traffic_monitor_rs::tray::TrayOperation; 0]);
    assert!(
        tray.reconcile(5, true, |_| Err("modify failed".into()))
            .is_err()
    );
    assert_eq!(tray.icon(), Some(4));
    assert!(
        tray.reconcile(5, false, |_| Err("delete failed".into()))
            .is_err()
    );
    assert!(tray.present());
    tray.shell_recreated();
    assert!(!tray.present());
    assert!(
        tray.reconcile(5, true, |op| if matches!(op, TrayOperation::SetVersion) {
            Err("version failed".into())
        } else {
            Ok(())
        })
        .is_err()
    );
    assert!(tray.present());
    assert!(!tray.version4());
    observed.clear();
    tray.reconcile(5, true, |operation| {
        observed.push(operation);
        Ok(())
    })
    .unwrap();
    assert_eq!(observed, [TrayOperation::SetVersion]);
    assert!(tray.version4());
    tray.reconcile(5, false, |_| Ok(())).unwrap();
    assert!(!tray.present());
}

#[test]
fn retained_tray_import_uses_exact_ordinals_without_reopening_original_and_native_choice_wins() {
    use serde_json::json;
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("tm-tray-import-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    let bytes =
        b"[config]\nnotify_icon_selected=5\nnotify_icon_auto_adapt=false\nshow_notify_icon=false\n";
    std::fs::write(&source, bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let receipt = json!({"version":1,"source":source,"source_bytes":bytes.as_slice(),"encoding":"ASCII (ACP compatible)","entries":import.entries.iter().map(|e|json!({"section":e.section,"key":e.key,"value":e.value,"status":e.status})).collect::<Vec<_>>()});
    std::fs::write(
        root.join("host-settings-import.json"),
        serde_json::to_vec(&receipt).unwrap(),
    )
    .unwrap();
    std::fs::remove_file(source).unwrap();
    let host = HostSettingsStore::new(&data);
    let native = TrayStore::new(&root);
    let temporary = root.join(format!("host-settings-import.{}.tmp", std::process::id()));
    std::fs::write(&temporary, b"occupied").unwrap();
    let lock = test_support::block_replace(&root.join("host-settings-import.json"));
    assert!(host.promote_retained_tray().is_err());
    assert!(!native.path().exists(), "receipt failure must permit retry");
    drop(lock);
    std::fs::remove_file(temporary).unwrap();
    assert!(host.promote_retained_tray().unwrap());
    assert_eq!(
        native.load().unwrap(),
        TraySettings::new(5, false, false).unwrap()
    );
    assert_eq!(host.retained().unwrap().unwrap().source_bytes, bytes);
    let chosen = TraySettings::new(2, true, true).unwrap();
    native.save(chosen).unwrap();
    assert!(!host.promote_retained_tray().unwrap());
    assert_eq!(native.load().unwrap(), chosen);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn all_six_embedded_icons_allocate_native_resources_without_contacting_shell() {
    let icons = traffic_monitor_rs::tray::native::TrayIcons::load().unwrap();
    for index in 0..6 {
        assert!(!icons.get(index).unwrap().is_invalid());
    }
    assert!(icons.get(6).is_none());
}

#[test]
fn confirmed_import_retains_invalid_index_and_reports_saved_valid_switches_before_runtime_application()
 {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("tm-tray-confirm-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("original.ini");
    let bytes =
        b"[config]\nnotify_icon_selected=6\nnotify_icon_auto_adapt=false\nshow_notify_icon=false\n";
    std::fs::write(&source, bytes).unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let host = HostSettingsStore::new(&data);
    let result = host
        .commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert!(result.tray_applied);
    assert!(result.has_failures);
    let retained = host.retained().unwrap().unwrap();
    assert!(retained.entries[0].status.starts_with("失败：托盘序号"));
    assert!(retained.entries[1].status.starts_with("已保存选择：托盘"));
    assert_eq!(
        TrayStore::new(&root).load().unwrap(),
        TraySettings::new(0, false, false).unwrap()
    );
    // Startup repeats promotion from the independent receipt after valid switches have created
    // the native file. The invalid fixed index must remain diagnosed on that second pass.
    let restarted = HostSettingsStore::new(&data);
    assert!(!restarted.promote_retained_tray().unwrap());
    let after_restart = restarted.retained().unwrap().unwrap();
    assert!(
        after_restart.entries[0]
            .status
            .starts_with("失败：托盘序号")
    );
    assert_eq!(after_restart.entries[0].value, "6");
    assert_eq!(
        TrayStore::new(&root).load().unwrap(),
        TraySettings::new(0, false, false).unwrap()
    );
    let native = TraySettings::new(3, false, true).unwrap();
    TrayStore::new(&root).save(native).unwrap();
    let again = host
        .commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert!(!again.tray_applied);
    assert_eq!(TrayStore::new(&root).load().unwrap(), native);
    assert!(
        !HostSettingsStore::new(&data)
            .promote_retained_tray()
            .unwrap()
    );
    assert!(
        host.retained().unwrap().unwrap().entries[0]
            .status
            .starts_with("失败：托盘序号")
    );
    assert_eq!(TrayStore::new(&root).load().unwrap(), native);
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn malformed_or_unsaved_preferences_preserve_the_previous_file_and_report_its_literal_path() {
    let root =
        std::env::temp_dir().join(format!("tm-tray-failure-{}-用户{{0}}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = TrayStore::new(&root);
    let original = TraySettings::new(3, false, true).unwrap();
    store.save(original).unwrap();
    let temporary = store
        .path()
        .with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temporary, b"occupied").unwrap();
    let lock = test_support::block_replace(store.path());
    let error = store.save(TraySettings::default()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains(&store.path().display().to_string())
    );
    assert_eq!(store.load().unwrap(), original);
    assert_eq!(std::fs::read(&temporary).unwrap(), b"occupied");
    std::fs::write(
        store.path(),
        br#"{"version":1,"settings":{"selected":6,"auto_adapt":true,"show":true}}"#,
    )
    .unwrap();
    assert!(store.load().is_err());
    assert!(std::fs::read(store.path()).unwrap().contains(&b'6'));
    drop(lock);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn english_tray_controls_and_dynamic_failure_details_have_complete_catalog_entries() {
    use traffic_monitor_rs::localization::Catalog;
    let english = Catalog::new("en-US");
    for label in [
        "ui.default_tray_icon_white",
        "ui.tray_icon_1_white",
        "ui.tray_icon_2_blue",
        "ui.tray_icon_3_application_icon",
        "ui.tray_icon_4_black",
        "ui.tray_icon_5_black",
        "ui.adapt_tray_icon_to_system_theme",
        "ui.show_tray_icon",
        "ui.tray_icon_settings",
        "ui.the_tray_stays_visible_because_the_taskbar_entry_is_unavailable_and_the_floating_window",
        "ui.tray_icon_resources_are_unavailable_basic_monitoring_and_settings_remain_available",
        "ui.tray_choice_saved_visibility_is_subject_to_recovery_protection_with_shell_results_in_run",
        "ui.failed_tray_index_must_be_0_5_and_switches_must_be_boolean_original_value_retained",
        "ui.not_applied_a_native_tray_choice_already_exists_original_value_retained",
    ] {
        let translated = english.lookup(label);
        assert!(translated.fallback.is_none(), "{label}");
        assert_ne!(translated.text, label);
    }
    let raw = "C:/用户/{0}/tray-settings.json: provider {payload}";
    for template in [
        "ui.tray_choice_applied_but_could_not_be_saved",
        "ui.tray_request_incomplete_actual_state_retained",
        "ui.tray_choice_saved_but_the_current_shell_request_is_incomplete",
        "ui.tray_settings_could_not_be_read_using_defaults_and_preserving_the_original_file",
        "ui.tray_icon_resources_could_not_be_loaded",
    ] {
        let translated = english.format(template, &[raw]);
        assert!(translated.fallback.is_none(), "{template}");
        assert!(translated.text.contains(raw));
    }
}
