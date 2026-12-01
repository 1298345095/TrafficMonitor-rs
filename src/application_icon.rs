//! The upstream multi-resolution icon, embedded in each Windows executable.
#![allow(
    unsafe_code,
    reason = "module resources and per-window icon ownership on the HWND thread"
)]
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                DestroyIcon, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadIconW,
                LoadImageW, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, SendMessageW,
                WM_DPICHANGED, WM_NCDESTROY, WM_SETICON,
            },
        },
    },
    core::{Error, PCWSTR, Result},
};

// Matches the application icon group in app.rc. MAKEINTRESOURCE stores this ID in a pointer value.
pub const RESOURCE_ID: u16 = 1;
const ICON_POLICY: usize = 1;

struct WindowIcons([HICON; 2]);
impl WindowIcons {
    fn load(dpi: u32) -> Result<Self> {
        let mut icons = Self([HICON::default(); 2]);
        // SAFETY: all identifiers are module-owned resources. Without LR_SHARED, each
        // requested DPI/size receives its own icon rather than the first cached size.
        unsafe {
            let module = HINSTANCE(GetModuleHandleW(None)?.0);
            for (icon, (width, height)) in icons
                .0
                .iter_mut()
                .zip([(SM_CXICON, SM_CYICON), (SM_CXSMICON, SM_CYSMICON)])
            {
                *icon = HICON(
                    LoadImageW(
                        Some(module),
                        PCWSTR(usize::from(RESOURCE_ID) as *const u16),
                        IMAGE_ICON,
                        GetSystemMetricsForDpi(width, dpi),
                        GetSystemMetricsForDpi(height, dpi),
                        LR_DEFAULTCOLOR,
                    )?
                    .0,
                );
            }
        }
        Ok(icons)
    }
    unsafe fn assign(window: HWND, icons: [HICON; 2]) {
        // SAFETY: caller owns the live window and retains these icons while it uses them.
        unsafe {
            for (icon, kind) in icons.into_iter().zip([ICON_BIG, ICON_SMALL]) {
                SendMessageW(
                    window,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}
impl Drop for WindowIcons {
    fn drop(&mut self) {
        for icon in self.0 {
            if !icon.is_invalid() {
                // SAFETY: LoadImageW returned this non-shared icon; this is its sole owner.
                let _ = unsafe { DestroyIcon(icon) };
            }
        }
    }
}

/// Loads the shared application icon for a native window class.
/// # Errors
/// Returns a module/resource loading error.
pub fn load() -> Result<HICON> {
    // SAFETY: the resource identifier is an integer, not a dereferenced pointer. The icon is
    // shared by the process module and stays valid until process exit; callers must not destroy it.
    unsafe {
        LoadIconW(
            Some(HINSTANCE(GetModuleHandleW(None)?.0)),
            PCWSTR(usize::from(RESOURCE_ID) as *const u16),
        )
    }
}

/// Installs both title-bar/Alt-Tab icon sizes and follows the window's DPI changes.
/// # Safety
/// Call once during creation of a live window owned by the calling thread.
/// # Errors
/// Returns a module/resource loading error.
pub unsafe fn install(window: HWND) -> Result<()> {
    // SAFETY: caller owns this live HWND. The subclass owns the Box until NCDESTROY;
    // failed installation retains normal RAII cleanup. Callers install once in window creation.
    unsafe {
        let icons = Box::new(WindowIcons::load(GetDpiForWindow(window))?);
        if !SetWindowSubclass(
            window,
            Some(icon_policy),
            ICON_POLICY,
            (&raw const *icons) as usize,
        )
        .as_bool()
        {
            return Err(Error::from_thread());
        }
        let icons = Box::into_raw(icons);
        WindowIcons::assign(window, (*icons).0);
    }
    Ok(())
}

unsafe extern "system" fn icon_policy(
    window: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _: usize,
    data: usize,
) -> windows::Win32::Foundation::LRESULT {
    // SAFETY: common controls calls on the HWND thread with our installed Box, which
    // remains live until the final NCDESTROY forwarding has completed.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, Some(icon_policy), ICON_POLICY);
            let result = DefSubclassProc(window, message, wp, lp);
            drop(Box::from_raw(data as *mut WindowIcons));
            return result;
        }
        if message == WM_DPICHANGED {
            let dpi = u32::try_from(wp.0 & usize::from(u16::MAX)).expect("DPI low word fits DWORD");
            match WindowIcons::load(dpi) {
                Ok(icons) => {
                    let old = std::mem::replace(&mut *(data as *mut WindowIcons), icons);
                    WindowIcons::assign(window, (*(data as *mut WindowIcons)).0);
                    drop(old);
                }
                Err(error) => {
                    tracing::warn!(target: "application_icon", %error, dpi, "retained previous window icons after DPI change");
                }
            }
        }
        DefSubclassProc(window, message, wp, lp)
    }
}
