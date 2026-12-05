//! Observes native anchors and delegates presentation to the `WinUI` hover card.
#![allow(
    unsafe_code,
    reason = "read-only observations of owned windows and pointer metadata"
)]
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use traffic_monitor_rs::{
    process_ranking::ProcessRankingSettings,
    ranking_interactions::{
        HoverCardBridge, PointerRegion, PopupAvoidance, RankingAction, RankingActivation,
        RankingInteraction, RankingTarget,
    },
};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    System::{
        SystemInformation::GetTickCount64,
        Threading::{GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::{
        Controls::TOOLTIPS_CLASS,
        WindowsAndMessaging::{
            FindWindowExW, GUI_INMENUMODE, GUI_POPUPMENUMODE, GUITHREADINFO, GetCursorPos,
            GetGUIThreadInfo, GetWindowRect, GetWindowThreadProcessId, IsChild, IsWindowVisible,
            WindowFromPoint,
        },
    },
};

const TOOLTIP_MARGIN_DIP: i32 = 8;
const CURSOR_MARGIN_DIP: i32 = 32;
const TASKBAR_ANCHOR_WIDTH_PX: i32 = 120;

#[derive(Clone, Copy)]
struct Anchor {
    target: RankingTarget,
    hwnd: HWND,
    bounds: RECT,
}
pub(super) struct RankingHover {
    preferences: Rc<RefCell<ProcessRankingSettings>>,
    interaction: RefCell<RankingInteraction>,
    hover_card: HoverCardBridge,
    anchor: Cell<Option<Anchor>>,
    avoidance: RefCell<PopupAvoidance>,
}
impl RankingHover {
    pub(super) fn new(
        card: HoverCardBridge,
        preferences: Rc<RefCell<ProcessRankingSettings>>,
    ) -> Self {
        Self {
            preferences,
            interaction: RefCell::new(RankingInteraction::default()),
            hover_card: card,
            anchor: Cell::new(None),
            avoidance: RefCell::new(PopupAvoidance::default()),
        }
    }
    pub(super) fn set_pinned(&self, pinned: bool) {
        self.interaction.borrow_mut().set_pinned(pinned);
        let presentation = self.hover_card.presentation();
        if presentation.visible {
            self.hover_card
                .show(presentation.anchor, self.interaction.borrow().pinned());
        }
    }
    fn show_at(&self, bounds: RECT) {
        self.hover_card
            .show(bounds, self.interaction.borrow().pinned());
    }
    pub fn dismiss(&self) {
        self.hover_card.hide();
        self.interaction.borrow_mut().dismiss();
        self.anchor.set(None);
    }

    pub fn taskbar_click(&self, anchor: HWND) -> windows_result::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        if !self.preferences.borrow().popup_enabled {
            self.dismiss();
            return Ok(());
        }
        let mut bounds = RECT::default();
        let mut point = POINT::default();
        // SAFETY: read metadata for the controller-validated source before changing interaction state.
        unsafe {
            GetWindowRect(anchor, &raw mut bounds)?;
            GetCursorPos(&raw mut point)?;
        }
        self.click_anchor(anchor, bounds, point);
        Ok(())
    }

    fn click_anchor(&self, anchor: HWND, bounds: RECT, point: POINT) {
        let enabled = self.preferences.borrow().popup_enabled;
        if enabled
            && self.anchor.get().is_some_and(|previous| {
                previous.target != RankingTarget::Taskbar || previous.hwnd != anchor
            })
        {
            // A click in another entry explicitly chooses that source instead of toggling
            // the previous source's pinned card off.
            self.interaction.borrow_mut().dismiss();
        }
        let action = self.interaction.borrow_mut().click(enabled);
        if action == Some(RankingAction::Hide) {
            self.dismiss();
        } else if action.is_some() {
            let bounds = taskbar_band(bounds, point);
            self.anchor.set(Some(Anchor {
                target: RankingTarget::Taskbar,
                hwnd: anchor,
                bounds,
            }));
            self.avoidance.replace(PopupAvoidance::default());
            self.show_at(bounds);
        }
    }

    pub fn observe_anchors(
        &self,
        floating: Option<HWND>,
        taskbars: &[(HWND, Option<HWND>)],
    ) -> windows_result::Result<()> {
        let _dpi_context = DpiContext::enter()?;
        // SAFETY: the monotonic clock has no parameters or ownership requirements.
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
        // SAFETY: the output buffer is initialized and sized for this same-thread query.
        unsafe {
            GetGUIThreadInfo(GetCurrentThreadId(), &raw mut gui)?;
        }
        let menu = gui.flags.contains(GUI_INMENUMODE)
            || gui.flags.contains(GUI_POPUPMENUMODE)
            || !gui.hwndMenuOwner.0.is_null();
        // SAFETY: reads window identity at an observed screen point without retaining ownership.
        let hovered = unsafe { WindowFromPoint(point) };
        // SAFETY: window metadata only; stale or null handles simply fail these predicates.
        let over = |window: HWND| unsafe {
            IsWindowVisible(window).as_bool()
                && (window == hovered || IsChild(window, hovered).as_bool())
        };
        let anchor = if let Some(window) = taskbars.iter().find_map(|(taskbar, area)| {
            area.filter(|window| over(*window))
                .or_else(|| over(*taskbar).then_some(*taskbar))
        }) {
            Some((RankingTarget::Taskbar, window))
        } else {
            floating
                .filter(|window| over(*window))
                .map(|window| (RankingTarget::Floating, window))
        };
        let popup = HWND(self.hover_card.window() as *mut _);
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
        self.observe_pointer(now, point, anchor, region, menu, taskbars)
    }

    fn observe_pointer(
        &self,
        now: u64,
        point: POINT,
        anchor: Option<(RankingTarget, HWND)>,
        region: PointerRegion,
        menu: bool,
        taskbars: &[(HWND, Option<HWND>)],
    ) -> windows_result::Result<()> {
        if self.anchor.get().is_some_and(|source| {
            source.target == RankingTarget::Taskbar
                && !taskbars
                    .iter()
                    .any(|(window, area)| *window == source.hwnd || *area == Some(source.hwnd))
        }) {
            self.dismiss();
        }
        let activation = {
            let preferences = self.preferences.borrow();
            let source = anchor
                .map(|(target, _)| target)
                .or_else(|| self.anchor.get().map(|source| source.target));
            if !preferences.popup_enabled
                || (source == Some(RankingTarget::Floating)
                    && !preferences.floating_tooltip_enabled)
            {
                RankingActivation::Disabled
            } else if source == Some(RankingTarget::Taskbar) && !preferences.taskbar_tooltip_enabled
            {
                RankingActivation::Click
            } else {
                RankingActivation::Hover
            }
        };
        let popup = HWND(self.hover_card.window() as *mut _);
        let mut action = self
            .interaction
            .borrow_mut()
            .tick(now, region, menu, activation);
        // Several windows share RankingTarget::Taskbar. A visible, unpinned card must
        // follow the new window even when the interaction kind did not change.
        if action.is_none()
            && activation == RankingActivation::Hover
            && self.interaction.borrow().visible()
            && !self.interaction.borrow().pinned()
            && anchor.is_some_and(|(target, window)| {
                self.anchor
                    .get()
                    .is_some_and(|previous| previous.target != target || previous.hwnd != window)
            })
        {
            action = anchor.map(|(target, _)| RankingAction::Show(target));
        }
        if menu {
            self.dismiss();
        }
        if action == Some(RankingAction::Hide) {
            self.dismiss();
        }
        if let Some(RankingAction::Show(target)) = action
            && let Some((_, window)) = anchor.filter(|(kind, _)| *kind == target)
        {
            let mut bounds = RECT::default();
            // SAFETY: read-only metadata for the observed live anchor.
            unsafe {
                GetWindowRect(window, &raw mut bounds)?;
            }
            if target == RankingTarget::Taskbar {
                bounds = taskbar_band(bounds, point);
            }
            self.anchor.set(Some(Anchor {
                target,
                hwnd: window,
                bounds,
            }));
            self.avoidance.replace(PopupAvoidance::default());
            self.show_at(bounds);
        }
        self.update_placement(popup, point, region, now)
    }

    fn update_placement(
        &self,
        popup: HWND,
        point: POINT,
        region: PointerRegion,
        now: u64,
    ) -> windows_result::Result<()> {
        if self.interaction.borrow().visible() {
            if popup.0.is_null() {
                return Ok(());
            }
            if let Some(mut anchor) = self.anchor.get() {
                if anchor.target == RankingTarget::Floating && !self.interaction.borrow().pinned() {
                    let mut moved = RECT::default();
                    // SAFETY: the controller owns this anchor; only its current bounds are read.
                    unsafe {
                        GetWindowRect(anchor.hwnd, &raw mut moved)?;
                    }
                    if moved != anchor.bounds {
                        anchor.bounds = moved;
                        self.anchor.set(Some(anchor));
                        self.show_at(moved);
                    }
                }
                let mut current = RECT::default();
                // SAFETY: borrowed popup HWND is used only for window metadata.
                unsafe {
                    GetWindowRect(popup, &raw mut current)?;
                }
                // SAFETY: reads DPI for the same borrowed popup HWND.
                let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(popup) }.max(96);
                let margin = scale(TOOLTIP_MARGIN_DIP, dpi).max(4);
                let overlap = native_tooltips().iter().any(|tip| {
                    current.left < tip.right + margin
                        && current.right > tip.left - margin
                        && current.top < tip.bottom + margin
                        && current.bottom > tip.top - margin
                });
                let near = cursor_near(point, current, scale(CURSOR_MARGIN_DIP, dpi), region);
                if self.avoidance.borrow_mut().update(now, overlap, near) {
                    self.show_at(anchor.bounds);
                }
            }
        }
        Ok(())
    }
}
pub(super) fn native_tooltips() -> Vec<RECT> {
    let mut tips = Vec::new();
    // SAFETY: only own-process visible native tooltip metadata is read; no foreign pointers.
    unsafe {
        let mut after = None;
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
fn cursor_near(point: POINT, popup: RECT, margin: i32, region: PointerRegion) -> bool {
    !matches!(region, PointerRegion::Anchor(_))
        && point.x >= popup.left - margin
        && point.x < popup.right + margin
        && point.y >= popup.top - margin
        && point.y < popup.bottom + margin
}
fn taskbar_band(bounds: RECT, point: POINT) -> RECT {
    let width = (bounds.right - bounds.left).min(TASKBAR_ANCHOR_WIDTH_PX);
    let left = (point.x - TASKBAR_ANCHOR_WIDTH_PX / 2)
        .clamp(bounds.left, (bounds.right - width).max(bounds.left));
    RECT {
        left,
        right: left + width,
        ..bounds
    }
}

fn scale(value: i32, dpi: u32) -> i32 {
    value * i32::try_from(dpi).unwrap_or(96) / 96
}

struct DpiContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT);
impl DpiContext {
    fn enter() -> windows_result::Result<Self> {
        // SAFETY: changes only this thread's DPI context; the local guard restores it.
        let previous = unsafe {
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            )
        };
        if previous.0.is_null() {
            Err(windows_result::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: this same-thread guard restores the exact context returned on entry.
        unsafe {
            windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(self.0);
        }
    }
}

#[cfg(test)]
mod tests;
