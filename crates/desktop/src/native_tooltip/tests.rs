use super::*;
use crate::rendering::composition::{Surface, test_window::Window};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
};

#[test]
fn truncation_preserves_surrogate_pairs_and_literal_prefixes() {
    let text = format!("{}😀end", "x".repeat(498));
    assert_eq!(truncate_text(&text), "x".repeat(498));
    let text = format!("{}😀end", "x".repeat(497));
    assert_eq!(truncate_text(&text), format!("{}😀", "x".repeat(497)));
    assert_eq!(
        truncate_text("A&B && 中文\ntext\0hidden"),
        "A&B && 中文\ntext"
    );
}

fn rgba(color: u32) -> [u8; 4] {
    let [r, g, b, _] = color.to_le_bytes();
    [b, g, r, 255]
}

#[test]
fn tooltip_glyphs_wrap_clear_resize_and_rebuild_on_hardware_and_warp_at_each_dpi() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new().unwrap();
        // SAFETY: hidden same-thread fixture lives until after the renderer is dropped.
        renderer.surface = unsafe { Surface::with_driver(window.0, driver).unwrap() };
        renderer.surface.capture_frames();
        for dpi in [96, 120, 144, 168, 192] {
            let mut scene = Snapshot::read(
                window.0,
                "TrafficMonitor Rust\n状态 & 速率 😀".into(),
                RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                },
            )
            .unwrap();
            scene.dpi = dpi;
            scene.font.lfHeight = -(12 * i32::try_from(dpi).unwrap() / 96);
            for colors in [
                [0x00ff_ffff, 0x0000_0000, 0x0040_4040],
                [0x0000_0000, 0x00ff_ffff, 0x00ff_ffff],
            ] {
                scene.colors = colors;
                scene.text = "TrafficMonitor Rust
状态 & 速率 😀"
                    .into();
                scene.work_size = (1920, 1080);
                let size = renderer.present(window.0, &scene).unwrap();
                let pixels = renderer.surface.pixels();
                assert_eq!(pixels.len(), usize::try_from(size.0 * size.1 * 4).unwrap());
                assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
                let width = usize::try_from(size.0).unwrap();
                let height = usize::try_from(size.1).unwrap();
                let background = rgba(colors[0]);
                assert_eq!(
                    &pixels[(2 * width + 2) * 4..(2 * width + 2) * 4 + 4],
                    &background
                );
                let ink = (3..height - 3)
                    .flat_map(|y| (3..width - 3).map(move |x| (y * width + x) * 4))
                    .filter(|i| pixels[*i..*i + 4] != background)
                    .count();
                assert!(ink > 20, "DirectWrite glyphs {driver:?} {dpi}");
                scene.text = "long-unbroken-path-中文-😀-".repeat(18);
                let long = renderer.present(window.0, &scene).unwrap();
                assert!(long.0 <= 480 * i32::try_from(dpi).unwrap() / 96 + 1);
                assert!(long.1 > size.1, "wrap without losing long-word text");
                scene.text.clear();
                let empty = renderer.present(window.0, &scene).unwrap();
                assert!(empty.1 < long.1);
                let pixels = renderer.surface.pixels();
                let width = usize::try_from(empty.0).unwrap();
                let height = usize::try_from(empty.1).unwrap();
                for y in 2..height - 2 {
                    for x in 2..width - 2 {
                        assert_eq!(
                            &pixels[(y * width + x) * 4..(y * width + x) * 4 + 4],
                            &background,
                            "no old glyphs after shrink"
                        );
                    }
                }
                scene.text = "A&B &&".into();
                renderer.present(window.0, &scene).unwrap();
                let literal = renderer.surface.pixels().to_vec();
                renderer.detach();
                // SAFETY: recreate with the selected driver, keeping both driver paths covered.
                renderer.surface = unsafe { Surface::with_driver(window.0, driver).unwrap() };
                renderer.surface.capture_frames();
                renderer.present(window.0, &scene).unwrap();
                assert_eq!(
                    renderer.surface.pixels(),
                    literal,
                    "recreated surface preserves glyphs"
                );
                scene.text = "AB".into();
                renderer.present(window.0, &scene).unwrap();
                assert_ne!(
                    renderer.surface.pixels(),
                    literal,
                    "ampersands remain literal"
                );
                scene.work_size = (40, 30);
                let bounded = renderer.present(window.0, &scene).unwrap();
                assert!(bounded.0 <= 40 && bounded.1 <= 30);
            }
        }
    }
}

#[test]
fn native_font_cell_and_zero_heights_preserve_tooltip_sizing_across_dpi() {
    let window = Window::new();
    let mut renderer = Renderer::new().unwrap();
    let mut scene = Snapshot::read(
        window.0,
        "A native tooltip wraps its message font into multiple lines. ".repeat(3),
        RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
    )
    .unwrap();
    for dpi in [96, 120, 144, 168, 192] {
        scene.dpi = dpi;
        scene.font.lfHeight = -(12 * i32::try_from(dpi).unwrap() / 96);
        let em_size = renderer.present(window.0, &scene).unwrap();
        scene.font.lfHeight = -scene.font.lfHeight;
        let cell_size = renderer.present(window.0, &scene).unwrap();
        assert!(cell_size.1 > 0 && cell_size.1 <= em_size.1);

        scene.font.lfHeight = 0;
        let minimum_size = renderer.present(window.0, &scene).unwrap();
        scene.font.lfHeight = -1;
        assert_eq!(renderer.present(window.0, &scene).unwrap(), minimum_size);
    }
}
