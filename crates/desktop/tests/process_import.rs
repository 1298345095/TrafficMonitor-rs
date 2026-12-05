#[path = "../src/test_support.rs"]
mod test_support;

use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    process_details::{ProcessDetailsSettings, ProcessSort},
    process_history::{HistoryRange, HistoryTime, ProcessHistory},
    process_import::{LegacyClock, ProcessImport, ProcessSettingsImport, SettingsPolicy},
    process_ranking::ProcessRankingSettings,
};

fn root() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    static LANGUAGE: std::sync::Once = std::sync::Once::new();
    LANGUAGE.call_once(|| {
        let root =
            std::env::temp_dir().join(format!("tm-import-tests-language-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let store = traffic_monitor_rs::localization::LanguageStore::new(&root);
        store
            .save(
                &traffic_monitor_rs::localization::LanguageSettings::for_language("en-US").unwrap(),
            )
            .unwrap();
        traffic_monitor_rs::localization::initialize(
            traffic_monitor_rs::localization::LanguageSession::start(&store, "en-US").unwrap(),
        )
        .unwrap();
        fs::remove_dir_all(root).unwrap();
    });
    let p = std::env::temp_dir().join(format!(
        "tm-import20-{}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&p).unwrap();
    p
}

#[test]
fn shared_process_theme_and_data_refresh_imports_keep_their_independent_native_choices() {
    use traffic_monitor_rs::{
        process_ranking::RankingColorMode,
        process_refresh::{ProcessRefreshSettings, RefreshOrigin},
    };
    let root = root();
    let source = root.join("settings.json");
    fs::write(&source, br#"{"color_mode":1,"refresh_ms":750}"#).unwrap();
    let imported = ProcessSettingsImport::read(&source).unwrap();
    let report = imported
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert!(
        report.contains("shared theme for details and ranking"),
        "{report}"
    );
    assert!(
        report.contains("data completion period")
            && report.contains("pending collector-service confirmation"),
        "{report}"
    );
    assert_eq!(
        ProcessRankingSettings::load(&root).unwrap().color_mode,
        RankingColorMode::Dark
    );
    let refresh = ProcessRefreshSettings::load(&root).unwrap();
    assert_eq!(
        (refresh.refresh_ms, refresh.origin),
        (750, RefreshOrigin::Imported)
    );
    assert_eq!(ProcessDetailsSettings::load(&root).unwrap().refresh_ms, 750);
    let mut theme = ProcessRankingSettings::load(&root).unwrap();
    theme.color_mode = RankingColorMode::Light;
    theme.save(&root).unwrap();
    ProcessRefreshSettings::save_native(&root, 500).unwrap();
    fs::write(&source, br#"{"color_mode":0,"refresh_ms":100}"#).unwrap();
    let replacement = ProcessSettingsImport::read(&source).unwrap();
    replacement
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert_eq!(
        ProcessRankingSettings::load(&root).unwrap().color_mode,
        RankingColorMode::Light
    );
    assert_eq!(ProcessRefreshSettings::load(&root).unwrap().refresh_ms, 500);
    assert_eq!(fs::read(&source).unwrap(), replacement.source_bytes());
    fs::remove_dir_all(root).unwrap();
}

fn fixture(version: u32, ticks: &[(u64, u64, u64)]) -> Vec<u8> {
    let mut b = Vec::new();
    for n in [0x504e_4d48, version, 1] {
        b.extend(n.to_le_bytes());
    }
    for s in ["worker.exe", "C:\\fixture\\worker.exe"] {
        let w: Vec<_> = s.encode_utf16().collect();
        b.extend(u32::try_from(w.len()).unwrap().to_le_bytes());
        for c in w {
            b.extend(c.to_le_bytes());
        }
    }
    b.extend(u32::try_from(ticks.len()).unwrap().to_le_bytes());
    for (t, d, u) in ticks {
        for n in [t, d, u] {
            b.extend(n.to_le_bytes());
        }
    }
    if version >= 2 {
        for _ in 0..3 {
            b.extend(0u32.to_le_bytes());
        }
    }
    b
}
#[test]
fn settings_preview_protects_native_choices_and_retains_unimplemented_values() {
    let root = root();
    let source = root.join("selected.json");
    fs::write(&source,br#"{"popup_enabled":false,"transparent_width":80,"refresh_ms":700,"sort_col":[4,6],"sort_asc":[true,false],"win_w":900,"win_h":600,"geo_proxy":"fixture-proxy","unknown":42}"#).unwrap();
    let import = ProcessSettingsImport::read(&source)
        .unwrap()
        .with_window_dpi(96);
    import
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert!(!ProcessRankingSettings::load(&root).unwrap().popup_enabled);
    let mut native = ProcessRankingSettings::load(&root).unwrap();
    native.popup_enabled = true;
    native.save(&root).unwrap();
    let report = import
        .preview(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert!(report.contains("protected"));
    assert!(report.contains("geo_proxy"));
    assert!(report.contains("not applied"));
    import
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert!(ProcessRankingSettings::load(&root).unwrap().popup_enabled);
    import.commit(&root, SettingsPolicy::ReplaceNative).unwrap();
    assert!(!ProcessRankingSettings::load(&root).unwrap().popup_enabled);
    let detail = ProcessDetailsSettings::load(&root).unwrap();
    assert_eq!((detail.width, detail.height), (900, 600));
    assert_eq!(detail.sort, ProcessSort::Upload);
    let retained = fs::read_to_string(root.join("process-import-settings.json")).unwrap();
    assert!(retained.contains("geo_proxy"));
    assert!(retained.contains("unknown"));
    assert_eq!(fs::read(&source).unwrap(), import.source_bytes());
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn a_broken_native_group_does_not_block_other_settings_or_retention() {
    let root = root();
    let source = root.join("selected.json");
    fs::write(
        &source,
        br#"{"popup_enabled":false,"lang":"en-US","geo_proxy":"fixture"}"#,
    )
    .unwrap();
    fs::write(root.join("process-ranking-settings.json"), b"broken native").unwrap();
    let import = ProcessSettingsImport::read(&source).unwrap();
    let report = import
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    assert!(report.contains("not applied"));
    assert_eq!(
        traffic_monitor_rs::localization::LanguageStore::new(&root)
            .load()
            .unwrap()
            .requested(),
        "en-US"
    );
    assert_eq!(
        fs::read(root.join("process-ranking-settings.json")).unwrap(),
        b"broken native"
    );
    assert!(
        fs::read_to_string(root.join("process-import-settings.json"))
            .unwrap()
            .contains("geo_proxy")
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn versions_one_to_four_use_fixed_clock_and_the_reference_counter_reset_rules() {
    for version in 1..=4 {
        let root = root();
        let clock = LegacyClock {
            wall_unix_ms: 1_792_800_000_000,
            uptime_ms: 90_000,
        };
        let tick = if version < 3 {
            80_000
        } else {
            clock.wall_unix_ms - 10_000
        };
        let bytes = fixture(
            version,
            &[
                (tick, 100, 80),
                (tick + 1000, 140, 100),
                (tick + 2000, 10, 7),
            ],
        );
        fs::write(root.join("history.dat"), bytes).unwrap();
        let import = ProcessImport::read(&root, clock);
        let legacy = import.history.as_ref().unwrap();
        assert_eq!(legacy.summary().contains("ESTIMATED"), version < 3);
        let mut history = ProcessHistory::open(&root).unwrap();
        history.import(legacy).unwrap();
        let rows = history.rows(
            HistoryRange::Today,
            HistoryTime::from_unix_ms(clock.wall_unix_ms).unwrap(),
            ProcessSort::Name,
            false,
        );
        assert_eq!(
            (rows[0].download_total, rows[0].upload_total),
            if version < 4 { (150, 107) } else { (250, 187) }
        );
        fs::remove_dir_all(root).unwrap();
    }
}
#[test]
fn malformed_history_has_source_and_reason_while_settings_remains_importable() {
    let root = root();
    let clock = LegacyClock {
        wall_unix_ms: 1_792_800_000_000,
        uptime_ms: 90_000,
    };
    let valid = fixture(4, &[(clock.wall_unix_ms, 1, 2)]);
    fs::write(root.join("settings.json"), b"{\"popup_enabled\":false}").unwrap();
    for (bytes, reason) in [
        (vec![0; 12], "magic"),
        (fixture(5, &[]), "version"),
        (valid[..valid.len() - 1].to_vec(), "short read"),
        (
            {
                let mut b = valid.clone();
                b[12..16].copy_from_slice(&513u32.to_le_bytes());
                b
            },
            "length",
        ),
        (
            {
                let mut b = valid.clone();
                b[16..18].copy_from_slice(&0xd800u16.to_le_bytes());
                b
            },
            "UTF-16",
        ),
        (
            {
                let mut b = valid.clone();
                b.push(0);
                b
            },
            "trailing",
        ),
    ] {
        fs::write(root.join("history.dat"), &bytes).unwrap();
        let import = ProcessImport::read(&root, clock);
        let error = import.history.as_ref().err().unwrap().to_string();
        assert!(error.contains("history.dat"), "{error}");
        assert!(error.contains(reason), "{error}");
        assert!(import.settings.is_ok());
        assert_eq!(fs::read(root.join("history.dat")).unwrap(), bytes);
    }
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn updated_or_moved_snapshot_replaces_only_legacy_and_failed_write_retries_once() {
    use traffic_monitor_rs::process_monitor::{
        CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic,
    };
    let root = root();
    let source = root.join("history.dat");
    let clock = LegacyClock {
        wall_unix_ms: 1_792_800_000_000,
        uptime_ms: 90_000,
    };
    fs::write(&source, fixture(4, &[(clock.wall_unix_ms, 240, 120)])).unwrap();
    let first = ProcessImport::read(&root, clock).history.unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    history.import(&first).unwrap();
    let time = HistoryTime::from_unix_ms(clock.wall_unix_ms).unwrap();
    let snapshot = ProcessSnapshot {
        session_id: 7,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(1),
                name: "worker.exe".into(),
            },
            upload_bytes: 30,
            download_bytes: 60,
        }],
        ..ProcessSnapshot::idle()
    };
    history.observe(&snapshot, time).unwrap();
    fs::write(&source, fixture(4, &[(clock.wall_unix_ms, 300, 150)])).unwrap();
    let second = ProcessImport::read(&root, clock).history.unwrap();
    let blocker = root
        .join("process-traffic.json")
        .with_extension(format!("json.{}.tmp", std::process::id()));
    fs::create_dir(&blocker).unwrap();
    let lock = test_support::block_replace(&root.join("process-traffic.json"));
    assert!(history.import(&second).is_err());
    let persisted = ProcessHistory::open(&root).unwrap();
    let rows = persisted.rows(HistoryRange::Today, time, ProcessSort::Name, false);
    assert_eq!((rows[0].download_total, rows[0].upload_total), (300, 150));
    drop(lock);
    fs::remove_dir(&blocker).unwrap();
    history.save().unwrap();
    drop(history);
    let moved = root.join("moved");
    fs::create_dir(&moved).unwrap();
    fs::copy(&source, moved.join("history.dat")).unwrap();
    let third = ProcessImport::read(&moved, clock).history.unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    history.import(&third).unwrap();
    history.observe(&snapshot, time).unwrap();
    let rows = history.rows(HistoryRange::Today, time, ProcessSort::Name, false);
    assert_eq!((rows[0].download_total, rows[0].upload_total), (360, 180));
    drop(history);
    let restarted = ProcessHistory::open(&root).unwrap();
    assert_eq!(
        restarted.rows(HistoryRange::Today, time, ProcessSort::Name, false)[0].download_total,
        360
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn physical_window_dimensions_use_frozen_destination_dpi_and_missing_dpi_is_retained() {
    let root = root();
    let source = root.join("selected.json");
    fs::write(&source, b"{\"win_w\":1500,\"win_h\":900}").unwrap();
    let import = ProcessSettingsImport::read(&source).unwrap();
    assert!(
        import
            .preview(&root, SettingsPolicy::PreserveNative)
            .unwrap()
            .contains("DPI unavailable")
    );
    import
        .with_window_dpi(144)
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    let detail = ProcessDetailsSettings::load(&root).unwrap();
    assert_eq!((detail.width, detail.height), (1000, 600));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn one_unsupported_sort_column_retains_that_tab_without_losing_the_supported_tab() {
    let root = root();
    let source = root.join("settings.json");
    fs::write(&source, br#"{"sort_col":[3,2]}"#).unwrap();
    ProcessDetailsSettings {
        sort: ProcessSort::Name,
        history_sort: ProcessSort::UploadTotal,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    let import = ProcessSettingsImport::read(&source).unwrap();
    let result = import.commit(&root, SettingsPolicy::ReplaceNative).unwrap();
    let settings = ProcessDetailsSettings::load(&root).unwrap();
    assert_eq!(settings.sort, ProcessSort::Download);
    assert_eq!(settings.history_sort, ProcessSort::UploadTotal);
    assert!(result.contains("not applied"));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn all_legacy_tiers_keep_their_first_counter_and_daily_averages_use_unsampled_seconds() {
    let root = root();
    let clock = LegacyClock {
        wall_unix_ms: 1_792_800_000_000,
        uptime_ms: 90_000,
    };
    let mut bytes = fixture(3, &[(clock.wall_unix_ms - 1000, 100, 50)]);
    bytes.truncate(bytes.len() - 12);
    for (download, upload) in [(200_u64, 100_u64), (300, 150), (400, 200)] {
        bytes.extend(1_u32.to_le_bytes());
        for n in [clock.wall_unix_ms - 1000, download, upload] {
            bytes.extend(n.to_le_bytes());
        }
    }
    fs::write(root.join("history.dat"), bytes).unwrap();
    let import = ProcessImport::read(&root, clock).history.unwrap();
    let mut history = ProcessHistory::open(&root).unwrap();
    history.import(&import).unwrap();
    let mut time = HistoryTime::from_unix_ms(clock.wall_unix_ms).unwrap();
    time.elapsed_seconds = 500;
    let rows = history.rows(HistoryRange::Today, time, ProcessSort::Name, false);
    assert_eq!((rows[0].download_total, rows[0].upload_total), (1000, 500));
    assert_eq!(
        (rows[0].download_rate, rows[0].upload_rate),
        (Some(2.0), Some(1.0))
    );
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn existing_geo_and_language_preferences_map_without_starting_any_network_work() {
    let root = root();
    let source = root.join("settings.json");
    fs::write(&source,br#"{"geo_enabled":false,"geo_proxy":"http://127.0.0.1:9","geo_update_days":23,"lang":"en-US","debug_logs":true}"#).unwrap();
    let import = ProcessSettingsImport::read(&source).unwrap();
    let report = import
        .commit(&root, SettingsPolicy::PreserveNative)
        .unwrap();
    let geo = traffic_monitor_rs::geolocation::update::GeoUpdateSettings::load(&root).unwrap();
    assert!(!geo.enabled);
    assert_eq!(
        (geo.update_days, geo.proxy.as_str()),
        (23, "http://127.0.0.1:9")
    );
    assert_eq!(
        traffic_monitor_rs::localization::LanguageStore::new(&root)
            .load()
            .unwrap()
            .requested(),
        "en-US"
    );
    assert!(report.contains("debug_logs: not applied"));
    fs::remove_dir_all(root).unwrap();
}
#[test]
fn preview_v4_and_confirmed_snapshot_survive_restart_without_double_counting() {
    let root = root();
    let source = root.join("selected");
    let target = root.join("native");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&target).unwrap();
    let clock = LegacyClock {
        wall_unix_ms: 1_792_800_000_000,
        uptime_ms: 90_000,
    };
    let bytes = fixture(4, &[(clock.wall_unix_ms, 240, 120)]);
    fs::write(source.join("history.dat"), &bytes).unwrap();
    fs::write(source.join("settings.json"), b"{\"popup_enabled\":false}").unwrap();
    let preview = ProcessImport::read(&source, clock);
    assert!(preview.history.is_ok());
    assert!(preview.settings.is_ok());
    let mut history = ProcessHistory::open(&target).unwrap();
    history.import(preview.history.as_ref().unwrap()).unwrap();
    history.import(preview.history.as_ref().unwrap()).unwrap();
    drop(history);
    let history = ProcessHistory::open(&target).unwrap();
    let time = HistoryTime::from_unix_ms(clock.wall_unix_ms).unwrap();
    let rows = history.rows(HistoryRange::Today, time, ProcessSort::Name, false);
    assert_eq!((rows[0].download_total, rows[0].upload_total), (240, 120));
    assert_eq!(fs::read(source.join("history.dat")).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}
