use super::*;
use crate::rendering::composition::test_window::Window;
use windows::Win32::UI::WindowsAndMessaging::*;

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one native z-order scenario compares both GPU drivers using shared fixtures"
)]
fn labels_draw_over_lower_group_boxes_and_leave_higher_edit_controls_uncovered() {
    let parent = Window::new();
    // SAFETY: all standard controls belong to this hidden fixture; no user desktop is activated.
    let (label, edit) = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!("Group"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_GROUPBOX as u32),
            0,
            0,
            500,
            200,
            Some(parent.0),
            None,
            None,
            None,
        )
        .unwrap();
        let label = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("A long native label"),
            WS_CHILD | WS_VISIBLE,
            20,
            20,
            360,
            50,
            Some(parent.0),
            None,
            None,
            None,
        )
        .unwrap();
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!("copyable"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_READONLY as u32),
            200,
            20,
            180,
            50,
            Some(parent.0),
            None,
            None,
            None,
        )
        .unwrap();
        (label, edit)
    };
    crate::native_ui_font::apply(parent.0).unwrap();
    // Specify the actual stacking contract rather than depending on creation-order defaults.
    unsafe {
        SetWindowPos(
            edit,
            Some(HWND_TOP),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .unwrap();
    }
    let state = lookup(parent.0).unwrap();
    assert!(state.overlays_children.get());
    state.renderer.borrow_mut().surface.capture_frames();
    state.present().unwrap();
    let scene = state.last.borrow().clone().unwrap();
    assert_eq!(scene.rows.len(), 1);
    assert_eq!(
        scene.rows[0].clips.as_ref().unwrap(),
        &[RECT {
            left: 20,
            top: 20,
            right: 200,
            bottom: 70
        }]
    );
    let pixel = |x: usize, y: usize| (y * scene.size.0 as usize + x) * 4;
    let offset = pixel(250, 40);
    assert_eq!(
        &state.renderer.borrow().surface.pixels()[offset..offset + 4],
        &[0; 4],
        "the native edit must remain visible through the GPU layer"
    );
    // Reordering only the native sibling changes the frozen scene and exposes the label below it.
    unsafe {
        SetWindowPos(
            edit,
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .unwrap();
    }
    state.present().unwrap();
    assert_ne!(
        &state.renderer.borrow().surface.pixels()[offset..offset + 4],
        &[0; 4]
    );
    assert_eq!(
        state.last.borrow().as_ref().unwrap().rows[0].bounds,
        RECT {
            left: 20,
            top: 20,
            right: 380,
            bottom: 70
        }
    );
    assert!(super::super::is_installed(label));
}
