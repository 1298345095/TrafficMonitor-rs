use traffic_monitor_rs::process_ranking::{ProcessRankingSettings, RankingColorMode};
use traffic_monitor_rs::ranking_interactions::{
    PointerRegion, RankingAction, RankingActivation, RankingInteraction, RankingTarget,
};
use traffic_monitor_rs::ranking_interactions::{PopupAvoidance, popup_position};
use windows::Win32::Foundation::RECT;

#[test]
fn hover_waits_keeps_the_popup_and_leaves_with_a_grace_period() {
    let mut interaction = RankingInteraction::default();
    let floating = PointerRegion::Anchor(RankingTarget::Floating);
    assert_eq!(
        interaction.tick(1_000, floating, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(1_399, floating, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(1_400, floating, false, RankingActivation::Hover),
        Some(RankingAction::Show(RankingTarget::Floating))
    );
    assert_eq!(
        interaction.tick(1_450, PointerRegion::Popup, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(
            1_500,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            1_799,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            1_800,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        Some(RankingAction::Hide)
    );
    assert!(!interaction.visible());
}

#[test]
fn taskbar_pin_toggles_and_menu_or_disabled_popup_resets_hover() {
    let mut interaction = RankingInteraction::default();
    assert_eq!(
        interaction.click(true),
        Some(RankingAction::Show(RankingTarget::Taskbar))
    );
    assert_eq!(
        interaction.tick(
            1_000,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            9_000,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(interaction.click(true), Some(RankingAction::Hide));
    assert_eq!(
        interaction.click(true),
        Some(RankingAction::Show(RankingTarget::Taskbar))
    );
    assert_eq!(
        interaction.tick(
            10_000,
            PointerRegion::Elsewhere,
            true,
            RankingActivation::Hover
        ),
        Some(RankingAction::Hide)
    );
    let floating = PointerRegion::Anchor(RankingTarget::Floating);
    assert_eq!(
        interaction.tick(10_100, floating, true, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(10_200, floating, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(10_599, floating, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(10_600, floating, false, RankingActivation::Hover),
        Some(RankingAction::Show(RankingTarget::Floating))
    );
    assert_eq!(
        interaction.tick(10_700, floating, false, RankingActivation::Disabled),
        Some(RankingAction::Hide)
    );
    assert_eq!(interaction.click(false), None);
}

#[test]
fn exact_plugin_options_migrate_without_guessing_unknown_keys() {
    let defaults: ProcessRankingSettings =
        serde_json::from_str(r#"{"version":1,"show_process_name":false}"#).unwrap();
    assert!(defaults.popup_enabled && defaults.native_tooltip_enabled);
    assert!(defaults.taskbar_tooltip_enabled && defaults.floating_tooltip_enabled);
    assert!(!defaults.transparent_area);
    assert_eq!(defaults.transparent_width, 100);
    let imported = defaults
        .with_legacy_options(
            br#"{
        "transparent_width": 245, "popup_enabled": false,
        "show_speed_items": false, "color_mode": 1, "unknown_option": 99
    }"#,
        )
        .unwrap();
    assert!(!imported.show_process_name);
    assert!(!imported.popup_enabled && !imported.native_tooltip_enabled);
    assert_eq!(imported.transparent_width, 245);
    assert_eq!(imported.color_mode, RankingColorMode::Dark);
    assert!(
        defaults
            .with_legacy_options(br#"{"transparent_width":501}"#)
            .is_err()
    );
    assert!(
        defaults
            .with_legacy_options(br#"{"popup_enabled":"false"}"#)
            .is_err()
    );
    assert!(
        defaults
            .with_legacy_options(br#"{"color_mode":3}"#)
            .is_err()
    );
}

#[test]
fn click_mode_never_arms_hover_and_keeps_clicked_cards_until_dismissed() {
    let mut interaction = RankingInteraction::default();
    let anchor = PointerRegion::Anchor(RankingTarget::Taskbar);
    for now in [0, 400, 10_000] {
        assert_eq!(
            interaction.tick(now, anchor, false, RankingActivation::Click),
            None
        );
        assert!(!interaction.visible());
    }
    assert_eq!(
        interaction.click(true),
        Some(RankingAction::Show(RankingTarget::Taskbar))
    );
    assert_eq!(
        interaction.tick(11_000, anchor, false, RankingActivation::Click),
        None
    );
    assert!(interaction.visible() && interaction.pinned());
    interaction.set_pinned(false);
    assert_eq!(
        interaction.tick(11_100, anchor, false, RankingActivation::Click),
        None
    );
    assert!(interaction.visible());
    assert_eq!(
        interaction.tick(
            11_200,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Click
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            11_500,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Click
        ),
        Some(RankingAction::Hide)
    );
    assert_eq!(
        interaction.tick(12_000, anchor, false, RankingActivation::Click),
        None
    );
    assert_eq!(
        interaction.tick(12_399, anchor, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(12_798, anchor, false, RankingActivation::Hover),
        None
    );
    assert_eq!(
        interaction.tick(12_799, anchor, false, RankingActivation::Hover),
        Some(RankingAction::Show(RankingTarget::Taskbar))
    );
}

#[test]
fn card_pin_keeps_the_visible_session_and_unpin_restores_the_leave_grace() {
    let mut interaction = RankingInteraction::default();
    interaction.tick(
        0,
        PointerRegion::Anchor(RankingTarget::Floating),
        false,
        RankingActivation::Hover,
    );
    assert_eq!(
        interaction.tick(
            400,
            PointerRegion::Anchor(RankingTarget::Floating),
            false,
            RankingActivation::Hover
        ),
        Some(RankingAction::Show(RankingTarget::Floating))
    );
    interaction.set_pinned(true);
    assert!(interaction.pinned());
    assert_eq!(
        interaction.tick(
            10_000,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    interaction.set_pinned(false);
    assert!(interaction.visible());
    assert_eq!(
        interaction.tick(
            10_100,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            10_399,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        None
    );
    assert_eq!(
        interaction.tick(
            10_400,
            PointerRegion::Elsewhere,
            false,
            RankingActivation::Hover
        ),
        Some(RankingAction::Hide)
    );
}

#[test]
fn popup_uses_anchor_monitor_and_steps_sideways_around_native_tooltip() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1000,
    };
    let anchor = RECT {
        left: 600,
        top: 1000,
        right: 720,
        bottom: 1040,
    };
    assert_eq!(
        popup_position(anchor, work, (400, 600), 96, &[]),
        RECT {
            left: 460,
            top: 396,
            right: 860,
            bottom: 996
        }
    );
    let tip = RECT {
        left: 460,
        top: 396,
        right: 650,
        bottom: 440,
    };
    assert_eq!(
        popup_position(anchor, work, (400, 600), 96, &[tip]),
        RECT {
            left: 662,
            top: 396,
            right: 1062,
            bottom: 996
        }
    );
    let secondary = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1000,
    };
    let left_anchor = RECT {
        left: -1920,
        top: 300,
        right: -1900,
        bottom: 420,
    };
    let positioned = popup_position(left_anchor, secondary, (400, 600), 144, &[]);
    assert_eq!(
        positioned,
        RECT {
            left: -1894,
            top: 60,
            right: -1494,
            bottom: 660
        }
    );
}

#[test]
fn popup_complete_layout_fits_a_small_work_area_at_high_dpi() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    let anchor = RECT {
        left: 600,
        top: 1040,
        right: 840,
        bottom: 1080,
    };
    let placed = popup_position(anchor, work, (1300, 1240), 192, &[]);
    assert!(placed.left >= work.left && placed.top >= work.top);
    assert!(
        placed.right <= work.right && placed.bottom <= work.bottom,
        "{placed:?}"
    );
    let layout_dpi = traffic_monitor_rs::ranking_interactions::popup_layout_dpi(work, 192);
    assert!(
        layout_dpi >= 144,
        "the common small screen still has a readable layout density"
    );
    let scale = |value| value * i32::try_from(layout_dpi).unwrap() / 96;
    let fitted = popup_position(anchor, work, (scale(650), scale(620)), 192, &[]);
    for (left, top, width, height) in [
        (18, 510, 260, 30),
        (280, 510, 75, 30),
        (365, 510, 115, 30),
        (495, 510, 115, 30),
    ] {
        assert!(fitted.left + scale(left) >= work.left);
        assert!(fitted.top + scale(top) >= work.top);
        assert!(fitted.left + scale(left + width) <= fitted.right);
        assert!(fitted.top + scale(top + height) <= fitted.bottom);
        assert!(fitted.bottom <= work.bottom && fitted.right <= work.right);
    }
}

#[test]
fn tooltip_avoidance_freezes_the_button_approach_then_waits_for_clearance() {
    let mut avoidance = PopupAvoidance::default();
    assert!(!avoidance.update(1_000, true, true));
    assert!(avoidance.update(1_100, true, false));
    assert!(!avoidance.update(1_200, false, false));
    assert!(!avoidance.update(1_699, false, false));
    assert!(!avoidance.update(1_700, false, true));
    assert!(avoidance.update(1_800, false, false));
    assert!(!avoidance.update(2_400, false, false));
}

#[test]
fn measured_native_tooltip_fits_recorded_taskbar_edge_and_popup_avoids_it() {
    let work = RECT {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1540,
    };
    let (x, y) = traffic_monitor_rs::ranking_interactions::native_tooltip_position(
        (2103, 1570),
        (420, 52),
        work,
    );
    assert!(x >= work.left && y >= work.top);
    assert!(
        x + 420 <= work.right && y + 52 <= work.bottom,
        "({x},{y})–({},{})",
        x + 420,
        y + 52
    );
    let tip = RECT {
        left: x,
        top: y,
        right: x + 420,
        bottom: y + 52,
    };
    let popup = popup_position(
        RECT {
            left: 2013,
            top: 1540,
            right: 2193,
            bottom: 1600,
        },
        work,
        (975, 930),
        144,
        &[tip],
    );
    assert!(
        popup.right <= tip.left
            || popup.left >= tip.right
            || popup.bottom <= tip.top
            || popup.top >= tip.bottom
    );
}
