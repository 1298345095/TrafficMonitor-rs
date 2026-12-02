#![allow(
    unsafe_code,
    reason = "owned UI-thread Win32 font and window-subclass lifetime"
)]

//! System message fonts for native dialog controls. Skin/taskbar renderers keep their own fonts.

use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{CreateFontIndirectW, DeleteObject, HFONT},
        UI::{
            HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                EnumChildWindows, GetPropW, NONCLIENTMETRICSW, RemovePropW,
                SPI_GETNONCLIENTMETRICS, SendMessageW, SetPropW, WM_GETFONT, WM_NCDESTROY,
                WM_SETFONT,
            },
        },
    },
    core::{BOOL, w},
};

/// Apply the system message font and retained text rendering to this dialog's native children.
/// The parent owns the font until its children have been destroyed. Repeated calls at the same
/// DPI reuse it; a DPI change assigns a new font before releasing the old one.
/// # Errors
/// Returns a native font-query, allocation or subclass-installation failure.
/// # Panics
/// Panics if the fixed Win32 metrics structure cannot fit its native 32-bit size field.
pub fn apply(window: HWND) -> windows::core::Result<()> {
    // SAFETY: DPI is queried for the same live UI-owned window as the font assignment.
    apply_at_dpi(window, unsafe { GetDpiForWindow(window) })
}

/// Apply the message font for the supplied DPI and install retained native text rendering.
/// # Errors
/// Returns a native font-query, allocation or subclass-installation failure.
pub fn apply_at_dpi(window: HWND, dpi: u32) -> windows::core::Result<()> {
    // SAFETY: callers own this live dialog and its children on the current UI thread. Win32
    // copies font descriptions; the root subclass retains the assigned font through child exit.
    unsafe {
        let existing = GetPropW(window, w!("TrafficMonitor.rs.NativeUIFont"));
        let state = if existing.is_invalid() {
            let state = Box::into_raw(Box::new(Font {
                font: create_message_font(dpi)?,
                dpi,
            }));
            if !SetWindowSubclass(window, Some(lifetime), 1, state as usize).as_bool() {
                let error = windows::core::Error::from_thread();
                drop(Box::from_raw(state));
                return Err(error);
            }
            if let Err(error) = SetPropW(
                window,
                w!("TrafficMonitor.rs.NativeUIFont"),
                Some(HANDLE(state.cast())),
            ) {
                let _ = RemoveWindowSubclass(window, Some(lifetime), 1);
                drop(Box::from_raw(state));
                return Err(error);
            }
            state
        } else {
            existing.0.cast::<Font>()
        };
        let old = if (*state).dpi == dpi {
            None
        } else {
            let font = create_message_font(dpi)?;
            (*state).dpi = dpi;
            Some(std::mem::replace(&mut (*state).font, font))
        };
        let font = (*state).font;
        SendMessageW(window, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
        let _ = EnumChildWindows(Some(window), Some(assign), LPARAM(font.0 as isize));
        if let Some(old) = old {
            let _ = DeleteObject(old.into());
        }
    }
    crate::native_metric_label::install_children(window)
}

struct Font {
    font: HFONT,
    dpi: u32,
}

impl Drop for Font {
    fn drop(&mut self) {
        // SAFETY: the parent has destroyed its children before releasing this uniquely owned font.
        unsafe {
            let _ = DeleteObject(self.font.into());
        }
    }
}

/// Create the same DPI-specific system message font used by standard dialogs.
/// The caller owns the returned GDI font and releases it after controls stop using it.
/// # Errors
/// Returns a native metrics-query or font-allocation failure.
/// # Panics
/// Panics if the fixed native metrics size does not fit its 32-bit size field.
pub fn create_message_font(dpi: u32) -> windows::core::Result<HFONT> {
    let size = u32::try_from(std::mem::size_of::<NONCLIENTMETRICSW>())
        .expect("native metrics size fits u32");
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: Win32 fills the initialized metrics and copies its font description.
    unsafe {
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            size,
            Some((&raw mut metrics).cast()),
            0,
            dpi,
        )?;
        let font = CreateFontIndirectW(&raw const metrics.lfMessageFont);
        if font.is_invalid() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(font)
        }
    }
}

unsafe extern "system" fn assign(child: HWND, font: LPARAM) -> BOOL {
    // SAFETY: EnumChildWindows invokes this synchronously for live children; root owns the font.
    unsafe {
        let font = HFONT(font.0 as *mut _);
        SendMessageW(child, WM_SETFONT, Some(WPARAM(font.0 as usize)), None);
    }
    BOOL(1)
}

unsafe extern "system" fn lifetime(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: data is the uniquely owned Font installed above. WM_NCDESTROY occurs after child
    // destruction; removal prevents another release, and the native procedure finishes first.
    unsafe {
        if message == WM_GETFONT {
            return LRESULT((*(data as *const Font)).font.0 as isize);
        }
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, Some(lifetime), id);
            let _ = RemovePropW(window, w!("TrafficMonitor.rs.NativeUIFont"));
            let result = DefSubclassProc(window, message, wp, lp);
            drop(Box::from_raw(data as *mut Font));
            return result;
        }
        DefSubclassProc(window, message, wp, lp)
    }
}
