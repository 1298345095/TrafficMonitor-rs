//! Native graphics adapters shared by the skin and taskbar renderers.
#![allow(
    unsafe_code,
    reason = "owned DirectWrite/Direct2D interfaces used on the window thread"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use windows::Win32::{
    Foundation::RPC_E_CHANGED_MODE,
    Graphics::{
        Direct2D::{
            Common::{D2D_RECT_F, D2D1_COLOR_F},
            D2D1_DRAW_TEXT_OPTIONS, D2D1_DRAW_TEXT_OPTIONS_CLIP, ID2D1Brush, ID2D1DeviceContext,
            ID2D1RenderTarget,
        },
        DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
            DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_METRICS,
            DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
            IDWriteTextFormat, IDWriteTextLayout,
        },
    },
};
use windows_canvas::{ColorF, DrawingSession, Paint};
use windows_core::Interface;
use windows_numerics::Vector2;
use windows_result::Result;
use windows_strings::{PCWSTR, w};
#[cfg(test)]
mod apartment_tests;
pub(crate) mod composition;
pub(crate) mod hit_mask;
pub(crate) mod logfont;

/// Balances only this adapter's initialization, while allowing an existing MTA.
pub(crate) struct Apartment {
    _sta: Option<windows_core::StaApartment>,
}
impl Apartment {
    pub fn new() -> Result<Self> {
        let sta = match windows_core::init_sta() {
            Ok(sta) => Some(sta),
            Err(error) if error.code() == RPC_E_CHANGED_MODE => None,
            Err(error) => return Err(error),
        };
        Ok(Self { _sta: sta })
    }
}

#[derive(Clone, Debug, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent font formatting flags match imported skin and taskbar settings"
)]
pub(crate) struct Font {
    pub name: String,
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
}
pub(crate) struct TextEngine {
    factory: IDWriteFactory,
    format: IDWriteTextFormat,
    font: Font,
}
impl TextEngine {
    pub fn new(font: Font) -> Result<Self> {
        let name: Vec<_> = font.name.encode_utf16().chain(Some(0)).collect();
        // SAFETY: strings are borrowed synchronously; all returned COM interfaces are owned.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = factory.CreateTextFormat(
                PCWSTR(name.as_ptr()),
                None,
                if font.bold {
                    DWRITE_FONT_WEIGHT_BOLD
                } else {
                    DWRITE_FONT_WEIGHT_NORMAL
                },
                if font.italic {
                    DWRITE_FONT_STYLE_ITALIC
                } else {
                    DWRITE_FONT_STYLE_NORMAL
                },
                DWRITE_FONT_STRETCH_NORMAL,
                font.size,
                w!(""),
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            Ok(Self {
                factory,
                format,
                font,
            })
        }
    }
    pub fn font(&self) -> &Font {
        &self.font
    }
    pub fn layout(
        &self,
        text: &str,
        width: f32,
        height: f32,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextLayout> {
        let wide: Vec<_> = text.encode_utf16().collect();
        // SAFETY: UTF-16 input is copied by CreateTextLayout; ranges refer to this exact input.
        unsafe {
            let layout = self.factory.CreateTextLayout(
                &wide,
                &self.format,
                width.max(0.0),
                height.max(0.0),
            )?;
            layout.SetTextAlignment(align)?;
            let range = DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: u32::try_from(wide.len()).expect("bounded display text"),
            };
            if self.font.underline {
                layout.SetUnderline(true, range)?;
            }
            if self.font.strike {
                layout.SetStrikethrough(true, range)?;
            }
            Ok(layout)
        }
    }
    pub fn measure(&self, text: &str) -> Result<DWRITE_TEXT_METRICS> {
        use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT_LEADING;
        let layout = self.layout(
            text,
            1_000_000.0,
            self.font.size * 2.0,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: writable metrics and owned live text layout.
        unsafe {
            layout.GetMetrics(&raw mut metrics)?;
        }
        Ok(metrics)
    }
    pub fn ellipsize(&self, layout: &IDWriteTextLayout) -> Result<()> {
        use windows::Win32::Graphics::DirectWrite::{
            DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
        };
        // SAFETY: the owned trimming sign retains the same format as this live layout.
        unsafe {
            let sign = self.factory.CreateEllipsisTrimmingSign(&self.format)?;
            layout.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )
        }
    }
    pub fn draw(
        &self,
        canvas: &DrawingSession<'_>,
        text: &str,
        rect: windows_canvas::Rect,
        align: DWRITE_TEXT_ALIGNMENT,
        color: u32,
    ) -> Result<()> {
        let layout = self.layout(text, rect.right - rect.left, rect.bottom - rect.top, align)?;
        let brush = canvas.create_solid_brush(canvas_color(color))?;
        Self::draw_canvas_layout(
            canvas,
            &layout,
            Vector2::new(rect.left, rect.top),
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
        Ok(())
    }
    pub fn draw_layout(
        target: &ID2D1RenderTarget,
        layout: &IDWriteTextLayout,
        rect: D2D_RECT_F,
        color: u32,
    ) -> Result<()> {
        // SAFETY: caller owns the live target's drawing scope; brush/layout remain live through draw.
        unsafe {
            let brush = target.CreateSolidColorBrush(&colorref(color), None)?;
            target.DrawTextLayout(
                Vector2::new(rect.left, rect.top),
                layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        Ok(())
    }
    /// Draws an existing fallible `DirectWrite` layout through a Canvas brush.
    /// `windows-text` constructors panic on native failures, so layout creation stays fallible.
    pub fn draw_canvas_layout(
        canvas: &DrawingSession<'_>,
        layout: &IDWriteTextLayout,
        origin: Vector2,
        brush: &impl Paint,
        options: D2D1_DRAW_TEXT_OPTIONS,
    ) {
        let brush = brush.as_raw_brush().as_interface::<ID2D1Brush>();
        // SAFETY: the borrowed context, owned brush and layout live through the synchronous draw.
        unsafe {
            canvas
                .as_interface::<ID2D1DeviceContext>()
                .DrawTextLayout(origin, layout, brush, options);
        }
    }
}
pub(crate) fn canvas_color(color: u32) -> ColorF {
    let [red, green, blue, _] = color.to_le_bytes();
    ColorF::from_rgb8(red, green, blue)
}
pub(crate) fn colorref(color: u32) -> D2D1_COLOR_F {
    let [red, green, blue, _] = color.to_le_bytes();
    D2D1_COLOR_F {
        r: f32::from(red) / 255.0,
        g: f32::from(green) / 255.0,
        b: f32::from(blue) / 255.0,
        a: 1.0,
    }
}

/// Completes `EndDraw` even when preparing one of the frame's objects fails.
pub(crate) fn draw_frame(
    target: &ID2D1RenderTarget,
    draw: impl FnOnce() -> Result<()>,
) -> Result<()> {
    // SAFETY: target is thread-owned; callers enter this helper once per complete frame.
    unsafe {
        target.BeginDraw();
    }
    let result = draw();
    // SAFETY: paired with the BeginDraw above, including a fallible draw closure.
    let completed = unsafe { target.EndDraw(None, None) };
    result.and(completed)
}
