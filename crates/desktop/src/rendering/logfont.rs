//! Fallible LOGFONT metadata conversion shared by native labels and tooltips.
use windows::Win32::{
    Foundation::E_INVALIDARG,
    Graphics::{
        DirectWrite::{
            DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
            DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, IDWriteFactory, IDWriteTextFormat,
        },
        Gdi::LOGFONTW,
    },
};
use windows_result::{Error, Result};
use windows_strings::{PCWSTR, w};

const MIN_FONT_WEIGHT: i32 = 1;
const MAX_FONT_WEIGHT: i32 = 999;

/// Resolves a physical LOGFONT cell/em height to em pixels without measuring text.
#[allow(
    clippy::cast_precision_loss,
    reason = "native font pixel heights become floating-point DirectWrite em sizes"
)]
pub(crate) fn em_height_pixels(factory: &IDWriteFactory, font: &LOGFONTW) -> Result<f32> {
    let mut size = font.lfHeight.unsigned_abs() as f32;
    // Positive heights denote a cell; negative heights already denote the em size.
    // Only metadata is bridged, without creating a GDI DC or measuring text through one.
    if font.lfHeight > 0 {
        let mut metrics = DWRITE_FONT_METRICS::default();
        // SAFETY: the copied LOGFONT and initialized metrics output remain live for these calls.
        unsafe {
            factory
                .GetGdiInterop()?
                .CreateFontFromLOGFONT(font)?
                .GetMetrics(&raw mut metrics);
        }
        let cell = f32::from(metrics.ascent) + f32::from(metrics.descent);
        if cell == 0.0 {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        size *= f32::from(metrics.designUnitsPerEm) / cell;
    }
    Ok(size)
}

/// Creates an owned format; callers supply the DIP size and retain layout/decoration policy.
pub(crate) fn text_format(
    factory: &IDWriteFactory,
    font: &LOGFONTW,
    em_size_dip: f32,
) -> Result<IDWriteTextFormat> {
    let name: Vec<_> = font
        .lfFaceName
        .iter()
        .copied()
        .take_while(|ch| *ch != 0)
        .chain(Some(0))
        .collect();
    // SAFETY: the factory copies the terminated family name and returns an owned format.
    unsafe {
        factory.CreateTextFormat(
            PCWSTR(name.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT(font.lfWeight.clamp(MIN_FONT_WEIGHT, MAX_FONT_WEIGHT)),
            if font.lfItalic != 0 {
                DWRITE_FONT_STYLE_ITALIC
            } else {
                DWRITE_FONT_STYLE_NORMAL
            },
            DWRITE_FONT_STRETCH_NORMAL,
            em_size_dip,
            w!(""),
        )
    }
}
