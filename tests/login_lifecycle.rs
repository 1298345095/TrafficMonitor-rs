use traffic_monitor_rs::login::{LoginSettings, LoginStartup};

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
