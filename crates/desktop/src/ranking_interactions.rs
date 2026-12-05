//! Ranking popup interaction decisions; the desktop owns native observations and time.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicIsize, Ordering},
};
use windows::Win32::Foundation::RECT;

/// Value-only presentation shared by the desktop owner and the retained `WinUI` hover surface.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HoverCardPresentation {
    pub visible: bool,
    pub anchor: RECT,
    pub pinned: bool,
}

/// The HWND token is borrowed for metadata only; its creating STA retains window ownership.
#[derive(Clone, Default)]
pub struct HoverCardBridge {
    presentation: Arc<Mutex<HoverCardPresentation>>,
    window: Arc<AtomicIsize>,
}
impl HoverCardBridge {
    /// # Panics
    /// Panics if the presentation mutex was poisoned by a panicking thread.
    pub fn show(&self, anchor: RECT, pinned: bool) {
        *self.presentation.lock().expect("hover presentation") = HoverCardPresentation {
            visible: true,
            anchor,
            pinned,
        };
    }
    /// # Panics
    /// Panics if the presentation mutex was poisoned by a panicking thread.
    pub fn hide(&self) {
        self.presentation
            .lock()
            .expect("hover presentation")
            .visible = false;
    }
    /// # Panics
    /// Panics if the presentation mutex was poisoned by a panicking thread.
    #[must_use]
    pub fn presentation(&self) -> HoverCardPresentation {
        *self.presentation.lock().expect("hover presentation")
    }
    #[must_use]
    pub fn window(&self) -> isize {
        self.window.load(Ordering::Acquire)
    }
    pub fn set_window(&self, window: isize) {
        self.window.store(window, Ordering::Release);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankingTarget {
    Floating,
    Taskbar,
}

fn intersects(a: RECT, b: RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}
fn inflated(mut rect: RECT, margin: i32) -> RECT {
    rect.left -= margin;
    rect.top -= margin;
    rect.right += margin;
    rect.bottom += margin;
    rect
}
/// Physical tracking-tooltip placement next to an already observed pointer.
#[must_use]
pub fn native_tooltip_position(point: (i32, i32), size: (i32, i32), work: RECT) -> (i32, i32) {
    (
        point
            .0
            .saturating_add(16)
            .clamp(work.left + 4, (work.right - size.0 - 4).max(work.left + 4)),
        point
            .1
            .saturating_add(20)
            .clamp(work.top + 4, (work.bottom - size.1 - 4).max(work.top + 4)),
    )
}
/// Avoid movement while the pointer approaches the popup; return only after
/// tooltips have stayed clear for 500 ms (pinned source `tooltip_popup.cpp`).
#[derive(Default)]
pub struct PopupAvoidance {
    avoided: bool,
    clear_since: Option<u64>,
}
impl PopupAvoidance {
    /// Returns whether the native owner should perform one placement pass.
    pub fn update(&mut self, now: u64, overlaps: bool, cursor_near: bool) -> bool {
        if overlaps {
            self.clear_since = None;
            if !cursor_near {
                self.avoided = true;
                return true;
            }
        } else if self.avoided {
            let since = *self.clear_since.get_or_insert(now);
            if now.saturating_sub(since) >= 500 && !cursor_near {
                *self = Self::default();
                return true;
            }
        }
        false
    }
}
/// Keeps the complete 650×620 logical layout readable within a smaller work area.
/// Normal monitors use their actual DPI; only an oversized popup reduces density.
#[must_use]
pub fn popup_layout_dpi(work: RECT, dpi: u32) -> u32 {
    let dpi = i64::from(dpi.max(1));
    let margin = (4 * dpi / 96).max(4);
    let width = (i64::from(work.right) - i64::from(work.left) - 2 * margin).max(1);
    let height = (i64::from(work.bottom) - i64::from(work.top) - 2 * margin).max(1);
    u32::try_from(dpi.min(width * 96 / 650).min(height * 96 / 620).max(1)).unwrap_or(1)
}

/// Placement on the anchor's monitor, with source side preference and tooltip avoidance.
#[must_use]
pub fn popup_position(anchor: RECT, work: RECT, size: (i32, i32), dpi: u32, tips: &[RECT]) -> RECT {
    let scale = |n: i32| n * i32::try_from(dpi).unwrap_or(96) / 96;
    let margin = scale(4).max(4);
    let gap = scale(8).max(4);
    let width = size.0.min((work.right - work.left - 2 * margin).max(1));
    let height = size.1.min((work.bottom - work.top - 2 * margin).max(1));
    let bottom = anchor.bottom >= work.bottom - 2;
    let top = !bottom && anchor.top <= work.top + 2;
    let left = !bottom && !top && anchor.left <= work.left + 2;
    let right = !bottom && !top && !left && anchor.right >= work.right - 2;
    let horizontal = bottom || top || (!left && !right);
    let centered_x = anchor.left + (anchor.right - anchor.left - width) / 2;
    let centered_y = anchor.top + (anchor.bottom - anchor.top - height) / 2;
    let mut x = if left {
        anchor.right + margin
    } else if right {
        anchor.left - width - margin
    } else {
        centered_x
    };
    let mut y = if bottom {
        anchor.top - height - margin
    } else if top {
        anchor.bottom + margin
    } else if left || right {
        centered_y
    } else if anchor.top - height - margin >= work.top {
        anchor.top - height - margin
    } else {
        anchor.bottom + margin
    };
    let clamp = |x: i32, y: i32| {
        (
            x.clamp(
                work.left + margin,
                (work.right - width - margin).max(work.left + margin),
            ),
            y.clamp(
                work.top + margin,
                (work.bottom - height - margin).max(work.top + margin),
            ),
        )
    };
    (x, y) = clamp(x, y);
    for _ in 0..4 {
        let Some(tip) = tips.iter().map(|tip| inflated(*tip, gap)).find(|tip| {
            intersects(
                RECT {
                    left: x,
                    top: y,
                    right: x + width,
                    bottom: y + height,
                },
                *tip,
            )
        }) else {
            break;
        };
        // Prefer lateral displacement so the native tip keeps its original position.
        let secondary = if horizontal {
            if tip.right + margin + width <= work.right - margin {
                Some((tip.right + margin, y))
            } else if tip.left - width - margin >= work.left + margin {
                Some((tip.left - width - margin, y))
            } else {
                None
            }
        } else if tip.bottom + margin + height <= work.bottom - margin {
            Some((x, tip.bottom + margin))
        } else if tip.top - height - margin >= work.top + margin {
            Some((x, tip.top - height - margin))
        } else {
            None
        };
        let primary = if bottom || (!top && !left && !right) {
            (tip.top - height >= work.top + margin).then_some((x, tip.top - height))
        } else if top {
            (tip.bottom + height <= work.bottom - margin).then_some((x, tip.bottom))
        } else if left {
            (tip.right + width <= work.right - margin).then_some((tip.right, y))
        } else {
            (tip.left - width >= work.left + margin).then_some((tip.left - width, y))
        };
        let opposite = if bottom || (!top && !left && !right) {
            (x, anchor.bottom + margin)
        } else if top {
            (x, anchor.top - height - margin)
        } else if left {
            (anchor.left - width - margin, y)
        } else {
            (anchor.right + margin, y)
        };
        (x, y) = secondary.or(primary).unwrap_or(opposite);
    }
    (x, y) = clamp(x, y);
    RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerRegion {
    Anchor(RankingTarget),
    Popup,
    Elsewhere,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankingAction {
    Show(RankingTarget),
    Hide,
}

/// Whether the current source permits automatic opening or explicit clicks only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RankingActivation {
    Disabled,
    Hover,
    Click,
}

/// Pinned-source timing: 400 ms to show, 300 ms grace after leaving anchor and popup.
#[derive(Default)]
pub struct RankingInteraction {
    visible: bool,
    pinned: bool,
    target: Option<RankingTarget>,
    hover_since: Option<u64>,
    leave_since: Option<u64>,
}
const HOVER_DELAY_MS: u64 = 400;
const LEAVE_GRACE_MS: u64 = 300;
impl RankingInteraction {
    #[must_use]
    pub const fn visible(&self) -> bool {
        self.visible
    }
    #[must_use]
    pub const fn pinned(&self) -> bool {
        self.pinned
    }
    /// A card's pin button changes persistence without dismissing the visible card.
    pub fn set_pinned(&mut self, pinned: bool) {
        if self.visible {
            self.pinned = pinned;
            self.leave_since = None;
        }
    }
    /// Taskbar click pins a hover popup, then a second click dismisses it.
    pub fn click(&mut self, enabled: bool) -> Option<RankingAction> {
        if !enabled {
            return None;
        }
        if self.visible && self.pinned {
            self.dismiss()
        } else {
            self.visible = true;
            self.pinned = true;
            self.target = Some(RankingTarget::Taskbar);
            self.leave_since = None;
            Some(RankingAction::Show(RankingTarget::Taskbar))
        }
    }
    /// Explicit close, right click, or opening details resets the hover session.
    pub fn dismiss(&mut self) -> Option<RankingAction> {
        let visible = self.visible;
        *self = Self::default();
        visible.then_some(RankingAction::Hide)
    }
    /// Advance from one UI-thread observation. Time is monotonic milliseconds.
    pub fn tick(
        &mut self,
        now: u64,
        pointer: PointerRegion,
        menu_open: bool,
        activation: RankingActivation,
    ) -> Option<RankingAction> {
        if menu_open || activation == RankingActivation::Disabled {
            return self.dismiss();
        }
        match pointer {
            PointerRegion::Anchor(target) => {
                self.leave_since = None;
                if activation == RankingActivation::Click {
                    self.hover_since = None;
                } else if self.target != Some(target) || self.hover_since.is_none() {
                    self.target = Some(target);
                    self.hover_since = Some(now);
                }
                if activation == RankingActivation::Hover
                    && !self.visible
                    && now.saturating_sub(self.hover_since.unwrap_or(now)) >= HOVER_DELAY_MS
                {
                    self.visible = true;
                    return Some(RankingAction::Show(target));
                }
            }
            PointerRegion::Popup => self.leave_since = None,
            PointerRegion::Elsewhere => {
                self.hover_since = None;
                if self.visible && !self.pinned {
                    let since = *self.leave_since.get_or_insert(now);
                    if now.saturating_sub(since) >= LEAVE_GRACE_MS {
                        self.visible = false;
                        self.target = None;
                        return Some(RankingAction::Hide);
                    }
                } else {
                    self.target = None;
                }
            }
        }
        None
    }
}
