use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::{
    display_settings::MonitorItem,
    taskbar_appearance::{Appearance, AppearanceStore},
};
fn root() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "tm-appearance-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}
#[test]
fn appearance_round_trip_keeps_font_labels_and_individual_color_pairs() {
    let root = root();
    let store = AppearanceStore::new(&root);
    let mut appearance = Appearance::default();
    appearance.font.face = "Consolas".into();
    appearance.font.points = 12;
    appearance.font.style = 3;
    appearance.item_mut(MonitorItem::Upload).label = Some("a long custom upload: ".into());
    appearance.colors.per_item = true;
    appearance.colors.items[0] = [0x0000ff, 0xff0000];
    store.save(&appearance).unwrap();
    let restored = store.load().unwrap();
    assert_eq!(restored, appearance);
    assert_eq!(restored.font.height(144), -24);
    assert_eq!(
        restored.label(MonitorItem::Upload),
        "a long custom upload: "
    );
    assert_eq!(
        restored.colors.for_item(MonitorItem::Upload),
        [0x0000ff, 0xff0000]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn graph_and_text_share_raw_snapshot_and_bit_layout_does_not_change_graph_scale() {
    use traffic_monitor_rs::{
        display_settings::DisplaySettings,
        monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
        taskbar_appearance::{SpeedUnit, ThemeState},
    };
    let snapshot = BaseSnapshot {
        measured_traffic: None,
        interface_session_traffic: vec![],
        network: Reading::Available(NetworkRate {
            upload_bytes_per_second: 1024.0,
            download_bytes_per_second: 4096.0,
        }),
        cpu_percent: Reading::Available(25.0),
        gpu: Default::default(),
        disk: Default::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: Some(std::time::Duration::from_secs(1)),
    };
    let display = DisplaySettings::default();
    let mut appearance = Appearance::default();
    appearance.format.speed = Some(SpeedUnit::AutoBits1024);
    appearance.format.space = false;
    appearance.graph.network = true;
    appearance.graph.utilization = true;
    appearance.graph.network_max = 2;
    let content = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        7,
        ThemeState::default(),
    );
    assert_eq!(content.items()[0].value, "8.00Kb/s");
    let frame = content.taskbar_frame().unwrap();
    assert_eq!(frame.value(MonitorItem::Upload), Some(5000));
    assert_eq!(frame.value(MonitorItem::Download), Some(10000));
    assert_eq!(frame.value(MonitorItem::Cpu), Some(2500));
    assert_eq!(frame.value(MonitorItem::Memory), None);
    assert_eq!(
        display.content(Some(&snapshot)).items()[0].value,
        "1.0 KiB/s"
    );
}

#[test]
fn changing_theme_preset_only_changes_colors_and_keeps_native_choices() {
    use traffic_monitor_rs::taskbar_appearance::{SpeedUnit, ThemeState};
    let mut appearance = Appearance::default();
    appearance.font.points = 14;
    appearance.item_mut(MonitorItem::Cpu).label = Some("custom cpu ".into());
    appearance.format.speed = Some(SpeedUnit::AutoBits1000);
    appearance.apply_preset(1).unwrap();
    assert_eq!(appearance.font.points, 14);
    assert_eq!(appearance.label(MonitorItem::Cpu), "custom cpu ");
    assert_eq!(appearance.format.speed, Some(SpeedUnit::AutoBits1000));
    appearance.follow_system = true;
    appearance.dark_preset = 0;
    appearance.light_preset = 3;
    assert_eq!(
        appearance
            .resolved_colors(ThemeState {
                light: false,
                accent: 0
            })
            .background,
        0
    );
    assert_eq!(
        appearance
            .resolved_colors(ThemeState {
                light: true,
                accent: 0
            })
            .background,
        0xd3d2d2
    );
    appearance.graph_follow_system = true;
    assert_eq!(
        appearance
            .resolved_colors(ThemeState {
                light: true,
                accent: 0x0000ff
            })
            .graph,
        0x6666ff
    );
    appearance.graph_follow_system = false;
    appearance.colors.background = 0x112233;
    appearance.presets[0].background = 0x888888;
    appearance.presets[0].items = [[0x888888; 2]; 9];
    assert_eq!(
        appearance.resolved_colors(ThemeState {
            light: false,
            accent: 0
        }),
        appearance.colors,
        "an unreadable automatic preset must keep the current colors just like manual Apply"
    );
}

#[test]
fn scrolling_graph_advances_on_observations_only_and_preserves_missing_sample_gaps() {
    use traffic_monitor_rs::{
        display_settings::DisplaySettings,
        taskbar_appearance::{GraphHistory, ThemeState},
    };
    let display = DisplaySettings::default();
    let mut appearance = Appearance::default();
    appearance.graph.utilization = true;
    let first = appearance.content(display.content(None), None, 1, ThemeState::default());
    let mut history = GraphHistory::default();
    for _ in 0..20 {
        history.observe(first.taskbar_frame().unwrap());
    }
    assert_eq!(history.series(MonitorItem::Cpu), [None]);
    let next = appearance.content(display.content(None), None, 2, ThemeState::default());
    history.observe(next.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::Cpu), [None, None]);
}

#[test]
fn english_appearance_text_uses_the_shared_catalog_and_keeps_user_labels_raw() {
    use traffic_monitor_rs::localization::Catalog;
    let english = Catalog::new("en-US");
    assert_eq!(
        english.lookup("任务栏外观与图形").text,
        "Taskbar appearance and graphs"
    );
    assert_eq!(english.lookup("自动比特（1024）").fallback, None);
    assert_eq!(
        english
            .lookup("请检查字号、颜色、间距和量程范围。")
            .fallback,
        None
    );
    let mut appearance = Appearance::default();
    appearance.item_mut(MonitorItem::Cpu).label = Some("my 原始 label ".into());
    assert_eq!(appearance.label(MonitorItem::Cpu), "my 原始 label ");
}
