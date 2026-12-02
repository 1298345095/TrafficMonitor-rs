use super::*;
use windows_canvas::{ColorF, DrawingSession};

#[test]
fn canvas_transforms_and_nested_clips_preserve_surface_local_coordinates_at_each_dpi() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = test_window::Window::new();
        let apartment = Apartment::new().unwrap();
        let d3d = create_device(driver).unwrap();
        // SAFETY: the fixture retains its hidden HWND until after the graphics resources.
        let mut resources = unsafe {
            Resources::from_device(
                window.0,
                (40, 24),
                d3d,
                driver == D3D_DRIVER_TYPE_HARDWARE,
                apartment,
                Layer::AboveChildren,
            )
            .unwrap()
        };
        for dpi in [96, 120, 144, 192] {
            let width = 40 * dpi / 96;
            resources.resize((width, 24 * dpi / 96)).unwrap();
            let output = resources
                .draw(
                    dpi,
                    |canvas| {
                        canvas.clear(ColorF::BLACK);
                        let red = canvas.create_solid_brush(ColorF::RED)?;
                        canvas.with_transform(&Matrix3x2::translation(4.0, 4.0), || {
                            canvas.fill_rect(&Rect::from_xywh(0.0, 0.0, 8.0, 8.0), &red);
                        });
                        assert_eq!(canvas.transform(), Matrix3x2::translation(0.0, 0.0));
                        canvas.with_clip(&Rect::from_xywh(24.0, 12.0, 8.0, 8.0), || {
                            canvas.clear(ColorF::GREEN);
                        });
                        let blue = canvas.create_solid_brush(ColorF::BLUE)?;
                        canvas.fill_rect(&Rect::from_xywh(0.0, 0.0, 2.0, 2.0), &blue);
                        Ok(())
                    },
                    true,
                )
                .unwrap();
            let pixel = |x, y| {
                let offset = usize::try_from(((y * dpi / 96) * width + x * dpi / 96) * 4).unwrap();
                &output.pixels[offset..offset + 4]
            };
            assert_eq!(pixel(1, 1), [255, 0, 0, 255], "clip restoration: dpi={dpi}");
            assert_eq!(pixel(8, 8), [0, 0, 255, 255], "local transform: dpi={dpi}");
            assert_eq!(pixel(28, 16), [0, 255, 0, 255], "nested clip: dpi={dpi}");
            assert_eq!(pixel(38, 22), [0, 0, 0, 255], "outside clip: dpi={dpi}");
        }
    }
}

#[test]
fn hardware_and_warp_surfaces_preserve_premultiplied_alpha_and_commit_opacity() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = test_window::Window::new();
        let apartment = Apartment::new().unwrap();
        let d3d = create_device(driver).unwrap();
        // SAFETY: the hidden HWND and its device chain stay on this fixture thread.
        let resources = unsafe {
            Resources::from_device(
                window.0,
                (32, 16),
                d3d,
                driver == D3D_DRIVER_TYPE_HARDWARE,
                apartment,
                Layer::AboveChildren,
            )
            .unwrap()
        };
        assert_eq!(resources.hardware, driver == D3D_DRIVER_TYPE_HARDWARE);
        for alpha in [255, 204, 153, 102] {
            let output = resources
                .draw(
                    96,
                    |canvas| {
                        canvas.clear(ColorF::new(1.0, 0.0, 0.0, 0.5));
                        Ok(())
                    },
                    true,
                )
                .unwrap();
            assert!(output.pixels.as_chunks::<4>().0.iter().all(|p| p[0] == 0
                && p[1] == 0
                && (127..=128).contains(&p[2])
                && (127..=128).contains(&p[3])));
            resources.commit(alpha).unwrap();
        }
        // A failed scene must still balance BeginDraw, so the same surface can be updated again.
        assert!(
            resources
                .draw(
                    96,
                    |_| Err(Error::new(E_FAIL, "fixture scene failure")),
                    false
                )
                .is_err()
        );
        resources.draw(96, |_| Ok(()), false).unwrap();
    }
}

#[test]
fn png_skin_keeps_premultiplied_alpha_and_input_coverage_on_hardware_and_warp() {
    use crate::{
        display_settings::DisplaySettings,
        skins::{LegacySkin, SkinSettings, direct2d},
    };
    let model = LegacySkin::read(std::path::Path::new("tests/fixtures/skins/xml_test")).unwrap();
    let renderer = direct2d::Renderer::new(&model).unwrap();
    let settings = SkinSettings::default();
    let content = DisplaySettings::default().content(None);
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = test_window::Window::new();
        let apartment = Apartment::new().unwrap();
        let d3d = create_device(driver).unwrap();
        // SAFETY: every resource is retained on this thread and released before the hidden HWND.
        let mut resources = unsafe {
            Resources::from_device(
                window.0,
                (232, 50),
                d3d,
                driver == D3D_DRIVER_TYPE_HARDWARE,
                apartment,
                Layer::AboveChildren,
            )
            .unwrap()
        };
        for dpi in [96, 144, 192] {
            let size = direct2d::pixel_size(&model, &settings, dpi).unwrap();
            resources
                .resize((
                    u32::try_from(size.0).unwrap(),
                    u32::try_from(size.1).unwrap(),
                ))
                .unwrap();
            let output = resources
                .draw(
                    dpi,
                    |canvas| {
                        renderer.draw_gpu(
                            canvas.as_interface::<ID2D1DeviceContext>(),
                            1,
                            &model,
                            &settings,
                            &content,
                            dpi,
                        )
                    },
                    true,
                )
                .unwrap();
            let mask = renderer.hit_mask(&model, &settings, &content, dpi).unwrap();
            assert!(
                output
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[..3].iter().all(|v| *v <= p[3]))
            );
            assert!(output.pixels.as_chunks::<4>().0.iter().any(|p| p[3] == 204));
            assert!(
                output
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(&mask.pixels)
                    .all(|(p, hit)| p[3] == 0 || *hit != 0),
                "driver={driver:?}, dpi={dpi}"
            );
            resources.commit(153).unwrap();
        }
    }
}

#[test]
fn failed_gpu_scene_discards_the_chain_and_next_frame_recreates_it() {
    let window = test_window::Window::new();
    let mut surface = Surface::new();
    surface.capture_frames();
    let fail = std::cell::Cell::new(false);
    let draw = |canvas: &DrawingSession<'_>, _| {
        if fail.get() {
            return Err(Error::new(E_FAIL, "fixture draw failure"));
        }
        canvas.clear(ColorF::rgb(0.2, 0.4, 0.6));
        Ok(())
    };
    // SAFETY: this test retains the hidden HWND until after Surface is destroyed.
    unsafe {
        surface.render(window.0, (40, 20), 96, 255, draw).unwrap();
    }
    let expected = surface.pixels().to_vec();
    assert!(surface.is_valid());
    let generation = surface.generation;
    fail.set(true);
    // SAFETY: the same fixture-owned HWND remains live during this intentionally failed update.
    unsafe {
        assert!(surface.render(window.0, (40, 20), 96, 255, draw).is_err());
    }
    assert!(surface.resources.is_none());
    assert!(!surface.is_valid());
    fail.set(false);
    // SAFETY: new resources are attached to the same live hidden HWND.
    unsafe {
        surface.render(window.0, (40, 20), 144, 153, draw).unwrap();
    }
    assert!(surface.generation > generation);
    assert_eq!(expected, surface.pixels());
}

#[test]
fn device_loss_hresult_recreates_and_retries_once() {
    let window = test_window::Window::new();
    let mut surface = Surface::new();
    surface.capture_frames();
    let calls = std::cell::Cell::new(0);
    // SAFETY: hidden fixture HWND is retained through the complete retry sequence.
    unsafe {
        surface
            .render(window.0, (20, 10), 96, 255, |canvas, _| {
                calls.set(calls.get() + 1);
                if calls.get() == 1 {
                    return Err(Error::from_hresult(D2DERR_RECREATE_TARGET));
                }
                canvas.clear(ColorF::GREEN);
                Ok(())
            })
            .unwrap();
    }
    assert_eq!(calls.get(), 2);
    assert_eq!(surface.generation, 2);
    assert!(
        surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 255, 0, 255])
    );
    calls.set(0);
    // SAFETY: the same HWND remains live while the fixture repeatedly reports device removal.
    let result = unsafe {
        surface.render(window.0, (20, 10), 96, 255, |_, _| {
            calls.set(calls.get() + 1);
            Err(Error::from_hresult(DXGI_ERROR_DEVICE_REMOVED))
        })
    };
    assert!(result.is_err());
    assert_eq!(
        calls.get(),
        2,
        "persistent device loss must not spin in an unbounded retry loop"
    );
    assert!(surface.resources.is_none());
}
