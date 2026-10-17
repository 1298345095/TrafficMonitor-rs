#![allow(
    unsafe_code,
    reason = "UI-thread-owned BMP handles are selected and restored synchronously"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use crate::{
    display_settings::DisplayContent,
    skins::{LegacySkin, SkinSettings},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::Gdi::{
            CreateCompatibleDC, DT_CENTER, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC,
            DeleteObject, DrawTextW, GetTextExtentPoint32W, HALFTONE, HBITMAP, HDC, SRCCOPY,
            SelectObject, SetBrushOrgEx, SetStretchBltMode, SetTextColor, StretchBlt,
        },
        UI::WindowsAndMessaging::{IMAGE_BITMAP, LR_CREATEDIBSECTION, LR_LOADFROMFILE, LoadImageW},
    },
    core::PCWSTR,
};

pub(super) struct NativeSkin {
    pub model: LegacySkin,
    pub settings: SkinSettings,
    large: Bitmap,
    small: Bitmap,
    mask_large: Option<Bitmap>,
    mask_small: Option<Bitmap>,
}
struct Bitmap {
    handle: HBITMAP,
    width: i32,
    height: i32,
}
impl Bitmap {
    fn load(path: &std::path::Path) -> windows::core::Result<Self> {
        use windows::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
        let path: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: LoadImage copies a live nul-terminated path; the returned handle is owned here.
        let handle = unsafe {
            LoadImageW(
                None,
                PCWSTR(path.as_ptr()),
                IMAGE_BITMAP,
                0,
                0,
                LR_LOADFROMFILE | LR_CREATEDIBSECTION,
            )?
        };
        let handle = HBITMAP(handle.0);
        let mut bitmap = BITMAP::default();
        // SAFETY: the output is a correctly sized BITMAP and the live handle identifies a bitmap.
        if unsafe {
            GetObjectW(
                handle.into(),
                i32::try_from(std::mem::size_of::<BITMAP>()).expect("BITMAP fits"),
                Some((&raw mut bitmap).cast()),
            )
        } == 0
        {
            unsafe {
                let _ = DeleteObject(handle.into());
            }
            return Err(windows::core::Error::from_thread());
        }
        Ok(Self {
            handle,
            width: bitmap.bmWidth,
            height: bitmap.bmHeight,
        })
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: every paint restores the previous selection before returning.
        unsafe {
            let _ = DeleteObject(self.handle.into());
        }
    }
}
impl NativeSkin {
    pub fn load(model: LegacySkin, settings: SkinSettings) -> windows::core::Result<Self> {
        Ok(Self {
            large: Bitmap::load(&model.background_large)?,
            small: Bitmap::load(&model.background_small)?,
            mask_large: Bitmap::load(&model.directory.join("background_mask_l.bmp")).ok(),
            mask_small: Bitmap::load(&model.directory.join("background_mask.bmp")).ok(),
            model,
            settings,
        })
    }
    #[allow(
        clippy::too_many_lines,
        reason = "mask DC selections and ownership transfer are paired in one scope"
    )]
    pub fn region(
        &self,
        hwnd: windows::Win32::Foundation::HWND,
        dpi: u32,
    ) -> windows::core::Result<()> {
        use windows::Win32::Graphics::Gdi::{
            CombineRgn, CreateCompatibleBitmap, CreateRectRgn, GetDC, GetPixel, GetRgnBox,
            NULLREGION, RGN_OR, ReleaseDC, SetWindowRgn,
        };
        let layout = self.model.layout(self.settings.large);
        let scale = |n: i32| n * i32::try_from(dpi).unwrap_or(96) / 96;
        let (width, height) = (scale(layout.width), scale(layout.height));
        let mask = if self.settings.large {
            &self.mask_large
        } else {
            &self.mask_small
        };
        // SAFETY: all DCs, temporary selections, bitmaps and regions are paired on the UI thread.
        // SetWindowRgn transfers a successful region to Windows; failure retains ownership here.
        unsafe {
            let region = CreateRectRgn(
                0,
                0,
                if mask.is_some() { 0 } else { width },
                if mask.is_some() { 0 } else { height },
            );
            if region.is_invalid() {
                return Err(windows::core::Error::from_thread());
            }
            if let Some(mask) = mask {
                let dc = GetDC(Some(hwnd));
                let source = CreateCompatibleDC(Some(dc));
                let target = CreateCompatibleDC(Some(dc));
                let scaled = CreateCompatibleBitmap(dc, width, height);
                if dc.is_invalid()
                    || source.is_invalid()
                    || target.is_invalid()
                    || scaled.is_invalid()
                {
                    let _ = DeleteDC(source);
                    let _ = DeleteDC(target);
                    let _ = DeleteObject(scaled.into());
                    ReleaseDC(Some(hwnd), dc);
                    let _ = DeleteObject(region.into());
                    return Err(windows::core::Error::from_thread());
                }
                let previous_source = SelectObject(source, mask.handle.into());
                let previous_target = SelectObject(target, scaled.into());
                SetStretchBltMode(target, HALFTONE);
                let _ = SetBrushOrgEx(target, 0, 0, None);
                let stretched = StretchBlt(
                    target,
                    0,
                    0,
                    width,
                    height,
                    Some(source),
                    0,
                    0,
                    mask.width,
                    mask.height,
                    SRCCOPY,
                );
                if stretched.as_bool() {
                    let opaque = |x, y| {
                        let color = GetPixel(target, x, y).0;
                        ((color & 255) + ((color >> 8) & 255) + ((color >> 16) & 255)) / 3 > 128
                    };
                    for y in 0..height {
                        let mut x = 0;
                        while x < width {
                            while x < width && !opaque(x, y) {
                                x += 1;
                            }
                            let left = x;
                            while x < width && opaque(x, y) {
                                x += 1;
                            }
                            if left < x {
                                let run = CreateRectRgn(left, y, x, y + 1);
                                CombineRgn(Some(region), Some(region), Some(run), RGN_OR);
                                let _ = DeleteObject(run.into());
                            }
                        }
                    }
                }
                SelectObject(source, previous_source);
                SelectObject(target, previous_target);
                let _ = DeleteObject(scaled.into());
                let _ = DeleteDC(source);
                let _ = DeleteDC(target);
                ReleaseDC(Some(hwnd), dc);
                let mut bounds = RECT::default();
                if !stretched.as_bool() || GetRgnBox(region, &raw mut bounds) == NULLREGION {
                    let _ = DeleteObject(region.into());
                    let fallback = CreateRectRgn(0, 0, width, height);
                    if SetWindowRgn(hwnd, Some(fallback), true) == 0 {
                        let _ = DeleteObject(fallback.into());
                        return Err(windows::core::Error::from_thread());
                    }
                    return Ok(());
                }
            }
            if SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(region.into());
                return Err(windows::core::Error::from_thread());
            }
        }
        Ok(())
    }
    pub fn paint(&self, dc: HDC, content: &DisplayContent, dpi: u32) {
        let scale = |n: i32| n * i32::try_from(dpi).unwrap_or(96) / 96;
        let layout = self.model.layout(self.settings.large);
        let bitmap = if self.settings.large {
            &self.large
        } else {
            &self.small
        };
        // SAFETY: borrowed target DC is valid for paint; memory DC, selection and deletion are paired.
        unsafe {
            let memory = CreateCompatibleDC(Some(dc));
            if !memory.is_invalid() {
                let previous = SelectObject(memory, bitmap.handle.into());
                SetStretchBltMode(dc, HALFTONE);
                let _ = SetBrushOrgEx(dc, 0, 0, None);
                let _ = StretchBlt(
                    dc,
                    0,
                    0,
                    scale(layout.width),
                    scale(layout.height),
                    Some(memory),
                    0,
                    0,
                    bitmap.width,
                    bitmap.height,
                    SRCCOPY,
                );
                SelectObject(memory, previous);
                let _ = DeleteDC(memory);
            }
            for item in self.model.text(content, &self.settings) {
                let p = item.placement;
                let mut rect = RECT {
                    left: scale(p.x),
                    top: scale(p.y),
                    right: scale(p.x) + scale(p.width),
                    bottom: scale(p.y) + scale(self.model.text_height),
                };
                SetTextColor(dc, COLORREF(item.color));
                let text = format!("{}{}", item.label, item.value);
                let mut bounds = windows::Win32::Foundation::SIZE::default();
                let _ = GetTextExtentPoint32W(
                    dc,
                    &text.encode_utf16().collect::<Vec<_>>(),
                    &raw mut bounds,
                );
                if p.align == 3 && bounds.cx < rect.right - rect.left {
                    DrawTextW(
                        dc,
                        &mut item.label.encode_utf16().collect::<Vec<_>>(),
                        &raw mut rect,
                        DT_SINGLELINE | DT_VCENTER | DT_LEFT,
                    );
                    DrawTextW(
                        dc,
                        &mut item.value.encode_utf16().collect::<Vec<_>>(),
                        &raw mut rect,
                        DT_SINGLELINE | DT_VCENTER | DT_RIGHT,
                    );
                } else {
                    DrawTextW(
                        dc,
                        &mut text.encode_utf16().collect::<Vec<_>>(),
                        &raw mut rect,
                        DT_SINGLELINE
                            | DT_VCENTER
                            | match p.align {
                                1 => DT_RIGHT,
                                2 => DT_CENTER,
                                _ => DT_LEFT,
                            },
                    );
                }
            }
        }
    }
}
use std::os::windows::ffi::OsStrExt;
