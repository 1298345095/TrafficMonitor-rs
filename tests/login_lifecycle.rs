use traffic_monitor_rs::login::{LoginSettings, LoginStartup};

#[test]
fn confirmed_host_import_registers_login_and_preserves_later_native_choice() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("tm-login-import-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let source = root.join("config.ini");
    std::fs::write(&source, "[general]\nauto_run = true\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let startup = LoginStartup::at_user_key(&format!(
        r"Software\TrafficMonitor-rs\Tests\Import-{}",
        std::process::id()
    ));
    let executable = std::env::current_exe().unwrap();
    let store = HostSettingsStore::new(&data);
    let result = store
        .commit_with_login_registration(
            &import,
            ReimportPolicy::PreserveChanges,
            &startup,
            &executable,
        )
        .unwrap();
    assert!(result.login_applied);
    assert!(result.summary.contains("实际登录启动项与当前程序匹配"));
    assert!(LoginSettings::load(&root).unwrap().login_startup_enabled);
    assert_eq!(
        startup.command().unwrap(),
        Some(LoginStartup::executable_command(&executable).unwrap())
    );
    LoginSettings::default()
        .apply(&root, &startup, &executable)
        .unwrap();
    let result = store
        .commit_with_login_registration(
            &import,
            ReimportPolicy::PreserveChanges,
            &startup,
            &executable,
        )
        .unwrap();
    assert!(!result.login_applied);
    assert!(!LoginSettings::load(&root).unwrap().login_startup_enabled);
    assert_eq!(startup.command().unwrap(), None);
    assert!(
        store
            .commit_with_login_registration(
                &import,
                ReimportPolicy::ReplaceChanges,
                &startup,
                &executable
            )
            .unwrap()
            .login_applied
    );
    assert!(LoginSettings::load(&root).unwrap().login_startup_enabled);
    startup.set_command(None).unwrap();
    assert_eq!(
        std::fs::read_to_string(&source).unwrap(),
        "[general]\nauto_run = true\n"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn old_receipt_promotes_desired_login_without_registration_and_keeps_newer_choice() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        login::LoginRegistrationStatus,
        user_data::UserData,
    };
    for native_choice in [None, Some(false)] {
        let root = std::env::temp_dir().join(format!(
            "tm-login-promote-{}-{native_choice:?}",
            std::process::id()
        ));
        let data = UserData::open_at(&root).unwrap();
        let source = root.join("config.ini");
        std::fs::write(&source, "[general]\nauto_run = true\n").unwrap();
        let import = HostSettingsImport::read(&source).unwrap();
        let store = HostSettingsStore::new(&data);
        store
            .commit(&import, ReimportPolicy::PreserveChanges)
            .unwrap();
        let receipt = root.join("host-settings-import.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
        value.as_object_mut().unwrap().remove("login_baseline");
        std::fs::write(&receipt, serde_json::to_vec(&value).unwrap()).unwrap();
        std::fs::remove_file(root.join("login-settings.json")).unwrap();
        if let Some(enabled) = native_choice {
            LoginSettings {
                login_startup_enabled: enabled,
                ..LoginSettings::default()
            }
            .save(&root)
            .unwrap();
        }
        assert_eq!(
            store.promote_retained_login().unwrap(),
            native_choice.is_none()
        );
        let loaded = LoginSettings::load(&root).unwrap();
        assert_eq!(loaded.login_startup_enabled, native_choice.unwrap_or(true));
        let startup = LoginStartup::at_user_key(&format!(
            r"Software\TrafficMonitor-rs\Tests\Promotion-{}-{native_choice:?}",
            std::process::id()
        ));
        let executable = std::env::current_exe().unwrap();
        assert_eq!(startup.command().unwrap(), None);
        if native_choice.is_none() {
            assert_eq!(
                startup.status(loaded, &executable).unwrap(),
                LoginRegistrationStatus::PendingEnable
            );
        }
        assert!(!store.promote_retained_login().unwrap());
        if native_choice.is_some() {
            assert!(
                !store
                    .commit_with_login_registration(
                        &import,
                        ReimportPolicy::PreserveChanges,
                        &startup,
                        &executable
                    )
                    .unwrap()
                    .login_applied
            );
            assert!(!LoginSettings::load(&root).unwrap().login_startup_enabled);
            assert_eq!(startup.command().unwrap(), None);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn collection_choice_survives_restart_without_registering_login_startup() {
    let root = std::env::temp_dir().join(format!("tm-login-settings-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    assert_eq!(
        LoginSettings::load(&root).unwrap(),
        LoginSettings::default()
    );
    let saved = LoginSettings {
        login_startup_enabled: false,
        process_monitoring_enabled: true,
    };
    saved.save(&root).unwrap();
    assert_eq!(LoginSettings::load(&root).unwrap(), saved);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_login_registration_round_trips_only_in_an_isolated_non_startup_key() {
    let key = format!(
        r"Software\TrafficMonitor-rs\Tests\Login-{}",
        std::process::id()
    );
    let startup = LoginStartup::at_user_key(&key);
    assert_eq!(startup.command().unwrap(), None);
    startup
        .set_command(Some(
            r#""C:\Apps\Traffic Monitor\TrafficMonitor-rs.exe" --login-startup"#,
        ))
        .unwrap();
    assert_eq!(
        startup.command().unwrap().as_deref(),
        Some(r#""C:\Apps\Traffic Monitor\TrafficMonitor-rs.exe" --login-startup"#)
    );
    startup.set_command(None).unwrap();
    assert_eq!(startup.command().unwrap(), None);
}

#[test]
fn newer_settings_are_preserved_before_any_login_registration_change() {
    let root = std::env::temp_dir().join(format!("tm-login-newer-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let original = br#"{"version":999,"future":"retained"}"#;
    std::fs::write(root.join("login-settings.json"), original).unwrap();
    let startup = LoginStartup::at_user_key(&format!(
        r"Software\TrafficMonitor-rs\Tests\Newer-{}",
        std::process::id()
    ));
    let settings = LoginSettings {
        login_startup_enabled: true,
        process_monitoring_enabled: true,
    };
    assert!(
        settings
            .apply(&root, &startup, &std::env::current_exe().unwrap())
            .is_err()
    );
    assert_eq!(startup.command().unwrap(), None);
    assert_eq!(
        std::fs::read(root.join("login-settings.json")).unwrap(),
        original
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn failed_settings_save_restores_existing_login_command() {
    let root = std::env::temp_dir().join(format!("tm-login-rollback-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    LoginSettings::default().save(&root).unwrap();
    let startup = LoginStartup::at_user_key(&format!(
        r"Software\TrafficMonitor-rs\Tests\Rollback-{}",
        std::process::id()
    ));
    startup.set_command(Some("previous exact command")).unwrap();
    // A competing/stale temporary writer makes the atomic save fail after registry update.
    let temporary = root.join(format!("login-settings.{}.tmp", std::process::id()));
    std::fs::write(&temporary, "existing writer").unwrap();
    let candidate = LoginSettings {
        login_startup_enabled: true,
        process_monitoring_enabled: true,
    };
    assert!(
        candidate
            .apply(&root, &startup, &std::env::current_exe().unwrap())
            .is_err()
    );
    assert_eq!(
        startup.command().unwrap().as_deref(),
        Some("previous exact command")
    );
    assert_eq!(
        LoginSettings::load(&root).unwrap(),
        LoginSettings::default()
    );
    startup.set_command(None).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn login_command_quotes_the_entire_executable_path() {
    assert_eq!(
        LoginStartup::executable_command(std::path::Path::new(
            r"C:\Apps\Traffic Monitor\TrafficMonitor-rs.exe"
        ))
        .unwrap(),
        r#""C:\Apps\Traffic Monitor\TrafficMonitor-rs.exe" --login-startup"#
    );
    assert!(LoginStartup::executable_command(std::path::Path::new("relative.exe")).is_err());
}
