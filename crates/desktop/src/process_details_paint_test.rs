#![allow(
    unsafe_code,
    reason = "read existing GDI pixels of an owned production window on a non-input desktop"
)]
#[path = "process_details_window.rs"]
#[allow(
    dead_code,
    reason = "focused private production-controller paint regression"
)]
mod window;

use crate::{
    geolocation::GeoSettings,
    process_details::{ProcessDetailsModel, ProcessDetailsSettings, ProcessSort},
    process_monitor::{
        CaptureState, ProcessIdentity, ProcessMonitorHandle, ProcessMonitorView,
        ProcessRefreshStatus, ProcessSnapshot, ProcessTraffic,
    },
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::{
            StationsAndDesktops::*,
            Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetCurrentThreadId, GetGuiResources},
        },
        UI::{
            Controls::*,
            HiDpi::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

thread_local! { static STABLE_PAINTS: Cell<usize> = const { Cell::new(0) }; }
unsafe extern "system" fn count_paints(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _role: usize,
) -> LRESULT {
    if matches!(message, WM_PAINT | WM_ERASEBKGND) {
        STABLE_PAINTS.with(|count| count.set(count.get() + 1));
    }
    // SAFETY: this subclass and its counter belong to the private UI thread and retain no references.
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(count_paints), id);
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

struct PixelSurface {
    hwnd: HWND,
    source: HDC,
    memory: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
}
impl Drop for PixelSurface {
    fn drop(&mut self) {
        // SAFETY: these GDI resources belong to this capture. Restore selection before deletion,
        // including when a failed native call or assertion unwinds the private UI thread.
        unsafe {
            if !self.previous.is_invalid() {
                SelectObject(self.memory, self.previous);
            }
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            }
            if !self.memory.is_invalid() {
                let _ = DeleteDC(self.memory);
            }
            if !self.source.is_invalid() {
                ReleaseDC(Some(self.hwnd), self.source);
            }
        }
    }
}

fn view(text: &str) -> ProcessMonitorView {
    ProcessMonitorView {
        revision: 1,
        text: text.into(),
        operation: "isolated-layout",
        windows_error: None,
        tcp: None,
        requested: true,
        details: Arc::default(),
        ranking: Arc::default(),
        refresh: ProcessRefreshStatus {
            settings: Some(crate::process_refresh::ProcessRefreshSettings::default()),
            effective_ms: Some(500),
            error: None,
            lost_intervals: 0,
        },
    }
}

unsafe fn bounds(hwnd: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: this thread owns the live private HWND and initialized output.
    unsafe {
        GetWindowRect(hwnd, &raw mut rect).unwrap();
    }
    rect
}
unsafe fn pump() {
    // SAFETY: dispatch only this private UI thread's messages. No synthetic user input is sent.
    unsafe {
        let mut message = MSG::default();
        while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
        }
        GdiFlush().ok().unwrap();
    }
}

// Copies existing pixels only: no PrintWindow, WM_PRINT, invalidation or UpdateWindow occurs here.
unsafe fn pixels(hwnd: HWND, screen: RECT, path: &std::path::Path) -> Vec<u8> {
    // SAFETY: the private window/DC/bitmap are owned for this synchronous copy. Restore the selected
    // bitmap before GetDIBits and release every GDI object/DC before returning the owned byte vector.
    unsafe {
        let window = bounds(hwnd);
        let width = screen.right - screen.left;
        let height = screen.bottom - screen.top;
        assert!(width > 0 && height > 0);
        let gdi_before = GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
        let mut surface = PixelSurface {
            hwnd,
            source: HDC::default(),
            memory: HDC::default(),
            bitmap: HBITMAP::default(),
            previous: HGDIOBJ::default(),
        };
        surface.source = GetWindowDC(Some(hwnd));
        assert!(!surface.source.is_invalid());
        surface.memory = CreateCompatibleDC(Some(surface.source));
        assert!(!surface.memory.is_invalid());
        surface.bitmap = CreateCompatibleBitmap(surface.source, width, height);
        assert!(!surface.bitmap.is_invalid());
        surface.previous = SelectObject(surface.memory, HGDIOBJ(surface.bitmap.0));
        assert!(!surface.previous.is_invalid());
        let copied = BitBlt(
            surface.memory,
            0,
            0,
            width,
            height,
            Some(surface.source),
            screen.left - window.left,
            screen.top - window.top,
            SRCCOPY,
        );
        SelectObject(surface.memory, surface.previous);
        surface.previous = HGDIOBJ::default();
        let mut data = vec![0_u8; usize::try_from(width * height * 4).unwrap()];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: u32::try_from(std::mem::size_of::<BITMAPINFOHEADER>()).unwrap(),
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let read = GetDIBits(
            surface.memory,
            surface.bitmap,
            0,
            u32::try_from(height).unwrap(),
            Some(data.as_mut_ptr().cast()),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        drop(surface);
        assert_eq!(
            GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS),
            gdi_before,
            "capture must release all GDI resources"
        );
        copied.unwrap();
        assert_eq!(read, height);
        let mut bmp = Vec::new();
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&u32::try_from(54 + data.len()).unwrap().to_le_bytes());
        bmp.extend_from_slice(&[0; 4]);
        bmp.extend_from_slice(&54_u32.to_le_bytes());
        bmp.extend_from_slice(&40_u32.to_le_bytes());
        bmp.extend_from_slice(&width.to_le_bytes());
        bmp.extend_from_slice(&(-height).to_le_bytes());
        bmp.extend_from_slice(&1_u16.to_le_bytes());
        bmp.extend_from_slice(&32_u16.to_le_bytes());
        bmp.extend_from_slice(&[0; 24]);
        bmp.extend_from_slice(&data);
        std::fs::write(path, bmp).unwrap();
        data
    }
}

#[test]
fn status_reflow_does_not_leave_old_connection_button_pixels() {
    let evidence = std::env::var_os("TM_DETAILS_LAYOUT_EVIDENCE").map_or_else(
        || std::env::temp_dir().join(format!("tm-details-paint-{}", std::process::id())),
        PathBuf::from,
    );
    std::fs::create_dir_all(evidence.join("data")).unwrap();
    if std::env::var_os("TM_DETAILS_LAYOUT_CHILD").is_none() {
        let output=std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact","process_details_paint_test::status_reflow_does_not_leave_old_connection_button_pixels","--nocapture","--test-threads=1"])
            .env("TM_DETAILS_LAYOUT_CHILD","1").env("TM_DETAILS_LAYOUT_EVIDENCE",&evidence).output().unwrap();
        eprintln!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }
    // SAFETY: private desktop ownership never switches or mutates the input desktop. Its GUI thread
    // exits before CloseDesktop, releasing native helper HWNDs even after production HWND destruction.
    unsafe {
        let input = GetThreadDesktop(GetCurrentThreadId()).unwrap();
        let name: Vec<_> = format!("TrafficMonitor.Layout.Paint.{}", std::process::id())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let desktop = CreateDesktopW(
            PCWSTR(name.as_ptr()),
            None,
            None,
            DESKTOP_CONTROL_FLAGS(0),
            0x01ff,
            None,
        )
        .unwrap();
        let owned = desktop.0 as usize;
        let directory = evidence.clone();
        let outcome = std::thread::spawn(move || run_private(&directory, owned)).join();
        CloseDesktop(desktop).unwrap();
        assert_eq!(GetThreadDesktop(GetCurrentThreadId()).unwrap(), input);
        let (different, colors, artifact) = outcome.unwrap();
        assert!(
            colors > 2,
            "existing private GDI surface must contain actual control pixels, not an all-black/empty copy: {artifact}"
        );
        assert_eq!(
            different, 0,
            "old connection-button pixels remain in the current action field despite non-overlapping child geometry; raw before repair retained at {artifact}"
        );
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "one private-desktop interaction sequence compares existing surfaces and reference frames"
)]
fn run_private(evidence: &std::path::Path, desktop: usize) -> (usize, usize, String) {
    let root = evidence.join("data").join(std::process::id().to_string());
    std::fs::create_dir(&root).unwrap();
    // Captured layout settings and status shape; identities remain entirely synthetic.
    ProcessDetailsSettings {
        height: 634,
        sort: ProcessSort::Pid,
        descending: false,
        ..Default::default()
    }
    .save(&root)
    .unwrap();
    GeoSettings { enabled: false }.save(&root).unwrap();
    let status = concat!(
        "服务可用（应用请求数 1）。进程网络 可用；会话 1793154353221577501，快照 9334。 ",
        "自有 ETW 会话：TrafficMonitor-rs Process TCP；TrafficMonitor-rs；",
        "配置支持 TCP/UDP IPv4/IPv6 与进程事件；同路径心跳已验证。"
    );
    let model = Rc::new(RefCell::new(ProcessDetailsModel::default()));
    let (handle, publish) = ProcessMonitorHandle::in_memory_for_test(view(status));
    // SAFETY: all following HWND/GDI operations are on this dedicated non-input desktop/thread.
    unsafe {
        SetThreadDesktop(HDESK(desktop as *mut _)).unwrap();
        let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        assert!(!previous.is_invalid());
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("private layout owner"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            800,
            600,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let widget =
            window::ProcessDetailsWindow::create(owner, root.clone(), Rc::clone(&model), handle)
                .unwrap();
        assert_eq!(
            widget.background_for_test(),
            (0, None),
            "hidden creation must not initialize the GPU backdrop"
        );
        widget.disable_process_lookups_for_test();
        let snapshot = ProcessSnapshot {
            session_id: 1,
            sequence: 1,
            interval_ns: 1_000_000_000,
            state: CaptureState::Available,
            processes: [101, 102]
                .into_iter()
                .map(|pid| ProcessTraffic {
                    identity: ProcessIdentity {
                        pid,
                        started_at_100ns: Some(134_000_000_000_000_000 + u64::from(pid)),
                        name: "ticket22-controlled-traffic.exe".into(),
                    },
                    upload_bytes: 65536,
                    download_bytes: 32768,
                })
                .collect(),
            ..ProcessSnapshot::idle()
        };
        model.borrow_mut().update(Some(&snapshot));
        widget.show();
        assert!(
            widget.background_for_test().0 > 0,
            "first background is submitted before show returns"
        );
        let hwnd = widget.hwnd();
        let list = GetDlgItem(Some(hwnd), 2800).unwrap();
        let mut expand = NMITEMACTIVATE {
            hdr: NMHDR {
                hwndFrom: list,
                idFrom: 2800,
                code: NM_DBLCLK,
            },
            iItem: 0,
            ..Default::default()
        };
        SendMessageW(
            hwnd,
            WM_NOTIFY,
            Some(WPARAM(2800)),
            Some(LPARAM((&raw mut expand) as isize)),
        );
        let selected = LVITEMW {
            stateMask: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0),
            state: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0),
            ..Default::default()
        };
        SendMessageW(
            list,
            LVM_SETITEMSTATE,
            Some(WPARAM(1)),
            Some(LPARAM((&raw const selected) as isize)),
        );
        let long = format!(
            "{status}\r\n采样中断；速率不可用。等待同路径原生采集心跳继续推进。重复的已确认身份保留累计流量，身份不完整的条目只展示当前区间。"
        );
        publish(view(&long));
        widget.refresh();
        pump();
        let button = GetDlgItem(Some(hwnd), 2804).unwrap();
        let old = bounds(button);
        // Exercise native control notifications without sending input to the user's desktop.
        // Each click is delivered only to a child HWND owned by this private UI thread.
        for step in 0..12 {
            let connection = GetDlgItem(Some(hwnd), 2804).unwrap();
            SendMessageW(connection, BM_CLICK, None, None);
            pump();
            publish(view(if step % 2 == 0 { status } else { &long }));
            widget.refresh();
            pump();
            if step % 3 == 0 {
                let combo = GetDlgItem(Some(hwnd), 2809).unwrap();
                SendMessageW(combo, CB_SHOWDROPDOWN, Some(WPARAM(1)), None);
                pump();
                SendMessageW(combo, CB_SHOWDROPDOWN, Some(WPARAM(0)), None);
                pump();
            }
        }
        publish(view(status));
        widget.refresh();
        pump();
        let current = bounds(button);
        let action = bounds(GetDlgItem(Some(hwnd), 2807).unwrap());
        let region = RECT {
            left: old.left.max(action.left),
            top: old.top.max(current.bottom).max(action.top),
            right: old.right.min(action.right),
            bottom: old.bottom.min(action.bottom),
        };
        eprintln!(
            "DPI={} old={old:?} current={current:?} action={action:?} region={region:?}",
            GetDpiForWindow(hwnd)
        );
        assert!(
            region.bottom > region.top && region.right > region.left,
            "captured dynamic status must expose the former button region inside the action field"
        );
        let raw_path = root.join("raw-before-repair.bmp");
        let raw = pixels(hwnd, region, &raw_path);
        let mut client = RECT::default();
        GetClientRect(hwnd, &raw mut client).unwrap();
        let mut origin = POINT::default();
        assert!(ClientToScreen(hwnd, &raw mut origin).as_bool());
        let full_region = RECT {
            left: origin.x,
            top: origin.y,
            right: origin.x + client.right,
            bottom: origin.y + client.bottom,
        };
        let full_raw = pixels(hwnd, full_region, &root.join("full-raw-before-repair.bmp"));
        // Oracle only AFTER the raw existing surface has been copied and persisted. Never PrintWindow.
        RedrawWindow(
            Some(hwnd),
            None,
            None,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        )
        .ok()
        .unwrap();
        pump();
        let clean = pixels(
            hwnd,
            region,
            &root.join("reference-after-explicit-repaint.bmp"),
        );
        let full_clean = pixels(
            hwnd,
            full_region,
            &root.join("full-reference-after-explicit-repaint.bmp"),
        );
        let full_different = full_raw
            .as_chunks::<4>()
            .0
            .iter()
            .zip(full_clean.as_chunks::<4>().0)
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        eprintln!(
            "full-client changed pixels={full_different}; interaction steps=12 connection clicks plus dropdown open/close"
        );
        let different = raw
            .as_chunks::<4>()
            .0
            .iter()
            .zip(clean.as_chunks::<4>().0)
            .filter(|(a, b)| a[..3] != b[..3])
            .count();
        let colors: std::collections::BTreeSet<_> = raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        eprintln!(
            "existing-surface changed pixels={different}; raw colors={}; no PrintWindow; artifacts={}",
            colors.len(),
            root.display()
        );
        assert!(SetWindowSubclass(hwnd, Some(count_paints), 1, 0).as_bool());
        assert!(SetWindowSubclass(list, Some(count_paints), 2, 0).as_bool());
        STABLE_PAINTS.with(|count| count.set(0));
        let stable_background = widget.background_for_test();
        for _ in 0..3 {
            widget.refresh();
            pump();
        }
        let stable_paints = STABLE_PAINTS.with(Cell::get);
        assert_eq!(
            widget.background_for_test(),
            stable_background,
            "unchanged samples do not resubmit the background"
        );
        assert!(RemoveWindowSubclass(hwnd, Some(count_paints), 1).as_bool());
        assert!(RemoveWindowSubclass(list, Some(count_paints), 2).as_bool());
        drop(widget);
        DestroyWindow(owner).unwrap();
        SetThreadDpiAwarenessContext(previous);
        eprintln!(
            "unchanged refresh paint/erase messages={stable_paints}; four pixel captures released GDI resources; owned window destroyed; private desktop joined and closed by parent"
        );
        assert_eq!(
            stable_paints, 0,
            "unchanged layout must keep the existing no-repaint path"
        );
        (different, colors.len(), raw_path.display().to_string())
    }
}
