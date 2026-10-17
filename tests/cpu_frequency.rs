use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit, SettingsStore},
    monitor::{BaseMonitor, NetworkSelection, Reading, SystemCounters},
    user_data::UserData,
};

#[test]
fn cpu_frequency_selection_survives_restart_and_displays_fresh_failure_and_recovery() {
    let root = std::env::temp_dir().join(format!("tm-frequency-{}", std::process::id()));
    let data = UserData::open_at(&root).unwrap();
    let store = SettingsStore::new(&data);
    let settings = DisplaySettings::new(
        vec![MonitorItem::CpuFrequency, MonitorItem::Cpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        750,
    )
    .unwrap();
    store.save(&settings).unwrap();
    let settings = SettingsStore::new(&UserData::open_at(&root).unwrap())
        .load()
        .unwrap()
        .settings;
    assert_eq!(
        settings.items(),
        [MonitorItem::CpuFrequency, MonitorItem::Cpu]
    );
    assert_eq!(settings.content(None).lines()[0], "CPU频率 采样中");
    let mut source = SystemCounters::new();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let mut sample = source.sample();
    sample.cpu_frequency_ghz = Reading::Available(4.125);
    let snapshot = monitor.observe(sample);
    assert_eq!(
        settings.content(Some(&snapshot)).lines()[0],
        "CPU频率 4.12 GHz"
    );
    let mut sample = source.sample();
    sample.cpu_frequency_ghz = Reading::Unavailable("PDH read failed".into());
    let snapshot = monitor.observe(sample);
    assert_eq!(
        settings.content(Some(&snapshot)).lines()[0],
        "CPU频率 不可用"
    );
    let mut sample = source.sample();
    sample.cpu_frequency_ghz = Reading::Available(0.0);
    let snapshot = monitor.observe(sample);
    assert_eq!(
        settings.content(Some(&snapshot)).lines()[0],
        "CPU频率 0.00 GHz"
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn real_windows_cpu_frequency_is_available_without_service() {
    let mut source = SystemCounters::new();
    assert!(matches!(
        source.sample().cpu_frequency_ghz,
        Reading::Sampling
    ));
    std::thread::sleep(std::time::Duration::from_secs(1));
    let sample = source.sample();
    println!(
        "phase=one-second frequency_ghz={:?}",
        sample.cpu_frequency_ghz
    );
    assert!(
        matches!(sample.cpu_frequency_ghz, Reading::Available(value) if value.is_finite() && value >= 0.0),
        "{:?}",
        sample.cpu_frequency_ghz
    );
}

#[test]
#[ignore = "manual bounded CPU-load observation; run alone when recording acceptance evidence"]
fn observe_frequency_before_during_and_after_bounded_cpu_load() {
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };
    let mut source = SystemCounters::new();
    let mut monitor = BaseMonitor::new(NetworkSelection::Automatic);
    let _ = monitor.observe(source.sample());
    let mut observe = |phase: &str| {
        std::thread::sleep(Duration::from_secs(1));
        let snapshot = monitor.observe(source.sample());
        println!(
            "phase={phase} frequency_ghz={:?} cpu_percent={:?}",
            snapshot.cpu_frequency_ghz, snapshot.cpu_percent
        );
    };
    for _ in 0..3 {
        observe("no-added-load");
    }
    let running = Arc::new(AtomicBool::new(true));
    let count = std::thread::available_parallelism().unwrap().get();
    println!("bounded_load_threads={count} duration_seconds=3");
    let workers: Vec<_> = (0..count)
        .map(|_| {
            let running = Arc::clone(&running);
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_secs(3);
                let mut state = 1_u64;
                while running.load(Ordering::Relaxed) && Instant::now() < deadline {
                    for _ in 0..1000 {
                        state = state
                            .wrapping_mul(6_364_136_223_846_793_005)
                            .wrapping_add(1);
                    }
                    std::hint::black_box(state);
                }
            })
        })
        .collect();
    for _ in 0..3 {
        observe("added-load");
    }
    running.store(false, Ordering::Relaxed);
    for worker in workers {
        worker.join().unwrap();
    }
    for _ in 0..3 {
        observe("after-load");
    }
}
