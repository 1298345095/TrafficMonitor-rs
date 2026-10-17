//! Owned-window observations adapt the small ranking interaction model to Win32.
use super::{
    CreateWindowExW, DestroyWindow, Direction, DpiContext, GetWindowRect, HWND, IsWindow, LPARAM,
    ProcessRankingWindow, RECT, SW_HIDE, SendMessageW, ShowWindow, WINDOW_STYLE, WPARAM,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP, scale, w,
};
use std::fmt::Write as _;
use traffic_monitor_rs::ranking_interactions::{
    PointerRegion, PopupAvoidance, RankingAction, RankingTarget,
};
use windows::{
    Win32::{
        Foundation::POINT,
        System::{
            SystemInformation::GetTickCount64,
            Threading::{GetCurrentProcessId, GetCurrentThreadId},
        },
        UI::{
            Controls::{
                ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, TOOLTIPS_CLASS,
                TTF_ABSOLUTE, TTF_TRACK, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_TRACKACTIVATE,
                TTM_TRACKPOSITION, TTM_UPDATETIPTEXTW, TTS_ALWAYSTIP, TTS_NOPREFIX, TTTOOLINFOW,
            },
            WindowsAndMessaging::{
                FindWindowExW, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetCursorPos,
                GetGUIThreadInfo, GetWindowThreadProcessId, IsChild, IsWindowVisible,
                WS_EX_TOPMOST, WindowFromPoint,
            },
        },
    },
    core::PWSTR,
};

#[derive(Clone, Copy)]
pub(super) struct Anchor {
    pub(super) target: RankingTarget,
    pub(super) hwnd: HWND,
    pub(super) bounds: RECT,
}

pub(super) fn native_tooltips() -> Vec<RECT> {
    let mut tips = Vec::new();
    let mut after = None;
    // SAFETY: only own-process visible native tooltip metadata is read; no foreign pointers.
    unsafe {
        while let Ok(window) = FindWindowExW(None, after, TOOLTIPS_CLASS, None) {
            after = Some(window);
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&raw mut pid));
            if pid == GetCurrentProcessId() && IsWindowVisible(window).as_bool() {
                let mut bounds = RECT::default();
                if GetWindowRect(window, &raw mut bounds).is_ok() {
                    tips.push(bounds);
                }
            }
        }
    }
    tips
}
pub(super) struct NativeTip {
    hwnd: HWND,
    parent: HWND,
    text: Vec<u16>,
    hovering: Option<(HWND, u64)>,
}
impl NativeTip {
    pub(super) fn create(parent: HWND) -> windows::core::Result<Self> {
        // SAFETY: initializes the standard native controls and creates only an owned tooltip.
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
        // Use the v2 layout through lParam: the existing application does not request
        // version 6 common controls, and no lpReserved/version 6 feature is needed.
        TTTOOLINFOW {
            cbSize: u32::try_from(std::mem::offset_of!(TTTOOLINFOW, lpReserved)).unwrap_or(0),
            uFlags: TTF_TRACK | TTF_ABSOLUTE,
            hwnd: self.parent,
            uId: 1,
            lpszText: PWSTR(self.text.as_mut_ptr()),
            ..Default::default()
        }
    }
    pub(super) fn hide(&mut self) {
        self.hovering = None;
        let info = self.info();
        // SAFETY: synchronous native tooltip message reads this local structure only.
        unsafe {
            SendMessageW(
                self.hwnd,
                TTM_TRACKACTIVATE,
                Some(WPARAM(0)),
                Some(LPARAM((&raw const info) as isize)),
            );
        }
    }
    fn observe(&mut self, now: u64, anchor: Option<HWND>, point: POINT, text: &str) {
        let Some(anchor) = anchor else {
            self.hide();
            return;
        };
        let since = match self.hovering {
            Some((old, since)) if old == anchor => since,
            _ => {
                self.hovering = Some((anchor, now));
                now
            }
        };
        if now.saturating_sub(since) < 500 {
            return;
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
        self.text = next;
        let info = self.info();
        // SAFETY: text buffer remains owned until the next synchronous update or destruction;
        // tracking coordinates are scalar screen positions clamped by the native tooltip.
        unsafe {
            SendMessageW(
                self.hwnd,
                TTM_UPDATETIPTEXTW,
                None,
                Some(LPARAM((&raw const info) as isize)),
            );
            let x = point.x.saturating_add(16);
            let y = point.y.saturating_add(20);
            SendMessageW(
                self.hwnd,
                TTM_TRACKPOSITION,
                None,
                Some(LPARAM(((y & 0xffff) << 16 | (x & 0xffff)) as isize)),
            );
            SendMessageW(
                self.hwnd,
                TTM_TRACKACTIVATE,
                Some(WPARAM(1)),
                Some(LPARAM((&raw const info) as isize)),
            );
        }
    }
}
impl Drop for NativeTip {
    fn drop(&mut self) {
        // SAFETY: the owner destroys its tooltip before the retained text buffer is dropped.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl ProcessRankingWindow {
    pub fn dismiss(&self) {
        self.state.interaction.borrow_mut().dismiss();
        self.state.visible.set(false);
        if let Some(tip) = self.state.native_tip.borrow_mut().as_mut() {
            tip.hide();
        }
        // SAFETY: only this retained view is hidden; no collection lifetime changes.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
    pub fn taskbar_click(&self, anchor: HWND) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let enabled = self.state.preferences.borrow().popup_enabled;
        let action = self.state.interaction.borrow_mut().click(enabled);
        if action == Some(RankingAction::Hide) {
            self.dismiss();
        } else if action.is_some() {
            let mut bounds = RECT::default();
            let mut point = POINT::default();
            // SAFETY: only live native anchor metadata and the pointer position are read.
            unsafe {
                GetWindowRect(anchor, &raw mut bounds)?;
                GetCursorPos(&raw mut point)?;
            }
            bounds = taskbar_band(bounds, point);
            self.state.anchor.set(Some(Anchor {
                target: RankingTarget::Taskbar,
                hwnd: anchor,
                bounds,
            }));
            self.state.avoidance.replace(PopupAvoidance::default());
            self.show_at(bounds)?;
        }
        Ok(())
    }
    /// Observe only the desktop controller's owned floating/taskbar windows.
    /// No source hooks, foreign class discovery, collector, IPC or input mutation is involved.
    #[allow(
        clippy::too_many_lines,
        reason = "one UI observation applies hover, tooltip and anchor decisions without retained native borrows"
    )]
    pub fn observe_anchors(
        &self,
        floating: Option<HWND>,
        taskbar: Option<HWND>,
        area: Option<HWND>,
    ) -> windows::core::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        let now = unsafe { GetTickCount64() };
        let mut point = POINT::default();
        let mut gui = GUITHREADINFO {
            cbSize: u32::try_from(std::mem::size_of::<GUITHREADINFO>()).unwrap_or(0),
            ..Default::default()
        };
        // SAFETY: read-only current-thread menu and desktop pointer observations.
        if unsafe { GetCursorPos(&raw mut point) }.is_err() {
            // A non-input desktop (including our private native fixtures) has no
            // readable input cursor. Hide transient UI without failing desktop exit.
            self.dismiss();
            return Ok(());
        }
        unsafe {
            GetGUIThreadInfo(GetCurrentThreadId(), &raw mut gui)?;
        }
        let menu = gui.flags.contains(GUI_INMENUMODE)
            || gui.flags.contains(GUI_POPUPMENUMODE)
            || !gui.hwndMenuOwner.0.is_null();
        let hovered = unsafe { WindowFromPoint(point) };
        let over = |window: HWND| unsafe {
            IsWindowVisible(window).as_bool()
                && (window == hovered || IsChild(window, hovered).as_bool())
        };
        let anchor = if let Some(window) = area
            .filter(|window| over(*window))
            .or_else(|| taskbar.filter(|window| over(*window)))
        {
            Some((RankingTarget::Taskbar, window))
        } else {
            floating
                .filter(|window| over(*window))
                .map(|window| (RankingTarget::Floating, window))
        };
        let region = anchor.map_or_else(
            || {
                if over(self.hwnd) {
                    PointerRegion::Popup
                } else {
                    PointerRegion::Elsewhere
                }
            },
            |(target, _)| PointerRegion::Anchor(target),
        );
        let enabled = self.state.preferences.borrow().popup_enabled;
        let action = self
            .state
            .interaction
            .borrow_mut()
            .tick(now, region, menu, enabled);
        if menu {
            self.dismiss();
        }
        if action == Some(RankingAction::Hide) {
            self.dismiss();
        }
        if let Some(RankingAction::Show(target)) = action {
            if let Some((_, window)) = anchor.filter(|(kind, _)| *kind == target) {
                let mut bounds = RECT::default();
                unsafe {
                    GetWindowRect(window, &raw mut bounds)?;
                }
                if target == RankingTarget::Taskbar {
                    bounds = taskbar_band(bounds, point);
                }
                self.state.anchor.set(Some(Anchor {
                    target,
                    hwnd: window,
                    bounds,
                }));
                self.state.avoidance.replace(PopupAvoidance::default());
                if target == RankingTarget::Floating {
                    self.show_anchored(window)?;
                } else {
                    self.show_at(bounds)?;
                }
            }
        }
        let mut tip_text = format!("TrafficMonitor Rust\n{}", self.state.status.borrow());
        if self.state.preferences.borrow().native_tooltip_enabled {
            let model = self.state.model.borrow();
            for (direction, label) in [(Direction::Upload, "↑"), (Direction::Download, "↓")] {
                for row in model.top(direction) {
                    let _ = write!(
                        tip_text,
                        "\n{label} {} {}",
                        row.identity.name,
                        self.state.unit.get().format(row.rate(direction))
                    );
                }
            }
        }
        if let Some(tip) = self.state.native_tip.borrow_mut().as_mut() {
            let tip_anchor = {
                let preferences = self.state.preferences.borrow();
                anchor
                    .filter(|(target, _)| match target {
                        RankingTarget::Taskbar => preferences.taskbar_tooltip_enabled,
                        RankingTarget::Floating => preferences.floating_tooltip_enabled,
                    })
                    .map(|(_, window)| window)
            };
            tip.observe(now, if menu { None } else { tip_anchor }, point, &tip_text);
        }
        if self.state.visible.get() {
            if let Some(mut anchor) = self.state.anchor.get() {
                if anchor.target == RankingTarget::Floating
                    && !self.state.interaction.borrow().pinned()
                {
                    let mut moved = RECT::default();
                    unsafe {
                        GetWindowRect(anchor.hwnd, &raw mut moved)?;
                    }
                    if moved != anchor.bounds {
                        anchor.bounds = moved;
                        self.state.anchor.set(Some(anchor));
                        self.show_at(moved)?;
                    }
                }
                let mut current = RECT::default();
                unsafe {
                    GetWindowRect(self.hwnd, &raw mut current)?;
                }
                let margin = scale(8, self.state.monitor_dpi.get()).max(4);
                let overlap = native_tooltips().iter().any(|tip| {
                    current.left < tip.right + margin
                        && current.right > tip.left - margin
                        && current.top < tip.bottom + margin
                        && current.bottom > tip.top - margin
                });
                let near = cursor_near(
                    point,
                    current,
                    scale(32, self.state.monitor_dpi.get()),
                    region,
                );
                if self.state.avoidance.borrow_mut().update(now, overlap, near) {
                    self.show_at(anchor.bounds)?;
                }
            }
        }
        Ok(())
    }
}
fn cursor_near(point: POINT, popup: RECT, margin: i32, region: PointerRegion) -> bool {
    !matches!(region, PointerRegion::Anchor(_))
        && point.x >= popup.left - margin
        && point.x < popup.right + margin
        && point.y >= popup.top - margin
        && point.y < popup.bottom + margin
}
fn taskbar_band(bounds: RECT, point: POINT) -> RECT {
    let width = (bounds.right - bounds.left).min(120);
    let left = (point.x - 60).clamp(bounds.left, (bounds.right - width).max(bounds.left));
    RECT {
        left,
        right: left + width,
        ..bounds
    }
}
