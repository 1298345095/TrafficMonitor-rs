use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
    user_data::UserData,
};

fn snapshot(network: Reading<NetworkRate>) -> BaseSnapshot {
    BaseSnapshot {
        network,
        measured_traffic: None,
        interface_session_traffic: vec![],
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    }
}

#[test]
fn new_metric_names_and_promotion_failures_use_the_active_catalog_contract() {
    let english = traffic_monitor_rs::localization::Catalog::new("en-US");
    for key in [
        "ui.total_speed",
        "ui.today_s_traffic",
        "ui.display_activation_receipt_could_not_be_saved_and_the_previous_display_settings_could_no",
        "ui.display_activation_receipt_could_not_be_saved_previous_display_settings_were_restored_re",
        "ui.appearance_activation_receipt_could_not_be_saved_and_the_previous_appearance_settings_co",
        "ui.appearance_activation_receipt_could_not_be_saved_previous_appearance_settings_were_resto",
    ] {
        assert_eq!(english.lookup(key).fallback, None, "{key}");
        assert_ne!(english.lookup(key).text, key);
    }
}

#[test]
fn today_reuses_imported_plus_native_history_after_restart_without_recounting_views() {
    use traffic_monitor_rs::{
        history::{HistoryRecorder, LegacyHistoryImport, LocalDate},
        monitor::{HistorySnapshot, MeasuredTraffic},
    };
    let root =
        std::env::temp_dir().join(format!("traffic-monitor-49-history-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("old.dat");
    let bytes = b"lines: \"1\"\r\n2026/10/24 4\r\n";
    std::fs::write(&source, bytes).unwrap();
    let date = LocalDate::new(2026, 10, 24).unwrap();
    let next = LocalDate::new(2026, 10, 25).unwrap();
    let mut recorder = HistoryRecorder::open(&root).unwrap();
    recorder
        .import_legacy(&LegacyHistoryImport::read(&source).unwrap())
        .unwrap();
    let mut sample = snapshot(Reading::Available(NetworkRate {
        upload_bytes_per_second: 1024.0,
        download_bytes_per_second: 2048.0,
    }));
    sample.measured_traffic = Some(MeasuredTraffic {
        sequence: 1,
        upload_bytes: 1024,
        download_bytes: 2048,
    });
    recorder.observe(&sample, date).unwrap();
    recorder.observe(&sample, date).unwrap();
    drop(recorder);
    let recorder = HistoryRecorder::open(&root).unwrap();
    let view = HistorySnapshot {
        rows: recorder.rows(),
        status: "ready".into(),
        error: None,
    };
    assert_eq!(view.today_bytes(date), Some(7168));
    assert_eq!(view.today_bytes(next), Some(0));
    let settings = DisplaySettings::new(
        vec![MonitorItem::TodayTraffic],
        NetworkUnit::Mibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    for _ in 0..3 {
        assert_eq!(
            settings
                .content(Some(&sample))
                .with_today_traffic(view.today_bytes(date))
                .text(),
            "今日流量 7 KB"
        );
    }
    assert_eq!(HistoryRecorder::open(&root).unwrap().rows(), view.rows);
    assert_eq!(std::fs::read(source).unwrap(), bytes);
    drop(recorder);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn today_uses_ready_local_day_totals_and_keeps_load_errors_unavailable() {
    use traffic_monitor_rs::{
        history::{DailyTraffic, LocalDate},
        monitor::HistorySnapshot,
    };
    let date = LocalDate::new(2026, 10, 24).unwrap();
    let tomorrow = LocalDate::new(2026, 10, 25).unwrap();
    let ready = HistorySnapshot {
        rows: vec![DailyTraffic {
            date,
            upload_bytes: 1024,
            download_bytes: 2048,
            unknown_direction_bytes: 4096,
        }],
        status: "fixture imported+native".into(),
        error: None,
    };
    assert_eq!(ready.today_bytes(date), Some(7168));
    assert_eq!(ready.today_bytes(tomorrow), Some(0));
    let settings = DisplaySettings::new(
        vec![MonitorItem::TodayTraffic],
        NetworkUnit::AutomaticBits,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    assert_eq!(
        settings
            .content(None)
            .with_today_traffic(ready.today_bytes(date))
            .text(),
        "今日流量 7 KB"
    );
    assert_eq!(
        settings
            .content(None)
            .with_today_traffic(ready.today_bytes(tomorrow))
            .text(),
        "今日流量 0 KB"
    );
    assert_eq!(
        settings
            .content(None)
            .with_today_traffic(Some(1_048_576))
            .text(),
        "今日流量 1.00 MB"
    );
    let failed = HistorySnapshot {
        error: Some("fixture load denied".into()),
        ..ready
    };
    assert_eq!(failed.today_bytes(date), None);
    assert_eq!(
        settings
            .content(None)
            .with_today_traffic(failed.today_bytes(date))
            .text(),
        "今日流量 不可用"
    );
}

#[test]
fn total_speed_uses_both_directions_of_one_snapshot_and_reopens_without_resetting_choices() {
    let settings = DisplaySettings::new(
        vec![MonitorItem::Cpu, MonitorItem::TotalSpeed],
        NetworkUnit::Kibibytes,
        MemoryUnit::Gibibytes,
        750,
    )
    .unwrap()
    .with_disk_device(Some("fixture-disk".into()));
    let valid = snapshot(Reading::Available(NetworkRate {
        upload_bytes_per_second: 1024.0,
        download_bytes_per_second: 3072.0,
    }));
    assert_eq!(
        settings.content(Some(&valid)).lines(),
        ["CPU 采样中", "总网速 4.0 KiB/s"]
    );
    assert_eq!(
        settings
            .content(Some(&snapshot(Reading::Available(NetworkRate {
                upload_bytes_per_second: 0.0,
                download_bytes_per_second: 0.0
            }))))
            .items()[1]
            .value,
        "0.0 KiB/s"
    );
    assert_eq!(
        settings
            .content(Some(&snapshot(Reading::Unavailable("fixture".into()))))
            .items()[1]
            .value,
        "不可用"
    );
    assert_eq!(
        settings
            .content(Some(&snapshot(Reading::Available(NetworkRate {
                upload_bytes_per_second: f64::NAN,
                download_bytes_per_second: 1024.0
            }))))
            .items()[1]
            .value,
        "不可用"
    );
    let root =
        std::env::temp_dir().join(format!("traffic-monitor-49-display-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    SettingsStore::new(&data).save(&settings).unwrap();
    assert_eq!(
        SettingsStore::new(&UserData::open_at(&root).unwrap())
            .load()
            .unwrap()
            .settings,
        settings
    );
    std::fs::remove_dir_all(root).unwrap();
}
