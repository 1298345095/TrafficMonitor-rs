//! UI-thread owned, modeless help and update settings window.
#![allow(
    unsafe_code,
    reason = "audited Win32 window and native-control boundary"
)]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
};
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    diagnostics::BUILD_ID,
    localization as l10n,
    updates::{UpdateCheck, UpdateSettings, UpdateStatus},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, HBRUSH},
        UI::WindowsAndMessaging::{
            BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CREATESTRUCTW, CW_USEDEFAULT,
            DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
            ES_READONLY, GWLP_USERDATA, GetWindowLongPtrW, GetWindowTextW, HMENU, IDC_ARROW,
            IsDialogMessageW, IsWindow, LoadCursorW, MSG, RegisterClassW, SW_HIDE, SW_RESTORE,
            SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
            WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_NCCREATE, WM_NCDESTROY,
            WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX, WS_OVERLAPPED,
            WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_HELP: u16 = 40100;
const HELP: u16 = 40101;
const PROJECT: u16 = 40102;
const SAVE: u16 = 40103;
const CHECK: u16 = 40104;
const SOURCE: u16 = 1100;
const AUTOMATIC: u16 = 1101;
const STATUS: u16 = 1102;
const CONTENT: u16 = 1103;

fn help_document() -> &'static str {
    if l10n::is_chinese() {
        include_str!("../docs/help.txt")
    } else {
        include_str!("../docs/help.en.txt")
    }
}

struct State {
    root: PathBuf,
    settings: RefCell<UpdateSettings>,
    check: RefCell<Option<UpdateCheck>>,
    diagnostics: RefCell<Vec<UpdateStatus>>,
    source: Cell<HWND>,
    automatic: Cell<HWND>,
    status: Cell<HWND>,
    content: Cell<HWND>,
}

pub struct HelpWindow {
    hwnd: HWND,
    state: Box<State>,
}

impl HelpWindow {
    pub fn create(parent: HWND, root: PathBuf) -> windows::core::Result<Self> {
        let (settings, load_error) = match UpdateSettings::load(&root) {
            Ok(settings) => (settings, None),
            Err(error) => (
                UpdateSettings {
                    check_at_startup: false,
                    source: String::new(),
                },
                Some(UpdateStatus::Unavailable {
                    reason: l10n::format(
                        "ui.could_not_read_update_settings",
                        &[&error.to_string()],
                    ),
                }),
            ),
        };
        let check = UpdateCheck::at_startup(&settings);
        let status = load_error.as_ref().map_or_else(
            || {
                if check.is_some() {
                    l10n::text("ui.checking_for_updates").into()
                } else {
                    l10n::text("ui.startup_checks_are_off_you_can_check_manually_at_any_time")
                        .into()
                }
            },
            UpdateStatus::display_text,
        );
        let state = Box::new(State {
            root,
            settings: RefCell::new(settings),
            check: RefCell::new(check),
            diagnostics: RefCell::new(load_error.into_iter().collect()),
            source: Cell::new(HWND::default()),
            automatic: Cell::new(HWND::default()),
            status: Cell::new(HWND::default()),
            content: Cell::new(HWND::default()),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.Help.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: the arrow cursor is a shared system resource.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: this class is registered once for the lifetime of the single desktop help window.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        // SAFETY: the boxed state remains stable until after the owned window is destroyed.
        let hwnd = unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_help_and_version")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                720,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        window.initialize(&status)?;
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(window)
    }

    fn initialize(&self, status: &str) -> windows::core::Result<()> {
        let state = &self.state;
        child(
            self.hwnd,
            "STATIC",
            &l10n::format(
                "ui.trafficmonitor_rs_build",
                &[env!("CARGO_PKG_VERSION"), BUILD_ID],
            ),
            1110,
            [20, 15, 710, 55],
            0,
        )?;
        child(
            self.hwnd,
            "BUTTON",
            l10n::text("ui.help_2"),
            HELP,
            [20, 75, 120, 30],
            0,
        )?;
        child(
            self.hwnd,
            "BUTTON",
            l10n::text("ui.about_this_project"),
            PROJECT,
            [150, 75, 130, 30],
            0,
        )?;
        state.content.set(child(
            self.hwnd,
            "EDIT",
            &document(help_document()),
            CONTENT,
            [20, 115, 710, 270],
            (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0 | WS_BORDER.0,
        )?);
        child(
            self.hwnd,
            "STATIC",
            l10n::text(
                "ui.rust_release_manifest_url_leave_blank_if_unconfigured_use_only_a_source_provided_by_the",
            ),
            1111,
            [20, 400, 710, 25],
            0,
        )?;
        state.source.set(child(
            self.hwnd,
            "EDIT",
            &state.settings.borrow().source,
            SOURCE,
            [20, 430, 710, 28],
            ES_AUTOHSCROLL as u32 | WS_BORDER.0,
        )?);
        state.automatic.set(child(
            self.hwnd,
            "BUTTON",
            l10n::text("ui.check_for_updates_at_startup_2"),
            AUTOMATIC,
            [20, 475, 250, 30],
            BS_AUTOCHECKBOX as u32,
        )?);
        // SAFETY: automatic is this window's native checkbox control.
        unsafe {
            SendMessageW(
                state.automatic.get(),
                BM_SETCHECK,
                Some(WPARAM(usize::from(
                    state.settings.borrow().check_at_startup,
                ))),
                None,
            )
        };
        child(
            self.hwnd,
            "BUTTON",
            l10n::text("ui.save_settings"),
            SAVE,
            [310, 475, 130, 30],
            0,
        )?;
        child(
            self.hwnd,
            "BUTTON",
            l10n::text("ui.check_now_2"),
            CHECK,
            [460, 475, 130, 30],
            0,
        )?;
        state.status.set(child(
            self.hwnd,
            "EDIT",
            status,
            STATUS,
            [20, 525, 710, 135],
            (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32 | WS_VSCROLL.0,
        )?);
        Ok(())
    }

    pub fn reload(&self) -> std::io::Result<()> {
        let settings = UpdateSettings::load(&self.state.root)?;
        self.state.check.borrow_mut().take();
        set_text(self.state.source.get(), &settings.source);
        // SAFETY: the owned checkbox is live on this UI thread; the message has no borrowed data.
        unsafe {
            SendMessageW(
                self.state.automatic.get(),
                BM_SETCHECK,
                Some(WPARAM(usize::from(settings.check_at_startup))),
                None,
            );
        }
        self.state.settings.replace(settings);
        set_text(
            self.state.status.get(),
            l10n::text(
                "ui.imported_settings_saved_the_startup_check_choice_applies_on_the_next_start",
            ),
        );
        Ok(())
    }
    pub fn show(&self) {
        // SAFETY: this UI thread owns the live help HWND.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn poll(&self) -> Vec<UpdateStatus> {
        let result = self
            .state
            .check
            .borrow()
            .as_ref()
            .and_then(UpdateCheck::poll);
        if let Some(result) = result {
            self.state.check.borrow_mut().take();
            self.state.report(result);
        }
        self.state.diagnostics.take()
    }

    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: this modeless window and the message belong to the UI thread.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}

impl Drop for HelpWindow {
    fn drop(&mut self) {
        // SAFETY: destruction is on the owning UI thread and occurs before boxed state is dropped.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

impl State {
    fn report(&self, result: UpdateStatus) {
        set_text(self.status.get(), &result.display_text());
        self.diagnostics.borrow_mut().push(result);
    }

    fn command(&self, command: u16) {
        match command {
            HELP => set_text(self.content.get(), &document(help_document())),
            PROJECT => set_text(
                self.content.get(),
                &document(if l10n::is_chinese() {
                    include_str!("../docs/project.txt")
                } else {
                    include_str!("../docs/project.en.txt")
                }),
            ),
            SAVE => {
                let mut text = vec![0_u16; 4096];
                // SAFETY: HWNDs refer to native controls on this thread and the buffer is writable.
                let (length, checked) = unsafe {
                    (
                        GetWindowTextW(self.source.get(), &mut text),
                        SendMessageW(self.automatic.get(), BM_GETCHECK, None, None).0 != 0,
                    )
                };
                let settings = UpdateSettings {
                    check_at_startup: checked,
                    source: String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
                        .trim()
                        .into(),
                };
                match settings.save(&self.root) {
                    Ok(()) => {
                        // A result from the previous source must not overwrite the newly saved status.
                        self.check.borrow_mut().take();
                        self.settings.replace(settings);
                        set_text(
                            self.status.get(),
                            l10n::text(
                                "ui.settings_saved_startup_checks_apply_on_the_next_start_check_now_uses_the_saved_source",
                            ),
                        );
                    }
                    Err(error) => self.report(UpdateStatus::Unavailable {
                        reason: l10n::format("ui.could_not_save_settings", &[&error.to_string()]),
                    }),
                }
            }
            CHECK if self.check.borrow().is_none() => {
                self.check.replace(Some(UpdateCheck::start(
                    self.settings.borrow().source.clone(),
                )));
                set_text(
                    self.status.get(),
                    l10n::text(
                        "ui.checking_for_updates_you_can_keep_monitoring_or_exit_the_application",
                    ),
                );
            }
            _ => {}
        }
    }
}

fn document(text: &str) -> String {
    text.replace('\n', "\r\n")
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn set_text(hwnd: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: native control belongs to this thread and reads the owned string synchronously.
    let _ = unsafe { SetWindowTextW(hwnd, PCWSTR(text.as_ptr())) };
}

fn child(
    parent: HWND,
    class: &str,
    text: &str,
    id: u16,
    bounds: [i32; 4],
    style: u32,
) -> windows::core::Result<HWND> {
    let class = wide(class);
    let text = wide(text);
    // SAFETY: parent is live; class/text are copied during creation; small integer IDs are menu identifiers.
    let hwnd = unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class.as_ptr()),
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
            bounds[0],
            bounds[1],
            bounds[2],
            bounds[3],
            Some(parent),
            Some(HMENU(usize::from(id) as *mut _)),
            None,
            None,
        )?
    };
    // SAFETY: the shared stock GUI font outlives the control and is never deleted by it.
    unsafe {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)),
            Some(LPARAM(1)),
        );
    }
    Ok(hwnd)
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: WM_NCCREATE supplies CREATESTRUCTW with the stable state pointer passed by create.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        // SAFETY: this window reserves userdata exclusively for its stable state pointer.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: userdata is null outside the owned state's lifetime, cleared before destruction finishes.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
    if !pointer.is_null() {
        // SAFETY: HelpWindow retains the box until after destroying this HWND.
        let state = unsafe { &*pointer };
        match message {
            WM_COMMAND => {
                state.command(u16::try_from(wp.0 & 0xffff).expect("command is masked to 16 bits"));
                return LRESULT(0);
            }
            WM_CLOSE => {
                // SAFETY: hiding retains this thread's owned modeless window for later use.
                unsafe {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => unsafe {
                // SAFETY: clear userdata before the Box can be dropped.
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            },
            _ => {}
        }
    }
    // SAFETY: untouched messages are forwarded to the default system procedure.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
