//! DirectWrite measurements and Direct2D drawing for the unskinned floating view.
//! The DC target is the first migration step: the existing buffered HWND presentation remains.
#![allow(
    unsafe_code,
    reason = "thread-owned Direct2D and DirectWrite COM adapters"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use crate::display_settings::DisplayContent;
use windows::{
    Win32::{
        Foundation::{D2DERR_RECREATE_TARGET, RECT},
        Graphics::{
            Direct2D::{
                Common::{D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT},
                D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
                D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
                D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_WEIGHT_NORMAL, DWRITE_MEASURING_MODE_NATURAL,
                DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_METRICS,
                DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
                IDWriteTextFormat,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::HDC,
        },
    },
    core::{Result, w},
};

const BASE_DPI: f32 = 96.0;
const FONT_SIZE_DIP: f32 = 16.0;
const MIN_COLUMN_DIP: i32 = 80;
const COLUMN_PADDING_DIP: i32 = 20;
const TEXT_INSET_DIP: i32 = 10;
const TOP_INSET_DIP: i32 = 6;
pub(super) const ROW_HEIGHT_DIP: i32 = 24;
pub(super) const VERTICAL_PADDING_DIP: i32 = 12;
const MEASUREMENT_WIDTH_DIP: f32 = 1_000_000.0;
const BACKGROUND: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const FOREGROUND: D2D1_COLOR_F = D2D1_COLOR_F {
    r: 32.0 / 255.0,
    g: 32.0 / 255.0,
    b: 32.0 / 255.0,
    a: 1.0,
};

/// Kept on the creating UI thread, alongside the HWND owner. No COM pointers cross threads.
pub(super) struct Renderer {
    factory: ID2D1Factory,
    text_factory: IDWriteFactory,
    format: IDWriteTextFormat,
    device: Option<DeviceResources>,
}

struct DeviceResources {
    brush: ID2D1SolidColorBrush,
    target: ID2D1DCRenderTarget,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        // SAFETY: factories return owned interfaces; this single-threaded adapter owns all uses.
        unsafe {
            let factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let text_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = text_factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                FONT_SIZE_DIP,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                factory,
                text_factory,
                format,
                device: None,
            })
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "the constant 24 DIP row height is exactly representable as f32"
    )]
    fn text_width(&self, text: &str) -> Result<f32> {
        let text: Vec<_> = text.encode_utf16().collect();
        // SAFETY: input is borrowed synchronously; the layout and metrics are owned locals.
        unsafe {
            let layout = self.text_factory.CreateTextLayout(
                &text,
                &self.format,
                MEASUREMENT_WIDTH_DIP,
                ROW_HEIGHT_DIP as f32,
            )?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&raw mut metrics)?;
            Ok(metrics.widthIncludingTrailingWhitespace)
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "bounded window dimensions convert measured DIPs to enclosing physical pixels"
    )]
    pub fn columns(&self, content: &DisplayContent, dpi: u32) -> Result<Vec<i32>> {
        let scale = dpi as f32 / BASE_DPI;
        let mut columns =
            vec![scaled(MIN_COLUMN_DIP, dpi); content.lines().len().div_ceil(2).max(1)];
        for (i, text) in content.width_hints().iter().enumerate() {
            let width = (self.text_width(text)? * scale).ceil() as i32;
            columns[i / 2] = columns[i / 2].max(width + scaled(COLUMN_PADDING_DIP, dpi));
        }
        Ok(columns)
    }

    fn create_device_resources(&mut self) -> Result<()> {
        if self.device.is_none() {
            let properties = D2D1_RENDER_TARGET_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: BASE_DPI,
                dpiY: BASE_DPI,
                ..Default::default()
            };
            // SAFETY: target and brush are owned together; the brush never outlives its target.
            unsafe {
                let target = self.factory.CreateDCRenderTarget(&raw const properties)?;
                let brush = target.CreateSolidColorBrush(&FOREGROUND, None)?;
                self.device = Some(DeviceResources { brush, target });
            }
        }
        Ok(())
    }

    /// # Safety
    /// `dc` must be a live, untransformed paint/memory DC on this thread for the complete call.
    /// `client` and `columns` use physical pixels. The DC must not be used concurrently.
    pub unsafe fn paint(
        &mut self,
        dc: HDC,
        client: RECT,
        dpi: u32,
        content: &DisplayContent,
        columns: &[i32],
    ) -> Result<()> {
        // Retry one lost target in this same complete frame, before buffered presentation.
        // SAFETY: the caller supplies a live exclusive DC for this synchronous frame.
        let result = unsafe { self.paint_frame(dc, client, dpi, content, columns) };
        if result
            .as_ref()
            .is_err_and(|error| error.code() == D2DERR_RECREATE_TARGET)
        {
            // SAFETY: the caller's DC and all borrowed inputs remain live for this retry.
            unsafe { self.paint_frame(dc, client, dpi, content, columns) }
        } else {
            result
        }
    }

    #[allow(
        clippy::cast_precision_loss,
        reason = "bounded physical window coordinates become DIPs"
    )]
    unsafe fn paint_frame(
        &mut self,
        dc: HDC,
        client: RECT,
        dpi: u32,
        content: &DisplayContent,
        columns: &[i32],
    ) -> Result<()> {
        if client.right <= client.left || client.bottom <= client.top {
            return Ok(());
        }
        self.create_device_resources()?;
        let device = self.device.as_ref().expect("device resources created");
        let scale = dpi as f32 / BASE_DPI;
        // SAFETY: caller retains the DC; BindDC is renewed for each frame and complete target bounds.
        // BeginDraw/EndDraw are paired with no early returns inside the draw scope.
        let result = unsafe {
            device.target.BindDC(dc, &raw const client).and_then(|()| {
                device.target.SetDpi(dpi as f32, dpi as f32);
                device
                    .target
                    .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
                device.target.BeginDraw();
                device.target.Clear(Some(&BACKGROUND));
                for (i, text) in content.lines().iter().enumerate() {
                    let column = i / 2;
                    let row = i32::try_from(i % 2).expect("one or two rows");
                    let x: i32 = columns[..column].iter().sum();
                    let bounds = D2D_RECT_F {
                        left: (x + scaled(TEXT_INSET_DIP, dpi)) as f32 / scale,
                        top: scaled(TOP_INSET_DIP + ROW_HEIGHT_DIP * row, dpi) as f32 / scale,
                        right: (x + columns[column]) as f32 / scale,
                        bottom: scaled(TOP_INSET_DIP + ROW_HEIGHT_DIP * (row + 1), dpi) as f32
                            / scale,
                    };
                    device.target.DrawText(
                        &text.encode_utf16().collect::<Vec<_>>(),
                        &self.format,
                        &raw const bounds,
                        &device.brush,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        DWRITE_MEASURING_MODE_NATURAL,
                    );
                }
                device.target.EndDraw(None, None)
            })
        };
        if result.is_err() {
            // All target-dependent resources must be discarded together, including its brush.
            self.device = None;
        }
        result
    }
}

fn scaled(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        display_settings::{DisplaySettings, MonitorItem},
        skins::Surface,
    };
    use windows::Win32::Graphics::Gdi::GetPixel;

    fn bounds(columns: &[i32], rows: usize, dpi: u32) -> RECT {
        RECT {
            right: columns.iter().sum(),
            bottom: scaled(ROW_HEIGHT_DIP, dpi) * i32::try_from(rows.clamp(1, 2)).unwrap()
                + scaled(VERTICAL_PADDING_DIP, dpi),
            ..Default::default()
        }
    }

    fn pixels(surface: &Surface) -> Vec<u32> {
        // SAFETY: the memory DC and its DIB remain owned while synchronous pixel reads complete.
        unsafe {
            (0..surface.height)
                .flat_map(|y| (0..surface.width).map(move |x| GetPixel(surface.dc, x, y).0))
                .collect()
        }
    }

    #[test]
    fn measured_columns_contain_actual_ink_at_multiple_dpis() {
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
            let client = bounds(&columns, content.lines().len(), dpi);
            let surface = Surface::new(client.right, client.bottom).unwrap();
            // SAFETY: the fixture exclusively owns this memory DC until after EndDraw.
            unsafe {
                renderer
                    .paint(surface.dc, client, dpi, &content, &columns)
                    .unwrap();
            }
            let image = pixels(&surface);
            let pixel = |x: i32, y: i32| image[usize::try_from(y * client.right + x).unwrap()];
            assert!(image.iter().all(|p| *p != u32::MAX), "invalid DC read");
            for (i, _) in content.lines().iter().enumerate() {
                let column = i / 2;
                let x: i32 = columns[..column].iter().sum();
                let y = scaled(
                    TOP_INSET_DIP + ROW_HEIGHT_DIP * i32::try_from(i % 2).unwrap(),
                    dpi,
                );
                let right = x + columns[column];
                let bottom = y + scaled(ROW_HEIGHT_DIP, dpi);
                let mut ink = 0;
                for row in y..bottom {
                    for col in x..right {
                        if pixel(col, row) != 0x00ff_ffff {
                            ink += 1;
                            assert!(col >= x + scaled(TEXT_INSET_DIP, dpi));
                            assert!(
                                col < right - scaled(2, dpi),
                                "ink touches right edge in row {i} at {dpi} DPI"
                            );
                        }
                    }
                }
                assert!(ink > 10, "missing text row {i} at {dpi} DPI");
            }
            // A complete white background is committed, including margins outside text rows.
            assert!((0..client.right).all(|x| pixel(x, 0) == 0x00ff_ffff));
            assert!((0..client.right).all(|x| pixel(x, client.bottom - 1) == 0x00ff_ffff));
        }
    }

    #[test]
    fn changed_reading_clears_previous_ink_and_recreated_target_matches_fresh_frame() {
        let mut renderer = Renderer::new().unwrap();
        let long = DisplayContent::for_render_test(MonitorItem::Download, "9999.9 KiB/s");
        let short = DisplayContent::for_render_test(MonitorItem::Download, "0.0 KiB/s");
        let columns = renderer.columns(&long, 144).unwrap();
        assert_eq!(columns, renderer.columns(&short, 144).unwrap());
        let client = bounds(&columns, 1, 144);
        let surface = Surface::new(client.right, client.bottom).unwrap();
        // SAFETY: both frames use the fixture's live, exclusively owned memory DC.
        unsafe {
            renderer
                .paint(surface.dc, client, 144, &long, &columns)
                .unwrap();
        }
        let previous = pixels(&surface);
        // SAFETY: the prior frame ended, and the fixture retains exclusive ownership of this DC.
        unsafe {
            renderer
                .paint(surface.dc, client, 144, &short, &columns)
                .unwrap();
        }
        let updated = pixels(&surface);
        assert_ne!(previous, updated);
        renderer.device = None;
        let fresh = Surface::new(client.right, client.bottom).unwrap();
        // SAFETY: rebind the rebuilt target to a different live fixture-owned DC.
        unsafe {
            renderer
                .paint(fresh.dc, client, 144, &short, &columns)
                .unwrap();
        }
        assert_eq!(
            updated,
            pixels(&fresh),
            "old rate text must not leave residual ink"
        );
    }

    #[test]
    fn failed_draw_discards_target_and_brush_and_next_frame_recovers() {
        let mut renderer = Renderer::new().unwrap();
        let content = DisplaySettings::default().content(None);
        let columns = renderer.columns(&content, 96).unwrap();
        let client = bounds(&columns, content.lines().len(), 96);
        let surface = Surface::new(client.right, client.bottom).unwrap();
        // SAFETY: all drawing uses the fixture's live exclusive memory DC.
        unsafe {
            renderer
                .paint(surface.dc, client, 96, &content, &columns)
                .unwrap();
        }
        let expected = pixels(&surface);
        // SAFETY: deliberately start an extra drawing scope on the same thread. Direct2D reports
        // nested BeginDraw as a recoverable wrong-state HRESULT from EndDraw, not memory unsafety.
        unsafe {
            renderer.device.as_ref().unwrap().target.BeginDraw();
            assert!(
                renderer
                    .paint(surface.dc, client, 96, &content, &columns)
                    .is_err()
            );
        }
        assert!(
            renderer.device.is_none(),
            "the failed target and its brush must be discarded together"
        );
        // SAFETY: the fixture DC remains live; the next frame must allocate usable resources.
        unsafe {
            renderer
                .paint(surface.dc, client, 96, &content, &columns)
                .unwrap();
        }
        assert_eq!(expected, pixels(&surface));
    }
}
