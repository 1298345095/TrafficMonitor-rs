use super::*;
use crate::rendering::composition::test_window::Window;
use windows::Win32::{
    Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP},
    UI::WindowsAndMessaging::{
        IsWindow, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, SetWindowTextW,
    },
};

pub(super) fn sample(text: &str, dpi: u32) -> Snapshot {
    let mut font = LOGFONTW {
        lfHeight: -(12 * i32::try_from(dpi).unwrap() / 96),
        lfWeight: 400,
        ..Default::default()
    };
    for (target, ch) in font.lfFaceName.iter_mut().zip("Segoe UI".encode_utf16()) {
        *target = ch;
    }
    Snapshot {
        text: text.into(),
        font,
        dpi,
        prefix: None,
        native_static: false,
    }
}
fn pixels(
    renderer: &mut Renderer,
    window: &Window,
    size: (u32, u32),
    snapshot: &Snapshot,
    colors: (u32, u32),
) -> Vec<u8> {
    // SAFETY: the hidden fixture retains its HWND and frozen inputs until after readback.
    unsafe {
        renderer.present(window.0, size, snapshot, colors).unwrap();
    }
    renderer.surface.pixels().to_vec()
}

#[test]
fn measured_wrapping_contains_gpu_glyphs_at_each_dpi_on_hardware_and_warp() {
    let paragraphs = [
        concat!(
            "Service unavailable. Basic monitoring remains available; ",
            "enable the optional collector to inspect process connections. ",
        )
        .repeat(4),
        concat!(
            "服务不可用，基础监控仍然可用。按进程查看实时速率、累计流量和连接信息。\r\n",
            "请检查采集状态。",
        )
        .repeat(4),
    ];
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new();
        // SAFETY: this hidden window outlives the explicit fixture device chain.
        renderer.surface = unsafe {
            crate::rendering::composition::Surface::with_driver(window.0, driver).unwrap()
        };
        renderer.surface.capture_frames();
        for dpi in [96, 120, 144, 168, 192] {
            for text in &paragraphs {
                let snapshot = sample(text, dpi);
                let narrow = 220 * dpi / 96;
                let wide = 550 * dpi / 96;
                let height = renderer
                    .measure(&snapshot, i32::try_from(narrow).unwrap())
                    .unwrap();
                assert!(
                    height
                        > renderer
                            .measure(&snapshot, i32::try_from(wide).unwrap())
                            .unwrap()
                );
                let height = u32::try_from(height).unwrap();
                let palette = (0x00ff_ffff, 0);
                let frame = pixels(
                    &mut renderer,
                    &window,
                    (narrow, height + 16),
                    &snapshot,
                    palette,
                );
                let visible = usize::try_from(narrow * height * 4).unwrap();
                assert!(
                    frame[..visible]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|p| p[..3] != [255; 3])
                );
                assert!(
                    frame[visible..].iter().all(|byte| *byte == 255),
                    "glyphs exceed measured height at {dpi} DPI"
                );
                let cropped = pixels(&mut renderer, &window, (narrow, height), &snapshot, palette);
                assert!(
                    cropped == frame[..visible],
                    "resizing clipped or changed glyphs at {dpi} DPI, {driver:?}"
                );
                assert!(
                    cropped == pixels(&mut renderer, &window, (narrow, height), &snapshot, palette),
                    "unchanged status must not move or flicker at {dpi} DPI"
                );
            }
        }
    }
}

#[test]
fn changed_text_palette_font_and_recreated_surface_do_not_leave_old_ink() {
    let window = Window::new();
    let mut renderer = Renderer::new();
    renderer.surface.capture_frames();
    let mut snapshot = sample(&"long status with multiple wrapped lines ".repeat(10), 96);
    pixels(
        &mut renderer,
        &window,
        (320, 240),
        &snapshot,
        (0x00ff_ffff, 0),
    );
    snapshot.text = "Ready.".into();
    let short_height = renderer.measure(&snapshot, 320).unwrap();
    let short = pixels(
        &mut renderer,
        &window,
        (320, 240),
        &snapshot,
        (0x00ff_ffff, 0),
    );
    assert!(
        short[(usize::try_from(short_height).unwrap() * 320 * 4)..]
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [255; 4])
    );
    snapshot.font.lfWeight = 700;
    snapshot.font.lfItalic = 1;
    snapshot.font.lfUnderline = 1;
    snapshot.font.lfStrikeOut = 1;
    let changed = pixels(
        &mut renderer,
        &window,
        (320, 240),
        &snapshot,
        (0x0020_2020, 0x00f0_f0f0),
    );
    assert_ne!(changed, short);
    assert_eq!(&changed[changed.len() - 4..], &[32, 32, 32, 255]);
    renderer.detach();
    assert_eq!(
        changed,
        pixels(
            &mut renderer,
            &window,
            (320, 240),
            &snapshot,
            (0x0020_2020, 0x00f0_f0f0)
        )
    );
    snapshot.text.clear();
    assert_eq!(renderer.measure(&snapshot, 320).unwrap(), 0);
    assert!(
        pixels(
            &mut renderer,
            &window,
            (320, 240),
            &snapshot,
            (0x0020_2020, 0x00f0_f0f0)
        )
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == [32, 32, 32, 255])
    );
}

#[test]
fn positive_native_cell_height_uses_directwrite_font_metrics() {
    let mut renderer = Renderer::new();
    for dpi in [96, 144, 192] {
        let mut snapshot = sample(
            "A native message font wraps into several lines at narrow widths.",
            dpi,
        );
        let em_height = renderer
            .measure(&snapshot, 200 * i32::try_from(dpi).unwrap() / 96)
            .unwrap();
        snapshot.font.lfHeight = -snapshot.font.lfHeight;
        let cell_height = renderer
            .measure(&snapshot, 200 * i32::try_from(dpi).unwrap() / 96)
            .unwrap();
        assert!(cell_height > 0 && cell_height <= em_height);
    }
}

#[test]
fn native_prefix_cues_and_long_word_clipping_are_rendered_without_changing_raw_text() {
    for driver in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
        let window = Window::new();
        let mut renderer = Renderer::new();
        // SAFETY: hidden same-thread fixture retains the exact backend until after readback.
        renderer.surface = unsafe {
            crate::rendering::composition::Surface::with_driver(window.0, driver).unwrap()
        };
        renderer.surface.capture_frames();
        let mut native = sample("保存(&S) && E&xit", 144);
        native.native_static = true;
        native.prefix = Some(true);
        let mut expected = sample("保存(S) & Exit", 144);
        expected.native_static = true;
        let palette = (0x00ff_ffff, 0);
        let hidden = pixels(&mut renderer, &window, (640, 80), &native, palette);
        assert!(hidden == pixels(&mut renderer, &window, (640, 80), &expected, palette));
        native.prefix = Some(false);
        assert!(
            hidden != pixels(&mut renderer, &window, (640, 80), &native, palette),
            "visible keyboard cues must underline their exact characters"
        );
        native.prefix = None;
        assert!(
            hidden != pixels(&mut renderer, &window, (640, 80), &native, palette),
            "SS_NOPREFIX must display literal ampersands"
        );
        assert_eq!(native.text, "保存(&S) && E&xit");
        native.text = "abcdefghijklmnopqrstuvwxyz0123456789".repeat(5);
        let native_height = renderer.measure(&native, 90).unwrap();
        native.native_static = false;
        assert!(
            native_height < renderer.measure(&native, 90).unwrap(),
            "native SS_LEFT clips a word wider than its box instead of splitting it across lines"
        );
    }
}

#[test]
fn static_text_and_font_messages_survive_without_installing_the_gdi_buffer() {
    let parent = Window::new();
    let label = StatusLabel::create(parent.0, 2801, "Waiting.").unwrap();
    let hwnd = label.hwnd();
    crate::native_ui_font::apply(parent.0).unwrap();
    crate::native_metric_label::install(hwnd).unwrap();
    assert!(is_installed(hwnd));
    // SAFETY: the fixture owns the standard STATIC and only sends synchronous copied messages.
    unsafe {
        SetWindowTextW(
            hwnd,
            w!("Longer status text to measure, while the parent is hidden."),
        )
        .unwrap();
    }
    let snapshot = snapshot(hwnd).unwrap();
    assert!(snapshot.text.starts_with("Longer status"));
    let height = label.measure_height(320).unwrap();
    assert!(height > 0);
    assert!(!label.state.renderer.borrow().surface.is_valid());
    // SAFETY: physical geometry of the hidden same-thread child; no input desktop is switched.
    unsafe {
        SetWindowPos(hwnd, None, 0, 0, 320, height, SWP_NOACTIVATE | SWP_NOZORDER).unwrap();
    }
    label.prepare_frame().unwrap();
    assert!(label.state.renderer.borrow().surface.is_valid());
    drop(label);
    // SAFETY: query a formerly owned handle without dereferencing Rust memory.
    assert!(!unsafe { IsWindow(Some(hwnd)) }.as_bool());
    assert!(!is_installed(hwnd));
    let retained = StatusLabel::create(parent.0, 2801, "Parent-owned teardown.").unwrap();
    let child = retained.hwnd();
    drop(parent);
    assert!(!retained.state.alive.get());
    assert!(!is_installed(child));
    drop(retained);
}
