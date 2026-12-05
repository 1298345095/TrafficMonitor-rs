use traffic_monitor_rs::{
    history::LocalDate,
    monitor::MemoryReading,
    notifications::{NotificationEngine, NotificationSettings},
};

#[test]
fn sustained_excess_notifies_once_and_real_recovery_rearms() {
    let settings = NotificationSettings {
        memory_usage_tip_enable: true,
        ..NotificationSettings::default()
    };
    let mut engine = NotificationEngine::new(settings).unwrap();
    let date = LocalDate::new(2026, 10, 15).unwrap();
    let memory = |used_bytes| MemoryReading::Available {
        used_bytes,
        total_bytes: 100,
    };
    assert_eq!(engine.evaluate(date, None, memory(80)).len(), 1);
    assert_eq!(
        engine.evaluate(date, None, memory(95)),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(date, None, MemoryReading::Unavailable { error_code: 5 }),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(date, None, memory(90)),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(date, None, memory(79)),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(engine.evaluate(date, None, memory(80)).len(), 1);
}

#[test]
fn daily_traffic_uses_binary_units_and_rearms_only_for_a_new_date_or_real_recovery() {
    use traffic_monitor_rs::notifications::TrafficUnit;
    let settings = NotificationSettings {
        traffic_tip_enable: true,
        traffic_tip_value: 1,
        traffic_tip_unit: TrafficUnit::Gb,
        ..NotificationSettings::default()
    };
    let mut engine = NotificationEngine::new(settings).unwrap();
    let first = LocalDate::new(2026, 10, 15).unwrap();
    let second = LocalDate::new(2026, 10, 16).unwrap();
    let missing = MemoryReading::Unavailable { error_code: 5 };
    assert_eq!(
        engine.evaluate(first, Some(1_073_741_823), missing),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(first, Some(1_073_741_824), missing).len(),
        1
    );
    assert_eq!(
        engine.evaluate(first, None, missing),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(first, Some(2_000_000_000), missing),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(second, None, missing),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(second, Some(1_073_741_824), missing).len(),
        1
    );
    assert_eq!(
        engine.evaluate(second, Some(0), missing),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(second, Some(1_073_741_824), missing).len(),
        1
    );
}

#[test]
fn disabling_stops_reminders_and_unchanged_settings_do_not_repeat_them() {
    let settings = NotificationSettings {
        memory_usage_tip_enable: true,
        ..NotificationSettings::default()
    };
    let mut engine = NotificationEngine::new(settings.clone()).unwrap();
    let date = LocalDate::new(2026, 10, 15).unwrap();
    let high = MemoryReading::Available {
        used_bytes: 90,
        total_bytes: 100,
    };
    assert_eq!(engine.evaluate(date, None, high).len(), 1);
    engine.apply_settings(settings.clone()).unwrap();
    assert_eq!(
        engine.evaluate(date, None, high),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    engine
        .apply_settings(NotificationSettings::default())
        .unwrap();
    assert_eq!(
        engine.evaluate(date, None, high),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    engine.apply_settings(settings).unwrap();
    assert_eq!(engine.evaluate(date, None, high).len(), 1);
    assert_eq!(
        engine.evaluate(
            date,
            None,
            MemoryReading::Available {
                used_bytes: 0,
                total_bytes: 0
            }
        ),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(
            date,
            None,
            MemoryReading::Available {
                used_bytes: 200,
                total_bytes: 100
            }
        ),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
    assert_eq!(
        engine.evaluate(date, None, high),
        [] as [traffic_monitor_rs::notifications::Notification; 0]
    );
}

#[test]
fn saved_and_imported_preferences_survive_restart_and_invalid_values_preserve_the_file() {
    use traffic_monitor_rs::notifications::TrafficUnit;
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-notifications-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let neighbor = root.join(format!("notifications.{}.tmp", std::process::id()));
    std::fs::write(&neighbor, b"another writer").unwrap();
    let settings = NotificationSettings {
        traffic_tip_enable: true,
        traffic_tip_value: 32767,
        traffic_tip_unit: TrafficUnit::Gb,
        memory_usage_tip_enable: true,
        memory_tip_value: 1,
    };
    settings.save(&root).unwrap();
    assert_eq!(NotificationSettings::load(&root).unwrap(), settings);
    let mut engine = NotificationEngine::new(NotificationSettings::load(&root).unwrap()).unwrap();
    let imported = NotificationSettings {
        traffic_tip_value: 1,
        traffic_tip_unit: TrafficUnit::Mb,
        ..settings.clone()
    };
    imported.save(&root).unwrap();
    engine.apply_settings(imported.clone()).unwrap();
    assert_eq!(engine.settings(), &imported);
    let invalid = NotificationSettings {
        memory_tip_value: 0,
        ..settings
    };
    assert!(invalid.save(&root).is_err());
    assert!(engine.apply_settings(invalid).is_err());
    assert_eq!(NotificationSettings::load(&root).unwrap(), imported);
    assert_eq!(std::fs::read(&neighbor).unwrap(), b"another writer");
    assert_eq!(engine.settings(), &imported);
    let mut restarted =
        NotificationEngine::new(NotificationSettings::load(&root).unwrap()).unwrap();
    let notices = restarted.evaluate(
        LocalDate::new(2026, 10, 15).unwrap(),
        Some(1_048_576),
        MemoryReading::Available {
            used_bytes: 1,
            total_bytes: 100,
        },
    );
    assert_eq!(notices.len(), 2);
    assert!(notices[0].message.contains("1 MB"));
    assert!(notices[1].message.contains("1%"));
    std::fs::remove_dir_all(&root).unwrap();
}
