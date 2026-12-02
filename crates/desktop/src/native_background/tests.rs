use super::*;
use crate::rendering::composition::{Layer, test_window::Window};
use windows::{
    Win32::{
        Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
        UI::WindowsAndMessaging::{CreateWindowExW, WINDOW_EX_STYLE, WS_EX_NOACTIVATE, WS_POPUP},
    },
    core::w,
};

fn window() -> Window {
    // SAFETY: hidden same-thread parent retains normal system redirection for native children.
    Window(unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("hidden background fixture"),
            WS_POPUP,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap()
    })
}

#[test]
fn opaque_background_covers_the_full_texture_and_reuses_stable_frames_at_each_dpi() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = window();
        let mut renderer = Renderer {
            // SAFETY: renderer is dropped before this hidden fixture HWND.
            surface: unsafe {
                Surface::with_driver_at_layer(window.0, driver, Layer::BelowChildren).unwrap()
            },
            ..Renderer::default()
        };
        renderer.surface.capture_frames();
        for dpi in [96, 120, 144, 168, 192] {
            for color in [
                0x0000_0000,
                0x00ff_ffff,
                0x0020_2020,
                0x00f9_f9f9,
                0x0000_ff80,
            ] {
                let size = (80 * dpi / 96, 60 * dpi / 96);
                // SAFETY: every frame retains the same hidden HWND and scalar scene through readback.
                unsafe {
                    assert!(renderer.present(window.0, size, dpi, color).unwrap());
                    let [red, green, blue, _] = color.to_le_bytes();
                    let expected = [blue, green, red, 255];
                    assert_eq!(
                        renderer.surface.pixels().len(),
                        usize::try_from(size.0 * size.1 * 4).unwrap()
                    );
                    assert!(
                        renderer
                            .surface
                            .pixels()
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|pixel| *pixel == expected),
                        "full opaque clear {driver:?} {dpi} {color:x}"
                    );
                    assert!(
                        !renderer.present(window.0, size, dpi, color).unwrap(),
                        "unchanged sampling must retain the frame"
                    );
                    assert!(
                        !renderer.present(window.0, (0, 0), dpi, color).unwrap(),
                        "minimizing does not submit an empty surface"
                    );
                    assert!(
                        !renderer.present(window.0, size, dpi, color).unwrap(),
                        "empty size does not invalidate a retained frame"
                    );
                    let smaller = (size.0 / 2, size.1 / 2);
                    assert!(renderer.present(window.0, smaller, dpi, color).unwrap());
                    assert_eq!(
                        renderer.surface.pixels().len(),
                        usize::try_from(smaller.0 * smaller.1 * 4).unwrap()
                    );
                }
            }
        }
        renderer.detach();
        assert!(!renderer.surface.is_valid());
        // SAFETY: recreate on the same live fixture with the selected driver.
        renderer.surface = unsafe {
            Surface::with_driver_at_layer(window.0, driver, Layer::BelowChildren).unwrap()
        };
        renderer.surface.capture_frames();
        // SAFETY: the hidden HWND outlives this recreated background target.
        unsafe {
            assert!(renderer.present(window.0, (100, 80), 96, 0).unwrap());
        }
        assert!(
            renderer
                .surface
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| *pixel == [0, 0, 0, 255])
        );
    }
}

#[test]
fn background_target_coexists_with_the_upper_label_target_and_releases_its_own_layer() {
    let window = window();
    let mut renderer = Renderer::default();
    let mut upper = Surface::new();
    // SAFETY: both composition layers retain the same hidden HWND on this thread.
    unsafe {
        renderer
            .present(window.0, (100, 80), 96, 0x0020_2020)
            .unwrap();
        upper
            .render(window.0, (100, 80), 96, 255, |target, _| {
                let clear = windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F::default();
                target.Clear(Some(&raw const clear));
                Ok(())
            })
            .unwrap();
        renderer.detach();
        assert!(
            upper.is_valid(),
            "releasing the background keeps upper label resources live"
        );
        renderer
            .present(window.0, (100, 80), 96, 0x00f9_f9f9)
            .unwrap();
    }
    assert!(upper.is_valid());
}
