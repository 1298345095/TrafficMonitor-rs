use super::*;
use crate::rendering::composition::test_window::Window;
use crate::{
    display_settings::{DisplayContent, DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
    process_ranking::ProcessRanking,
    taskbar_appearance::{Appearance, GraphHistory, ThemeState},
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};

struct Gpu {
    renderer: Renderer,
    window: Window,
}
impl Gpu {
    fn new(warp: bool) -> Self {
        let window = Window::new();
        let mut renderer = Renderer::new();
        // SAFETY: the hidden HWND remains on this thread and is dropped after the renderer.
        renderer.surface = unsafe {
            Surface::with_driver(
                window.0,
                if warp {
                    D3D_DRIVER_TYPE_WARP
                } else {
                    D3D_DRIVER_TYPE_HARDWARE
                },
            )
            .unwrap()
        };
        renderer.surface.capture_frames();
        Self { renderer, window }
    }
    fn pixels(
        &mut self,
        width: u32,
        height: u32,
        dpi: u32,
        content: &DisplayContent,
        history: &GraphHistory,
    ) -> Vec<u8> {
        // SAFETY: the fixture owns the hidden composition HWND and immutable scene inputs.
        unsafe {
            self.renderer
                .render(self.window.0, (width, height), dpi, content, history)
                .unwrap();
        }
        self.renderer.surface.pixels().to_vec()
    }
}
fn color(pixel: &[u8]) -> u32 {
    u32::from(pixel[2]) | (u32::from(pixel[1]) << 8) | (u32::from(pixel[0]) << 16)
}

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
    color_value: u32,
    rows: std::ops::Range<i32>,
    dpi: u32,
) -> Vec<(i32, i32)> {
    let height = 80 * dpi / 96;
    let pixels = Gpu::new(false).pixels(1200, height, dpi, content, &GraphHistory::default());
    let mut found = Vec::new();
    for y in rows {
        for x in 0..1200 {
            let index = usize::try_from((y * 1200 + x) * 4).unwrap();
            if color(&pixels[index..index + 4]) == color_value {
                found.push((x, y));
            }
        }
    }
    found
}

#[test]
fn transparent_monochrome_text_does_not_produce_colored_subpixel_edges() {
    let mut colored_edges = 0;
    let mut smoothed_edges = 0;
    for warp in [false, true] {
        let mut gpu = Gpu::new(warp);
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
            let pixels = gpu.pixels(320, 64, 96, &content, &GraphHistory::default());
            for pixel in pixels.as_chunks::<4>().0 {
                let [blue, green, red, alpha] = *pixel;
                assert_eq!(
                    alpha, 255,
                    "previews show RGB backgrounds even for transparent presets"
                );
                colored_edges += usize::from(red != green || green != blue);
                smoothed_edges +=
                    usize::from(red == green && green == blue && red > 0 && red < 255);
            }
        }
    }
    assert_eq!(
        colored_edges, 0,
        "monochrome preview glyphs acquired colored fringes"
    );
    assert!(
        smoothed_edges > 0,
        "glyphs must retain grayscale antialiasing"
    );
}

#[test]
fn transparent_palettes_preview_rgb_backgrounds_and_keep_foreground_text() {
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
        assert_ne!(
            colored_pixels(&content, foreground, 0..80),
            [] as [(i32, i32); 0]
        );
    }
}

#[test]
fn preview_font_changes_and_device_recreation_preserve_the_shared_scene() {
    for warp in [false, true] {
        let mut gpu = Gpu::new(warp);
        let display = DisplaySettings::default();
        let mut appearance = Appearance::default();
        let content = appearance.content(display.content(None), None, 1, ThemeState::default());
        let first = gpu.pixels(1200, 120, 96, &content, &GraphHistory::default());
        appearance.font.face = "Consolas".into();
        appearance.font.points = 18;
        let content = appearance.content(display.content(None), None, 1, ThemeState::default());
        let changed = gpu.pixels(1200, 120, 96, &content, &GraphHistory::default());
        assert_ne!(
            first, changed,
            "font editing must update actual preview pixels"
        );
        gpu.renderer.surface.detach();
        let recreated = gpu.pixels(1200, 120, 96, &content, &GraphHistory::default());
        assert_eq!(changed, recreated);
    }
}

#[test]
fn hidden_child_defers_gpu_initialization_and_teardown_destroys_its_hwnd() {
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{IsWindow, SendMessageW, WM_PAINT},
    };
    let parent = Window::new();
    let preview = AppearancePreview::create(parent.0, 42).unwrap();
    let child = preview.hwnd;
    preview
        .set_bounds(
            RECT {
                left: 12,
                top: 20,
                right: 612,
                bottom: 100,
            },
            96,
        )
        .unwrap();
    let content = Appearance::default().content(
        DisplaySettings::default().content(None),
        None,
        1,
        ThemeState::default(),
    );
    assert!(!preview.update(content, GraphHistory::default()).unwrap());
    assert!(!preview.state.renderer.borrow().surface.is_valid());
    // SAFETY: the fixture owns this hidden child and performs synchronous paint validation only.
    unsafe {
        SendMessageW(child, WM_PAINT, Some(WPARAM(0)), Some(LPARAM(0)));
    }
    assert!(!preview.state.renderer.borrow().surface.is_valid());
    preview.prepare_frame().unwrap();
    assert!(preview.state.renderer.borrow().surface.is_valid());
    drop(preview);
    // SAFETY: IsWindow accepts a previously owned handle and never dereferences Rust storage.
    assert!(!unsafe { IsWindow(Some(child)) }.as_bool());
}

#[test]
fn proactive_layout_and_presentation_match_the_hwnd_and_restore_an_unaware_caller() {
    use windows::Win32::UI::HiDpi::{
        AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        DPI_AWARENESS_CONTEXT_UNAWARE, GetThreadDpiAwarenessContext,
    };
    // SAFETY: only this test thread changes awareness; guards restore both previous contexts.
    let _creation = DpiContext::enter(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2).unwrap();
    let parent = Window::new();
    let preview = AppearancePreview::create(parent.0, 43).unwrap();
    preview.state.renderer.borrow_mut().surface.capture_frames();
    // SAFETY: this independent caller context is restored before fixture window destruction.
    let _caller = DpiContext::enter(DPI_AWARENESS_CONTEXT_UNAWARE).unwrap();
    preview
        .set_bounds(
            RECT {
                left: 12,
                top: 20,
                right: 612,
                bottom: 100,
            },
            96,
        )
        .unwrap();
    preview.prepare_frame().unwrap();
    assert_eq!(
        preview.state.renderer.borrow().surface.pixels().len(),
        600 * 80 * 4
    );
    // SAFETY: read-only DPI context queries; no input desktop or process-wide awareness changes.
    assert!(
        unsafe {
            AreDpiAwarenessContextsEqual(
                GetThreadDpiAwarenessContext(),
                DPI_AWARENESS_CONTEXT_UNAWARE,
            )
        }
        .as_bool()
    );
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
    let mut gpu = Gpu::new(false);
    let first = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        1,
        ThemeState::default(),
    );
    let pixels = gpu.pixels(600, 80, 96, &first, &GraphHistory::default());
    let index = (4 * 600 + 4) * 4;
    assert_eq!(color(&pixels[index..index + 4]), 0x00_00_ff);
    snapshot.cpu_percent = Reading::Unavailable("fixture gap".into());
    let gap = appearance.content(
        display.content(Some(&snapshot)),
        Some(&snapshot),
        2,
        ThemeState::default(),
    );
    let pixels = gpu.pixels(600, 80, 96, &gap, &GraphHistory::default());
    assert_eq!(color(&pixels[index..index + 4]), 0xff_ff_ff);
    assert_eq!(gap.taskbar_frame().unwrap().value(MonitorItem::Cpu), None);
}

#[test]
fn total_rate_gets_a_native_speed_graph_but_daily_traffic_never_does() {
    use crate::monitor::NetworkRate;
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
    assert_ne!(graph, [] as [(i32, i32); 0]);
    assert_eq!(
        colored_pixels(&content, 0x00_00_ff, 40..80),
        [] as [(i32, i32); 0]
    );
}
