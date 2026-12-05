use super::*;
use windows::Win32::{
    Foundation::HWND,
    System::{
        StationsAndDesktops::{
            CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, DESKTOP_CREATEWINDOW,
            DESKTOP_READOBJECTS, DESKTOP_WRITEOBJECTS, GetThreadDesktop, HDESK, SetThreadDesktop,
        },
        Threading::GetCurrentThreadId,
    },
    UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
};
use windows_strings::{PCWSTR, w};

struct Desktop {
    previous: HDESK,
    private: HDESK,
}
impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: all fixture windows have dropped before restoring this fresh thread's desktop.
        unsafe {
            SetThreadDesktop(self.previous).unwrap();
            CloseDesktop(self.private).unwrap();
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: the hidden fixture window belongs only to this thread and desktop.
        unsafe { DestroyWindow(self.0).unwrap() };
    }
}

fn with_anchors(test: impl FnOnce(HWND, HWND) + Send + 'static) {
    std::thread::spawn(move || {
        let name: Vec<_> = format!(
            "TrafficMonitor.Hover.Test.{}.{}\0",
            std::process::id(),
            // SAFETY: only the current thread's scalar identity is queried.
            unsafe { GetCurrentThreadId() }
        )
        .encode_utf16()
        .collect();
        // SAFETY: a fresh thread creates an invisible desktop; it never becomes the input desktop.
        let desktop = unsafe {
            let previous = GetThreadDesktop(GetCurrentThreadId()).unwrap();
            let private = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                DESKTOP_CREATEWINDOW.0 | DESKTOP_READOBJECTS.0 | DESKTOP_WRITEOBJECTS.0,
                None,
            )
            .unwrap();
            SetThreadDesktop(private).unwrap();
            Desktop { previous, private }
        };
        let dpi = DpiContext::enter().unwrap();
        let create = |left| {
            // SAFETY: predefined STATIC needs no callback state; the local owner destroys it.
            Window(unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("STATIC"),
                    None,
                    WS_POPUP,
                    left,
                    900,
                    100,
                    48,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap()
            })
        };
        let first = create(-1200);
        let second = create(1600);
        test(first.0, second.0);
        drop(second);
        drop(first);
        drop(dpi);
        drop(desktop);
    })
    .join()
    .unwrap();
}

fn observe(hover: &RankingHover, now: u64, window: HWND, taskbars: &[(HWND, Option<HWND>)]) {
    let mut bounds = RECT::default();
    // SAFETY: the test retains both fixture windows through this production observation path.
    unsafe { GetWindowRect(window, &raw mut bounds).unwrap() };
    hover
        .observe_pointer(
            now,
            POINT {
                x: bounds.left + 50,
                y: bounds.top + 24,
            },
            Some((RankingTarget::Taskbar, window)),
            PointerRegion::Anchor(RankingTarget::Taskbar),
            false,
            taskbars,
        )
        .unwrap();
}

#[test]
fn unpinned_popup_moves_to_another_taskbar_without_waiting_to_hide() {
    with_anchors(|first, second| {
        let bridge = HoverCardBridge::default();
        let hover = RankingHover::new(
            bridge.clone(),
            Rc::new(RefCell::new(ProcessRankingSettings::default())),
        );
        let taskbars = [(first, None), (second, None)];
        observe(&hover, 0, first, &taskbars);
        assert!(!bridge.presentation().visible);
        observe(&hover, 400, first, &taskbars);
        assert_eq!(bridge.presentation().anchor.left, -1200);
        observe(&hover, 500, second, &taskbars);
        assert_eq!(
            bridge.presentation().anchor.left,
            1600,
            "visible popup retained the previous taskbar anchor"
        );
        hover.set_pinned(true);
        observe(&hover, 600, first, &taskbars);
        assert_eq!(bridge.presentation().anchor.left, 1600);
        hover.set_pinned(false);
        observe(&hover, 700, first, &taskbars);
        assert_eq!(bridge.presentation().anchor.left, -1200);
    });
}

#[test]
fn removing_the_pinned_source_dismisses_it_but_removing_another_display_does_not() {
    with_anchors(|first, second| {
        let bridge = HoverCardBridge::default();
        let hover = RankingHover::new(
            bridge.clone(),
            Rc::new(RefCell::new(ProcessRankingSettings::default())),
        );
        let taskbars = [(first, None), (second, None)];
        observe(&hover, 0, first, &taskbars);
        observe(&hover, 400, first, &taskbars);
        hover.set_pinned(true);
        hover
            .observe_pointer(
                500,
                POINT::default(),
                None,
                PointerRegion::Elsewhere,
                false,
                &[(first, None)],
            )
            .unwrap();
        assert!(bridge.presentation().visible);
        hover
            .observe_pointer(
                600,
                POINT::default(),
                None,
                PointerRegion::Elsewhere,
                false,
                &[],
            )
            .unwrap();
        assert!(
            !bridge.presentation().visible,
            "pinned popup outlived its selected taskbar source"
        );
        assert!(!hover.interaction.borrow().pinned());
        observe(&hover, 700, second, &[(second, None)]);
        observe(&hover, 1100, second, &[(second, None)]);
        assert_eq!(bridge.presentation().anchor.left, 1600);
        assert!(bridge.presentation().visible);
    });
}

#[test]
fn clicking_another_taskbar_reanchors_a_pinned_card_and_clicking_it_again_hides_it() {
    with_anchors(|first, second| {
        let bridge = HoverCardBridge::default();
        let hover = RankingHover::new(
            bridge.clone(),
            Rc::new(RefCell::new(ProcessRankingSettings::default())),
        );
        let mut bounds = RECT::default();
        // SAFETY: both source windows remain owned by this invisible desktop fixture.
        unsafe { GetWindowRect(first, &raw mut bounds).unwrap() };
        hover.click_anchor(
            first,
            bounds,
            POINT {
                x: bounds.left + 50,
                y: bounds.top + 24,
            },
        );
        assert!(bridge.presentation().pinned);
        unsafe { GetWindowRect(second, &raw mut bounds).unwrap() };
        let point = POINT {
            x: bounds.left + 50,
            y: bounds.top + 24,
        };
        hover.click_anchor(second, bounds, point);
        assert!(
            bridge.presentation().visible,
            "clicking another taskbar dismissed its card"
        );
        assert!(bridge.presentation().pinned);
        assert_eq!(bridge.presentation().anchor.left, 1600);
        hover.click_anchor(second, bounds, point);
        assert!(!bridge.presentation().visible);
    });
}

#[test]
fn click_only_setting_keeps_the_clicked_anchor_without_hover_opening_or_following() {
    with_anchors(|first, second| {
        let bridge = HoverCardBridge::default();
        let preferences = Rc::new(RefCell::new(ProcessRankingSettings {
            taskbar_tooltip_enabled: false,
            ..ProcessRankingSettings::default()
        }));
        let hover = RankingHover::new(bridge.clone(), Rc::clone(&preferences));
        let taskbars = [(first, None), (second, None)];
        for (now, source) in [(0, first), (400, first), (1000, second), (1400, second)] {
            observe(&hover, now, source, &taskbars);
            assert!(!bridge.presentation().visible);
        }
        let bounds = RECT {
            left: -1200,
            top: 900,
            right: -1100,
            bottom: 948,
        };
        let point = POINT { x: -1150, y: 924 };
        hover.click_anchor(first, bounds, point);
        observe(&hover, 1500, first, &taskbars);
        assert!(bridge.presentation().visible && bridge.presentation().pinned);
        observe(&hover, 1900, second, &taskbars);
        assert_eq!(bridge.presentation().anchor.left, bounds.left);

        hover.set_pinned(false);
        observe(&hover, 2000, second, &taskbars);
        assert!(bridge.presentation().visible);
        assert_eq!(bridge.presentation().anchor.left, bounds.left);
        hover.set_pinned(true);
        hover.click_anchor(first, bounds, point);
        observe(&hover, 2100, first, &taskbars);
        observe(&hover, 2500, first, &taskbars);
        assert!(
            !bridge.presentation().visible,
            "click-close must not immediately reopen on hover"
        );

        preferences.borrow_mut().taskbar_tooltip_enabled = true;
        observe(&hover, 2600, first, &taskbars);
        assert!(!bridge.presentation().visible);
        observe(&hover, 3000, first, &taskbars);
        assert!(bridge.presentation().visible);
        preferences.borrow_mut().popup_enabled = false;
        observe(&hover, 3100, first, &taskbars);
        assert!(!bridge.presentation().visible);
        hover.click_anchor(first, bounds, point);
        assert!(!bridge.presentation().visible);
        assert!(preferences.borrow().floating_tooltip_enabled);
    });
}
