#![allow(
    unsafe_code,
    reason = "native preview fixture copies Direct2D output into its own memory bitmap"
)]
use traffic_monitor_rs::{
    display_settings::{DisplayContent, DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
    process_ranking::ProcessRanking,
    taskbar::draw_preview,
    taskbar_appearance::{Appearance, GraphHistory, ThemeState},
};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*};

fn process_content(items: Vec<MonitorItem>, name: &str, appearance: &Appearance) -> DisplayContent {
    let display =
        DisplaySettings::new(items, NetworkUnit::Kibibytes, MemoryUnit::Percent, 1000).unwrap();
    let snapshot = ProcessSnapshot {
        session_id: 32,
        sequence: 1,
        interval_ns: 1_000_000_000,
        state: CaptureState::Available,
        processes: vec![ProcessTraffic {
            identity: ProcessIdentity {
                pid: 42,
                started_at_100ns: Some(100),
                name: name.into(),
            },
            upload_bytes: 1024,
            download_bytes: 0,
        }],
        ..ProcessSnapshot::idle()
    };
    let mut ranking = ProcessRanking::default();
    ranking.observe(Some(&snapshot));
    appearance.content(
        display.content_with_processes(None, &ranking, true),
        None,
        1,
        ThemeState::default(),
    )
}

fn colored_pixels(
    content: &DisplayContent,
    color: u32,
    rows: std::ops::Range<i32>,
) -> Vec<(i32, i32)> {
    colored_pixels_at_dpi(content, color, rows, 96)
}

fn colored_pixels_at_dpi(
    content: &DisplayContent,
    color: u32,
    rows: std::ops::Range<i32>,
    dpi: u32,
) -> Vec<(i32, i32)> {
    let height = 80 * i32::try_from(dpi).unwrap() / 96;
    // SAFETY: this fixture owns its memory DC/bitmap and restores the selection before deletion.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateBitmap(1200, height, 1, 32, None);
        assert!(!dc.is_invalid() && !bitmap.is_invalid());
        let old = SelectObject(dc, bitmap.into());
        draw_preview(
            dc,
            RECT {
                left: 0,
                top: 0,
                right: 1200,
                bottom: height,
            },
            dpi,
            content,
            &GraphHistory::default(),
        )
        .unwrap();
        let mut pixels = Vec::new();
        for y in rows {
            for x in 0..1200 {
                if GetPixel(dc, x, y).0 == color {
                    pixels.push((x, y));
                }
            }
        }
        SelectObject(dc, old);
        assert!(DeleteObject(bitmap.into()).as_bool());
        assert!(DeleteDC(dc).as_bool());
        pixels
    }
}

#[test]
fn monochrome_text_retains_grayscale_antialiasing_without_colored_edges() {
    // SAFETY: all drawing stays in the fixture's owned memory bitmap and DC.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateBitmap(320, 64, 1, 32, None);
        assert!(!dc.is_invalid() && !bitmap.is_invalid());
        let old = SelectObject(dc, bitmap.into());
        let mut colored_edges = 0;
        let mut smoothed_edges = 0;
        for (background, foreground) in [(0, 0xff_ff_ff), (0xff_ff_ff, 0)] {
            let mut appearance = Appearance::default();
            appearance.colors.background = background;
            appearance.colors.transparent = background;
            appearance.colors.items = [[foreground; 2]; MonitorItem::ALL.len()];
            let content = appearance.content(
                DisplaySettings::default().content(None),
                None,
                1,
                ThemeState::default(),
            );
            draw_preview(
                dc,
                RECT {
                    left: 0,
                    top: 0,
                    right: 320,
                    bottom: 64,
                },
                96,
                &content,
                &GraphHistory::default(),
            )
            .unwrap();
            for y in 0..64 {
                for x in 0..320 {
                    let pixel = GetPixel(dc, x, y).0;
                    let red = pixel & 255;
                    let green = (pixel >> 8) & 255;
                    let blue = (pixel >> 16) & 255;
                    colored_edges += usize::from(red != green || green != blue);
                    smoothed_edges +=
                        usize::from(red == green && green == blue && red > 0 && red < 255);
                }
            }
        }
        SelectObject(dc, old);
        assert!(DeleteObject(bitmap.into()).as_bool());
        assert!(DeleteDC(dc).as_bool());
        assert_eq!(
            colored_edges, 0,
            "monochrome DirectWrite taskbar glyphs acquired colored fringes"
        );
        assert!(
            smoothed_edges > 0,
            "glyphs must retain grayscale antialiasing"
        );
    }
}

#[test]
fn transparent_palette_previews_show_the_background_swatch_and_foreground_text() {
    let mut appearance = Appearance::default();
    for preset in [None, Some(0), Some(3)] {
        if let Some(preset) = preset {
            appearance.apply_preset(preset).unwrap();
        }
        let colors = appearance.resolved_colors(ThemeState::default());
        assert!(colors.is_background_transparent());
        let content = appearance.content(
            DisplaySettings::default().content(None),
            None,
            1,
            ThemeState::default(),
        );
        assert!(colored_pixels(&content, colors.transparent, 0..80).len() > 1000);
        let foreground = colors.for_item(MonitorItem::Upload)[0];
        assert_ne!(foreground, colors.transparent);
        assert!(!colored_pixels(&content, foreground, 0..80).is_empty());
    }
}

#[test]
fn simulated_target_dpis_scale_text_and_keep_paired_process_rows_in_their_hit_halves() {
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.per_item = true;
    appearance.colors.items[MonitorItem::ProcessUpload as usize] = [0, 0x00_00_ff];
    appearance.colors.items[MonitorItem::ProcessDownload as usize] = [0, 0xff_00_00];
    let content = process_content(
        vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
        "fixture.exe",
        &appearance,
    );
    let mut heights = Vec::new();
    for dpi in [96, 144, 192] {
        let height = 80 * i32::try_from(dpi).unwrap() / 96;
        let upper = colored_pixels_at_dpi(&content, 0x00_00_ff, 0..height, dpi);
        let lower = colored_pixels_at_dpi(&content, 0xff_00_00, 0..height, dpi);
        assert!(!upper.is_empty() && !lower.is_empty());
        assert!(upper.iter().all(|(_, y)| *y < height / 2));
        assert!(lower.iter().all(|(_, y)| *y >= height / 2 && *y < height));
        heights.push(
            upper.iter().map(|(_, y)| *y).max().unwrap()
                - upper.iter().map(|(_, y)| *y).min().unwrap(),
        );
    }
    assert!(
        heights[1] > heights[0] && heights[2] > heights[1],
        "target DPI must recreate larger text: {heights:?}"
    );
}

#[test]
fn left_aligned_process_rate_has_a_separate_nonoverlapping_native_rectangle() {
    let mut appearance = Appearance::default();
    appearance.layout.horizontal = true;
    appearance.layout.right_align = false;
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.per_item = true;
    appearance.colors.items[MonitorItem::ProcessUpload as usize] = [0x00_00_ff, 0xff_00_00];
    let content = process_content(
        vec![MonitorItem::ProcessUpload],
        "a-long-process-name.exe",
        &appearance,
    );
    let labels = colored_pixels(&content, 0x00_00_ff, 0..80);
    let values = colored_pixels(&content, 0xff_00_00, 0..80);
    assert!(!labels.is_empty() && !values.is_empty());
    assert!(
        labels.iter().map(|p| p.0).max().unwrap() < values.iter().map(|p| p.0).min().unwrap(),
        "process name and left-aligned rate overlap"
    );
}

#[test]
fn mixed_column_keeps_cpu_value_pixels_when_process_name_exceeds_reserved_width() {
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.per_item = true;
    appearance.colors.items[MonitorItem::Cpu as usize] = [0x00_00_ff, 0xff_00_00];
    let short = process_content(
        vec![MonitorItem::Cpu, MonitorItem::ProcessUpload],
        "short.exe",
        &appearance,
    );
    let long = process_content(
        vec![MonitorItem::Cpu, MonitorItem::ProcessUpload],
        &"very-long-runtime-process-name-".repeat(20),
        &appearance,
    );
    let before = colored_pixels(&short, 0xff_00_00, 0..40);
    let after = colored_pixels(&long, 0xff_00_00, 0..40);
    assert!(!before.is_empty(), "fixture CPU value must be visible");
    assert_eq!(
        after, before,
        "process label displaced the independently measured CPU value"
    );
}
#[test]
fn native_frame_paints_graph_before_text_and_does_not_turn_missing_metrics_into_zero() {
    let display = DisplaySettings::new(
        vec![MonitorItem::Cpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.graph = 0x00_00_ff;
    appearance.graph.utilization = true;
    let mut snapshot = BaseSnapshot {
        interface_session_traffic: vec![],
        measured_traffic: None,
        network: Reading::Sampling,
        cpu_percent: Reading::Available(50.0),
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Unavailable { error_code: 0 },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    };
    // SAFETY: all objects are owned by this fixture; the selected bitmap is restored before delete.
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bitmap = CreateBitmap(600, 80, 1, 32, None);
        assert!(!dc.is_invalid() && !bitmap.is_invalid());
        let previous = SelectObject(dc, bitmap.into());
        let bounds = RECT {
            left: 0,
            top: 0,
            right: 600,
            bottom: 80,
        };
        let first = appearance.content(
            display.content(Some(&snapshot)),
            Some(&snapshot),
            1,
            ThemeState::default(),
        );
        draw_preview(dc, bounds, 96, &first, &GraphHistory::default()).unwrap();
        assert_eq!(GetPixel(dc, 4, 4).0, 0x00_00_ff);
        snapshot.cpu_percent = Reading::Unavailable("fixture gap".into());
        let gap = appearance.content(
            display.content(Some(&snapshot)),
            Some(&snapshot),
            2,
            ThemeState::default(),
        );
        draw_preview(dc, bounds, 96, &gap, &GraphHistory::default()).unwrap();
        assert_eq!(GetPixel(dc, 4, 4).0, 0xff_ff_ff);
        assert_eq!(gap.taskbar_frame().unwrap().value(MonitorItem::Cpu), None);
        SelectObject(dc, previous);
        assert!(DeleteObject(bitmap.into()).as_bool());
        assert!(DeleteDC(dc).as_bool());
    }
}

#[test]
fn total_rate_gets_a_native_speed_graph_but_daily_traffic_never_does() {
    use traffic_monitor_rs::monitor::NetworkRate;
    let settings = DisplaySettings::new(
        vec![MonitorItem::TotalSpeed, MonitorItem::TodayTraffic],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.graph = 0x00_00_ff;
    appearance.graph.network = true;
    appearance.graph.utilization = true;
    appearance.graph.network_max = 4;
    let snapshot = BaseSnapshot {
        network: Reading::Available(NetworkRate {
            upload_bytes_per_second: 1024.0,
            download_bytes_per_second: 1024.0,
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
    let content = appearance.content(
        settings
            .content(Some(&snapshot))
            .with_today_traffic(Some(1_048_576)),
        Some(&snapshot),
        1,
        ThemeState::default(),
    );
    let graph = colored_pixels(&content, 0x00_00_ff, 0..40);
    assert!(!graph.is_empty());
    assert!(colored_pixels(&content, 0x00_00_ff, 40..80).is_empty());
}
