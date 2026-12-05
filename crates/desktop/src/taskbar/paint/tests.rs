use super::*;
use crate::{
    display_settings::{DisplaySettings, MemoryUnit, NetworkUnit},
    monitor::{BaseSnapshot, MemoryReading, NetworkSelection, Reading},
    rendering::composition::{Surface, test_window::Window},
    taskbar_appearance::{Appearance, ThemeState},
};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};

struct Gpu {
    surface: Surface,
    window: Window,
}
struct Frame {
    pixels: Vec<u8>,
    size: (i32, i32),
    layout: MeasuredLayout,
}
impl Frame {
    fn pixel(&self, x: i32, y: i32) -> &[u8] {
        let start = usize::try_from(y * self.size.0 + x).unwrap() * 4;
        &self.pixels[start..start + 4]
    }
    fn count_color(&self, color: u32) -> usize {
        let [r, g, b, _] = color.to_le_bytes();
        self.pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p == [b, g, r, 255])
            .count()
    }
}
impl Gpu {
    fn new(warp: bool) -> Self {
        let window = Window::new();
        // SAFETY: only a hidden fixture HWND on the current thread is bound to the explicit device.
        let mut surface = unsafe {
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
        surface.capture_frames();
        Self { surface, window }
    }
    fn draw(
        &mut self,
        content: &DisplayContent,
        history: &GraphHistory,
        dpi: u32,
        axis: Axis,
        cross: i32,
    ) -> Frame {
        let font = content
            .taskbar_frame()
            .map_or_else(Default::default, |v| v.appearance.font.clone());
        let engine = super::super::create_font(&font).unwrap();
        let layout = measure_layout(&engine.0, dpi, content, axis, cross).unwrap();
        let size = if axis == Axis::Horizontal {
            (layout.extent, cross)
        } else {
            (cross, layout.extent)
        };
        // SAFETY: all immutable scene inputs, the HWND and surface remain owned on this thread.
        unsafe {
            self.surface
                .render(
                    self.window.0,
                    (
                        u32::try_from(size.0).unwrap(),
                        u32::try_from(size.1).unwrap(),
                    ),
                    dpi,
                    255,
                    |target, _| {
                        draw(
                            target,
                            RECT {
                                left: 0,
                                top: 0,
                                right: size.0,
                                bottom: size.1,
                            },
                            &engine.0,
                            dpi,
                            layout,
                            content,
                            history,
                            false,
                        )
                    },
                )
                .unwrap();
        }
        Frame {
            pixels: self.surface.pixels().to_vec(),
            size,
            layout,
        }
    }
}
fn snapshot(memory: u64) -> BaseSnapshot {
    BaseSnapshot {
        network: Reading::Sampling,
        measured_traffic: None,
        interface_session_traffic: vec![],
        cpu_percent: Reading::Sampling,
        gpu: traffic_monitor_rs::monitor::GpuSnapshot::default(),
        disk: traffic_monitor_rs::monitor::DiskSnapshot::default(),
        cpu_frequency_ghz: Reading::Sampling,
        memory: MemoryReading::Available {
            used_bytes: memory,
            total_bytes: 100,
        },
        interfaces: vec![],
        selection: NetworkSelection::Automatic,
        effective_interfaces: vec![],
        interval: None,
    }
}
fn memory(appearance: &Appearance, value: u64, sequence: u64) -> DisplayContent {
    let snapshot = snapshot(value);
    let settings = DisplaySettings::new(
        vec![MonitorItem::Memory],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    appearance.content(
        settings.content(Some(&snapshot)),
        Some(&snapshot),
        sequence,
        ThemeState::default(),
    )
}

#[test]
fn rate_unit_budget_is_stable_across_fonts_dpi_formats_and_collection_states() {
    use crate::{monitor::NetworkRate, taskbar_appearance::SpeedUnit};
    for face in ["Segoe UI", "Consolas"] {
        let mut appearance = Appearance::default();
        appearance.font.face = face.into();
        let engine = super::super::create_font(&appearance.font).unwrap();
        for dpi in [96, 144, 192] {
            for horizontal in [false, true] {
                appearance.layout.horizontal = horizontal;
                for speed in std::iter::once(None).chain(SpeedUnit::ALL.map(Some)) {
                    appearance.format.speed = speed;
                    for (short, space, hide_unit) in [
                        (false, true, false),
                        (true, false, false),
                        (false, false, true),
                    ] {
                        appearance.format.short = short;
                        appearance.format.space = space;
                        appearance.format.hide_unit = hide_unit;
                        let settings = DisplaySettings::new(
                            vec![
                                MonitorItem::Upload,
                                MonitorItem::Download,
                                MonitorItem::TotalSpeed,
                            ],
                            NetworkUnit::AutomaticBytes,
                            MemoryUnit::Percent,
                            1000,
                        )
                        .unwrap();
                        let mut snapshot = snapshot(40);
                        let content = |snapshot: &BaseSnapshot| {
                            appearance.content(
                                settings.content(Some(snapshot)),
                                Some(snapshot),
                                1,
                                ThemeState::default(),
                            )
                        };
                        let initial = measure_layout(
                            &engine.0,
                            dpi,
                            &content(&snapshot),
                            Axis::Horizontal,
                            60,
                        )
                        .unwrap();
                        for rate in [
                            0.0,
                            311.9,
                            12_345.0,
                            1_250_000.0,
                            1_073_741_823.0,
                            2_345_678_900.0,
                            100.0,
                        ] {
                            snapshot.network = Reading::Available(NetworkRate {
                                upload_bytes_per_second: rate,
                                download_bytes_per_second: rate * 0.7,
                            });
                            let content = content(&snapshot);
                            // Fixed units may exceed the selected digit budget. They must retain
                            // the existing expansion behavior so large numbers remain readable.
                            if content.items().iter().any(|item| {
                                item.value
                                    .chars()
                                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                                    .filter(char::is_ascii_digit)
                                    .count()
                                    > usize::from(appearance.layout.digits)
                            }) {
                                continue;
                            }
                            let current =
                                measure_layout(&engine.0, dpi, &content, Axis::Horizontal, 60)
                                    .unwrap();
                            assert_eq!(
                                current.extent,
                                initial.extent,
                                "{face} {dpi} horizontal={horizontal} speed={speed:?} text={}",
                                content.text()
                            );
                            assert_eq!(current.items, initial.items);
                        }
                        snapshot.network = Reading::Unavailable("fixture gap".into());
                        let gap = measure_layout(
                            &engine.0,
                            dpi,
                            &content(&snapshot),
                            Axis::Horizontal,
                            60,
                        )
                        .unwrap();
                        assert_eq!(gap.extent, initial.extent);
                    }
                }
            }
        }
    }
}

#[test]
fn opaque_backgrounds_cover_the_surface_and_toggle_back_to_transparency() {
    for warp in [false, true] {
        let mut gpu = Gpu::new(warp);
        let mut appearance = Appearance::default();
        for dpi in [96, 144, 192] {
            for background in [0, 0xff_ff_ff, 0x12_34_56] {
                appearance.colors.set_background(background);
                appearance.colors.per_item = false;
                appearance.colors.items[0] = [if background == 0 { 0xff_ff_ff } else { 0 }; 2];
                for transparent in [false, true, false] {
                    appearance.colors.set_background_transparent(transparent);
                    let frame = gpu.draw(
                        &memory(&appearance, 40, 1),
                        &GraphHistory::default(),
                        dpi,
                        Axis::Horizontal,
                        48 * i32::try_from(dpi).unwrap() / 96,
                    );
                    if transparent {
                        assert_eq!(frame.pixel(1, 1)[3], 0, "opaque background survived toggle");
                    } else {
                        assert!(
                            frame
                                .pixels
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .all(|pixel| pixel[3] == 255)
                        );
                        assert!(frame.count_color(background) > frame.pixels.len() / 8);
                    }
                }
            }
        }
    }
}

#[test]
fn presets_and_alpha_render_on_hardware_and_warp_without_color_key_holes() {
    for warp in [false, true] {
        let mut gpu = Gpu::new(warp);
        let mut appearance = Appearance::default();
        for dpi in [96, 144, 192] {
            for preset in [0, 1, 2, 3, 2, 1, 0, 3] {
                appearance.apply_preset(preset).unwrap();
                let frame = gpu.draw(
                    &memory(&appearance, 40, 1),
                    &GraphHistory::default(),
                    dpi,
                    Axis::Horizontal,
                    48 * i32::try_from(dpi).unwrap() / 96,
                );
                let colors = appearance.resolved_colors(ThemeState::default());
                if colors.is_background_transparent() {
                    assert!(
                        frame
                            .pixels
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .filter(|p| p[3] == 0)
                            .count()
                            > frame.pixels.len() / 8
                    );
                } else {
                    assert!(frame.count_color(colors.background) > frame.pixels.len() / 8);
                }
                assert!(frame.count_color(colors.for_item(MonitorItem::Memory)[1]) > 0);
                assert!(
                    frame
                        .pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .all(|p| p[..3].iter().all(|v| *v <= p[3]))
                );
            }
        }
        appearance.colors.background = 0;
        appearance.colors.transparent = 0;
        appearance.colors.per_item = false;
        appearance.colors.items[0] = [0; 2];
        let frame = gpu.draw(
            &memory(&appearance, 40, 1),
            &GraphHistory::default(),
            96,
            Axis::Horizontal,
            48,
        );
        assert!(
            frame.count_color(0) > 10,
            "black foreground matching the old key must remain visible"
        );
        assert!(
            frame
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] > 0 && p[3] < 255)
        );
        assert!(
            frame
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] == p[1] && p[1] == p[2])
        );
    }
}

#[test]
fn changing_and_constant_gpu_updates_keep_labels_geometry_and_clear_old_digits() {
    const MAX_CHANNEL_ROUNDING_ERROR: u8 = 1;
    for changing in [false, true] {
        let mut gpu = Gpu::new(false);
        let mut appearance = Appearance::default();
        appearance.colors.set_background_transparent(false);
        appearance.colors.per_item = true;
        appearance.colors.items[MonitorItem::Memory as usize] = [0xff_00_00, 0x00_80_00];
        let history = GraphHistory::default();
        let first = gpu.draw(
            &memory(&appearance, 40, 1),
            &history,
            96,
            Axis::Horizontal,
            48,
        );
        for index in 0..100 {
            let frame = gpu.draw(
                &memory(
                    &appearance,
                    if changing { 40 + index % 10 } else { 40 },
                    index + 2,
                ),
                &history,
                96,
                Axis::Horizontal,
                48,
            );
            assert_eq!(frame.size, first.size);
            assert_eq!(frame.layout.items, first.layout.items);
            assert!(
                frame.count_color(0xff_00_00) > 5,
                "label disappeared at update {index}"
            );
            assert!(
                frame.count_color(0x00_80_00) > 5,
                "value disappeared at update {index}"
            );
        }
        let short = memory(&appearance, 1, 200);
        let reused = gpu.draw(&short, &history, 96, Axis::Horizontal, 48);
        gpu.surface.detach();
        let rebuilt = gpu.draw(&short, &history, 96, Axis::Horizontal, 48);
        // Native glyph antialiasing may round one channel level differently
        // after rebuilding the device and its atlas.
        assert_eq!(reused.pixels.len(), rebuilt.pixels.len());
        assert!(
            reused
                .pixels
                .iter()
                .zip(&rebuilt.pixels)
                .all(|(a, b)| a.abs_diff(*b) <= MAX_CHANNEL_ROUNDING_ERROR),
            "old digits survived a shorter reading or device rebuild"
        );
    }
}

#[test]
fn gpu_graphs_keep_missing_samples_as_gaps_and_draw_behind_text() {
    let mut appearance = Appearance::default();
    appearance.colors.background = 0xff_ff_ff;
    appearance.colors.transparent = 0xff_ff_ff;
    appearance.colors.graph = 0x00_00_ff;
    appearance.graph.utilization = true;
    let settings = DisplaySettings::new(
        vec![MonitorItem::Cpu],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut input = snapshot(0);
    let mut history = GraphHistory::default();
    let mut gpu = Gpu::new(false);
    input.cpu_percent = Reading::Available(50.0);
    let content = appearance.content(
        settings.content(Some(&input)),
        Some(&input),
        1,
        ThemeState::default(),
    );
    let bar = gpu.draw(&content, &history, 96, Axis::Horizontal, 48);
    assert_eq!(bar.pixel(1, 1), [0, 0, 255, 255]);
    assert_eq!(bar.pixel(bar.size.0 - 2, 1)[3], 0);
    assert!(bar.count_color(0) > 5);
    input.cpu_percent = Reading::Unavailable("fixture gap".into());
    let content = appearance.content(
        settings.content(Some(&input)),
        Some(&input),
        2,
        ThemeState::default(),
    );
    let gap = gpu.draw(&content, &history, 96, Axis::Horizontal, 48);
    assert_eq!(gap.pixel(1, 1)[3], 0);
    appearance.graph.scrolling = true;
    for (seq, value) in [Some(0.0), None, Some(100.0)].into_iter().enumerate() {
        input.cpu_percent = value.map_or(Reading::Sampling, Reading::Available);
        let content = appearance.content(
            settings.content(Some(&input)),
            Some(&input),
            seq as u64 + 3,
            ThemeState::default(),
        );
        history.observe(content.taskbar_frame().unwrap());
    }
    let content = appearance.content(
        settings.content(Some(&input)),
        Some(&input),
        6,
        ThemeState::default(),
    );
    let line = gpu.draw(&content, &history, 96, Axis::Horizontal, 48);
    assert_eq!(line.pixel(line.size.0 - 1, 0), [0, 0, 255, 255]);
    assert_eq!(
        line.pixel(line.size.0 - 2, 3)[3],
        0,
        "missing sample must break the line"
    );
    assert_eq!(line.pixel(line.size.0 - 3, 47), [0, 0, 255, 255]);
    appearance.graph.dashed_box = true;
    let content = appearance.content(
        settings.content(Some(&input)),
        Some(&input),
        7,
        ThemeState::default(),
    );
    let dashed = gpu.draw(&content, &history, 96, Axis::Horizontal, 48);
    assert!(dashed.count_color(0x00_00_ff) > line.count_color(0x00_00_ff));
}

#[test]
fn gpu_process_ellipsis_preserves_rate_and_vertical_cells_at_multiple_dpis() {
    use crate::{
        process_monitor::{CaptureState, ProcessIdentity, ProcessSnapshot, ProcessTraffic},
        process_ranking::ProcessRanking,
    };
    let settings = DisplaySettings::new(
        vec![MonitorItem::ProcessUpload, MonitorItem::ProcessDownload],
        NetworkUnit::Kibibytes,
        MemoryUnit::Percent,
        1000,
    )
    .unwrap();
    let mut appearance = Appearance::default();
    appearance.colors.per_item = true;
    appearance.colors.items[MonitorItem::ProcessUpload as usize] = [0xff_00_00, 0x00_00_ff];
    appearance.colors.items[MonitorItem::ProcessDownload as usize] = [0xff_00_00, 0x00_80_00];
    let mut gpu = Gpu::new(false);
    let mut extents = Vec::new();
    for name in [
        "worker.exe".to_owned(),
        format!("{}.exe", "very-long-name-".repeat(60)),
    ] {
        let is_long = name.len() > 100;
        let mut ranking = ProcessRanking::default();
        ranking.observe(Some(&ProcessSnapshot {
            session_id: 1,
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
                download_bytes: 2048,
            }],
            ..ProcessSnapshot::idle()
        }));
        let content = appearance.content(
            settings.content_with_processes(None, &ranking, true),
            None,
            1,
            ThemeState::default(),
        );
        assert_eq!(content.process_parts(0).unwrap().0.len() > 100, is_long);
        for dpi in [96, 144, 192] {
            for axis in [Axis::Horizontal, Axis::Vertical] {
                let cross = if axis == Axis::Horizontal { 48 } else { 160 }
                    * i32::try_from(dpi).unwrap()
                    / 96;
                let frame = gpu.draw(&content, &GraphHistory::default(), dpi, axis, cross);
                if is_long {
                    let old = extents.iter().find(|(key, _)| *key == (dpi, axis)).unwrap();
                    assert_eq!(
                        frame.size, old.1,
                        "runtime process names must not expand the reservation"
                    );
                } else {
                    extents.push(((dpi, axis), frame.size));
                }
                assert!(frame.count_color(0x00_00_ff) > 0 && frame.count_color(0x00_80_00) > 0);
                assert!(frame.layout.items[0].bottom <= frame.layout.items[1].top);
                for (index, rect) in frame.layout.items[..2].iter().enumerate() {
                    let [r, g, b, _] = appearance.colors.items
                        [MonitorItem::ProcessUpload as usize + index][1]
                        .to_le_bytes();
                    for (pixel, p) in frame.pixels.as_chunks::<4>().0.iter().enumerate() {
                        if *p == [b, g, r, 255] {
                            let y = i32::try_from(pixel / usize::try_from(frame.size.0).unwrap())
                                .unwrap();
                            assert!(
                                y >= rect.top && y < rect.bottom,
                                "rate crossed its click rectangle"
                            );
                        }
                    }
                }
            }
        }
    }
}
