//! DirectWrite text and GPU composition for the floating window and its migrated skins.
#![allow(
    unsafe_code,
    reason = "window-thread-owned Direct2D drawing and composition"
)]
use super::skin::NativeSkin;
use crate::{
    display_settings::DisplayContent,
    rendering::{Font, TextEngine, composition::Surface},
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_LEADING,
};
use windows_canvas::{ColorF, DrawingSession, Rect};
use windows_result::Result;
const BASE_DPI: f32 = 96.0;
const FONT_SIZE_DIP: f32 = 16.0;
const MIN_COLUMN_DIP: i32 = 80;
const COLUMN_PADDING_DIP: i32 = 20;
const TEXT_INSET_DIP: i32 = 10;
const TOP_INSET_DIP: i32 = 6;
pub(super) const ROW_HEIGHT_DIP: i32 = 24;
pub(super) const VERTICAL_PADDING_DIP: i32 = 12;

pub(super) struct Renderer {
    text: TextEngine,
    surface: Surface,
}
#[derive(Clone, Copy)]
pub(super) enum Scene<'a> {
    Plain(&'a DisplayContent, &'a [i32]),
    Skin(&'a NativeSkin, &'a DisplayContent),
}
impl Renderer {
    pub fn new() -> Result<Self> {
        Ok(Self {
            text: TextEngine::new(Font {
                name: "Segoe UI".into(),
                size: FONT_SIZE_DIP,
                bold: false,
                italic: false,
                underline: false,
                strike: false,
            })?,
            surface: Surface::new(),
        })
    }
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "bounded measured DIPs convert to enclosing physical pixels"
    )]
    pub fn columns(&self, content: &DisplayContent, dpi: u32) -> Result<Vec<i32>> {
        let scale = dpi as f32 / BASE_DPI;
        let mut columns =
            vec![scaled(MIN_COLUMN_DIP, dpi); content.lines().len().div_ceil(2).max(1)];
        for (i, text) in content.width_hints().iter().enumerate() {
            let width =
                (self.text.measure(text)?.widthIncludingTrailingWhitespace * scale).ceil() as i32;
            columns[i / 2] = columns[i / 2].max(width + scaled(COLUMN_PADDING_DIP, dpi));
        }
        Ok(columns)
    }
    /// # Safety
    /// The HWND must be a live composition window on this thread for the complete submission.
    pub unsafe fn present(
        &mut self,
        hwnd: HWND,
        client: RECT,
        dpi: u32,
        alpha: u8,
        scene: Scene<'_>,
    ) -> Result<()> {
        let size = (
            u32::try_from((client.right - client.left).max(0)).unwrap(),
            u32::try_from((client.bottom - client.top).max(0)).unwrap(),
        );
        if let Scene::Skin(skin, _) = scene {
            skin.pixel_size(dpi)?;
        }
        let text = &self.text;
        // SAFETY: inherited same-thread live HWND contract; inputs are immutable through submission.
        unsafe {
            self.surface
                .render(hwnd, size, dpi, alpha, |canvas, generation| match scene {
                    Scene::Plain(content, columns) => {
                        draw_scene(text, canvas, dpi, content, columns)
                    }
                    Scene::Skin(skin, content) => skin.draw_gpu(canvas, generation, content, dpi),
                })
        }
    }
    pub fn detach(&mut self) {
        self.surface.detach();
    }
    pub fn is_valid(&self) -> bool {
        self.surface.is_valid()
    }
}
#[allow(
    clippy::cast_precision_loss,
    reason = "bounded physical window coordinates become DIPs"
)]
fn draw_scene(
    text: &TextEngine,
    target: &DrawingSession<'_>,
    dpi: u32,
    content: &DisplayContent,
    columns: &[i32],
) -> Result<()> {
    let scale = dpi as f32 / BASE_DPI;
    target.clear(ColorF::WHITE);
    for (i, value) in content.lines().iter().enumerate() {
        let column = i / 2;
        let row = i32::try_from(i % 2).expect("one or two rows");
        let x: i32 = columns[..column].iter().sum();
        let bounds = Rect {
            left: (x + scaled(TEXT_INSET_DIP, dpi)) as f32 / scale,
            top: scaled(TOP_INSET_DIP + ROW_HEIGHT_DIP * row, dpi) as f32 / scale,
            right: (x + columns[column]) as f32 / scale,
            bottom: scaled(TOP_INSET_DIP + ROW_HEIGHT_DIP * (row + 1), dpi) as f32 / scale,
        };
        text.draw(
            target,
            value,
            bounds,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            0x0020_2020,
        )?;
    }
    Ok(())
}
fn scaled(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        display_settings::{DisplaySettings, MonitorItem},
        rendering::composition::test_window::Window,
    };

    fn frame(
        renderer: &mut Renderer,
        hwnd: HWND,
        content: &DisplayContent,
        dpi: u32,
    ) -> (RECT, Vec<u32>) {
        let columns = renderer.columns(content, dpi).unwrap();
        let client = RECT {
            right: columns.iter().sum(),
            bottom: scaled(ROW_HEIGHT_DIP, dpi)
                * i32::try_from(content.lines().len().clamp(1, 2)).unwrap()
                + scaled(VERTICAL_PADDING_DIP, dpi),
            ..Default::default()
        };
        renderer.surface.capture_frames();
        // SAFETY: the hidden fixture HWND and its GPU owner share this thread and lifetime.
        unsafe {
            renderer
                .present(hwnd, client, dpi, 255, Scene::Plain(content, &columns))
                .unwrap();
        }
        assert!(
            renderer
                .surface
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 255),
            "opaque scene lost alpha"
        );
        let pixels = renderer
            .surface
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| u32::from_le_bytes(*p) & 0x00ff_ffff)
            .collect();
        (client, pixels)
    }
    #[test]
    fn measured_columns_contain_actual_gpu_ink_at_multiple_dpis() {
        let window = Window::new();
        let mut renderer = Renderer::new().unwrap();
        let content = DisplaySettings::default()
            .with_items(vec![
                MonitorItem::Upload,
                MonitorItem::Download,
                MonitorItem::Cpu,
                MonitorItem::Memory,
                MonitorItem::TodayTraffic,
            ])
            .unwrap()
            .content(None)
            .with_today_traffic(Some(12_345 * 1024 * 1024));
        for dpi in [96, 144, 192] {
            let columns = renderer.columns(&content, dpi).unwrap();
            let (client, image) = frame(&mut renderer, window.0, &content, dpi);
            let pixel = |x: i32, y: i32| image[usize::try_from(y * client.right + x).unwrap()];
            for (i, _) in content.lines().iter().enumerate() {
                let column = i / 2;
                let x: i32 = columns[..column].iter().sum();
                let y = scaled(
                    TOP_INSET_DIP + ROW_HEIGHT_DIP * i32::try_from(i % 2).unwrap(),
                    dpi,
                );
                let (right, bottom) = (x + columns[column], y + scaled(ROW_HEIGHT_DIP, dpi));
                let mut ink = 0;
                for row in y..bottom {
                    for col in x..right {
                        if pixel(col, row) != 0x00ff_ffff {
                            ink += 1;
                            assert!(col >= x + scaled(TEXT_INSET_DIP, dpi));
                            assert!(
                                col < right - scaled(2, dpi),
                                "ink clipped in row {i} at {dpi} DPI"
                            );
                        }
                    }
                }
                assert!(ink > 10, "missing GPU text in row {i} at {dpi} DPI");
            }
            assert!((0..client.right).all(|x| pixel(x, 0) == 0x00ff_ffff));
            assert!((0..client.right).all(|x| pixel(x, client.bottom - 1) == 0x00ff_ffff));
        }
    }
    #[test]
    fn changed_reading_clears_previous_gpu_ink_and_recreated_device_matches_fresh_frame() {
        const MAX_CHANNEL_ROUNDING_ERROR: u8 = 1;
        let window = Window::new();
        let mut renderer = Renderer::new().unwrap();
        let long = DisplayContent::for_render_test(MonitorItem::Download, "9999.9 KiB/s");
        let short = DisplayContent::for_render_test(MonitorItem::Download, "0.0 KiB/s");
        let (_, previous) = frame(&mut renderer, window.0, &long, 144);
        let (_, updated) = frame(&mut renderer, window.0, &short, 144);
        assert_ne!(previous, updated);
        renderer.detach();
        let (_, fresh) = frame(&mut renderer, window.0, &short, 144);
        // Native glyph antialiasing can round an 8-bit channel differently on a
        // new device/atlas. A stale glyph differs by much more than one level.
        assert_eq!(updated.len(), fresh.len());
        assert!(
            updated.iter().zip(&fresh).all(|(updated, fresh)| updated
                .to_le_bytes()
                .into_iter()
                .zip(fresh.to_le_bytes())
                .all(|(a, b)| a.abs_diff(b) <= MAX_CHANNEL_ROUNDING_ERROR)),
            "stale rate text survived a GPU update or device rebuild"
        );
    }
}
