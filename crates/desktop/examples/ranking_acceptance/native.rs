//! Opt-in native interaction/screenshot driver for the explicit own-store fixture.
#![allow(
    unsafe_code,
    reason = "owned fixture windows and bounded GDI screenshot resources"
)]
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap,
            CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HBITMAP,
            HDC, HGDIOBJ, ReleaseDC, SRCCOPY, SelectObject,
        },
        System::{
            StationsAndDesktops::{GetThreadDesktop, SetThreadDesktop},
            Threading::GetCurrentThreadId,
        },
        UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        UI::WindowsAndMessaging::{
            FindWindowExW, FindWindowW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
            IsWindowVisible, PostMessageW, PostThreadMessageW, WM_CLOSE, WM_COMMAND, WM_LBUTTONUP,
            WM_QUIT,
        },
    },
    core::w,
};

struct Exit(u32);
impl Drop for Exit {
    fn drop(&mut self) {
        // SAFETY: this is the main UI thread created by this fixture process. WM_QUIT lets
        // its normal owner cleanup release tray/taskbar/controllers, even after a failed check.
        let _ = unsafe { PostThreadMessageW(self.0, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}
pub fn start(root: PathBuf) -> JoinHandle<io::Result<()>> {
    // SAFETY: read the current main UI thread ID before it enters the desktop loop.
    let ui = unsafe { GetCurrentThreadId() };
    thread::spawn(move || {
        let _exit = Exit(ui);
        // SAFETY: this fresh worker owns no windows; use the same desktop as its UI thread.
        unsafe {
            SetThreadDesktop(GetThreadDesktop(ui).map_err(io::Error::other)?)
                .map_err(io::Error::other)?;
        }
        // SAFETY: only this fixture worker uses physical coordinates for native clicks
        // and screenshots. No window, process, or system DPI setting is changed.
        let previous_dpi =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let result = verify(&root);
        // SAFETY: restore the worker's context after its GDI/DC resources are released.
        if !previous_dpi.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(previous_dpi) };
        }
        if let Err(error) = &result {
            fs::write(root.join("ranking-live-failed.txt"), error.to_string())?;
        }
        result
    })
}
fn owned(hwnd: HWND) -> bool {
    let mut pid = 0;
    // SAFETY: read-only ownership query with writable PID output.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
    }
    pid == std::process::id()
}
fn wait_for(mut check: impl FnMut() -> Option<HWND>) -> io::Result<HWND> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if let Some(hwnd) = check() {
            return Ok(hwnd);
        }
        thread::sleep(Duration::from_millis(25));
    }
    Err(io::Error::other(
        "expected owned native window/state not found within 5 seconds",
    ))
}
fn verify(root: &Path) -> io::Result<()> {
    let desktop = wait_for(|| {
        // SAFETY: read native class metadata, and act only on our own PID.
        unsafe {
            FindWindowW(w!("TrafficMonitorRs.Desktop.v1"), None)
                .ok()
                .filter(|hwnd| owned(*hwnd))
        }
    })?;
    let view = wait_for(|| {
        // SAFETY: read the existing taskbar hierarchy; no system-owned windows are modified.
        unsafe {
            let shell = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
            let parent = FindWindowExW(Some(shell), None, w!("ReBarWindow32"), None)
                .or_else(|_| FindWindowExW(Some(shell), None, w!("WorkerW"), None))
                .ok()?;
            FindWindowExW(Some(parent), None, w!("TrafficMonitorRs.Taskbar.v1"), None)
                .ok()
                .filter(|hwnd| owned(*hwnd))
        }
    })
    .map_err(|error| io::Error::other(format!("actual taskbar view missing: {error}")))?;
    let mut view_bounds = RECT::default();
    let mut content = [0_u16; 2048];
    // SAFETY: own child, writable buffers and scalar asynchronous mouse action.
    unsafe {
        GetWindowRect(view, &raw mut view_bounds).map_err(io::Error::other)?;
        GetWindowTextW(view, &mut content);
        PostMessageW(Some(view), WM_LBUTTONUP, WPARAM(0), LPARAM(0x0001_0001))
            .map_err(io::Error::other)?;
    }
    let popup = wait_for(|| {
        // SAFETY: read only, requiring this fixture's own visible popup.
        unsafe {
            FindWindowW(w!("TrafficMonitorRs.ProcessRanking.v1"), None)
                .ok()
                .filter(|hwnd| owned(*hwnd) && IsWindowVisible(*hwnd).as_bool())
        }
    })?;
    thread::sleep(Duration::from_millis(300));
    let before = capture(popup, &root.join("ranking-live-popup.bmp"))?;
    // SAFETY: both posted targets are verified owned by this fixture.
    unsafe {
        PostMessageW(Some(popup), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(io::Error::other)?;
    }
    wait_for(|| {
        // SAFETY: popup is owned and remains alive when closed/hidden.
        (!unsafe { IsWindowVisible(popup) }.as_bool()).then_some(popup)
    })?;
    let y = (view_bounds.bottom - view_bounds.top) / 2 + 1;
    // SAFETY: scalar mouse action exercises the actual download-row hit handler.
    unsafe {
        PostMessageW(
            Some(view),
            WM_LBUTTONUP,
            WPARAM(0),
            LPARAM(((y << 16) | 1) as isize),
        )
        .map_err(io::Error::other)?;
    }
    wait_for(|| {
        // SAFETY: popup remains retained by the desktop owner.
        unsafe { IsWindowVisible(popup) }.as_bool().then_some(popup)
    })?;
    let after = capture(popup, &root.join("ranking-live-popup-download.bmp"))?;
    if before != after {
        return Err(io::Error::other("popup moved/resized on refresh or reopen"));
    }
    capture(view, &root.join("ranking-live-taskbar.bmp"))?;
    let text = String::from_utf16_lossy(
        &content[..content
            .iter()
            .position(|ch| *ch == 0)
            .unwrap_or(content.len())],
    );
    fs::write(
        root.join("ranking-live-result.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "pid":std::process::id(), "store":root, "taskbar_text":text, "upload_click":true, "download_click":true, "close":true, "stable_bounds":[before.left,before.top,before.right,before.bottom], "service_collection_requested":false
        }))?,
    )?;
    // SAFETY: normal Exit command to the exact owned main window.
    unsafe {
        PostMessageW(Some(desktop), WM_COMMAND, WPARAM(40002), LPARAM(0))
            .map_err(io::Error::other)?;
    }
    Ok(())
}
#[derive(Default)]
struct CaptureResources {
    screen: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}
impl Drop for CaptureResources {
    fn drop(&mut self) {
        // SAFETY: each non-null handle was acquired by this owner. Restore the borrowed
        // selected object, then destroy its DC before deleting our bitmap so the bitmap
        // is deselected even if restoration fails.
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.memory, self.previous);
            }
            if !self.memory.is_invalid() {
                let _ = DeleteDC(self.memory);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
            if !self.screen.is_invalid() {
                ReleaseDC(None, self.screen);
            }
        }
    }
}
fn capture(hwnd: HWND, path: &Path) -> io::Result<RECT> {
    // SAFETY: screenshot reads only this fixture's window bounds; all DC/bitmap resources
    // are restored/released before returning. GetDIBits writes into a correctly sized buffer.
    unsafe {
        let mut bounds = RECT::default();
        GetWindowRect(hwnd, &raw mut bounds).map_err(io::Error::other)?;
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        if width <= 0 || height <= 0 {
            return Err(io::Error::other("empty screenshot"));
        }
        let mut resources = CaptureResources {
            screen: GetDC(None),
            ..Default::default()
        };
        if resources.screen.is_invalid() {
            return Err(io::Error::other("screenshot GDI allocation failed"));
        }
        resources.memory = CreateCompatibleDC(Some(resources.screen));
        if resources.memory.is_invalid() {
            return Err(io::Error::other("screenshot GDI allocation failed"));
        }
        resources.bitmap = CreateCompatibleBitmap(resources.screen, width, height);
        if resources.bitmap.is_invalid() {
            return Err(io::Error::other("screenshot GDI allocation failed"));
        }
        let previous = SelectObject(resources.memory, resources.bitmap.into());
        if previous.is_invalid() || previous.0 as isize == -1 {
            return Err(io::Error::other("screenshot bitmap selection failed"));
        }
        resources.previous = previous;
        let copied = BitBlt(
            resources.memory,
            0,
            0,
            width,
            height,
            Some(resources.screen),
            bounds.left,
            bounds.top,
            SRCCOPY,
        );
        let restored = SelectObject(resources.memory, resources.previous);
        if restored.is_invalid() || restored.0 as isize == -1 {
            return Err(io::Error::other("screenshot bitmap restoration failed"));
        }
        resources.previous = HGDIOBJ::default();
        let mut pixels =
            vec![0_u8; usize::try_from(width).unwrap() * usize::try_from(height).unwrap() * 4];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: 40,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let lines = GetDIBits(
            resources.screen,
            resources.bitmap,
            0,
            u32::try_from(height).unwrap(),
            Some(pixels.as_mut_ptr().cast()),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        drop(resources);
        copied.map_err(io::Error::other)?;
        if lines != height {
            return Err(io::Error::other("screenshot pixel read failed"));
        }
        let mut file = fs::File::create(path)?;
        file.write_all(b"BM")?;
        file.write_all(&(54 + u32::try_from(pixels.len()).unwrap()).to_le_bytes())?;
        file.write_all(&[0; 4])?;
        file.write_all(&54_u32.to_le_bytes())?;
        file.write_all(&40_u32.to_le_bytes())?;
        file.write_all(&width.to_le_bytes())?;
        file.write_all(&(-height).to_le_bytes())?;
        file.write_all(&1_u16.to_le_bytes())?;
        file.write_all(&32_u16.to_le_bytes())?;
        file.write_all(&[0; 24])?;
        file.write_all(&pixels)?;
        Ok(bounds)
    }
}
