use traffic_monitor_rs::{
    display_settings::MonitorItem,
    taskbar_appearance::{Appearance, AppearanceStore},
};

#[test]
fn old_nine_item_appearance_keeps_native_choices_and_appends_only_new_metric_defaults() {
    let root = std::env::temp_dir().join(format!(
        "traffic-monitor-49-appearance-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let mut saved = Appearance::default();
    saved.font.face = "Consolas".into();
    saved.colors.items[2] = [123, 456];
    saved.item_mut(MonitorItem::Cpu).label = Some("user CPU".into());
    let mut old = serde_json::to_value(&saved).unwrap();
    old["items"].as_array_mut().unwrap().truncate(9);
    old["colors"]["items"].as_array_mut().unwrap().truncate(9);
    for palette in old["presets"].as_array_mut().unwrap() {
        palette["items"].as_array_mut().unwrap().truncate(9);
    }
    let store = AppearanceStore::new(&root);
    let bytes = serde_json::to_vec(&old).unwrap();
    std::fs::write(store.path(), &bytes).unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.font, saved.font);
    assert_eq!(loaded.colors.items[2], [123, 456]);
    assert_eq!(loaded.label(MonitorItem::Cpu), "user CPU");
    assert_eq!(
        loaded.presets[1].for_item(MonitorItem::TotalSpeed),
        [13_425_662, 16_777_215]
    );
    assert_eq!(
        loaded.presets[1].for_item(MonitorItem::TodayTraffic),
        [4_574_711, 4_574_711]
    );
    assert_eq!(
        loaded.presets[2].for_item(MonitorItem::TotalSpeed),
        [167_504, 0]
    );
    assert_eq!(
        loaded.presets[2].for_item(MonitorItem::TodayTraffic),
        [31_957, 31_957]
    );
    assert_eq!(std::fs::read(store.path()).unwrap(), bytes);
    store.save(&loaded).unwrap();
    assert_eq!(store.load().unwrap(), loaded);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn total_speed_text_and_graph_share_rates_while_today_stays_a_daily_byte_total() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, NetworkUnit},
        monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
        taskbar_appearance::{GraphHistory, SpeedUnit, ThemeState},
    };
    let mut snapshot = BaseSnapshot {
        network: Reading::Available(NetworkRate {
            upload_bytes_per_second: 1024.0,
            download_bytes_per_second: 3072.0,
        }),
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
    };
    let settings = DisplaySettings::new(
        vec![MonitorItem::TotalSpeed, MonitorItem::TodayTraffic],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.format.speed = Some(SpeedUnit::AutoBits1024);
    appearance.format.space = false;
    appearance.graph.network = true;
    appearance.graph.network_max = 8;
    appearance.item_mut(MonitorItem::TotalSpeed).label = Some("user sum: ".into());
    let content = appearance.content(
        settings
            .content(Some(&snapshot))
            .with_today_traffic(Some(1_048_576)),
        Some(&snapshot),
        1,
        ThemeState::default(),
    );
    assert_eq!(content.lines(), ["user sum: 32.0Kb/s", "今日流量 1.00 MB"]);
    let frame = content.taskbar_frame().unwrap();
    assert_eq!(frame.value(MonitorItem::TotalSpeed), Some(5000));
    assert_eq!(frame.value(MonitorItem::TodayTraffic), None);
    let mut history = GraphHistory::default();
    history.observe(frame);
    history.observe(frame);
    assert_eq!(history.series(MonitorItem::TotalSpeed), [Some(5000)]);
    snapshot.network = Reading::Unavailable("fixture".into());
    let gap = appearance.content(
        settings.content(Some(&snapshot)).with_today_traffic(None),
        Some(&snapshot),
        2,
        ThemeState::default(),
    );
    history.observe(gap.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::TotalSpeed), [Some(5000), None]);
    assert_eq!(gap.items()[0].value, "不可用");
    assert_eq!(gap.items()[1].value, "不可用");
}
