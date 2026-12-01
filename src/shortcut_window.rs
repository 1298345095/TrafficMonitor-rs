//! Native host shortcut preferences. Apply saves one host; Cancel discards uncommitted edits.
#![allow(
    unsafe_code,
    reason = "UI-thread-owned native controls and value-only parent commands"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{io, path::PathBuf};
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::{
    host_shortcuts::{Host, ShortcutChoice, ShortcutStore},
    localization as l10n,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CW_USEDEFAULT,
            DefWindowProcW, DestroyWindow, ES_AUTOHSCROLL, GW_OWNER, GetDlgItem, GetWindow,
            GetWindowTextLengthW, GetWindowTextW, HMENU, IsDialogMessageW, MSG, PostMessageW,
            RegisterClassW, SW_HIDE, SW_RESTORE, SendMessageW, SetForegroundWindow, SetWindowTextW,
            ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WNDCLASSW, WS_BORDER,
            WS_CAPTION, WS_CHILD, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_SHORTCUTS: u16 = 45100;
pub const APPLY_FLOATING: u16 = 45101;
pub const APPLY_TASKBAR: u16 = 45102;
const CANCEL: u16 = 45103;
const CHOICE: [i32; 2] = [45110, 45120];
const PROGRAM: [i32; 2] = [45111, 45121];
const RESULT: i32 = 45130;
pub struct ShortcutWindow {
    hwnd: HWND,
    root: PathBuf,
}
impl ShortcutWindow {
    pub fn create(parent: HWND, root: PathBuf) -> windows::core::Result<Self> {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.HostShortcuts.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: static class/callback and UI-owned parent remain valid throughout creation.
        unsafe {
            RegisterClassW(&raw const class);
            let hwnd = create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.host_double_click_actions")).as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                720,
                430,
                Some(parent),
                None,
                None,
                None,
            )?;
            for (index, title) in [
                l10n::text("ui.main_floating_window"),
                l10n::text("ui.taskbar_monitor_area"),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 20 + i32::try_from(index).expect("two hosts") * 125;
                control(
                    hwnd,
                    w!("STATIC"),
                    l10n::text(title),
                    0,
                    (16, y, 160, 24),
                    WINDOW_STYLE::default(),
                )?;
                let combo = control(
                    hwnd,
                    w!("COMBOBOX"),
                    "",
                    CHOICE[index],
                    (180, y, 310, 250),
                    WS_TABSTOP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
                )?;
                for action in Host::ALL[index].choices() {
                    SendMessageW(
                        combo,
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(wide(action.label()).as_ptr() as isize)),
                    );
                }
                control(
                    hwnd,
                    w!("BUTTON"),
                    l10n::text("ui.apply_and_save"),
                    i32::from([APPLY_FLOATING, APPLY_TASKBAR][index]),
                    (510, y, 170, 28),
                    WS_TABSTOP,
                )?;
                control(
                    hwnd,
                    w!("STATIC"),
                    l10n::text("ui.full_path_to_the_selected_exe_no_arguments"),
                    0,
                    (16, y + 36, 480, 24),
                    WINDOW_STYLE::default(),
                )?;
                control(
                    hwnd,
                    w!("EDIT"),
                    "",
                    PROGRAM[index],
                    (16, y + 62, 664, 28),
                    WS_BORDER | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                )?;
            }
            control(
                hwnd,
                w!("STATIC"),
                "",
                RESULT,
                (16, 275, 664, 58),
                WINDOW_STYLE::default(),
            )?;
            control(
                hwnd,
                w!("BUTTON"),
                l10n::text("ui.discard_unapplied_edits_close"),
                i32::from(CANCEL),
                (410, 338, 270, 30),
                WS_TABSTOP,
            )?;
            let window = Self { hwnd, root };
            traffic_monitor_rs::native_ui_font::apply(hwnd)?;
            Ok(window)
        }
    }
    pub fn show(&self) -> io::Result<()> {
        let store = ShortcutStore::new(&self.root);
        for (index, host) in Host::ALL.into_iter().enumerate() {
            let choice = store.load(host)?;
            // SAFETY: live child controls copy the owned UTF-16 buffers synchronously.
            unsafe {
                SendMessageW(
                    GetDlgItem(Some(self.hwnd), CHOICE[index])?,
                    CB_SETCURSEL,
                    Some(WPARAM(
                        host.choices()
                            .iter()
                            .position(|action| *action == choice.action)
                            .expect("validated choice"),
                    )),
                    None,
                );
                SetWindowTextW(
                    GetDlgItem(Some(self.hwnd), PROGRAM[index])?,
                    PCWSTR(wide(&choice.program.to_string_lossy()).as_ptr()),
                )?;
            }
        }
        self.result(l10n::text(
            "ui.apply_each_host_separately_saving_or_opening_settings_does_not_launch_a_program",
        ));
        // SAFETY: this wrapper owns the modeless window on its GUI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
        Ok(())
    }
    pub fn apply(&self, host: Host) -> io::Result<()> {
        let index = usize::from(host == Host::Taskbar);
        // SAFETY: owned controls and writable local text buffer are used synchronously.
        let choice = unsafe {
            let ordinal = SendMessageW(
                GetDlgItem(Some(self.hwnd), CHOICE[index])?,
                CB_GETCURSEL,
                None,
                None,
            )
            .0;
            let action = usize::try_from(ordinal)
                .ok()
                .and_then(|index| host.choices().get(index))
                .copied()
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        l10n::text("ui.select_a_valid_double_click_action"),
                    )
                })?;
            let edit = GetDlgItem(Some(self.hwnd), PROGRAM[index])?;
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(edit)).unwrap_or(0) + 1];
            let length = GetWindowTextW(edit, &mut text);
            ShortcutChoice {
                action,
                program: String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
                    .into(),
            }
        };
        ShortcutStore::new(&self.root).save(host, &choice)
    }
    pub fn result(&self, text: &str) {
        // SAFETY: result child copies the temporary UTF-16 string.
        unsafe {
            if let Ok(child) = GetDlgItem(Some(self.hwnd), RESULT) {
                let _ = SetWindowTextW(child, PCWSTR(wide(text).as_ptr()));
            }
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: dialog navigation receives a live modeless window and message.
        unsafe { IsDialogMessageW(self.hwnd, message).as_bool() }
    }
}
impl Drop for ShortcutWindow {
    fn drop(&mut self) {
        // SAFETY: the wrapper exclusively owns this window and its children.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
unsafe fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    id: i32,
    rect: (i32, i32, i32, i32),
    style: WINDOW_STYLE,
) -> windows::core::Result<HWND> {
    // SAFETY: caller owns the live parent; Win32 copies text synchronously.
    unsafe {
        create_window(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(wide(text).as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            rect.0,
            rect.1,
            rect.2,
            rect.3,
            Some(parent),
            Some(HMENU(usize::try_from(id).expect("control ID") as *mut _)),
            None,
            None,
        )
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_CLOSE || (message == WM_COMMAND && wp.0 & 0xffff == usize::from(CANCEL)) {
        // SAFETY: cancel only hides this owned modeless window; show reloads committed choices.
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        return LRESULT(0);
    }
    if message == WM_COMMAND
        && [APPLY_FLOATING, APPLY_TASKBAR]
            .into_iter()
            .any(|command| usize::from(command) == wp.0 & 0xffff)
    {
        // SAFETY: value-only command goes to the existing controller/owner.
        unsafe {
            if let Ok(parent) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(parent), WM_COMMAND, wp, LPARAM(0));
            }
        }
        return LRESULT(0);
    }
    // SAFETY: unhandled OS message is forwarded unchanged.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
