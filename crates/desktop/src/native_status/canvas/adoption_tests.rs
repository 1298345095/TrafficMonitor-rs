use super::*;
use crate::{native_status::is_installed, rendering::composition::test_window::Window};
use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        COLOR_GRAYTEXT, CreateSolidBrush, DeleteObject, GetStockObject, HBRUSH, HDC, HGDIOBJ,
        HOLLOW_BRUSH, SetBkColor, SetTextColor,
    },
    UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};

fn label(parent: HWND, id: u16, style: WINDOW_STYLE) -> HWND {
    // SAFETY: fixture owns the standard native child and keeps its parent live.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Native &label && text"),
            WS_CHILD | WS_VISIBLE | style,
            20,
            20,
            360,
            50,
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )
        .unwrap()
    }
}

#[test]
fn adoption_reuses_hwnds_fonts_and_canvas_and_releases_native_ownership() {
    let parent = Window::new();
    let ordinary = label(parent.0, 701, WINDOW_STYLE::default());
    let centered = label(parent.0, 702, WINDOW_STYLE(1));
    let bordered = label(parent.0, 703, WS_BORDER);
    let edit = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("EDIT"),
            w!("copyable"),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_READONLY as u32),
            20,
            90,
            360,
            50,
            Some(parent.0),
            Some(HMENU(704_usize as *mut _)),
            None,
            None,
        )
        .unwrap()
    };
    let mut before = RECT::default();
    // SAFETY: initialized output for the actual fixture child.
    unsafe {
        GetWindowRect(ordinary, &raw mut before).unwrap();
    }
    crate::native_ui_font::apply(parent.0).unwrap();
    let state = lookup(parent.0).unwrap();
    assert!(state.window_owned.get());
    let lifetime = Rc::downgrade(&state);
    assert!(is_installed(ordinary));
    assert!(!is_installed(centered) && !is_installed(bordered) && !is_installed(edit));
    for _ in 0..3 {
        crate::native_ui_font::apply(parent.0).unwrap();
    }
    assert!(Rc::ptr_eq(&state, &lookup(parent.0).unwrap()));
    assert_eq!(state.labels.borrow().len(), 1);
    // SAFETY: inspect retained ID, bounds, standard text and borrowed font without repainting.
    unsafe {
        assert_eq!(GetDlgItem(Some(parent.0), 701).unwrap(), ordinary);
        assert_eq!(GetParent(ordinary).unwrap(), parent.0);
        let mut after = RECT::default();
        GetWindowRect(ordinary, &raw mut after).unwrap();
        assert_eq!(before, after);
        assert_ne!(SendMessageW(ordinary, WM_GETFONT, None, None).0, 0);
        assert_eq!(
            super::super::snapshot(ordinary).unwrap().text,
            "Native &label && text"
        );
        let _ = ShowWindow(ordinary, SW_HIDE);
    }
    state.present().unwrap();
    assert!(!state.renderer.borrow().surface.is_valid());
    let late = label(parent.0, 705, WINDOW_STYLE::default());
    crate::native_ui_font::apply(parent.0).unwrap();
    assert!(is_installed(late));
    assert_eq!(state.labels.borrow().len(), 2);
    drop(state);
    drop(parent);
    assert!(
        lifetime.upgrade().is_none(),
        "native parent retained a canvas/font/label cycle"
    );
}

#[test]
fn adopted_controls_reuse_typed_canvas_and_survive_its_early_drop() {
    let parent = Window::new();
    let canvas = StatusCanvas::create(parent.0).unwrap();
    let owned = canvas
        .create_label(801, "owned", (20, 20, 300, 40))
        .unwrap();
    let borrowed = label(parent.0, 802, WINDOW_STYLE::default());
    let old_style = unsafe { GetWindowLongPtrW(borrowed, GWL_EXSTYLE) };
    crate::native_ui_font::apply(parent.0).unwrap();
    assert!(Rc::ptr_eq(&canvas.state, &lookup(parent.0).unwrap()));
    assert!(!canvas.state.window_owned.get());
    assert_eq!(canvas.state.labels.borrow().len(), 2);
    drop(canvas);
    // SAFETY: the typed group owns only its created child; its adopted sibling returns to native paint.
    unsafe {
        assert!(!IsWindow(Some(owned)).as_bool());
        assert!(IsWindow(Some(borrowed)).as_bool());
        assert!(!is_installed(borrowed));
        assert_eq!(GetWindowLongPtrW(borrowed, GWL_EXSTYLE), old_style);
        assert!(lookup(parent.0).is_none());
        SetWindowTextW(borrowed, w!("Native again")).unwrap();
    }
}

struct Colors {
    mode: Cell<usize>,
    brushes: [HBRUSH; 2],
}
impl Drop for Colors {
    fn drop(&mut self) {
        for brush in self.brushes {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(brush.0));
            }
        }
    }
}
struct Fixture {
    parent: Window,
    colors: Box<Colors>,
}
impl Fixture {
    fn new() -> Self {
        let fixture = Self {
            parent: Window::new(),
            colors: Box::new(Colors {
                mode: Cell::new(0),
                brushes: unsafe {
                    [
                        CreateSolidBrush(COLORREF(0x0030_2010)),
                        CreateSolidBrush(COLORREF(0x00f0_f0f0)),
                    ]
                },
            }),
        };
        unsafe {
            SetWindowSubclass(
                fixture.parent.0,
                Some(colors),
                77,
                (&raw const *fixture.colors) as usize,
            )
            .ok()
            .unwrap();
        }
        fixture
    }
}
unsafe extern "system" fn colors(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    // SAFETY: Fixture destroys its parent before dropping the boxed palette and owned brushes.
    unsafe {
        if message == WM_CTLCOLORSTATIC {
            let colors = &*(data as *const Colors);
            let index = colors.mode.get();
            SetTextColor(
                HDC(wp.0 as *mut _),
                COLORREF(if index == 0 { 0x00ff_ffff } else { 0 }),
            );
            SetBkColor(
                HDC(wp.0 as *mut _),
                COLORREF(if index == 0 { 0x0030_2010 } else { 0x00f0_f0f0 }),
            );
            return LRESULT(if index == 2 {
                GetStockObject(HOLLOW_BRUSH).0 as isize
            } else {
                colors.brushes[index].0 as isize
            });
        }
        DefSubclassProc(hwnd, message, wp, lp)
    }
}

#[test]
fn native_color_brush_disabled_text_and_prefix_policy_reach_actual_gpu_pixels() {
    let fixture = Fixture::new();
    let hwnd = label(fixture.parent.0, 901, WINDOW_STYLE::default());
    crate::native_ui_font::apply(fixture.parent.0).unwrap();
    let state = lookup(fixture.parent.0).unwrap();
    state.renderer.borrow_mut().surface.capture_frames();
    for (mode, expected) in [
        (0, [48, 32, 16, 255]),
        (1, [240, 240, 240, 255]),
        (2, [0; 4]),
    ] {
        fixture.colors.mode.set(mode);
        state.present().unwrap();
        let scene = state.last.borrow().clone().unwrap();
        let row = &scene.rows[0];
        let x = usize::try_from(row.bounds.right - 2).unwrap();
        let y = usize::try_from(row.bounds.bottom - 2).unwrap();
        let offset = (y * scene.size.0 as usize + x) * 4;
        assert_eq!(
            &state.renderer.borrow().surface.pixels()[offset..offset + 4],
            &expected
        );
        assert!(row.snapshot.native_static);
        assert!(row.snapshot.prefix.is_some());
    }
    unsafe {
        let _ = EnableWindow(hwnd, false);
    }
    state.present().unwrap();
    assert_eq!(
        state.last.borrow().as_ref().unwrap().rows[0]
            .palette
            .unwrap()
            .text,
        unsafe { GetSysColor(COLOR_GRAYTEXT) }
    );
    // Drop the extra state reference before the fixture ends to exercise its native-owned lifetime.
    drop(state);
}
