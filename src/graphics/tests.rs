//! Pixel regressions use WARP so CI exercises the actual Direct2D/DWrite path
//! without requiring a desktop compositor or a particular physical GPU.

use super::{Font, Frame, Rect, TextAlign, draw_frame, render_offscreen_using, runtime};

fn pixel(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
    pixels[(y * width + x) * 4..(y * width + x + 1) * 4]
        .try_into()
        .expect("one BGRA pixel")
}

fn assert_pixel_near(actual: [u8; 4], expected: [u8; 4]) {
    for (channel, (actual, expected)) in actual.into_iter().zip(expected).enumerate() {
        assert!(
            actual.abs_diff(expected) <= 1,
            "BGRA channel {channel}: got {actual}, expected {expected}"
        );
    }
}

#[test]
fn offscreen_pixels_are_premultiplied_bgra_with_source_over_blending() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let pixels = render_offscreen_using(&shared, 8, 8, 96, |frame| {
        frame.clear(0, 0.0);
        frame.fill_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 4.0,
                height: 8.0,
            },
            0x00ff_0000,
            0.5,
        )?;
        frame.fill_rect(
            Rect {
                x: 2.0,
                y: 2.0,
                width: 4.0,
                height: 4.0,
            },
            0x0000_00ff,
            0.5,
        )
    })
    .expect("draw transparent source-over frame");

    assert_eq!(pixels.len(), 8 * 8 * 4);
    assert_pixel_near(pixel(&pixels, 8, 1, 1), [128, 0, 0, 128]);
    assert_pixel_near(pixel(&pixels, 8, 5, 3), [0, 0, 128, 128]);
    assert_pixel_near(pixel(&pixels, 8, 3, 3), [64, 0, 128, 192]);
    assert_eq!(pixel(&pixels, 8, 7, 7), [0, 0, 0, 0]);

    let transparent = render_offscreen_using(&shared, 8, 8, 96, |frame| {
        frame.clear(0x00ab_cdef, 0.0);
        Ok(())
    })
    .expect("clear to transparent");
    assert!(transparent.iter().all(|channel| *channel == 0));
}

#[test]
fn dip_geometry_is_scaled_once_at_fractional_and_double_dpi() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    for (dpi, start, side) in [(96, 2, 4), (144, 3, 6), (192, 4, 8)] {
        let pixels = render_offscreen_using(&shared, 24, 24, dpi, |frame| {
            frame.clear(0, 0.0);
            frame.fill_rect(
                Rect {
                    x: 2.0,
                    y: 2.0,
                    width: 4.0,
                    height: 4.0,
                },
                0x00ff_ffff,
                1.0,
            )
        })
        .expect("draw DIP rectangle");

        let covered = pixels.chunks_exact(4).filter(|pixel| pixel[3] != 0).count();
        assert_eq!(covered, side * side, "unexpected area at {dpi} DPI");
        for y in 0..24 {
            for x in 0..24 {
                let expected =
                    if (start..start + side).contains(&x) && (start..start + side).contains(&y) {
                        [255; 4]
                    } else {
                        [0; 4]
                    };
                assert_eq!(
                    pixel(&pixels, 24, x, y),
                    expected,
                    "({x}, {y}) at {dpi} DPI"
                );
            }
        }
    }
}

#[test]
fn transparent_text_uses_grayscale_edges_and_measures_trailing_spaces() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let font = Font::new("Segoe UI", 26.0, 0).expect("create DirectWrite font");
    let (plain_width, plain_height) = font.measure("Rate").expect("measure text");
    let (padded_width, padded_height) = font.measure("Rate    ").expect("measure padded text");
    assert!(plain_width > 0.0 && plain_height > 0.0);
    assert!(padded_width > plain_width);
    assert_eq!(plain_height, padded_height);

    let pixels = render_offscreen_using(&shared, 160, 48, 96, |frame| {
        frame.clear(0, 0.0);
        frame.text(
            &font,
            "AaBb",
            Rect {
                x: 4.0,
                y: 4.0,
                width: 152.0,
                height: 40.0,
            },
            TextAlign::Left,
            false,
            0x00ff_ffff,
        )
    })
    .expect("draw white text over transparency");

    let mut fractional_edges = 0;
    for pixel in pixels.chunks_exact(4) {
        assert_eq!(pixel[0], pixel[1], "blue/green text coverage differs");
        assert_eq!(pixel[1], pixel[2], "green/red text coverage differs");
        assert!(
            pixel[2].abs_diff(pixel[3]) <= 1,
            "white text must remain premultiplied"
        );
        if pixel[3] > 0 && pixel[3] < 255 {
            fractional_edges += 1;
        }
    }
    assert!(
        fractional_edges > 0,
        "text should have antialiased grayscale edges"
    );
}

#[test]
fn failed_bitmap_draw_ends_the_same_target_before_the_next_frame() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let target = shared
        .resources
        .borrow()
        .device
        .create_render_target(8, 8)
        .expect("create reusable render target");
    let missing = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/nonexistent-graphics-bitmap.png");
    assert!(!missing.exists(), "this test requires a missing image");
    let mut callback_error = None;
    let mut failing = |frame: &mut Frame<'_, '_>| {
        frame.clear(0, 0.0);
        frame.bitmap(
            &missing,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 8.0,
                height: 8.0,
            },
            1.0,
        )
    };
    let failed =
        target.draw(|session| draw_frame(session, &shared, 96, &mut failing, &mut callback_error));
    assert!(failed.is_err());
    assert!(callback_error.is_some());

    callback_error = None;
    let mut successful = |frame: &mut Frame<'_, '_>| {
        frame.clear(0, 0.0);
        frame.fill_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 8.0,
                height: 8.0,
            },
            0x0000_ff00,
            1.0,
        )
    };
    target
        .draw(|session| draw_frame(session, &shared, 96, &mut successful, &mut callback_error))
        .expect("the failed callback must leave BeginDraw/EndDraw balanced");
    assert!(callback_error.is_none());
    let pixels = target.read_pixels().expect("read the next frame");
    assert!(
        pixels
            .chunks_exact(4)
            .all(|pixel| pixel == [0, 255, 0, 255])
    );
}

#[test]
fn bitmap_region_uses_source_pixels_despite_embedded_image_dpi() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let fixture = BitmapFixture::new();
    let pixels = render_offscreen_using(&shared, 4, 4, 96, |frame| {
        frame.clear(0, 0.0);
        let bitmap = frame.load_bitmap(&fixture.path)?;
        assert_eq!((bitmap.width(), bitmap.height()), (4.0, 2.0));
        frame.bitmap_region(
            &fixture.path,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 4.0,
                height: 4.0,
            },
            Rect {
                x: 2.0,
                y: 0.0,
                width: 2.0,
                height: 2.0,
            },
            1.0,
        )
    })
    .expect("crop the right half using image pixels");
    // The source is red on the left and blue on the right. Sample inside the
    // selected half, away from the linear filter's boundary footprint.
    assert_eq!(pixel(&pixels, 4, 2, 2), [255, 0, 0, 255]);
}

#[test]
fn bitmap_alpha_policies_preserve_source_rgb_and_keep_device_caches_separate() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let fixture = BitmapFixture::with_alpha();
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: 3.0,
        height: 1.0,
    };
    let render_alpha = || {
        render_offscreen_using(&shared, 3, 1, 96, |frame| {
            frame.clear(0, 0.0);
            frame.bitmap(&fixture.path, bounds, 1.0)
        })
        .expect("preserve source image alpha")
    };
    let alpha = render_alpha();
    assert_eq!(pixel(&alpha, 3, 0, 0), [0, 0, 0, 0]);
    assert_pixel_near(pixel(&alpha, 3, 1, 0), [16, 52, 106, 128]);
    assert_eq!(pixel(&alpha, 3, 2, 0), [31, 103, 211, 255]);

    let opaque = render_offscreen_using(&shared, 3, 1, 96, |frame| {
        frame.clear(0, 0.0);
        frame.bitmap_opaque(&fixture.path, bounds, 1.0)
    })
    .expect("ignore source alpha without premultiplying its RGB");
    assert!(
        opaque
            .chunks_exact(4)
            .all(|pixel| pixel == [31, 103, 211, 255]),
        "opaque image drawing must preserve source RGB for every alpha value"
    );
    assert_eq!(
        render_alpha(),
        alpha,
        "the same device must retain the independent alpha-preserving cache entry"
    );
}

struct BitmapFixture {
    directory: std::path::PathBuf,
    path: std::path::PathBuf,
}

impl BitmapFixture {
    fn from_bytes(name: &str, bytes: &[u8]) -> Self {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "trafficmonitor-graphics-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&directory).expect("create image fixture directory");
        let path = directory.join(name);
        let fixture = Self { directory, path };
        std::fs::write(&fixture.path, bytes).expect("write image fixture");
        fixture
    }

    fn new() -> Self {
        // A 4x2, 24-bit BMP with a 40-byte BITMAPINFOHEADER. Four pixels occupy
        // twelve bytes, so neither scanline needs padding. 11811 pixels/metre
        // represents 300 DPI and must not rescale source-pixel crop coordinates.
        let mut bytes = vec![0_u8; 54];
        bytes[0..2].copy_from_slice(b"BM");
        bytes[2..6].copy_from_slice(&78_u32.to_le_bytes());
        bytes[10..14].copy_from_slice(&54_u32.to_le_bytes());
        bytes[14..18].copy_from_slice(&40_u32.to_le_bytes());
        bytes[18..22].copy_from_slice(&4_i32.to_le_bytes());
        bytes[22..26].copy_from_slice(&2_i32.to_le_bytes());
        bytes[26..28].copy_from_slice(&1_u16.to_le_bytes());
        bytes[28..30].copy_from_slice(&24_u16.to_le_bytes());
        bytes[34..38].copy_from_slice(&24_u32.to_le_bytes());
        bytes[38..42].copy_from_slice(&11811_i32.to_le_bytes());
        bytes[42..46].copy_from_slice(&11811_i32.to_le_bytes());
        for _ in 0..2 {
            bytes.extend_from_slice(&[0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0]);
        }
        Self::from_bytes("source-300dpi.bmp", &bytes)
    }

    fn with_alpha() -> Self {
        // This WIC/Frame fixture is a 3x1 BITMAPV5HEADER with straight BGRA,
        // explicit channel masks and sRGB. The drawing-boundary test varies
        // only alpha, from 0 to 128 to 255, while preserving the same RGB.
        let mut bytes = vec![0_u8; 138];
        bytes[0..2].copy_from_slice(b"BM");
        bytes[2..6].copy_from_slice(&150_u32.to_le_bytes());
        bytes[10..14].copy_from_slice(&138_u32.to_le_bytes());
        bytes[14..18].copy_from_slice(&124_u32.to_le_bytes());
        bytes[18..22].copy_from_slice(&3_i32.to_le_bytes());
        bytes[22..26].copy_from_slice(&1_i32.to_le_bytes());
        bytes[26..28].copy_from_slice(&1_u16.to_le_bytes());
        bytes[28..30].copy_from_slice(&32_u16.to_le_bytes());
        bytes[30..34].copy_from_slice(&3_u32.to_le_bytes()); // BI_BITFIELDS
        bytes[34..38].copy_from_slice(&12_u32.to_le_bytes());
        bytes[54..58].copy_from_slice(&0x00ff_0000_u32.to_le_bytes());
        bytes[58..62].copy_from_slice(&0x0000_ff00_u32.to_le_bytes());
        bytes[62..66].copy_from_slice(&0x0000_00ff_u32.to_le_bytes());
        bytes[66..70].copy_from_slice(&0xff00_0000_u32.to_le_bytes());
        bytes[70..74].copy_from_slice(&0x7352_4742_u32.to_le_bytes()); // LCS_sRGB
        bytes[122..126].copy_from_slice(&4_u32.to_le_bytes()); // LCS_GM_IMAGES
        for alpha in [0, 128, 255] {
            bytes.extend_from_slice(&[31, 103, 211, alpha]);
        }
        Self::from_bytes("source-alpha.bmp", &bytes)
    }
}

impl Drop for BitmapFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(&self.directory);
    }
}

#[test]
fn device_recreation_retains_device_independent_text_layouts() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    let font = Font::new("Segoe UI", 18.0, 1).expect("create DirectWrite font");
    let draw = |frame: &mut Frame<'_, '_>| {
        frame.clear(0, 0.0);
        frame.fill_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 80.0,
                height: 32.0,
            },
            0x00ff_0000,
            0.5,
        )?;
        frame.text(
            &font,
            "Rate 42",
            Rect {
                x: 0.0,
                y: 0.0,
                width: 80.0,
                height: 32.0,
            },
            TextAlign::Left,
            false,
            0x00ff_ffff,
        )
    };
    let before =
        render_offscreen_using(&shared, 120, 48, 144, draw).expect("draw before device recreation");
    shared.recover_device().expect("recreate WARP device");
    let after = render_offscreen_using(&shared, 120, 48, 144, draw)
        .expect("reuse the font on the replacement device");
    assert_eq!(before, after);
}

#[test]
fn signaled_device_notification_replaces_the_device_once() {
    use windows_graphics::core::Interface;

    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    // Retain the old COM reference so its identity cannot be recycled while
    // checking that recovery installed a genuinely different device instance.
    let before = shared.resources.borrow().device.d3d_device().clone();
    shared
        .signal_device_loss_for_test()
        .expect("signal the registered OS event");
    shared
        .poll_device_loss()
        .expect("recover from the signaled notification");
    let replacement = shared.resources.borrow().device.d3d_device().clone();
    assert_ne!(before.as_raw(), replacement.as_raw());

    shared
        .poll_device_loss()
        .expect("poll the replacement event");
    let after_idle_poll = shared.resources.borrow().device.d3d_device().clone();
    assert_eq!(replacement.as_raw(), after_idle_poll.as_raw());
}

#[test]
fn invalid_offscreen_dimensions_and_dpi_fail_before_drawing() {
    let shared = runtime::Shared::new(true).expect("create WARP graphics");
    for (width, height, dpi) in [(-1, 4, 96), (4, 0, 96), (4, 4, 0), (i32::MAX, 2, 96)] {
        let result = render_offscreen_using(&shared, width, height, dpi, |_| {
            panic!("invalid offscreen input must not start drawing")
        });
        assert!(
            result.is_err(),
            "accepted invalid {width}x{height} at {dpi} DPI"
        );
    }
}
