use super::*;
use crate::rendering::composition::{Layer, test_window::Window};
use windows::Win32::{
    Graphics::{
        Direct2D::{
            Common::D2D_RECT_F, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, ID2D1DeviceContext,
            ID2D1RenderTarget,
        },
        Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
    },
    UI::WindowsAndMessaging::{IDI_APPLICATION, LoadIconW},
};

#[test]
fn canvas_icons_match_native_wic_upload_for_alpha_and_legacy_masks_at_each_dpi() {
    let alpha = crate::native_image::tests::icon(
        32,
        4,
        &[
            0, 0, 0, 0, 16, 32, 48, 64, 32, 64, 96, 128, 64, 128, 192, 255,
        ],
        [0; 4],
    );
    let mask = crate::native_image::tests::icon(24, 2, &[0, 0, 255, 0, 255, 0], [0x80, 0, 0, 0]);
    // SAFETY: this shared system icon remains live throughout every upload and draw.
    let shared = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap();
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new().unwrap();
        // SAFETY: the same-thread hidden HWND outlives the renderer's composition surface.
        renderer.surface = unsafe {
            Surface::with_driver_at_layer(window.0, driver, Layer::BelowChildren).unwrap()
        };
        renderer.surface.capture_frames();
        for icon in [alpha.0, mask.0, shared] {
            for dpi in [96, 120, 144, 192] {
                let painter = &renderer.painter;
                let width = 64 * dpi / 96;
                let height = 24 * dpi / 96;
                // SAFETY: HWND and borrowed icon owners remain live through this synchronous update.
                unsafe {
                    renderer
                        .surface
                        .render(window.0, (width, height), dpi, 255, |canvas, _| {
                            canvas.clear(windows_canvas::ColorF::TRANSPARENT);
                            let converted = painter.icon_source(icon)?;
                            let target = canvas.as_interface::<ID2D1DeviceContext>();
                            // The original path lets Direct2D upload the WIC source directly.
                            let native = target.CreateBitmapFromWicBitmap(&converted, None)?;
                            ID2D1RenderTarget::DrawBitmap(
                                target,
                                &native,
                                Some(&D2D_RECT_F {
                                    left: 0.0,
                                    top: 0.0,
                                    right: 18.0,
                                    bottom: 18.0,
                                }),
                                1.0,
                                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                                None,
                            );
                            let bitmap = painter.icon_bitmap(canvas, icon)?;
                            canvas.draw_bitmap(
                                &bitmap,
                                &Rect::from_xywh(32.0, 0.0, 18.0, 18.0),
                                1.0,
                            );
                            Ok(())
                        })
                        .unwrap();
                }
                let pixels = renderer.surface.pixels();
                assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
                let stride = usize::try_from(width * 4).unwrap();
                let max_difference = pixels
                    .chunks_exact(stride)
                    .flat_map(|row| {
                        row[..stride / 2]
                            .iter()
                            .zip(&row[stride / 2..])
                            .map(|(native, canvas)| native.abs_diff(*canvas))
                    })
                    .max()
                    .unwrap();
                assert_eq!(
                    max_difference, 0,
                    "driver={driver:?}, dpi={dpi}, icon={icon:?}"
                );
            }
        }
    }
}

fn scene() -> Scene {
    // SAFETY: borrowed shared system icon remains live for every synchronous fixture update.
    let icon = unsafe { LoadIconW(None, IDI_APPLICATION).unwrap() };
    Scene {
        background: 0x00f9_f9f9,
        foreground: 0x001e_1e1e,
        state: "有效采样 / current sample".into(),
        status: "TCP / UDP / IPv4 / IPv6".into(),
        sections: ["Upload Top 5", "Download Top 5"].map(|title| Section {
            title: title.into(),
            empty: "No current traffic".into(),
            rows: (1..=5)
                .map(|pid| Row {
                    identity: ProcessIdentity {
                        pid,
                        started_at_100ns: Some(1),
                        name: format!("process-{pid}.exe"),
                    },
                    name: format!("[{pid}] 很长的进程名称-long-process-name.exe").repeat(10),
                    rate: "123.4 KiB/s".into(),
                    icon,
                })
                .collect(),
        }),
        preference_error: String::new(),
        theme_error: String::new(),
    }
}
fn frame(renderer: &mut Renderer, window: &Window, dpi: u32, scene: &Scene) -> (Vec<u8>, usize) {
    let width = 650 * dpi / 96;
    let height = 620 * dpi / 96;
    // SAFETY: the hidden HWND and shared icon inputs outlive this frame and readback.
    unsafe {
        renderer
            .present(window.0, (width, height), dpi, scene)
            .unwrap();
    }
    (renderer.surface.pixels().to_vec(), width as usize)
}
fn rgba(color: u32) -> [u8; 4] {
    let [red, green, blue, _] = color.to_le_bytes();
    [blue, green, red, 255]
}
fn ink(pixels: &[u8], width: usize, dpi: u32, rect: [usize; 4], background: u32) -> usize {
    let [x, y, w, h] = rect.map(|n| n * dpi as usize / 96);
    let background = rgba(background);
    (y..y + h)
        .flat_map(|py| (x..x + w).map(move |px| (py * width + px) * 4))
        .filter(|index| pixels[*index..*index + 4] != background)
        .count()
}

#[test]
fn both_five_row_sections_keep_icons_names_rates_and_opaque_themes_at_each_dpi() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new().unwrap();
        // SAFETY: the hidden fixture retains the same thread/HWND until after renderer destruction.
        renderer.surface = unsafe {
            Surface::with_driver_at_layer(window.0, driver, Layer::BelowChildren).unwrap()
        };
        renderer.surface.capture_frames();
        let mut scene = scene();
        for (background, foreground) in [(0x00f9_f9f9, 0x001e_1e1e), (0x0020_2020, 0x00f0_f0f0)] {
            scene.background = background;
            scene.foreground = foreground;
            for dpi in [96, 144, 192] {
                let (pixels, width) = frame(&mut renderer, &window, dpi, &scene);
                assert_eq!(&pixels[..4], &rgba(background));
                assert!(pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
                for section_y in [76, 282] {
                    for row in 0..5 {
                        let y = section_y + 32 + row * 32;
                        assert!(
                            ink(&pixels, width, dpi, [18, y + 6, 18, 18], background) > 0,
                            "icon {driver:?} {dpi} {row}"
                        );
                        assert!(
                            ink(&pixels, width, dpi, [46, y, 300, 30], background) > 0,
                            "name {dpi} {row}"
                        );
                        assert!(
                            ink(&pixels, width, dpi, [500, y, 110, 30], background) > 0,
                            "rate {dpi} {row}"
                        );
                        assert_eq!(
                            ink(&pixels, width, dpi, [612, y, 25, 30], background),
                            0,
                            "clipping {dpi} {row}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn icon_textures_survive_updates_rebuild_after_detachment_and_release_departed_rows() {
    let window = Window::new();
    let mut renderer = Renderer::new().unwrap();
    renderer.surface.capture_frames();
    let mut scene = scene();
    let (first, width) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().uploads, 5);
    frame(&mut renderer, &window, 144, &scene);
    scene.status = "A new reading".into();
    frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().uploads, 5);
    scene.status = "TCP / UDP / IPv4 / IPv6".into();
    renderer.detach();
    let (recreated, _) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(first, recreated);
    assert_eq!(renderer.painter.icons.borrow().uploads, 10);
    for section in &mut scene.sections {
        section.rows.clear();
        section.empty.clear();
    }
    let (empty, _) = frame(&mut renderer, &window, 96, &scene);
    assert!(renderer.painter.icons.borrow().entries.is_empty());
    for y in [108, 314] {
        assert_eq!(
            ink(&empty, width, 96, [18, y, 594, 160], scene.background),
            0
        );
    }
}

#[test]
fn an_unavailable_icon_does_not_hide_the_row_or_leave_a_stale_texture() {
    let window = Window::new();
    let mut renderer = Renderer::new().unwrap();
    renderer.surface.capture_frames();
    let mut scene = scene();
    frame(&mut renderer, &window, 96, &scene);
    for section in &mut scene.sections {
        section.rows[0].icon = HICON::default();
    }
    let (pixels, width) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().entries.len(), 4);
    for y in [108, 314] {
        assert_eq!(
            ink(&pixels, width, 96, [18, y + 6, 18, 18], scene.background),
            0
        );
        assert!(ink(&pixels, width, 96, [46, y, 300, 30], scene.background) > 0);
        assert!(ink(&pixels, width, 96, [500, y, 110, 30], scene.background) > 0);
    }
}

#[test]
fn changed_icon_handle_replaces_one_texture_and_reuses_it_across_dpi_changes() {
    let window = Window::new();
    let mut renderer = Renderer::new().unwrap();
    renderer.surface.capture_frames();
    let mut scene = scene();
    let (before, _) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().uploads, 5);
    let replacement = crate::native_image::tests::icon(
        32,
        4,
        &[
            0, 0, 0, 0, 16, 32, 48, 64, 32, 64, 96, 128, 64, 128, 192, 255,
        ],
        [0; 4],
    );
    for section in &mut scene.sections {
        section.rows[0].icon = replacement.0;
    }
    let (changed, _) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().uploads, 6);
    assert_ne!(changed, before);
    frame(&mut renderer, &window, 144, &scene);
    let (reused, _) = frame(&mut renderer, &window, 96, &scene);
    assert_eq!(renderer.painter.icons.borrow().uploads, 6);
    assert_eq!(changed, reused);
}
