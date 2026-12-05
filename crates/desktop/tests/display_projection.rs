use traffic_monitor_rs::{
    display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkRate, NetworkSelection, Reading},
    process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
    process_ranking::ProcessRanking,
    taskbar_appearance::{Appearance, GraphHistory, MemoryFormat, SpeedUnit, ThemeState},
};

fn snapshot() -> BaseSnapshot {
    BaseSnapshot {
        network: Reading::Available(NetworkRate {
            upload_bytes_per_second: 2048.0,
            download_bytes_per_second: 4096.0,
        }),
        measured_traffic: None,
        interface_session_traffic: vec![],
        cpu_percent: Reading::Available(25.0),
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
    }
}

#[test]
fn edited_lines_preserve_exact_text_after_growth_shrinkage_and_unicode_labels() {
    let settings = DisplaySettings::new(
        vec![MonitorItem::TodayTraffic, MonitorItem::Upload],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let snapshot = snapshot();
    let original = settings.content(Some(&snapshot));
    let mut content = original.clone();
    let mut appearance = Appearance::default();
    for (label, bytes) in [
        ("很长的今日流量标签".repeat(3), u64::MAX),
        ("短".into(), 0),
        ("流量🙂".into(), 1024),
        ("短".into(), 0),
    ] {
        appearance.item_mut(MonitorItem::TodayTraffic).label = Some(label);
        content = appearance
            .content(content, Some(&snapshot), 1, ThemeState::default())
            .with_today_traffic(Some(bytes));
        for (line, row) in content.lines().iter().zip(content.items()) {
            assert_eq!(line, &format!("{}{}", row.label, row.value));
        }
    }
    assert_eq!(content.items()[0].value, "0 KB");
    assert!(content.lines()[0].ends_with("0 KB"));
    assert_eq!(original, settings.content(Some(&snapshot)));

    let without_today = DisplaySettings::default().content(Some(&snapshot));
    assert_eq!(
        without_today.clone().with_today_traffic(Some(u64::MAX)),
        without_today
    );
}

#[test]
fn mixed_rows_keep_their_identity_and_measurement_after_all_presentation_layers() {
    let items = vec![
        MonitorItem::Cpu,
        MonitorItem::ProcessDownload,
        MonitorItem::TotalSpeed,
        MonitorItem::TodayTraffic,
        MonitorItem::ProcessUpload,
        MonitorItem::Memory,
    ];
    let settings = DisplaySettings::new(
        items.clone(),
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&ProcessSnapshot {
        session_id: 1,
        sequence: 1,
        sampled_at_unix_ms: 1000,
        interval_ns: 1_000_000_000,
        state: CaptureState::Partial,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(123),
                name: "下载 app.exe".into(),
            },
            upload_bytes: 1024,
            download_bytes: 4096,
        }],
        ..ProcessSnapshot::idle()
    }));
    let snapshot = snapshot();
    let original = settings
        .content_with_processes(Some(&snapshot), &ranking, true)
        .with_today_traffic(Some(3 * 1024))
        .with_ranking_area(155);
    assert!(original.items()[1].label.contains("下载 app.exe"));
    assert_eq!(original.items()[1].value, "≥ 4.0 KiB/s");
    let mut appearance = Appearance::default();
    appearance.item_mut(MonitorItem::ProcessDownload).label = Some("程序: ".into());
    appearance.item_mut(MonitorItem::TodayTraffic).label = Some("累计: ".into());
    appearance.format.speed = Some(SpeedUnit::AutoBits1000);
    appearance.format.memory = MemoryFormat::Available;
    appearance.format.space = false;
    appearance.format.hide_percent = true;
    appearance.graph.network = true;
    appearance.graph.utilization = true;
    let content = appearance
        .content(original.clone(), Some(&snapshot), 7, ThemeState::default())
        .with_today_traffic(Some(7 * 1024));

    assert_eq!(content.ranking_area_width(), 155);
    assert_eq!(content.items().len(), items.len());
    assert_eq!(content.lines().len(), items.len());
    assert_eq!(content.width_hints().len(), items.len());
    for (index, expected_item) in items.iter().enumerate() {
        let row = &content.items()[index];
        assert_eq!(row.item, *expected_item);
        assert_eq!(
            content.lines()[index],
            format!("{}{}", row.label, row.value)
        );
        if matches!(
            row.item,
            MonitorItem::ProcessUpload | MonitorItem::ProcessDownload
        ) {
            assert_eq!(
                content.process_parts(index),
                Some((row.label.as_str(), row.value.as_str()))
            );
            assert!(content.width_hints()[index].contains("88888 Gbit/s"));
        } else {
            assert_eq!(content.process_parts(index), None);
        }
    }
    assert_eq!(content.items()[0].value, "25.0");
    assert_eq!(content.items()[1].label, "程序: ");
    assert_eq!(content.items()[2].value, "49.2kbit/s");
    assert_eq!(content.lines()[3], "累计: 7 KB");
    assert_eq!(content.items()[5].value, "24.00GB");
    assert_eq!(content.taskbar_frame().unwrap().observation, 7);
    assert_eq!(
        content.taskbar_frame().unwrap().value(MonitorItem::Memory),
        Some(2500)
    );

    // Decorating one view preserves the base content used by another view.
    assert_eq!(original.items()[0].value, "25.0%");
    assert!(original.taskbar_frame().is_none());
    assert_eq!(original.items()[3].value, "3 KB");
}

#[test]
fn stale_repaint_replaces_the_current_graph_bucket_and_scale_change_resets_history() {
    let display = DisplaySettings::default();
    let snapshot = snapshot();
    let mut appearance = Appearance::default();
    appearance.graph.network = true;
    appearance.graph.network_max = 4;
    let mut history = GraphHistory::default();
    let initial = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        12,
        ThemeState::default(),
    );
    history.observe(initial.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::Upload), [Some(5000)]);

    // A redraw of the same observation cannot manufacture a fresh measurement.
    let stale = appearance.content(display.content(None), None, 12, ThemeState::default());
    history.observe(stale.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::Upload), [None]);
    let next = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        13,
        ThemeState::default(),
    );
    history.observe(next.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::Upload), [None, Some(5000)]);

    appearance.graph.network_max = 8;
    let rescaled = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        13,
        ThemeState::default(),
    );
    history.observe(rescaled.taskbar_frame().unwrap());
    assert_eq!(history.series(MonitorItem::Upload), [Some(2500)]);
}
