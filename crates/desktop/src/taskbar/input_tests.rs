use super::*;
use crate::{display_settings::DisplaySettings, rendering::composition::test_window::Window};
use windows::Win32::UI::WindowsAndMessaging::{
    CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, ChildWindowFromPointEx,
};

#[test]
fn native_composition_children_remain_targets_when_user_skips_transparent_siblings() {
    // The parent stays hidden. USER child selection needs no input desktop or real cursor.
    let parent = Window::new();
    let content = DisplaySettings::default().content(None);
    let font_spec = TaskbarFont::default();
    let font = create_font(&font_spec).unwrap();
    let layout = measure(&font.0, 96, &content, Axis::Horizontal, 48).unwrap();
    let state = view_state(parent.0, font, font_spec, content, layout);
    let view = RECT {
        left: 0,
        top: 0,
        right: layout.extent,
        bottom: 48,
    };
    register_view_class().unwrap();
    let window = Window(
        create_child(
            parent.0,
            view,
            &state,
            &wide("monitor"),
            Backdrop::NativeXaml,
        )
        .unwrap(),
    );
    let area_bounds = RECT {
        left: view.right,
        right: view.right + 100,
        ..view
    };
    let area = ranking_area::RankingArea::create(
        parent.0,
        parent.0,
        area_bounds,
        true,
        Backdrop::NativeXaml,
    )
    .unwrap();
    // SAFETY: only fixture children under an invisible parent are marked visible; never activate.
    unsafe {
        let _ = ShowWindow(window.0, SW_SHOWNOACTIVATE);
        for (target, x) in [
            (window.0, view.left + 2),
            (area.hwnd().unwrap(), area_bounds.left + 2),
        ] {
            assert_eq!(
                ChildWindowFromPointEx(
                    parent.0,
                    POINT { x, y: 2 },
                    CWP_SKIPDISABLED | CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT
                ),
                target,
                "USER skipped the native composition pointer target"
            );
        }
    }
    drop(area);
    drop(window);
    drop(state);
}
