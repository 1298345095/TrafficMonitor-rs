use super::*;
use crate::{
    display_settings::{DisplaySettings, MonitorItem},
    rendering::composition::{Surface, test_window::Window},
    skins::SkinFont,
};

fn capture(
    surface: &mut Surface,
    window: &Window,
    renderer: &Renderer,
    model: &LegacySkin,
    settings: &SkinSettings,
    content: &DisplayContent,
    dpi: u32,
) -> Vec<u8> {
    let (width, height) = pixel_size(model, settings, dpi).unwrap();
    surface.capture_frames();
    // SAFETY: the fixture retains its hidden HWND through the entire GPU draw and texture readback.
    unsafe {
        surface
            .render(
                window.0,
                (
                    u32::try_from(width).unwrap(),
                    u32::try_from(height).unwrap(),
                ),
                dpi,
                255,
                |canvas, generation| {
                    renderer.draw_gpu(canvas, generation, model, settings, content, dpi)
                },
            )
            .unwrap();
    }
    surface.pixels().to_vec()
}
fn background_model() -> LegacySkin {
    let mut model = LegacySkin::read(Path::new("tests/fixtures/skins/legacy03")).unwrap();
    model.small.items.clear();
    model.large.items.clear();
    model
}

fn patterned_background(png: bool) -> (LegacySkin, Renderer) {
    let mut model = background_model();
    model.png = png;
    model.small.width = 37;
    model.small.height = 23;
    model.large.width = 31;
    model.large.height = 41;
    let mut renderer = Renderer::new(&model).unwrap();
    // Distinct BGRA channels and alpha expose channel swaps, sampling and blend changes.
    let palette = [
        [0, 0, 0, 0],
        [0, 0, 1, 1],
        [0, 0, 64, 64],
        [0, 96, 0, 128],
        [192, 0, 0, 192],
        [32, 96, 128, 255],
    ];
    for image in &mut renderer.images {
        image.width = 5;
        image.height = 3;
        image.pixels = (0..15)
            .flat_map(|index| {
                let mut pixel = palette[index % palette.len()];
                if !png {
                    pixel[3] = 255;
                }
                pixel
            })
            .collect();
    }
    (model, renderer)
}

fn native_background(
    surface: &mut Surface,
    window: &Window,
    renderer: &Renderer,
    model: &LegacySkin,
    settings: &SkinSettings,
    dpi: u32,
) -> Vec<u8> {
    let (width, height) = pixel_size(model, settings, dpi).unwrap();
    surface.capture_frames();
    // SAFETY: the fixture retains this same-thread HWND through drawing and readback;
    // the context and uploaded textures are used only inside the active drawing scope.
    unsafe {
        surface
            .render(
                window.0,
                (
                    u32::try_from(width).unwrap(),
                    u32::try_from(height).unwrap(),
                ),
                dpi,
                255,
                |canvas, _| {
                    let target = canvas.as_interface::<ID2D1DeviceContext>();
                    let backgrounds = renderer.create_backgrounds(target)?;
                    renderer.draw_background(
                        target,
                        &backgrounds,
                        (width, height, dpi),
                        settings,
                        model.png,
                    );
                    Ok(())
                },
            )
            .unwrap();
    }
    surface.pixels().to_vec()
}

#[test]
fn canvas_bitmaps_match_native_background_scaling_crop_and_alpha_on_hardware_and_warp() {
    use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};

    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        // SAFETY: this fixture retains its same-thread hidden HWND until after the surface.
        let mut surface = unsafe { Surface::with_driver(window.0, driver) }.unwrap();
        for png in [false, true] {
            let (model, renderer) = patterned_background(png);
            let content = DisplaySettings::default().content(None);
            for large in [false, true] {
                let settings = SkinSettings {
                    large,
                    ..Default::default()
                };
                for dpi in [96, 120, 144, 192] {
                    let reference =
                        native_background(&mut surface, &window, &renderer, &model, &settings, dpi);
                    let actual = capture(
                        &mut surface,
                        &window,
                        &renderer,
                        &model,
                        &settings,
                        &content,
                        dpi,
                    );
                    assert_eq!(actual.len(), reference.len());
                    let max_difference = actual
                        .iter()
                        .zip(&reference)
                        .map(|(actual, expected)| actual.abs_diff(*expected))
                        .max()
                        .unwrap();
                    // Compare the migrated GPU path to its original native GPU behavior.
                    assert_eq!(
                        max_difference, 0,
                        "driver={driver:?}, png={png}, large={large}, dpi={dpi}, max difference={max_difference}"
                    );
                }
            }
            assert_eq!(renderer.uploads.get(), 1);
        }
    }
}

#[test]
fn gpu_backgrounds_reuse_textures_across_updates_sizes_and_font_changes() {
    let window = Window::new();
    let mut surface = Surface::new();
    let mut model = background_model();
    let renderer = Renderer::new(&model).unwrap();
    let mut settings = SkinSettings::default();
    let content = DisplaySettings::default().content(None);
    let first = capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        96,
    );
    assert_eq!(&first[..4], &renderer.images[0].pixels[..4]);
    assert!(first.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    assert_eq!(renderer.uploads.get(), 1);
    let second = capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        96,
    );
    assert_eq!(first, second);
    for dpi in [144, 192] {
        let pixels = capture(
            &mut surface,
            &window,
            &renderer,
            &model,
            &settings,
            &content,
            dpi,
        );
        assert_eq!(&pixels[..4], &renderer.images[0].pixels[..4]);
    }
    settings.large = true;
    let large = capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        144,
    );
    assert_eq!(&large[..4], &renderer.images[1].pixels[..4]);
    model.large.items = model.small.items.clone();
    settings.font = Some(SkinFont {
        name: "Consolas".into(),
        points: 12,
        style: 15,
    });
    capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        144,
    );
    assert_eq!(
        renderer.uploads.get(),
        1,
        "DPI, size, and font changes must reuse this device's frozen background pair"
    );
    assert!(
        renderer.frame.borrow().is_none(),
        "live GPU draws must not allocate an offscreen CPU frame"
    );
    settings.large = false;
    surface.detach();
    let recreated = capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        96,
    );
    assert_eq!(first, recreated);
    assert_eq!(
        renderer.uploads.get(),
        2,
        "a recreated device must upload compatible textures"
    );
}

#[test]
fn distinct_composition_devices_with_equal_generations_never_share_gpu_bitmaps() {
    let window = Window::new();
    let mut first_surface = Surface::new();
    let mut second_surface = Surface::new();
    let model = background_model();
    let renderer = Renderer::new(&model).unwrap();
    let settings = SkinSettings::default();
    let content = DisplaySettings::default().content(None);
    let first = capture(
        &mut first_surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        96,
    );
    // Detach the first HWND target before binding a second composition device to this HWND.
    first_surface.detach();
    let second = capture(
        &mut second_surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        96,
    );
    assert_eq!(first, second);
    assert_eq!(
        renderer.uploads.get(),
        2,
        "the canonical device identity must distinguish both generation-1 domains"
    );
}

#[test]
fn gpu_skin_text_preserves_font_style_flags_without_reuploading_backgrounds() {
    let window = Window::new();
    let mut surface = Surface::new();
    let mut model = LegacySkin::read(Path::new("tests/fixtures/skins/legacy03")).unwrap();
    model
        .small
        .items
        .retain(|item| item.item == Some(MonitorItem::Download));
    model.small.items[0].width = 200;
    model.small.items[0].x = 2;
    let renderer = Renderer::new(&model).unwrap();
    let mut settings = SkinSettings {
        font: Some(SkinFont {
            name: "Consolas".into(),
            points: 10,
            style: 0,
        }),
        ..Default::default()
    };
    let content = DisplayContent::for_render_test(MonitorItem::Download, "104.1 KiB/s");
    let normal = capture(
        &mut surface,
        &window,
        &renderer,
        &model,
        &settings,
        &content,
        144,
    );
    for style in [1, 2, 4, 8, 15] {
        settings.font.as_mut().unwrap().style = style;
        let styled = capture(
            &mut surface,
            &window,
            &renderer,
            &model,
            &settings,
            &content,
            144,
        );
        assert_ne!(normal, styled, "skin font style {style} was not applied");
    }
    assert_eq!(renderer.uploads.get(), 1);
}

#[test]
fn bmp_background_discards_source_alpha_without_darkening_rgb() {
    const FILE_HEADER_BYTES: usize = 14;
    const DIB_HEADER_BYTES: usize = 108;
    const PIXEL_BYTES: usize = 8;
    const PIXEL_OFFSET: usize = FILE_HEADER_BYTES + DIB_HEADER_BYTES;
    const FILE_BYTES: usize = PIXEL_OFFSET + PIXEL_BYTES;
    let apartment = Apartment::new().unwrap();
    // This thread owns the factory until before its apartment guard is released.
    let wic: IWICImagingFactory = windows_core::create_instance(&CLSID_WICImagingFactory).unwrap();
    let path = std::env::temp_dir().join(format!("tm-bmp-opaque-{}.bmp", std::process::id()));
    // BITMAPV4HEADER with explicit BGRA masks: transparent and quarter-opaque source pixels.
    let mut bytes = vec![0u8; FILE_BYTES];
    bytes[..2].copy_from_slice(b"BM");
    bytes[2..6].copy_from_slice(&u32::try_from(FILE_BYTES).unwrap().to_le_bytes());
    bytes[10..14].copy_from_slice(&u32::try_from(PIXEL_OFFSET).unwrap().to_le_bytes());
    bytes[14..18].copy_from_slice(&u32::try_from(DIB_HEADER_BYTES).unwrap().to_le_bytes());
    bytes[18..22].copy_from_slice(&2i32.to_le_bytes());
    bytes[22..26].copy_from_slice(&1i32.to_le_bytes());
    bytes[26..28].copy_from_slice(&1u16.to_le_bytes());
    bytes[28..30].copy_from_slice(&32u16.to_le_bytes());
    bytes[30..34].copy_from_slice(&3u32.to_le_bytes());
    for (offset, mask) in [
        (54, 0x00ff_0000u32),
        (58, 0x0000_ff00),
        (62, 0x0000_00ff),
        (66, 0xff00_0000),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&mask.to_le_bytes());
    }
    bytes[70..74].copy_from_slice(&0x7352_4742u32.to_le_bytes());
    bytes[PIXEL_OFFSET..].copy_from_slice(&[16, 32, 240, 0, 200, 64, 32, 64]);
    std::fs::write(&path, bytes).unwrap();
    let image = Image::load(&wic, &path, false);
    std::fs::remove_file(path).unwrap();
    assert_eq!(image.unwrap().pixels, [16, 32, 240, 255, 200, 64, 32, 255]);
    drop(wic);
    drop(apartment);
}

fn assert_coverage(pixels: &[u8], mask: &Mask, context: &str) {
    let missing: Vec<_> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .zip(&mask.pixels)
        .enumerate()
        .filter(|(_, (p, hit))| p[3] != 0 && **hit == 0)
        .map(|(index, (p, _))| {
            (
                index % usize::try_from(mask.width).unwrap(),
                index / usize::try_from(mask.width).unwrap(),
                p[3],
            )
        })
        .collect();
    assert!(
        missing.is_empty(),
        "visible pixels would be clipped: {context}: {:?} ({} total)",
        &missing[..missing.len().min(12)],
        missing.len()
    );
}

#[test]
fn png_background_coverage_preserves_alpha_and_center_crop_at_each_dpi() {
    let window = Window::new();
    let mut surface = Surface::new();
    let mut model = LegacySkin::read(Path::new("tests/fixtures/skins/png_default")).unwrap();
    model.small.items.clear();
    model.large.items.clear();
    model.small.width = 37;
    model.small.height = 23;
    model.large.width = 31;
    model.large.height = 41;
    let mut renderer = Renderer::new(&model).unwrap();
    for image in &mut renderer.images {
        image.width = 5;
        image.height = 3;
        image.pixels = [0, 0, 64, 128, 255, 0, 0, 0, 32, 255, 0, 0, 0, 0, 0]
            .into_iter()
            .flat_map(|alpha| [alpha; 4])
            .collect();
    }
    let content = DisplaySettings::default().content(None);
    for large in [false, true] {
        let settings = SkinSettings {
            large,
            ..Default::default()
        };
        for dpi in [96, 120, 144, 192] {
            let pixels = capture(
                &mut surface,
                &window,
                &renderer,
                &model,
                &settings,
                &content,
                dpi,
            );
            let mask = renderer.hit_mask(&model, &settings, &content, dpi).unwrap();
            assert_coverage(
                &pixels,
                &mask,
                &format!("background large={large}, dpi={dpi}"),
            );
            assert!(
                pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] > 0 && p[3] < 255)
            );
            assert!(mask.pixels.contains(&0));
            assert!(
                renderer.frame.borrow().is_none(),
                "live PNG must not create a CPU color frame"
            );
        }
    }
    assert_eq!(renderer.uploads.get(), 1);
}

#[test]
fn png_glyph_coverage_includes_antialiasing_decorations_and_clips_without_filling_text_boxes() {
    let window = Window::new();
    let mut surface = Surface::new();
    let mut model = LegacySkin::read(Path::new("tests/fixtures/skins/png_default")).unwrap();
    model
        .small
        .items
        .retain(|p| p.item == Some(MonitorItem::Download));
    model.small.width = 260;
    model.small.height = 60;
    model.text_height = 40;
    model.small.items[0].x = 4;
    model.small.items[0].y = 4;
    model.small.items[0].width = 180;
    let mut renderer = Renderer::new(&model).unwrap();
    for image in &mut renderer.images {
        image.pixels.fill(0);
    }
    let content = DisplayContent::for_render_test(MonitorItem::Download, "104.1 KiB/s");
    let mut settings = SkinSettings {
        font: Some(SkinFont {
            name: "Consolas".into(),
            points: 12,
            style: 0,
        }),
        labels: Some([
            String::new(),
            "下载 RX ".into(),
            String::new(),
            String::new(),
        ]),
        ..Default::default()
    };
    for dpi in [96, 120, 144, 192] {
        for align in 0..=3 {
            model.small.items[0].align = align;
            for style in [0, 3, 12, 15] {
                settings.font.as_mut().unwrap().style = style;
                let pixels = capture(
                    &mut surface,
                    &window,
                    &renderer,
                    &model,
                    &settings,
                    &content,
                    dpi,
                );
                let mask = renderer.hit_mask(&model, &settings, &content, dpi).unwrap();
                assert_coverage(
                    &pixels,
                    &mask,
                    &format!("dpi={dpi}, align={align}, style={style}"),
                );
                assert!(mask.pixels.iter().any(|v| *v != 0));
                assert!(
                    mask.pixels.iter().filter(|v| **v != 0).count() < mask.pixels.len() / 3,
                    "transparent gaps around and inside glyphs must remain pass-through"
                );
            }
        }
    }
    assert_eq!(renderer.uploads.get(), 1);
}
