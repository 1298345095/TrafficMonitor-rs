use super::*;
use crate::native_status::is_installed;
use crate::native_status::snapshot;
use crate::rendering::composition::{Layer, Surface, test_window::Window};
use windows::Win32::{
    Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
    UI::WindowsAndMessaging::{
        GetDlgItem, GetParent, IsWindow, SW_HIDE, SW_SHOW, SetWindowTextW, ShowWindow,
    },
};
use windows_strings::w;

fn scene(dpi: u32) -> Scene {
    let scale = |v| v * i32::try_from(dpi).unwrap() / 96;
    Scene {
        size: (640 * dpi / 96, 240 * dpi / 96),
        dpi,
        colors: (0x00ff_ffff, 0),
        rows: (0..6)
            .map(|row| Row {
                palette: None,
                clips: None,
                snapshot: super::super::tests::sample(
                    &format!(
                        "监控项目 {row}: CPU 42.5% upload 104.1 KiB/s {}",
                        "more text ".repeat(8)
                    ),
                    dpi,
                ),
                bounds: RECT {
                    left: scale(20),
                    top: scale(8 + row * 36),
                    right: scale(610),
                    bottom: scale(8 + row * 36 + 26),
                },
            })
            .collect(),
    }
}
fn frame(renderer: &mut Renderer, window: &Window, scene: &Scene) -> Vec<u8> {
    // SAFETY: the hidden fixture and immutable scene remain live until the texture read completes.
    unsafe {
        renderer.present_scene(window.0, scene).unwrap();
    }
    renderer.surface.pixels().to_vec()
}

#[test]
fn six_labels_share_one_surface_and_clip_each_row_on_hardware_and_warp() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new();
        // SAFETY: the hidden HWND outlives this explicit below-children device chain.
        renderer.surface = unsafe {
            Surface::with_driver_at_layer(window.0, driver, Layer::BelowChildren).unwrap()
        };
        renderer.surface.capture_frames();
        for dpi in [96, 120, 144, 168, 192] {
            let mut scene = scene(dpi);
            let pixels = frame(&mut renderer, &window, &scene);
            let width = usize::try_from(scene.size.0).unwrap();
            let mut ink = [0; 6];
            for (index, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                let x = i32::try_from(index % width).unwrap();
                let y = i32::try_from(index / width).unwrap();
                let row = scene.rows.iter().position(|row| {
                    x >= row.bounds.left
                        && x < row.bounds.right
                        && y >= row.bounds.top
                        && y < row.bounds.bottom
                });
                if let Some(row) = row {
                    assert_eq!(pixel[3], 255);
                    ink[row] += usize::from(pixel[..3] != [255; 3]);
                } else {
                    assert!(
                        *pixel == [0; 4],
                        "glyph or background escaped its native rectangle"
                    );
                }
            }
            assert!(ink.iter().all(|count| *count > 100));
            assert!(
                pixels == frame(&mut renderer, &window, &scene),
                "same labels moved at {dpi} DPI"
            );
            scene.rows[0].snapshot.text = "Ready".into();
            scene.rows.remove(1);
            scene.colors = (0x0020_2020, 0x00ff_ffff);
            let changed = frame(&mut renderer, &window, &scene);
            let old_row = (44 * dpi / 96 * scene.size.0 + 22 * dpi / 96) as usize * 4;
            assert_eq!(
                &changed[old_row..old_row + 4],
                &[0; 4],
                "hidden row left old pixels"
            );
            renderer.detach();
            assert!(changed == frame(&mut renderer, &window, &scene));
        }
    }
}

#[test]
fn native_labels_keep_ids_fonts_visibility_and_parent_owned_teardown() {
    let parent = Window::new();
    let canvas = StatusCanvas::create(parent.0).unwrap();
    let labels: Vec<_> = (0..6)
        .map(|n| {
            canvas
                .create_label(1200 + n, "采样中", (20, 10 + i32::from(n) * 30, 600, 28))
                .unwrap()
        })
        .collect();
    crate::native_ui_font::apply(parent.0).unwrap();
    // SAFETY: only synchronous text/visibility queries to this fixture's same-thread children.
    unsafe {
        for (index, label) in labels.iter().enumerate() {
            assert_eq!(GetParent(*label).unwrap(), parent.0);
            assert_eq!(
                GetDlgItem(Some(parent.0), 1200 + i32::try_from(index).unwrap()).unwrap(),
                *label
            );
            assert!(is_installed(*label));
            assert!(snapshot(*label).unwrap().font.lfHeight != 0);
            SetWindowTextW(*label, w!("内存：42%")).unwrap();
            let _ = ShowWindow(*label, SW_HIDE);
        }
    }
    canvas.prepare_frame().unwrap();
    assert!(!canvas.state.renderer.borrow().surface.is_valid());
    // SAFETY: showing the child does not show its hidden fixture parent.
    unsafe {
        let _ = ShowWindow(labels[0], SW_SHOW);
    }
    canvas.prepare_frame().unwrap();
    assert!(canvas.state.renderer.borrow().surface.is_valid());
    assert_eq!(canvas.state.last.borrow().as_ref().unwrap().rows.len(), 1);
    canvas.state.renderer.borrow_mut().detach();
    canvas.prepare_frame().unwrap();
    assert!(
        canvas.state.renderer.borrow().surface.is_valid(),
        "an unchanged cached scene must recreate its detached surface"
    );
    // Every label's own renderer remains lazy: the group owns the only GPU surface.
    assert!(
        canvas.state.labels.borrow().iter().all(|label| !label
            .state
            .renderer
            .borrow()
            .surface
            .is_valid())
    );
    // SAFETY: hiding the last label must detach the old frame, not retain its ink.
    unsafe {
        let _ = ShowWindow(labels[0], SW_HIDE);
    }
    canvas.prepare_frame().unwrap();
    assert!(!canvas.state.renderer.borrow().surface.is_valid());
    drop(parent);
    assert!(!canvas.state.alive.get());
    assert!(
        labels
            .iter()
            .all(|label| !unsafe { IsWindow(Some(*label)) }.as_bool())
    );
    drop(canvas);
}

#[test]
fn dropping_canvas_destroys_labels_but_keeps_its_parent() {
    let parent = Window::new();
    let canvas = StatusCanvas::create(parent.0).unwrap();
    let child = canvas.create_label(1201, "CPU", (20, 20, 600, 28)).unwrap();
    canvas.prepare_frame().unwrap();
    drop(canvas);
    // SAFETY: read-only handle queries after the group removed its parent subclass and children.
    unsafe {
        assert!(IsWindow(Some(parent.0)).as_bool());
        assert!(!IsWindow(Some(child)).as_bool());
    }
}
