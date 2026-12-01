//! One modeless language preference; saving never changes this process's active catalog.
#![allow(
    unsafe_code,
    reason = "audited UI-thread language settings and owned controls"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    path::Path,
};
use traffic_monitor_rs::localization::{self, LanguageSettings, LanguageStore};
use traffic_monitor_rs::native_ui_dpi::create_window;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, DEFAULT_GUI_FONT, GetStockObject, HBRUSH},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CBS_DROPDOWNLIST,
            CREATESTRUCTW, CW_USEDEFAULT, DefWindowProcW, DestroyWindow, ES_MULTILINE, ES_READONLY,
            GWLP_USERDATA, GetWindowLongPtrW, HMENU, IsDialogMessageW, IsWindow, MSG,
            RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SendMessageW, SetWindowLongPtrW,
            SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
            WM_NCCREATE, WM_NCDESTROY, WM_SETFONT, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD,
            WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const OPEN_LANGUAGE: u16 = 40920;
const CHOICE: i32 = 2900;
const SAVE: i32 = 2901;
const STATUS: i32 = 2902;
struct State {
    store: LanguageStore,
    choices: RefCell<Vec<LanguageSettings>>,
    combo: Cell<HWND>,
    status: Cell<HWND>,
    info: Cell<HWND>,
}
pub struct LanguageWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl LanguageWindow {
    #[allow(
        clippy::too_many_lines,
        reason = "keep owned control creation adjacent to HWND/state lifetime proof"
    )]
    pub fn create(parent: HWND, root: &Path) -> windows::core::Result<Self> {
        let store = LanguageStore::new(root);
        let (settings, status) = match store.load() {
            Ok(settings) => (
                settings,
                localization::text("修改后将在下次启动生效；当前界面语言保持不变。").to_owned(),
            ),
            Err(error) => (
                LanguageSettings::default(),
                localization::format("读取语言设置失败，原文件保留：{0}", &[&error.to_string()]),
            ),
        };
        let state = Box::new(State {
            store,
            choices: RefCell::new(Vec::new()),
            combo: Cell::new(HWND::default()),
            status: Cell::new(HWND::default()),
            info: Cell::new(HWND::default()),
        });
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            lpszClassName: w!("TrafficMonitorRs.Language.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        };
        // SAFETY: class name and callback are process-lifetime, and registration is on the UI thread.
        if unsafe { RegisterClassW(&raw const class) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let title = wide(localization::text("界面语言"));
        // SAFETY: the stable boxed state outlives this owned modeless window; title is copied.
        let hwnd = unsafe {
            create_window(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                760,
                400,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        child(
            hwnd,
            "STATIC",
            localization::text("统一选择主程序、任务栏、主悬浮窗及进程监控的界面语言。"),
            2903,
            [20, 20, 700, 44],
            0,
        )?;
        child(
            hwnd,
            "STATIC",
            localization::text("下次启动使用"),
            2905,
            [20, 80, 170, 28],
            0,
        )?;
        let combo = child(
            hwnd,
            "COMBOBOX",
            "",
            CHOICE,
            [200, 78, 500, 200],
            CBS_DROPDOWNLIST as u32,
        )?;
        window.state.combo.set(combo);
        child(
            hwnd,
            "BUTTON",
            localization::text("保存并在下次启动应用"),
            SAVE,
            [20, 120, 250, 34],
            0,
        )?;
        window.state.info.set(child(
            hwnd,
            "STATIC",
            &State::info_text(&settings),
            2904,
            [20, 170, 700, 90],
            0,
        )?);
        window.state.status.set(child(
            hwnd,
            "EDIT",
            &status,
            STATUS,
            [20, 270, 700, 60],
            ES_MULTILINE as u32 | ES_READONLY as u32 | WS_BORDER.0 | WS_VSCROLL.0,
        )?);
        window.state.refresh_choices(&settings);
        traffic_monitor_rs::native_ui_font::apply(hwnd)?;
        Ok(window)
    }
    pub fn show(&self) {
        self.state.reload_pending();
        // SAFETY: the window is owned by this UI thread; showing does not change active language.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
        }
    }
    pub fn navigate(&self, message: &MSG) -> bool {
        // SAFETY: dialog navigation targets this owned live modeless window synchronously.
        unsafe { IsDialogMessageW(self.hwnd, message) }.as_bool()
    }
}
impl Drop for LanguageWindow {
    fn drop(&mut self) {
        // SAFETY: destroy the HWND before the boxed callback state is released.
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
impl State {
    fn refresh_choices(&self, pending: &LanguageSettings) {
        let mut choices = vec![
            LanguageSettings::default(),
            LanguageSettings::for_language("zh-CN").expect("built-in tag"),
            LanguageSettings::for_language("en-US").expect("built-in tag"),
        ];
        let index = choices
            .iter()
            .position(|choice| choice.requested() == pending.requested())
            .unwrap_or_else(|| {
                choices.push(pending.clone());
                choices.len() - 1
            });
        let labels: Vec<_> = choices
            .iter()
            .map(|choice| match choice.requested() {
                "system" => localization::text("跟随系统").to_owned(),
                "zh-CN" => localization::text("简体中文").to_owned(),
                "en-US" => "English".to_owned(),
                tag => localization::format("未提供翻译：{0}（中文回退）", &[tag]),
            })
            .collect();
        self.choices.replace(choices);
        // SAFETY: the owned combo copies each owned label synchronously. All RefCell borrows have
        // ended before any message can re-enter this window's callback.
        unsafe {
            SendMessageW(self.combo.get(), CB_RESETCONTENT, None, None);
            for label in labels {
                let label = wide(&label);
                SendMessageW(
                    self.combo.get(),
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(label.as_ptr() as isize)),
                );
            }
            SendMessageW(self.combo.get(), CB_SETCURSEL, Some(WPARAM(index)), None);
        }
    }
    fn reload_pending(&self) {
        match self.store.load() {
            Ok(settings) => {
                self.refresh_choices(&settings);
                set_text(self.info.get(), &Self::info_text(&settings));
                set_text(
                    self.status.get(),
                    localization::text("修改后将在下次启动生效；当前界面语言保持不变。"),
                );
            }
            Err(error) => set_text(
                self.status.get(),
                &localization::format("读取语言设置失败，原文件保留：{0}", &[&error.to_string()]),
            ),
        }
    }
    fn info_text(pending: &LanguageSettings) -> String {
        localization::format(
            "当前界面：{0}\r\n已保存选择：{1}\r\n提供简体中文与英文；其它语言或缺失译文使用中文回退。",
            &[localization::active_language(), pending.requested()],
        )
    }
    fn save(&self) {
        // SAFETY: owned combo returns an index only, with no retained buffers or callbacks.
        let index = unsafe { SendMessageW(self.combo.get(), CB_GETCURSEL, None, None) }.0;
        let settings = usize::try_from(index)
            .ok()
            .and_then(|index| self.choices.borrow().get(index).cloned());
        let message = match settings {
            Some(settings) => match self.store.save(&settings) {
                Ok(()) => {
                    let info = Self::info_text(&settings);
                    set_text(self.info.get(), &info);
                    localization::text("已保存；语言将在下次启动生效，当前界面保持不变。")
                        .to_owned()
                }
                Err(error) => localization::format("无法保存语言选择：{0}", &[&error.to_string()]),
            },
            None => localization::text("请选择有效的界面语言。").to_owned(),
        };
        set_text(self.status.get(), &message);
    }
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn set_text(hwnd: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: owned UTF-16 storage lives through the synchronous copy to this own control.
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(text.as_ptr()));
    }
}
fn child(
    parent: HWND,
    class: &str,
    title: &str,
    id: i32,
    bounds: [i32; 4],
    style: u32,
) -> windows::core::Result<HWND> {
    let class = wide(class);
    let title = wide(title);
    // SAFETY: parent is live on this thread, strings live through creation, ID is parent-local.
    unsafe {
        let hwnd = create_window(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(style),
            bounds[0],
            bounds[1],
            bounds[2],
            bounds[3],
            Some(parent),
            Some(HMENU(
                usize::try_from(id).expect("positive control id") as *mut _
            )),
            None,
            None,
        )?;
        SendMessageW(
            hwnd,
            WM_SETFONT,
            Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)),
            Some(LPARAM(1)),
        );
        Ok(hwnd)
    }
}
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: creation supplies a stable boxed State; clear its pointer before destruction finishes.
    unsafe {
        if message == WM_NCCREATE {
            let create = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        if !state.is_null() {
            match message {
                WM_COMMAND if wp.0 & 0xffff == usize::try_from(SAVE).expect("control id") => {
                    (*state).save();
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
