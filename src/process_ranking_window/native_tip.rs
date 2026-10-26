//! Owned native tracking tooltip; observations use already sampled physical coordinates.
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        UI::{
            Controls::{
                ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TOOLTIPS_CLASS,
                TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_TRACKACTIVATE,
                TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetWindowRect, IsWindow, SendMessageW,
                WINDOW_STYLE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{PWSTR, w},
};

pub(crate) struct NativeTip {
    hwnd: HWND,
    parent: HWND,
    text: Vec<u16>,
    hovering: Option<(HWND, u64)>,
    active: bool,
}
impl NativeTip {
    pub(crate) fn create(parent: HWND) -> windows::core::Result<Self> {
        // SAFETY: initializes native controls and creates only an owned tooltip.
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: u32::try_from(std::mem::size_of::<INITCOMMONCONTROLSEX>()).unwrap_or(0),
                dwICC: ICC_WIN95_CLASSES,
            })
            .ok()?;
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                TOOLTIPS_CLASS,
                w!(""),
                WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                None,
                None,
            )?;
            let mut tip = Self {
                hwnd,
                parent,
                text: vec![0],
                hovering: None,
                active: false,
            };
            let info = tip.info();
            if SendMessageW(
                hwnd,
                TTM_ADDTOOLW,
                None,
                Some(LPARAM((&raw const info) as isize)),
            )
            .0 == 0
            {
                return Err(windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "native tooltip TTM_ADDTOOLW failed",
                ));
            }
            SendMessageW(hwnd, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(480)));
            Ok(tip)
        }
    }
    fn info(&mut self) -> TTTOOLINFOW {
        // The application keeps the existing non-v6 common-control manifest.
        TTTOOLINFOW {
            cbSize: u32::try_from(std::mem::offset_of!(TTTOOLINFOW, lpReserved)).unwrap_or(0),
            uFlags: TTF_TRACK | TTF_ABSOLUTE,
            hwnd: self.parent,
            uId: 1,
            lpszText: PWSTR(self.text.as_mut_ptr()),
            ..Default::default()
        }
    }
    pub(crate) fn hide(&mut self) {
        self.hovering = None;
        if !self.active {
            return;
        }
        let info = self.info();
        // SAFETY: synchronous native message reads this local structure only.
        unsafe {
            SendMessageW(
                self.hwnd,
                TTM_TRACKACTIVATE,
                Some(WPARAM(0)),
                Some(LPARAM((&raw const info) as isize)),
            );
        }
        self.active = false;
    }
    pub(crate) fn observe(
        &mut self,
        now: u64,
        anchor: Option<HWND>,
        point: POINT,
        text: &str,
    ) -> windows::core::Result<()> {
        let Some(anchor) = anchor else {
            self.hide();
            return Ok(());
        };
        let since = match self.hovering {
            Some((old, since)) if old == anchor => since,
            _ => {
                self.hide();
                self.hovering = Some((anchor, now));
                now
            }
        };
        if now.saturating_sub(since) < 500 {
            return Ok(());
        }
        let mut monitor = MONITORINFO {
            cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: anchor is the same live owned HWND observed by the controller;
        // the caller's physical-coordinate scope remains unchanged.
        unsafe {
            GetMonitorInfoW(
                MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .ok()?;
        }
        let mut next = Vec::new();
        for ch in text.chars() {
            if next.len() + ch.len_utf16() > 499 {
                break;
            }
            let mut encoded = [0; 2];
            next.extend_from_slice(ch.encode_utf16(&mut encoded));
        }
        next.push(0);
        if self.text != next {
            // Keep the old retained pointer valid until the native control accepts its replacement.
            let previous = std::mem::replace(&mut self.text, next);
            let info = self.info();
            // SAFETY: both old and new text allocations live through the synchronous replacement.
            unsafe {
                SendMessageW(
                    self.hwnd,
                    TTM_UPDATETIPTEXTW,
                    None,
                    Some(LPARAM((&raw const info) as isize)),
                );
            }
            drop(previous);
        }
        if !self.active {
            let info = self.info();
            // Reuse the measured previous size before activation, avoiding a jump
            // back to an unclamped point on every 100-ms observation.
            self.position(point, monitor.rcWork)?;
            // SAFETY: tool identity and its retained text stay owned until native destruction.
            unsafe {
                SendMessageW(
                    self.hwnd,
                    TTM_TRACKACTIVATE,
                    Some(WPARAM(1)),
                    Some(LPARAM((&raw const info) as isize)),
                );
            }
            self.active = true;
        }
        // First activation (and changed text) can establish a new native extent.
        // TTF_ABSOLUTE does not clamp that extent for us.
        self.position(point, monitor.rcWork)
    }
    fn position(&self, point: POINT, work: RECT) -> windows::core::Result<()> {
        let mut measured = RECT::default();
        // SAFETY: read the live native tooltip's actual physical extent, then send
        // only scalar tracking coordinates; no retained native pointers are involved.
        unsafe {
            GetWindowRect(self.hwnd, &raw mut measured)?;
            let (x, y) = traffic_monitor_rs::ranking_interactions::native_tooltip_position(
                (point.x, point.y),
                (
                    measured.right - measured.left,
                    measured.bottom - measured.top,
                ),
                work,
            );
            if (x, y) != (measured.left, measured.top) {
                SendMessageW(
                    self.hwnd,
                    TTM_TRACKPOSITION,
                    None,
                    Some(LPARAM(((y & 0xffff) << 16 | (x & 0xffff)) as isize)),
                );
            }
        }
        Ok(())
    }
}
impl Drop for NativeTip {
    fn drop(&mut self) {
        // SAFETY: destroy before dropping the retained native text buffer.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
