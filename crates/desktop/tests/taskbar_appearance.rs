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
    appearance.colors.items[0] = [0x00_00_ff, 0xff_00_00];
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
        [0x00_00_ff, 0xff_00_00]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn transparent_background_can_be_toggled_edited_and_saved_without_changing_foreground_colors() {
    let root = root();
    let store = AppearanceStore::new(&root);
    let mut appearance = store.load().unwrap();
    assert!(appearance.colors.is_background_transparent());
    let foreground = appearance.colors.items;
    appearance.colors.set_background(0x12_34_56);
    assert_eq!(appearance.colors.transparent, 0x12_34_56);
    store.save(&appearance).unwrap();
    assert_eq!(store.load().unwrap(), appearance);

    appearance.colors.set_background_transparent(false);
    assert!(!appearance.colors.is_background_transparent());
    // Selecting the previous key as a background must retain opaque mode.
    appearance
        .colors
        .set_background(appearance.colors.transparent);
    assert!(!appearance.colors.is_background_transparent());
    store.save(&appearance).unwrap();
    assert_eq!(store.load().unwrap(), appearance);
    appearance.colors.set_background_transparent(true);
    assert!(appearance.colors.is_background_transparent());
    assert_eq!(appearance.colors.items, foreground);
    store.save(&appearance).unwrap();
    assert_eq!(store.load().unwrap(), appearance);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn saved_opaque_color_pairs_and_theme_preset_transparency_are_preserved() {
    use traffic_monitor_rs::taskbar_appearance::ThemeState;
    let root = root();
    let store = AppearanceStore::new(&root);
    let mut appearance = Appearance::default();
    // The previously shipped default (or a custom opaque palette) remains opaque on load.
    appearance.colors.transparent = 0xff_00_ff;
    let raw = serde_json::to_vec(&appearance).unwrap();
    fs::write(store.path(), &raw).unwrap();
    assert_eq!(store.load().unwrap(), appearance);
    assert_eq!(fs::read(store.path()).unwrap(), raw);
    appearance.follow_system = true;
    appearance.presets[0].set_background_transparent(false);
    let dark = ThemeState {
        light: false,
        accent: 0,
    };
    let light = ThemeState {
        light: true,
        accent: 0,
    };
    assert!(!appearance.resolved_colors(dark).is_background_transparent());
    assert!(
        appearance
            .resolved_colors(light)
            .is_background_transparent()
    );
    appearance.apply_preset(3).unwrap();
    assert!(appearance.colors.is_background_transparent());
    store.save(&appearance).unwrap();
    assert_eq!(store.load().unwrap(), appearance);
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
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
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
        0xd3_d2_d2
    );
    appearance.graph_follow_system = true;
    assert_eq!(
        appearance
            .resolved_colors(ThemeState {
                light: true,
                accent: 0x00_00_ff
            })
            .graph,
        0x66_66_ff
    );
    appearance.graph_follow_system = false;
    appearance.colors.background = 0x11_22_33;
    appearance.presets[0].background = 0x88_88_88;
    appearance.presets[0].items = [[0x88_88_88; 2]; MonitorItem::ALL.len()];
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
        english.lookup("ui.taskbar_appearance_and_graphs").text,
        "Taskbar appearance and graphs"
    );
    assert_eq!(english.lookup("ui.automatic_bits_1024").fallback, None);
    assert_eq!(
        english
            .lookup("ui.check_the_font_size_colors_spacing_and_graph_range")
            .fallback,
        None
    );
    let mut appearance = Appearance::default();
    appearance.item_mut(MonitorItem::Cpu).label = Some("my 原始 label ".into());
    assert_eq!(appearance.label(MonitorItem::Cpu), "my 原始 label ");
}

#[test]
fn inherited_native_units_keep_their_basis_when_taskbar_layout_flags_change() {
    use traffic_monitor_rs::{
        display_settings::{DisplaySettings, MemoryUnit, NetworkUnit},
        monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
        taskbar_appearance::{MemoryFormat, ThemeState},
    };
    let snapshot = BaseSnapshot {
        interface_session_traffic: vec![],
        measured_traffic: None,
        network: Reading::Available(NetworkRate {
            upload_bytes_per_second: 2048.0,
            download_bytes_per_second: 0.0,
        }),
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Available {
            used_bytes: 8 * 1_073_741_824,
            total_bytes: 32 * 1_073_741_824,
        },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    };
    let settings = DisplaySettings::new(
        vec![MonitorItem::Upload, MonitorItem::Memory],
        NetworkUnit::AutomaticBits,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.format.short = true;
    appearance.format.space = false;
    appearance.format.memory = MemoryFormat::Available;
    appearance.graph.utilization = true;
    let content = appearance.content(
        settings.content(Some(&snapshot)),
        Some(&snapshot),
        1,
        ThemeState::default(),
    );
    assert_eq!(content.items()[0].value, "16kbit/s");
    assert_eq!(
        settings.content(Some(&snapshot)).items()[0].value,
        "16.4 kbit/s"
    );
    assert_eq!(content.items()[1].value, "24.00GB");
    assert_eq!(
        content.taskbar_frame().unwrap().value(MonitorItem::Memory),
        Some(2500)
    );
}

#[test]
fn malformed_native_appearance_is_reported_and_never_silently_replaced() {
    let root = root();
    let store = AppearanceStore::new(&root);
    let mut document = serde_json::to_value(Appearance::default()).unwrap();
    document["layout"]["offset_left"] = serde_json::json!(-128);
    let bytes = serde_json::to_vec(&document).unwrap();
    fs::write(store.path(), &bytes).unwrap();
    assert!(
        store
            .load()
            .unwrap_err()
            .to_string()
            .contains("taskbar-appearance.json")
    );
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    let mut invalid = Appearance::default();
    invalid.font.points = 4;
    assert!(store.save(&invalid).is_err());
    assert_eq!(fs::read(store.path()).unwrap(), bytes);
    fs::remove_dir_all(root).unwrap();
}
