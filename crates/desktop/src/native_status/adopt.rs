//! Native STATIC metadata and same-HWND adoption; no GDI glyph or bitmap rendering.
use super::{
    PROPERTY, Renderer, Snapshot, State, StatusLabel, canvas, is_installed, procedure, snapshot,
};
use std::{
    cell::{Cell, RefCell},
    rc::Weak,
};
use windows::Win32::{
    Foundation::E_NOTIMPL,
    Graphics::Gdi::{
        BS_HOLLOW, BS_SOLID, COLOR_GRAYTEXT, GetBkColor, GetDC, GetTextColor, HGDIOBJ, LOGBRUSH,
        ReleaseDC, RestoreDC, SaveDC,
    },
    UI::{
        Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{
            EnumChildWindows, GWL_EXSTYLE, GetClassNameW, GetParent, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
            WM_CTLCOLORSTATIC, WM_QUERYUISTATE, WS_BORDER, WS_EX_CLIENTEDGE, WS_EX_STATICEDGE,
        },
    },
};
use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM},
    Graphics::Gdi::{GetObjectW, GetSysColor},
    UI::{
        Shell::SetWindowSubclass,
        WindowsAndMessaging::{
            GWL_STYLE, GetWindowLongPtrW, SendMessageW, SetPropW, WS_EX_NOREDIRECTIONBITMAP,
            WS_VISIBLE,
        },
    },
};
use windows_result::{Error, Result};

const STATIC_STYLE_BITS: isize = 0xffff;
const STATIC_NOPREFIX: isize = 0x0080;
const STATIC_NOTIFY: isize = 0x0100;
const HIDE_ACCELERATOR_CUES: isize = 0x0002;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Palette {
    pub(super) background: Option<u32>,
    pub(super) text: u32,
}

pub(super) fn visible_fragments(
    hwnd: HWND,
    parent: HWND,
    bounds: RECT,
    managed: &[HWND],
) -> Result<(Vec<RECT>, usize)> {
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::MapWindowPoints,
        UI::WindowsAndMessaging::{
            BS_GROUPBOX, BS_TYPEMASK, GW_HWNDPREV, GetWindow, GetWindowRect,
        },
    };
    let mut visible = vec![bounds];
    let mut z_index = 0;
    // SAFETY: all sibling HWNDs and their geometry belong to this same UI-thread parent.
    unsafe {
        let mut sibling = GetWindow(hwnd, GW_HWNDPREV).ok();
        while let Some(window) = sibling {
            z_index += 1;
            let mut name = [0; 32];
            let count = usize::try_from(GetClassNameW(window, &mut name)).unwrap_or(0);
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            // Standard group boxes draw a border/title around controls; their interior must
            // not occlude labels. Managed labels are instead drawn in their original Z order.
            let group = String::from_utf16_lossy(&name[..count]).eq_ignore_ascii_case("BUTTON")
                && style & isize::try_from(BS_TYPEMASK).unwrap()
                    == isize::try_from(BS_GROUPBOX).unwrap();
            if style & isize::try_from(WS_VISIBLE.0).unwrap() != 0
                && !group
                && !managed.contains(&window)
            {
                let mut rect = RECT::default();
                GetWindowRect(window, &raw mut rect)?;
                let mut points = [
                    POINT {
                        x: rect.left,
                        y: rect.top,
                    },
                    POINT {
                        x: rect.right,
                        y: rect.bottom,
                    },
                ];
                MapWindowPoints(None, Some(parent), &mut points);
                let covered = RECT {
                    left: points[0].x,
                    top: points[0].y,
                    right: points[1].x,
                    bottom: points[1].y,
                };
                visible = visible
                    .into_iter()
                    .flat_map(|rect| subtract(rect, covered))
                    .collect();
            }
            sibling = GetWindow(window, GW_HWNDPREV).ok();
        }
    }
    Ok((visible, z_index))
}

fn subtract(rect: RECT, covered: RECT) -> Vec<RECT> {
    let intersection = RECT {
        left: rect.left.max(covered.left),
        top: rect.top.max(covered.top),
        right: rect.right.min(covered.right),
        bottom: rect.bottom.min(covered.bottom),
    };
    if intersection.left >= intersection.right || intersection.top >= intersection.bottom {
        return vec![rect];
    }
    [
        RECT {
            bottom: intersection.top,
            ..rect
        },
        RECT {
            top: intersection.bottom,
            ..rect
        },
        RECT {
            top: intersection.top,
            bottom: intersection.bottom,
            right: intersection.left,
            ..rect
        },
        RECT {
            top: intersection.top,
            bottom: intersection.bottom,
            left: intersection.right,
            ..rect
        },
    ]
    .into_iter()
    .filter(|rect| rect.left < rect.right && rect.top < rect.bottom)
    .collect()
}

pub(super) fn candidates(parent: HWND) -> Vec<HWND> {
    unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> windows_result::BOOL {
        // SAFETY: synchronous enumeration borrows this vector and only queries live child metadata.
        unsafe {
            let mut name = [0; 32];
            let count = usize::try_from(GetClassNameW(hwnd, &mut name)).unwrap_or(0);
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let exstyle = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let plain = style & STATIC_STYLE_BITS & !(STATIC_NOPREFIX | STATIC_NOTIFY) == 0
                && style & isize::try_from(WS_BORDER.0).unwrap() == 0
                && exstyle & isize::try_from((WS_EX_CLIENTEDGE | WS_EX_STATICEDGE).0).unwrap() == 0;
            if String::from_utf16_lossy(&name[..count]).eq_ignore_ascii_case("STATIC")
                && plain
                && !is_installed(hwnd)
                && palette(hwnd).is_ok_and(|value| value.is_some())
            {
                (*(data.0 as *mut Vec<HWND>)).push(hwnd);
            }
        }
        windows_result::BOOL(1)
    }
    let mut result = Vec::new();
    // SAFETY: the callback retains no reference to this vector after enumeration returns.
    unsafe {
        let _ = EnumChildWindows(
            Some(parent),
            Some(collect),
            LPARAM((&raw mut result) as isize),
        );
    }
    result
}

pub(super) fn palette(hwnd: HWND) -> Result<Option<Palette>> {
    // SAFETY: acquire a control DC only for the existing WM_CTLCOLORSTATIC metadata contract;
    // save/restore its state and release it before returning. No pixels are measured or drawn.
    unsafe {
        let parent = GetParent(hwnd)?;
        let dc = GetDC(Some(hwnd));
        if dc.is_invalid() {
            return Err(Error::from_thread());
        }
        let saved = SaveDC(dc);
        let brush = SendMessageW(
            parent,
            WM_CTLCOLORSTATIC,
            Some(WPARAM(dc.0 as usize)),
            Some(LPARAM(hwnd.0 as isize)),
        );
        let mut description = LOGBRUSH::default();
        let valid = GetObjectW(
            HGDIOBJ(brush.0 as *mut _),
            i32::try_from(size_of::<LOGBRUSH>()).unwrap(),
            Some((&raw mut description).cast()),
        );
        let text = if IsWindowEnabled(hwnd).as_bool() {
            GetTextColor(dc).0
        } else {
            GetSysColor(COLOR_GRAYTEXT)
        };
        let fallback_background = GetBkColor(dc).0;
        let result = if brush.0 == 0 {
            Some(Palette {
                background: Some(fallback_background),
                text,
            })
        } else if valid == 0 {
            None
        } else if description.lbStyle == BS_SOLID {
            Some(Palette {
                background: Some(description.lbColor.0),
                text,
            })
        } else if description.lbStyle == BS_HOLLOW {
            Some(Palette {
                background: None,
                text,
            })
        } else {
            None
        };
        if saved != 0 {
            let _ = RestoreDC(dc, saved);
        }
        ReleaseDC(Some(hwnd), dc);
        Ok(result)
    }
}

pub(super) fn snapshot_for_canvas(label: &StatusLabel) -> Result<Snapshot> {
    let mut result = snapshot(label.hwnd)?;
    if label.original_exstyle.is_some() {
        result.native_static = true;
        // SAFETY: standard STATIC retains its exact native prefix and accelerator-cue policy.
        unsafe {
            if GetWindowLongPtrW(label.hwnd, GWL_STYLE) & STATIC_NOPREFIX == 0 {
                result.prefix = Some(
                    SendMessageW(label.hwnd, WM_QUERYUISTATE, None, None).0 & HIDE_ACCELERATOR_CUES
                        != 0,
                );
            }
        }
    }
    Ok(result)
}

impl StatusLabel {
    pub(super) fn adopt(hwnd: HWND, canvas: Weak<canvas::State>) -> Result<Self> {
        if palette(hwnd)?.is_none() {
            return Err(Error::from_hresult(E_NOTIMPL));
        }
        // SAFETY: the caller retains this existing same-thread native STATIC throughout adoption.
        let original_exstyle = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let state = Box::new(State {
            alive: Cell::new(true),
            colors: Cell::new((0, 0)),
            renderer: RefCell::new(Renderer::new()),
            canvas: Some(canvas),
        });
        let owner = Self {
            hwnd,
            state,
            original_exstyle: Some(original_exstyle),
        };
        // SAFETY: stable Box lifetime is retained by the canvas; failure restores the original control.
        unsafe {
            SetWindowSubclass(hwnd, Some(procedure), 1, (&raw const *owner.state) as usize).ok()?;
            SetPropW(
                hwnd,
                PROPERTY,
                Some(HANDLE((&raw const *owner.state).cast_mut().cast())),
            )?;
            crate::native_metric_label::remove_buffer(hwnd);
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                original_exstyle | isize::try_from(WS_EX_NOREDIRECTIONBITMAP.0).unwrap(),
            );
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        Ok(owner)
    }
}
