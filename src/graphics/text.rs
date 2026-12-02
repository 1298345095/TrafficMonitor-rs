//! Fallible DirectWrite adapter. windows-text 0.101 unwraps native failures in
//! its format/layout constructors; this boundary preserves the host's Result API.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use windows_graphics::{
    Win32::{
        Globalization::GetUserDefaultLocaleName,
        Graphics::DirectWrite::{
            DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
            DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
            DWRITE_TEXT_RANGE, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
            IDWriteTextLayout,
        },
    },
    core::PCWSTR,
};

use super::describe_error;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone)]
pub struct Font(Rc<FontData>);

#[derive(Eq, Hash, PartialEq)]
struct FontKey {
    family: String,
    size: u32,
    style: u8,
}

thread_local! {
    // Skin drawing can request its font from a value snapshot on every refresh.
    // Retain a bounded set of formats/layouts on the UI thread across those calls.
    static FONTS: RefCell<HashMap<FontKey, Rc<FontData>>> = RefCell::new(HashMap::new());
}

struct FontData {
    layouts: RefCell<HashMap<LayoutKey, IDWriteTextLayout>>,
    format: IDWriteTextFormat,
    factory: IDWriteFactory,
    style: u8,
}

#[derive(Eq, Hash, PartialEq)]
struct LayoutKey {
    text: String,
    width: u32,
    height: u32,
    alignment: TextAlign,
    ellipsis: bool,
    vertically_centered: bool,
}

impl Font {
    /// `style` uses the existing skin bits: bold=1, italic=2, underline=4,
    /// strikethrough=8. Font sizes and all returned measurements are DIPs.
    pub fn new(family: &str, size_dip: f32, style: u8) -> Result<Self, String> {
        if family.is_empty() || family.contains('\0') || !size_dip.is_finite() || size_dip <= 0.0 {
            return Err("Invalid font family or size".to_owned());
        }
        let key = FontKey { family: family.to_owned(), size: size_dip.to_bits(), style };
        if let Some(font) = FONTS.with(|fonts| fonts.borrow().get(&key).cloned()) {
            return Ok(Self(font));
        }
        let family: Vec<u16> = family.encode_utf16().chain(Some(0)).collect();
        let mut locale = [0_u16; 85];
        // SAFETY: the buffers are initialized, zero-terminated and remain live
        // until CreateTextFormat returns. DirectWrite retains its own strings.
        let (factory, format) = unsafe {
            if GetUserDefaultLocaleName(&mut locale) == 0 {
                for (target, value) in locale.iter_mut().zip("en-US".encode_utf16()) {
                    *target = value;
                }
            }
            let factory: IDWriteFactory =
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).map_err(describe_error)?;
            let format = factory
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    if style & 1 != 0 { DWRITE_FONT_WEIGHT_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL },
                    if style & 2 != 0 { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
                    DWRITE_FONT_STRETCH_NORMAL,
                    size_dip,
                    PCWSTR(locale.as_ptr()),
                )
                .map_err(describe_error)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).map_err(describe_error)?;
            (factory, format)
        };
        let font = Rc::new(FontData {
            layouts: RefCell::new(HashMap::new()),
            format,
            factory,
            style,
        });
        FONTS.with(|fonts| {
            let mut fonts = fonts.borrow_mut();
            if fonts.len() >= 32 {
                fonts.clear();
            }
            fonts.insert(key, Rc::clone(&font));
        });
        Ok(Self(font))
    }

    /// Includes trailing whitespace, which taskbar width hints intentionally use.
    pub fn measure(&self, text: &str) -> Result<(f32, f32), String> {
        let layout = self.layout(text, 1_000_000.0, 1_000_000.0, TextAlign::Left, false, false)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: layout is live and metrics points to an initialized output.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(describe_error)?;
        Ok((metrics.widthIncludingTrailingWhitespace, metrics.height))
    }

    pub(super) fn layout(
        &self,
        text: &str,
        width: f32,
        height: f32,
        alignment: TextAlign,
        ellipsis: bool,
        vertically_centered: bool,
    ) -> Result<IDWriteTextLayout, String> {
        let key = LayoutKey {
            text: text.to_owned(),
            width: width.to_bits(),
            height: height.to_bits(),
            alignment,
            ellipsis,
            vertically_centered,
        };
        if let Some(layout) = self.0.layouts.borrow().get(&key) {
            return Ok(layout.clone());
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let length = u32::try_from(wide.len()).map_err(|_| "Text is too long".to_owned())?;
        // SAFETY: DirectWrite copies the UTF-16 input. All interface references
        // come from this format's factory and remain alive throughout the calls.
        let layout = unsafe {
            let layout = self.0.factory
                .CreateTextLayout(&wide, &self.0.format, width, height)
                .map_err(describe_error)?;
            layout.SetTextAlignment(match alignment {
                TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            }).map_err(describe_error)?;
            if vertically_centered {
                layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
                    .map_err(describe_error)?;
            }
            let range = DWRITE_TEXT_RANGE { startPosition: 0, length };
            if self.0.style & 4 != 0 {
                layout.SetUnderline(true, range).map_err(describe_error)?;
            }
            if self.0.style & 8 != 0 {
                layout.SetStrikethrough(true, range).map_err(describe_error)?;
            }
            if ellipsis {
                let sign = self.0.factory.CreateEllipsisTrimmingSign(&self.0.format)
                    .map_err(describe_error)?;
                layout.SetTrimming(&DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                }, &sign).map_err(describe_error)?;
            }
            layout
        };
        let mut cache = self.0.layouts.borrow_mut();
        // Rates change continuously; keep this cache bounded over long uptimes.
        if cache.len() >= 128 {
            cache.clear();
        }
        cache.insert(key, layout.clone());
        Ok(layout)
    }
}
