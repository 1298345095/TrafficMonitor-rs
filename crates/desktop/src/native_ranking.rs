//! GPU presentation for the retained native Top 5 window, below its standard child controls.
#![allow(
    unsafe_code,
    reason = "owned window-thread DirectWrite, WIC and composition resources"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::{
    process_monitor::ProcessIdentity,
    rendering::{Apartment, Font, TextEngine, colorref, composition::Surface},
};
use std::{cell::RefCell, collections::BTreeMap};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{
                Common::D2D_RECT_F, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1Bitmap, ID2D1DeviceContext,
                ID2D1RenderTarget,
            },
            DirectWrite::{
                DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            },
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
                WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom,
            },
        },
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::WindowsAndMessaging::HICON,
    },
    core::Result,
};

#[cfg(test)]
mod tests;

const FONT_SIZE_DIP: f32 = 13.0;
const SECTION_TOPS_DIP: [f32; 2] = [76.0, 282.0];
const ROW_HEIGHT_DIP: f32 = 32.0;
const NAME_LEFT_DIP: f32 = 46.0;
const ROW_RIGHT_DIP: f32 = 610.0;
const COLUMN_GAP_DIP: f32 = 12.0;
const MAX_ROWS: usize = 5;

/// Frozen text and borrowed icon inputs for one synchronous native-window update.
pub struct Scene {
    pub background: u32,
    pub foreground: u32,
    pub state: String,
    pub status: String,
    pub sections: [Section; 2],
    pub preference_error: String,
    pub theme_error: String,
}
pub struct Section {
    pub title: String,
    pub empty: String,
    pub rows: Vec<Row>,
}
pub struct Row {
    pub identity: ProcessIdentity,
    pub name: String,
    pub rate: String,
    pub icon: HICON,
}

/// Owns the same GPU backend as the floating and taskbar displays.
pub struct Renderer {
    surface: Surface,
    painter: Painter,
}
struct Painter {
    text: TextEngine,
    icons: RefCell<Icons>,
    wic: IWICImagingFactory,
    _apartment: Apartment,
}
#[derive(Default)]
struct Icons {
    generation: u64,
    entries: BTreeMap<ProcessIdentity, Icon>,
    #[cfg(test)]
    uploads: usize,
}
struct Icon {
    handle: HICON,
    bitmap: ID2D1Bitmap,
}

impl Renderer {
    /// # Errors
    /// Returns a DirectWrite or WIC initialization failure. GPU creation is lazy.
    pub fn new() -> Result<Self> {
        let apartment = Apartment::new()?;
        // SAFETY: this owned factory and all other interfaces precede the apartment guard in Drop.
        let wic =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self {
            surface: Surface::below_children(),
            painter: Painter {
                text: TextEngine::new(Font {
                    name: "Segoe UI".into(),
                    size: FONT_SIZE_DIP,
                    bold: false,
                    italic: false,
                    underline: false,
                    strike: false,
                })?,
                icons: RefCell::new(Icons::default()),
                wic,
                _apartment: apartment,
            },
        })
    }
    /// # Safety
    /// Retain this same-thread composition HWND and every non-null scene HICON until return.
    /// # Errors
    /// Returns a native graphics failure after the shared backend's device-loss retry.
    pub unsafe fn present(
        &mut self,
        hwnd: HWND,
        size: (u32, u32),
        dpi: u32,
        scene: &Scene,
    ) -> Result<()> {
        let painter = &self.painter;
        // SAFETY: forwarded HWND and icon borrows remain valid for the complete synchronous update.
        unsafe {
            self.surface
                .render(hwnd, size, dpi, 255, |target, generation| {
                    painter.draw(target, generation, scene)
                })
        }
    }
    /// Release composition before destroying the owned HWND.
    pub fn detach(&mut self) {
        self.painter.icons.borrow_mut().entries.clear();
        self.surface.detach();
    }
}
impl Painter {
    fn label(
        &self,
        target: &ID2D1RenderTarget,
        value: &str,
        r: [f32; 4],
        align: DWRITE_TEXT_ALIGNMENT,
        color: u32,
        ellipsis: bool,
    ) -> Result<()> {
        if value.is_empty() {
            return Ok(());
        }
        let [x, y, width, height] = r;
        let layout = self.text.layout(value, width, height, align)?;
        if ellipsis {
            self.text.ellipsize(&layout)?;
        }
        TextEngine::draw_layout(
            target,
            &layout,
            D2D_RECT_F {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
            color,
        )
    }
    fn draw(&self, target: &ID2D1DeviceContext, generation: u64, scene: &Scene) -> Result<()> {
        let background = colorref(scene.background);
        // SAFETY: this is the active composition scope; the Clear color outlives the FFI call.
        unsafe {
            target.Clear(Some(&raw const background));
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        self.prepare_icons(target, generation, scene);
        let left = DWRITE_TEXT_ALIGNMENT_LEADING;
        self.label(
            target,
            &scene.state,
            [18.0, 12.0, 612.0, 25.0],
            left,
            scene.foreground,
            true,
        )?;
        self.label(
            target,
            &scene.status,
            [18.0, 40.0, 612.0, 24.0],
            left,
            scene.foreground,
            true,
        )?;
        for (section, y) in scene.sections.iter().zip(SECTION_TOPS_DIP) {
            self.draw_section(target, section, y, scene.foreground)?;
        }
        self.label(
            target,
            &scene.preference_error,
            [18.0, 548.0, 595.0, 24.0],
            left,
            scene.foreground,
            true,
        )?;
        self.label(
            target,
            &scene.theme_error,
            [18.0, 576.0, 595.0, 24.0],
            left,
            scene.foreground,
            true,
        )
    }
    fn draw_section(
        &self,
        target: &ID2D1DeviceContext,
        section: &Section,
        y: f32,
        color: u32,
    ) -> Result<()> {
        self.label(
            target,
            &section.title,
            [18.0, y, 612.0, 28.0],
            DWRITE_TEXT_ALIGNMENT_LEADING,
            color,
            false,
        )?;
        if section.rows.is_empty() {
            self.label(
                target,
                &section.empty,
                [45.0, y + 34.0, 565.0, 28.0],
                DWRITE_TEXT_ALIGNMENT_LEADING,
                color,
                false,
            )?;
        }
        for (index, row) in section.rows.iter().take(MAX_ROWS).enumerate() {
            let y = y + ROW_HEIGHT_DIP + f32::from(u16::try_from(index).unwrap()) * ROW_HEIGHT_DIP;
            self.draw_row(target, row, y, color)?;
        }
        Ok(())
    }
    fn draw_row(&self, target: &ID2D1DeviceContext, row: &Row, y: f32, color: u32) -> Result<()> {
        {
            let icons = self.icons.borrow();
            if let Some(icon) = icons.entries.get(&row.identity) {
                // SAFETY: bitmap belongs to the current Surface generation and remains borrowed through drawing.
                unsafe {
                    ID2D1RenderTarget::DrawBitmap(
                        target,
                        &icon.bitmap,
                        Some(&D2D_RECT_F {
                            left: 18.0,
                            top: y + 6.0,
                            right: 36.0,
                            bottom: y + 24.0,
                        }),
                        1.0,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
            }
        }
        let rate_width = self
            .text
            .measure(&row.rate)?
            .widthIncludingTrailingWhitespace;
        let name_right = (ROW_RIGHT_DIP - rate_width - COLUMN_GAP_DIP).max(NAME_LEFT_DIP);
        self.label(
            target,
            &row.name,
            [NAME_LEFT_DIP, y, name_right - NAME_LEFT_DIP, 30.0],
            DWRITE_TEXT_ALIGNMENT_LEADING,
            color,
            true,
        )?;
        let rate_left = (ROW_RIGHT_DIP - rate_width).max(18.0);
        self.label(
            target,
            &row.rate,
            [rate_left, y, ROW_RIGHT_DIP - rate_left, 30.0],
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            color,
            false,
        )
    }
    fn icon_bitmap(&self, target: &ID2D1RenderTarget, icon: HICON) -> Result<ID2D1Bitmap> {
        // SAFETY: the scene retains its borrowed icons through this synchronous copy into a GPU texture.
        unsafe {
            let source = self.wic.CreateBitmapFromHICON(icon)?;
            let converter = self.wic.CreateFormatConverter()?;
            converter.Initialize(
                &source,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            target.CreateBitmapFromWicBitmap(&converter, None)
        }
    }
    fn prepare_icons(&self, target: &ID2D1DeviceContext, generation: u64, scene: &Scene) {
        let target: &ID2D1RenderTarget = target;
        let mut icons = self.icons.borrow_mut();
        // A renderer has one Surface whose generation increases across every device replacement.
        if icons.generation != generation {
            icons.entries.clear();
            icons.generation = generation;
        }
        icons.entries.retain(|identity, _| {
            scene.sections.iter().any(|s| {
                s.rows
                    .iter()
                    .take(MAX_ROWS)
                    .any(|r| &r.identity == identity)
            })
        });
        for row in scene
            .sections
            .iter()
            .flat_map(|s| s.rows.iter().take(MAX_ROWS))
        {
            if icons
                .entries
                .get(&row.identity)
                .is_some_and(|old| old.handle == row.icon)
            {
                continue;
            }
            if row.icon.is_invalid() {
                icons.entries.remove(&row.identity);
                continue;
            }
            // As with the old DrawIconEx path, one unavailable icon must not suppress rate text.
            let Ok(bitmap) = self.icon_bitmap(target, row.icon) else {
                icons.entries.remove(&row.identity);
                continue;
            };
            icons.entries.insert(
                row.identity.clone(),
                Icon {
                    handle: row.icon,
                    bitmap,
                },
            );
            #[cfg(test)]
            {
                icons.uploads += 1;
            }
        }
    }
}
