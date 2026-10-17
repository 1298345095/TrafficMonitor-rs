use traffic_monitor_rs::monitor::{GpuCounters, GpuDevice, GpuEngineCounter, Reading};

fn counters() -> GpuCounters {
    GpuCounters {
        devices: vec![
            GpuDevice {
                id: "A".into(),
                key: "A".into(),
                name: "Adapter A".into(),
            },
            GpuDevice {
                id: "B".into(),
                key: "B".into(),
                name: "Adapter B".into(),
            },
        ],
        engines: Reading::Available(vec![
            GpuEngineCounter {
                device_id: "A".into(),
                engine_type: "3D".into(),
                percent: Reading::Available(20.0),
            },
            GpuEngineCounter {
                device_id: "A".into(),
                engine_type: "3D".into(),
                percent: Reading::Available(15.0),
            },
            GpuEngineCounter {
                device_id: "A".into(),
                engine_type: "Copy".into(),
                percent: Reading::Available(5.0),
            },
            GpuEngineCounter {
                device_id: "B".into(),
                engine_type: "3D".into(),
                percent: Reading::Available(45.0),
            },
        ]),
    }
}

#[test]
fn gpu_display_uses_lite_engine_type_totals_and_selected_adapter() {
    let counters = counters();
    assert_eq!(counters.snapshot(None).percent, Reading::Available(80.0));
    assert_eq!(
        counters.snapshot(Some("A")).percent,
        Reading::Available(35.0)
    );
    assert_eq!(
        counters.snapshot(Some("B")).percent,
        Reading::Available(45.0)
    );
    assert!(
        counters
            .snapshot(Some("A"))
            .status_text()
            .contains("Adapter A")
    );
}

#[test]
fn saved_gpu_descriptor_rebinds_changed_luid_but_never_guesses_ambiguous_hardware() {
    let mut observation = counters();
    observation.devices[0].id = "new-luid".into();
    if let Reading::Available(engines) = &mut observation.engines {
        for engine in engines.iter_mut().filter(|engine| engine.device_id == "A") {
            engine.device_id = "new-luid".into();
        }
    }
    assert_eq!(
        observation.snapshot(Some("A")).percent,
        Reading::Available(35.0),
        "same saved hardware descriptor must work after Windows assigns a new LUID"
    );
    let mut duplicate = observation.devices[0].clone();
    duplicate.id = "other-luid".into();
    observation.devices.push(duplicate);
    let ambiguous = observation.snapshot(Some("A"));
    assert!(matches!(ambiguous.percent, Reading::Unavailable(_)));
    assert!(ambiguous.status_text().contains("多个"));
    assert_eq!(
        observation
            .snapshot_for_device(Some("A"), Some("new-luid"))
            .percent,
        Reading::Available(35.0)
    );
    assert!(
        matches!(
            observation
                .snapshot_for_device(Some("B"), Some("new-luid"))
                .percent,
            Reading::Unavailable(_)
        ),
        "session LUID cannot substitute a different hardware descriptor"
    );
}

#[test]
fn gpu_choice_and_display_survive_restart_and_missing_device_recovers() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
        user_data::UserData,
    };
    let root = std::env::temp_dir().join(format!("gpu-choice-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let settings = DisplaySettings::new(
        vec![MonitorItem::Gpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        750,
    )
    .unwrap()
    .with_gpu_device(Some("A".into()));
    let store = SettingsStore::new(&data);
    store.save(&settings).unwrap();
    let loaded = store.load().unwrap().settings;
    assert_eq!(loaded.gpu_device(), Some("A"));
    assert_eq!(loaded.items(), [MonitorItem::Gpu]);
    let mut observation = counters();
    observation.devices.retain(|d| d.id != "A");
    assert!(matches!(
        observation.snapshot(loaded.gpu_device()).percent,
        Reading::Unavailable(_)
    ));
    assert_eq!(
        counters().snapshot(loaded.gpu_device()).percent,
        Reading::Available(35.0)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn gpu_failure_missing_counters_and_real_zero_remain_distinct() {
    let mut observation = counters();
    observation.engines = Reading::Unavailable("driver read failed".into());
    let failed = observation.snapshot(Some("A"));
    assert!(matches!(failed.percent, Reading::Unavailable(_)));
    assert!(failed.status_text().contains("driver read failed"));
    observation.engines = Reading::Available(vec![]);
    assert!(matches!(
        observation.snapshot(Some("A")).percent,
        Reading::Unavailable(_)
    ));
    observation.engines = Reading::Sampling;
    assert_eq!(observation.snapshot(Some("A")).percent, Reading::Sampling);
    observation.engines = Reading::Available(vec![GpuEngineCounter {
        device_id: "A".into(),
        engine_type: "3D".into(),
        percent: Reading::Available(0.0),
    }]);
    assert_eq!(
        observation.snapshot(Some("A")).percent,
        Reading::Available(0.0)
    );
    assert_eq!(
        counters().snapshot(Some("A")).percent,
        Reading::Available(35.0)
    );
}

#[test]
fn gpu_display_formats_percentage_and_never_formats_failed_read_as_zero() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
        monitor::{BaseMonitor, NetworkSelection, SystemCounters},
    };
    let settings = DisplaySettings::new(
        vec![MonitorItem::Gpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut snapshot =
        BaseMonitor::new(NetworkSelection::Automatic).observe(SystemCounters::new().sample());
    snapshot.gpu = counters().snapshot(Some("A"));
    assert_eq!(settings.content(Some(&snapshot)).lines(), ["GPU 35.0%"]);
    snapshot.gpu.percent = Reading::Unavailable("counter missing".into());
    assert_eq!(settings.content(Some(&snapshot)).lines(), ["GPU 不可用"]);
    snapshot.gpu.percent = Reading::Sampling;
    assert_eq!(settings.content(Some(&snapshot)).lines(), ["GPU 采样中"]);
}
