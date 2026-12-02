#![allow(
    unsafe_code,
    reason = "exact production tooltip adapter on a private invisible desktop"
)]
use traffic_monitor_rs::native_tooltip as native_tip;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, WPARAM},
        Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        },
        System::{
            StationsAndDesktops::{
                CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, GetThreadDesktop, HDESK,
                SetThreadDesktop,
            },
            Threading::GetCurrentThreadId,
            Variant::VARIANT,
        },
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible, ROLE_SYSTEM_TOOLTIP},
            HiDpi::{
                AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetThreadDpiAwarenessContext,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{GetActiveWindow, GetFocus},
            WindowsAndMessaging::*,
        },
    },
    core::{Interface, PCWSTR, w},
};
thread_local! {
    static ORIGINAL_PROC: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
    static TIP_MESSAGES: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}
unsafe extern "system" fn observe_tip_messages(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    TIP_MESSAGES.with(|messages| {
        let (updates, activations) = messages.get();
        messages.set((
            updates + usize::from(message == WM_SETTEXT),
            activations + usize::from(message == WM_SHOWWINDOW),
        ));
    });
    // SAFETY: this fixture saves the live same-thread tooltip procedure before subclassing;
    // the tooltip is destroyed before the thread-local storage is released.
    unsafe {
        CallWindowProcW(
            std::mem::transmute::<isize, WNDPROC>(ORIGINAL_PROC.with(std::cell::Cell::get)),
            hwnd,
            message,
            wp,
            lp,
        )
    }
}
struct Desktop(HDESK, HDESK);
impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: every owned window has already been destroyed on this thread.
        unsafe {
            SetThreadDesktop(self.0).unwrap();
            CloseDesktop(self.1).unwrap();
        }
    }
}
struct Dpi(DPI_AWARENESS_CONTEXT);
impl Drop for Dpi {
    fn drop(&mut self) {
        // SAFETY: restore the exact context saved by this worker thread.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: owned same-thread parent outlives its tooltip.
        unsafe {
            DestroyWindow(self.0).unwrap();
        }
    }
}
#[test]
#[allow(
    clippy::too_many_lines,
    reason = "one private fixture keeps native tooltip, retained text, DPI and desktop lifetimes together"
)]
fn production_tracking_tooltip_fits_the_anchor_work_area_at_recorded_pointer() {
    std::thread::spawn(|| {
        // SAFETY: fresh worker never switches the input desktop or mutates the pointer.
        unsafe {
            let name: Vec<_> = format!(
                "TrafficMonitorRs.TipEdge.{}.{}",
                std::process::id(),
                GetCurrentThreadId()
            )
            .encode_utf16()
            .chain(Some(0))
            .collect();
            let desktop = Desktop(
                GetThreadDesktop(GetCurrentThreadId()).unwrap(),
                CreateDesktopW(
                    PCWSTR(name.as_ptr()),
                    None,
                    None,
                    DESKTOP_CONTROL_FLAGS(0),
                    0x01ff,
                    None,
                )
                .unwrap(),
            );
            SetThreadDesktop(desktop.1).unwrap();
            let context = GetThreadDpiAwarenessContext();
            let dpi = Dpi(SetThreadDpiAwarenessContext(
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            ));
            let parent = Window(
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("STATIC"),
                    w!("recorded taskbar anchor"),
                    WS_POPUP,
                    2013,
                    1540,
                    180,
                    60,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap(),
            );
            let active = GetActiveWindow();
            let focus = GetFocus();
            let first = native_tip::NativeTip::create(parent.0).unwrap();
            let first_hwnd = FindWindowExW(None, None, native_tip::CLASS_NAME, None).unwrap();
            drop(first);
            assert!(
                !IsWindow(Some(first_hwnd)).as_bool(),
                "tip-first destruction releases its HWND"
            );
            let mut tip = native_tip::NativeTip::create(parent.0).unwrap();
            let text = String::from("TrafficMonitor Rust\n未安装。基础监控可正常使用。");
            tip.observe(0, Some(parent.0), POINT { x: 2103, y: 1570 }, &text)
                .unwrap();
            let hwnd = FindWindowExW(None, None, native_tip::CLASS_NAME, None).unwrap();
            assert!(
                !IsWindowVisible(hwnd).as_bool(),
                "first observation keeps 500ms delay"
            );
            tip.observe(600, Some(parent.0), POINT { x: 2103, y: 1570 }, &text)
                .unwrap();
            drop(text);
            let hwnd = FindWindowExW(None, None, native_tip::CLASS_NAME, None).unwrap();
            assert_eq!(GetWindow(hwnd, GW_OWNER).unwrap(), parent.0);
            assert!(IsWindowVisible(hwnd).as_bool());
            assert_eq!(GetActiveWindow(), active);
            assert_eq!(GetFocus(), focus);
            let mut rect = windows::Win32::Foundation::RECT::default();
            GetWindowRect(hwnd, &raw mut rect).unwrap();
            let mut monitor = MONITORINFO {
                cbSize: u32::try_from(std::mem::size_of::<MONITORINFO>()).unwrap(),
                ..Default::default()
            };
            GetMonitorInfoW(
                MonitorFromWindow(parent.0, MONITOR_DEFAULTTONEAREST),
                &raw mut monitor,
            )
            .ok()
            .unwrap();
            assert!(
                rect.left >= monitor.rcWork.left
                    && rect.top >= monitor.rcWork.top
                    && rect.right <= monitor.rcWork.right
                    && rect.bottom <= monitor.rcWork.bottom,
                "measured native tooltip {rect:?} exceeds anchor work area {:?}",
                monitor.rcWork
            );
            let mut output = [0_u16; 512];
            GetWindowTextW(hwnd, &mut output);
            assert!(String::from_utf16_lossy(&output).starts_with("TrafficMonitor Rust"));
            let mut accessible: Option<IAccessible> = None;
            AccessibleObjectFromWindow(
                hwnd,
                OBJID_CLIENT.0.cast_unsigned(),
                &IAccessible::IID,
                (&raw mut accessible).cast(),
            )
            .unwrap();
            let accessible: IAccessible = accessible.unwrap();
            let child = VARIANT::from(0_i32);
            assert_eq!(
                i32::try_from(&accessible.get_accRole(&child).unwrap()).unwrap(),
                i32::try_from(ROLE_SYSTEM_TOOLTIP).unwrap()
            );
            assert!(
                accessible
                    .get_accName(&child)
                    .unwrap()
                    .display()
                    .to_string()
                    .starts_with("TrafficMonitor Rust")
            );
            drop(accessible);
            assert_eq!(
                SendMessageW(hwnd, WM_MOUSEACTIVATE, None, None).0,
                MA_NOACTIVATE.cast_signed() as isize
            );
            assert_eq!(
                SendMessageW(hwnd, WM_NCHITTEST, None, None).0,
                HTTRANSPARENT as isize
            );
            let stable = rect;
            ORIGINAL_PROC.with(|original| {
                original.set(SetWindowLongPtrW(
                    hwnd,
                    GWLP_WNDPROC,
                    observe_tip_messages as *const () as isize,
                ));
            });
            TIP_MESSAGES.with(|messages| messages.set((0, 0)));
            tip.observe(
                700,
                Some(parent.0),
                POINT { x: 2103, y: 1570 },
                "TrafficMonitor Rust\n未安装。基础监控可正常使用。",
            )
            .unwrap();
            GetWindowRect(hwnd, &raw mut rect).unwrap();
            assert_eq!(
                rect, stable,
                "repeated observations keep the measured clamped position"
            );
            assert_eq!(
                TIP_MESSAGES.with(std::cell::Cell::get),
                (0, 0),
                "stationary unchanged tooltip must not update its name or toggle visibility"
            );
            let longer = format!("TrafficMonitor Rust\n{}", "更长的状态文本。".repeat(35));
            tip.observe(800, Some(parent.0), POINT { x: 2103, y: 1570 }, &longer)
                .unwrap();
            assert!(
                IsWindowVisible(hwnd).as_bool(),
                "changed text preserves active native visibility"
            );
            GetWindowRect(hwnd, &raw mut rect).unwrap();
            assert!(
                rect.bottom - rect.top > stable.bottom - stable.top,
                "new text must establish a new native extent"
            );
            assert!(
                rect.top >= monitor.rcWork.top
                    && rect.bottom <= monitor.rcWork.bottom
                    && rect.left >= monitor.rcWork.left
                    && rect.right <= monitor.rcWork.right
            );
            assert_eq!(
                TIP_MESSAGES.with(std::cell::Cell::get),
                (1, 0),
                "changed text updates its name without toggling visibility"
            );
            tip.observe(900, Some(parent.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            GetWindowRect(hwnd, &raw mut rect).unwrap();
            assert_ne!(
                rect.left, stable.left,
                "pointer changes still reposition the tooltip"
            );
            tip.hide();
            assert!(!IsWindowVisible(hwnd).as_bool());
            tip.observe(1000, Some(parent.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(
                !IsWindowVisible(hwnd).as_bool(),
                "a new hover retains the delay"
            );
            tip.observe(1600, Some(parent.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(
                IsWindowVisible(hwnd).as_bool(),
                "same text can reactivate after leaving"
            );
            assert_eq!(GetActiveWindow(), active);
            assert_eq!(GetFocus(), focus);
            let other = Window(
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("STATIC"),
                    w!("second anchor"),
                    WS_POPUP,
                    10,
                    10,
                    100,
                    40,
                    Some(parent.0),
                    None,
                    None,
                    None,
                )
                .unwrap(),
            );
            tip.observe(1700, Some(other.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(
                !IsWindowVisible(hwnd).as_bool(),
                "switching anchors restarts the delay"
            );
            tip.observe(2199, Some(other.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(!IsWindowVisible(hwnd).as_bool());
            tip.observe(2200, Some(other.0), POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(
                IsWindowVisible(hwnd).as_bool(),
                "500ms on the new anchor shows the tip"
            );
            tip.observe(2300, None, POINT { x: 100, y: 100 }, &longer)
                .unwrap();
            assert!(
                !IsWindowVisible(hwnd).as_bool(),
                "leaving the anchor hides the tip"
            );
            drop(other);
            // Destruction of the owner must detach composition before destroying the popup.
            drop(parent);
            assert!(!IsWindow(Some(hwnd)).as_bool());
            tip.observe(2400, None, POINT::default(), "after owner exit")
                .unwrap();
            drop(tip);
            assert!(!IsWindow(Some(hwnd)).as_bool());
            drop(dpi);
            assert!(
                AreDpiAwarenessContextsEqual(context, GetThreadDpiAwarenessContext()).as_bool()
            );
        }
    })
    .join()
    .unwrap();
}
