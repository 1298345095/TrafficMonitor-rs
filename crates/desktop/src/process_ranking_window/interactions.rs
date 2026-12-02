//! Owned-window observations adapt the small ranking interaction model to Win32.
use super::{
    Direction, DpiContext, GetWindowRect, HWND, ProcessRankingWindow, RECT, SW_HIDE, ShowWindow,
    scale,
};
use std::fmt::Write as _;
pub(super) use traffic_monitor_rs::native_tooltip::NativeTip;
use traffic_monitor_rs::ranking_interactions::{
    PointerRegion, PopupAvoidance, RankingAction, RankingTarget,
};
use windows::Win32::{
    Foundation::POINT,
    System::{
        SystemInformation::GetTickCount64,
        Threading::{GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::{
        Controls::TOOLTIPS_CLASS,
        WindowsAndMessaging::{
            FindWindowExW, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetCursorPos,
            GetGUIThreadInfo, GetWindowThreadProcessId, IsChild, IsWindowVisible, WindowFromPoint,
        },
    },
};

#[derive(Clone, Copy)]
pub(super) struct Anchor {
    pub(super) target: RankingTarget,
    pub(super) hwnd: HWND,
    pub(super) bounds: RECT,
}

pub(super) fn native_tooltips() -> Vec<RECT> {
    let mut tips = Vec::new();
    // SAFETY: only own-process visible native tooltip metadata is read; no foreign pointers.
    unsafe {
        for class in [
            TOOLTIPS_CLASS,
            traffic_monitor_rs::native_tooltip::CLASS_NAME,
        ] {
            let mut after = None;
            while let Ok(window) = FindWindowExW(None, after, class, None) {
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
    }
    tips
}
impl ProcessRankingWindow {
    pub fn dismiss(&self) {
        if let Some(card) = self.state.hover_card.borrow().as_ref() {
            card.hide();
        }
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
        let popup = self
            .state
            .hover_card
            .borrow()
            .as_ref()
            .map_or(self.hwnd, |card| HWND(card.window() as *mut _));
        let modern = self.state.hover_card.borrow().is_some();
        let region = anchor.map_or_else(
            || {
                if over(popup) {
                    PointerRegion::Popup
                } else {
                    PointerRegion::Elsewhere
                }
            },
            |(target, _)| PointerRegion::Anchor(target),
        );
        let enabled = {
            let preferences = self.state.preferences.borrow();
            preferences.popup_enabled
                && (!modern
                    || anchor.is_none_or(|(target, _)| match target {
                        RankingTarget::Taskbar => preferences.taskbar_tooltip_enabled,
                        RankingTarget::Floating => preferences.floating_tooltip_enabled,
                    }))
        };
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
        if !modern {
            let mut tip_text = format!("TrafficMonitor Rust\n{}", self.state.status.borrow());
            if self.state.preferences.borrow().native_tooltip_enabled {
                let model = self.state.model.borrow();
                for (direction, label) in [(Direction::Upload, "↑"), (Direction::Download, "↓")]
                {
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
                tip.observe(now, if menu { None } else { tip_anchor }, point, &tip_text)?;
            }
        }
        if self.state.visible.get() {
            if popup.0.is_null() {
                return Ok(());
            }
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
                    GetWindowRect(popup, &raw mut current)?;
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
