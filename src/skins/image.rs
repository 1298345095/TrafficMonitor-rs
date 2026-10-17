#![allow(
    unsafe_code,
    reason = "owned GDI+ images are decoded and disposed on the calling UI thread"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::GdiPlus::{
            GdipDisposeImage, GdipGetImageHeight, GdipGetImageWidth, GdipLoadImageFromFile,
            GdiplusShutdown, GdiplusStartup, GdiplusStartupInput, GpImage, Ok as GdiOk, Status,
        },
    },
    core::{Error, PCWSTR},
};

pub(crate) fn check(status: Status) -> windows::core::Result<()> {
    if status == GdiOk {
        std::result::Result::Ok(())
    } else {
        Err(Error::new(E_FAIL, format!("GDI+ status {}", status.0)))
    }
}
struct Runtime(usize);
impl Runtime {
    fn new() -> windows::core::Result<Self> {
        let mut token = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        // SAFETY: initialized writable token and live input; this token outlives all owned images.
        unsafe {
            check(GdiplusStartup(
                &raw mut token,
                &raw const input,
                std::ptr::null_mut(),
            ))?;
        }
        std::result::Result::Ok(Self(token))
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: Image::drop disposes the last object before its runtime is dropped.
        unsafe {
            GdiplusShutdown(self.0);
        }
    }
}
pub(crate) struct Image {
    pub handle: *mut GpImage,
    pub width: i32,
    pub height: i32,
    _runtime: Runtime,
}
impl Image {
    pub fn load(path: &Path) -> windows::core::Result<Self> {
        let runtime = Runtime::new()?;
        let path_w: Vec<_> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let mut handle = std::ptr::null_mut();
        // SAFETY: nul-terminated path is live synchronously; returned image belongs to this wrapper.
        unsafe {
            check(GdipLoadImageFromFile(
                PCWSTR(path_w.as_ptr()),
                &raw mut handle,
            ))
            .map_err(|e| Error::new(e.code(), format!("无法读取 {}：{e}", path.display())))?;
            let mut width = 0;
            let mut height = 0;
            let result = check(GdipGetImageWidth(handle, &raw mut width))
                .and_then(|()| check(GdipGetImageHeight(handle, &raw mut height)));
            if let Err(e) = result {
                GdipDisposeImage(handle);
                return Err(e);
            }
            if width == 0 || height == 0 || width > 16384 || height > 16384 {
                GdipDisposeImage(handle);
                return Err(Error::new(
                    E_INVALIDARG,
                    format!("{} 图片尺寸无效", path.display()),
                ));
            }
            std::result::Result::Ok(Self {
                handle,
                width: i32::try_from(width).expect("bounded width"),
                height: i32::try_from(height).expect("bounded height"),
                _runtime: runtime,
            })
        }
    }
}
impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: this wrapper exclusively owns a live image and its runtime remains live here.
        unsafe {
            GdipDisposeImage(self.handle);
        }
    }
}
