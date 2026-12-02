//! Modeless current-user startup and collection preferences; desktop owns collection.
#![allow(unsafe_code, reason = "UI-thread owned Win32 controls")]
#![deny(unsafe_op_in_unsafe_fn)]
use std::cell::Cell;
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::login::LoginSettings;
use traffic_monitor_rs::native_ui_dpi::create_window;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, GetSysColorBrush},
        UI::WindowsAndMessaging::{
            BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CREATESTRUCTW, CW_USEDEFAULT,
            DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW, HMENU,
            IsDialogMessageW, IsWindow, MSG, PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE,
            SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
            WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_NCCREATE, WM_NCDESTROY,
            WNDCLASSW, WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_LOGIN_SETTINGS: u16 = 42100;
pub const APPLY_LOGIN_SETTINGS: u16 = 42101;
pub const ENABLE_COLLECTION: u16 = 42102;
pub const DISABLE_COLLECTION: u16 = 42103;
struct State {
    parent: HWND,
    controls: Cell<[HWND; 3]>,
}
pub struct LoginWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl LoginWindow {
    pub fn create(
        parent: HWND,
        settings: LoginSettings,
        status: &str,
    ) -> windows::core::Result<Self> {
        let state = Box::new(State {
            parent,
            controls: Cell::new([HWND::default(); 3]),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("TrafficMonitorRs.Login.v1"),
            // SAFETY: shared system brush has process lifetime and is not owned by this window.
            hbrBackground: unsafe { GetSysColorBrush(COLOR_WINDOW) },
            ..Default::default()
        };
        // SAFETY: static callback/class and stable boxed state outlive the owned native window.
        let hwnd = unsafe {
            if RegisterClassW(&raw const class) == 0 {
                return Err(windows::core::Error::from_thread());
            }
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.login_and_process_collection_settings")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                740,
                340,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let owner = Self { hwnd, state };
        let checkbox = WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32);
        let login = owner.control(
            w!("BUTTON"),
            l10n::text("ui.start_at_windows_sign_in_current_user_actual_status_below"),
            3200,
            20,
            20,
            690,
            30,
            checkbox,
        )?;
        let collection = owner.control(
            w!("BUTTON"),
            l10n::text("ui.enable_process_monitoring_while_this_application_runs_keep_this_choice_for_the_next_star"),
            3201,
            20,
            60,
            690,
            30,
            checkbox,
        )?;
        owner.control(
            w!("BUTTON"),
            l10n::text("ui.apply_and_save"),
            APPLY_LOGIN_SETTINGS,
            20,
            105,
            180,
            32,
            WS_TABSTOP,
        )?;
        let label = owner.control(
            w!("STATIC"),
            status,
            3202,
            20,
            150,
            690,
            125,
            WINDOW_STYLE::default(),
        )?;
        owner.state.controls.set([login, collection, label]);
        owner.set_settings(settings);
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(owner)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "native control creation arguments"
    )]
    fn control(
        &self,
        class: PCWSTR,
        text: &str,
        id: u16,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        style: WINDOW_STYLE,
    ) -> windows::core::Result<HWND> {
        let text = wide(text);
        // SAFETY: strings are terminated and copied; parent belongs to this UI thread.
        unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR(text.as_ptr()),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                height,
                Some(self.hwnd),
                Some(HMENU(usize::from(id) as *mut _)),
                None,
                None,
            )
        }
    }
    pub fn set_settings(&self, settings: LoginSettings) {
        for (control, value) in self.state.controls.get()[..2].iter().zip([
            settings.login_startup_enabled,
            settings.process_monitoring_enabled,
        ]) {
            // SAFETY: synchronous message to a live owned checkbox.
            unsafe {
                SendMessageW(
                    *control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(value))),
                    None,
                );
            }
        }
    }
    pub fn read(&self) -> LoginSettings {
        let [login, collection, _] = self.state.controls.get();
        // SAFETY: synchronous read of owned controls; no borrowed pointers.
        unsafe {
            LoginSettings {
                login_startup_enabled: SendMessageW(login, BM_GETCHECK, None, None).0 == 1,
                process_monitoring_enabled: SendMessageW(collection, BM_GETCHECK, None, None).0
                    == 1,
                ..LoginSettings::default()
            }
        }
    }
    pub fn status(&self, message: &str) {
        let text = wide(message);
        // SAFETY: live owned label copies terminated text during the call.
        let _ = unsafe { SetWindowTextW(self.state.controls.get()[2], PCWSTR(text.as_ptr())) };
    }
    pub fn show(&self) {
        // SAFETY: owned window belongs to this UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: message belongs to this UI loop and hwnd remains live.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for LoginWindow {
    fn drop(&mut self) {
        // SAFETY: state remains alive until the window finishes destruction.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: creation receives the stable State; NCDESTROY clears it before owner release.
    unsafe {
        if message == WM_NCCREATE {
            let creation = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        if !pointer.is_null() {
            match message {
                WM_COMMAND if wp.0 & 0xffff == usize::from(APPLY_LOGIN_SETTINGS) => {
                    let _ = PostMessageW(
                        Some((*pointer).parent),
                        WM_COMMAND,
                        WPARAM(usize::from(APPLY_LOGIN_SETTINGS)),
                        LPARAM(0),
                    );
                    return LRESULT(0);
                }
                WM_CLOSE => {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    return LRESULT(0);
                }
                WM_NCDESTROY => {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                _ => {}
            }
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
