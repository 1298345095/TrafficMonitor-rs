#[path = "../src/test_support.rs"]
mod test_support;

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
        let native = root.join("login-settings.json");
        let original = native_choice.map(|_| std::fs::read(&native).unwrap());
        let receipt_before = std::fs::read(&receipt).unwrap();
        let lock = test_support::block_replace(&receipt);
        assert!(store.promote_retained_login().is_err());
        assert_eq!(std::fs::read(&receipt).unwrap(), receipt_before);
        match original {
            Some(bytes) => assert_eq!(std::fs::read(&native).unwrap(), bytes),
            None => assert!(!native.try_exists().unwrap()),
        }
        drop(lock);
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
        ..LoginSettings::default()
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
        ..LoginSettings::default()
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
    // Rollback must preserve an old value even if it exceeds today's generated-command limit.
    let previous = "previous exact command ".repeat(20);
    startup.set_command(Some(&previous)).unwrap();
    // A locked destination makes the atomic save fail after registry update.
    let temporary = root.join(format!("login-settings.{}.tmp", std::process::id()));
    std::fs::write(&temporary, "existing writer").unwrap();
    let lock = test_support::block_replace(&root.join("login-settings.json"));
    let candidate = LoginSettings {
        login_startup_enabled: true,
        process_monitoring_enabled: true,
        ..LoginSettings::default()
    };
    assert!(
        candidate
            .apply(&root, &startup, &std::env::current_exe().unwrap())
            .is_err()
    );
    assert_eq!(
        startup.command().unwrap().as_deref(),
        Some(previous.as_str())
    );
    assert_eq!(
        LoginSettings::load(&root).unwrap(),
        LoginSettings::default()
    );
    startup.set_command(None).unwrap();
    drop(lock);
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

#[test]
fn generated_login_command_rejects_more_than_260_utf16_units() {
    // C:\ (3), filename (236), .exe (4), quotes (2), space + --login-startup (16).
    let executable = std::path::PathBuf::from(format!(r"C:\{}.exe", "a".repeat(236)));
    let error = LoginStartup::executable_command(&executable).unwrap_err();
    assert!(error.to_string().contains("260"));
}

#[test]
fn generated_login_command_accepts_260_units_and_counts_surrogate_pairs() {
    // Full command lengths, including quotes and the space + --login-startup suffix.
    for (name, units) in [
        ("a".repeat(234), 259),
        ("a".repeat(235), 260),
        (format!("{}😀", "a".repeat(233)), 260),
    ] {
        let executable = std::path::PathBuf::from(format!(r"C:\{name}.exe"));
        let command = LoginStartup::executable_command(&executable).unwrap();
        assert_eq!(command, format!(r#""C:\{name}.exe" --login-startup"#));
        assert_eq!(command.encode_utf16().count(), units);
    }
    // This has 260 Unicode scalars but 261 UTF-16 units, because 😀 uses a surrogate pair.
    let executable = std::path::PathBuf::from(format!(r"C:\{}😀.exe", "a".repeat(234)));
    assert!(LoginStartup::executable_command(&executable).is_err());
}

struct CommandLimitFixture {
    root: std::path::PathBuf,
    startup: LoginStartup,
}
impl CommandLimitFixture {
    fn new(label: &str) -> Self {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let suffix = format!("{label}-{}-{unique}", std::process::id());
        let root = std::env::temp_dir().join(format!("tm-login-command-{suffix}"));
        std::fs::create_dir(&root).unwrap();
        Self {
            root,
            startup: LoginStartup::at_user_key(&format!(
                r"Software\TrafficMonitor-rs\Tests\Command-{suffix}"
            )),
        }
    }
}
impl Drop for CommandLimitFixture {
    fn drop(&mut self) {
        let _ = self.startup.set_command(None);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn confirmed_import_save_failure_restores_an_overlimit_previous_command() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let fixture = CommandLimitFixture::new("import-rollback");
    let data = UserData::open_at(&fixture.root).unwrap();
    let original =
        br#"{"version":1,"login_startup_enabled":false,"process_monitoring_enabled":true}"#;
    std::fs::write(fixture.root.join("login-settings.json"), original).unwrap();
    let previous = "previous exact command ".repeat(20);
    fixture.startup.set_command(Some(&previous)).unwrap();
    let source = fixture.root.join("config.ini");
    std::fs::write(&source, "[general]\nauto_run=true\n").unwrap();
    // A locked destination forces the preference save to fail after a valid registry update.
    std::fs::write(
        fixture
            .root
            .join(format!("login-settings.{}.tmp", std::process::id())),
        "existing writer",
    )
    .unwrap();
    let _lock = test_support::block_replace(&fixture.root.join("login-settings.json"));
    let result = HostSettingsStore::new(&data)
        .commit_with_login_registration(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
            &fixture.startup,
            std::path::Path::new(r"C:\Apps\TrafficMonitor-rs.exe"),
        )
        .unwrap();
    assert!(!result.login_applied && result.has_failures);
    assert_eq!(fixture.startup.command().unwrap(), Some(previous));
    assert_eq!(
        std::fs::read(fixture.root.join("login-settings.json")).unwrap(),
        original
    );
}

#[test]
fn explicit_apply_rejects_overlong_command_without_changing_registration_or_preferences() {
    let fixture = CommandLimitFixture::new("apply");
    let original =
        br#"{"version":1,"login_startup_enabled":false,"process_monitoring_enabled":true}"#;
    std::fs::write(fixture.root.join("login-settings.json"), original).unwrap();
    fixture
        .startup
        .set_command(Some("previous exact command"))
        .unwrap();
    let executable = std::path::PathBuf::from(format!(r"C:\{}.exe", "a".repeat(236)));
    let enabled = LoginSettings {
        login_startup_enabled: true,
        process_monitoring_enabled: true,
        ..LoginSettings::default()
    };
    let error = enabled
        .apply(&fixture.root, &fixture.startup, &executable)
        .unwrap_err();
    assert!(error.to_string().contains("260"));
    assert_eq!(
        fixture.startup.command().unwrap().as_deref(),
        Some("previous exact command")
    );
    assert_eq!(
        std::fs::read(fixture.root.join("login-settings.json")).unwrap(),
        original
    );

    // Disabling never needs a usable generated command, even at an overlong current path.
    let disabled = LoginSettings {
        login_startup_enabled: false,
        ..enabled
    };
    disabled
        .apply(&fixture.root, &fixture.startup, &executable)
        .unwrap();
    assert_eq!(fixture.startup.command().unwrap(), None);
    assert_eq!(LoginSettings::load(&fixture.root).unwrap(), disabled);
}

#[test]
fn confirmed_import_reports_overlong_command_and_preserves_prior_login_state() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let fixture = CommandLimitFixture::new("import");
    let data = UserData::open_at(&fixture.root).unwrap();
    let source = fixture.root.join("config.ini");
    let original =
        br#"{"version":1,"login_startup_enabled":false,"process_monitoring_enabled":true}"#;
    std::fs::write(fixture.root.join("login-settings.json"), original).unwrap();
    fixture
        .startup
        .set_command(Some("previous exact command"))
        .unwrap();
    std::fs::write(&source, "[general]\nauto_run=true\n").unwrap();
    let import = HostSettingsImport::read(&source).unwrap();
    let store = HostSettingsStore::new(&data);
    let executable = std::path::PathBuf::from(format!(r"C:\{}😀.exe", "a".repeat(234)));
    let result = store
        .commit_with_login_registration(
            &import,
            ReimportPolicy::PreserveChanges,
            &fixture.startup,
            &executable,
        )
        .unwrap();
    assert!(!result.login_applied);
    assert!(result.has_failures);
    assert!(result.summary.contains("260"));
    assert!(
        store
            .retained()
            .unwrap()
            .unwrap()
            .entries
            .iter()
            .any(|entry| {
                entry.section == "general"
                    && entry.key == "auto_run"
                    && entry.status.contains("260")
            })
    );
    assert_eq!(
        fixture.startup.command().unwrap().as_deref(),
        Some("previous exact command")
    );
    assert_eq!(
        std::fs::read(fixture.root.join("login-settings.json")).unwrap(),
        original
    );
    assert_eq!(
        std::fs::read_to_string(&source).unwrap(),
        "[general]\nauto_run=true\n"
    );

    // A retry at exactly 260 units succeeds through the same import boundary.
    let supported = std::path::PathBuf::from(format!(r"C:\{}.exe", "a".repeat(235)));
    let result = store
        .commit_with_login_registration(
            &import,
            ReimportPolicy::PreserveChanges,
            &fixture.startup,
            &supported,
        )
        .unwrap();
    assert!(result.login_applied && !result.has_failures);
    assert_eq!(
        fixture.startup.command().unwrap(),
        Some(format!(r#""C:\{}.exe" --login-startup"#, "a".repeat(235)))
    );
    assert!(
        LoginSettings::load(&fixture.root)
            .unwrap()
            .process_monitoring_enabled
    );

    std::fs::write(&source, "[general]\nauto_run=false\n").unwrap();
    let result = store
        .commit_with_login_registration(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::ReplaceChanges,
            &fixture.startup,
            &executable,
        )
        .unwrap();
    assert!(result.login_applied && !result.has_failures);
    assert_eq!(fixture.startup.command().unwrap(), None);
    assert_eq!(
        LoginSettings::load(&fixture.root).unwrap(),
        LoginSettings {
            login_startup_enabled: false,
            process_monitoring_enabled: true,
            ..LoginSettings::default()
        }
    );
}

#[test]
fn silent_startup_round_trips_without_changing_login_or_collection_choices() {
    let fixture = CommandLimitFixture::new("silent-startup");
    fixture
        .startup
        .set_command(Some("existing isolated startup command"))
        .unwrap();
    // Existing version-1 files have no new key and retain normal manual startup.
    std::fs::write(
        fixture.root.join("login-settings.json"),
        br#"{"version":1,"login_startup_enabled":true,"process_monitoring_enabled":true}"#,
    )
    .unwrap();
    assert!(!LoginSettings::load(&fixture.root).unwrap().silent_startup);
    for enabled in [true, false] {
        let saved = LoginSettings::save_silent_startup(&fixture.root, enabled).unwrap();
        assert_eq!(LoginSettings::load(&fixture.root).unwrap(), saved);
        assert_eq!(saved.silent_startup, enabled);
        assert!(saved.login_startup_enabled && saved.process_monitoring_enabled);
        assert_eq!(
            fixture.startup.command().unwrap().as_deref(),
            Some("existing isolated startup command")
        );
    }
}

#[test]
fn silent_startup_preserves_the_recovery_entry_and_explicit_login_launch() {
    for silent_startup in [false, true] {
        let settings = LoginSettings {
            silent_startup,
            ..LoginSettings::default()
        };
        assert_eq!(
            settings.show_settings_on_start(false, true),
            !silent_startup
        );
        assert!(!settings.show_settings_on_start(true, true));
        for login_launch in [false, true] {
            assert!(
                settings.show_settings_on_start(login_launch, false),
                "no usable entry must reopen settings"
            );
        }
    }
}

#[test]
fn silent_startup_does_not_replace_a_newer_or_unreadable_settings_file() {
    let fixture = CommandLimitFixture::new("silent-startup-invalid");
    for original in [r#"{"version":99,"silent_startup":true}"#, "not valid json"] {
        std::fs::write(fixture.root.join("login-settings.json"), original).unwrap();
        assert!(LoginSettings::save_silent_startup(&fixture.root, true).is_err());
        assert_eq!(
            std::fs::read_to_string(fixture.root.join("login-settings.json")).unwrap(),
            original
        );
    }
}
