use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MonitorItem},
    monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
    skins::{LegacySkin, SkinSettings},
};

#[test]
fn xml_total_and_today_keep_layout_user_text_and_render_the_real_metrics() {
    let root = std::env::temp_dir().join(format!("traffic-monitor-49-skin-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for file in ["background.png", "background_l.png"] {
        std::fs::copy(
            std::path::Path::new("tests/fixtures/skins/xml_test").join(file),
            root.join(file),
        )
        .unwrap();
    }
    let xml = r#"<root><skin><display_text><total_speed>SUM raw: </total_speed><today_traffic>DAY raw: </today_traffic></display_text><text_color>0</text_color></skin><layout text_height="20"><layout_l width="240" height="80"><total_speed x="5" y="2" width="230" show="1"/><today_traffic x="5" y="42" width="230" show="1"/></layout_l><layout_s width="240" height="80"><today_traffic x="5" y="42" width="230" show="1"/></layout_s></layout></root>"#;
    std::fs::write(root.join("skin.xml"), xml).unwrap();
    let skin = LegacySkin::read(&root).unwrap();
    assert_eq!(
        skin.monitor_items(),
        [MonitorItem::TotalSpeed, MonitorItem::TodayTraffic]
    );
    assert_eq!(skin.warnings, [] as [std::string::String; 0]);
    let snapshot = BaseSnapshot {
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
    let display = DisplaySettings::default();
    let content = display
        .content_for_items(Some(&snapshot), &skin.monitor_items())
        .with_today_traffic(Some(1_048_576));
    let settings = SkinSettings {
        large: true,
        ..Default::default()
    };
    let text = skin.text(&content, &settings);
    assert_eq!(
        (&*text[0].label, &*text[0].value, text[0].placement.x),
        ("SUM raw: ", "4.0 KiB/s", 5)
    );
    assert_eq!(
        (&*text[1].label, &*text[1].value, text[1].placement.y),
        ("DAY raw: ", "1.00 MB", 42)
    );
    let valid = skin.render_png(&content, &settings, 144).unwrap();
    let zero = skin
        .render_png(
            &display
                .content_for_items(Some(&snapshot), &skin.monitor_items())
                .with_today_traffic(Some(0)),
            &settings,
            144,
        )
        .unwrap();
    assert_eq!((valid.width, valid.height), (360, 120));
    assert_ne!(valid.pixels, zero.pixels);
    assert_eq!(std::fs::read_to_string(root.join("skin.xml")).unwrap(), xml);
    std::fs::remove_dir_all(root).unwrap();
}
