//! UI-thread owner of the native desktop window and notification icon.
#![allow(unsafe_code, reason = "audited native Win32 UI resource owner")]
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    cell::{Cell, RefCell},
    error::Error,
    mem::size_of,
};
use traffic_monitor_rs::{
    monitor::{BaseSnapshot, MemoryReading, MonitorWorker, NetworkSelection},
    user_data::{RunLog, UserData},
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{COLOR_WINDOW, HBRUSH},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
                NIM_SETVERSION, NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL,
                CBN_SELCHANGE, CBS_DROPDOWNLIST, CREATESTRUCTW, CW_USEDEFAULT, CreatePopupMenu,
                CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
                ES_AUTOHSCROLL, ES_READONLY, GWLP_USERDATA, GetCursorPos, GetMessageW,
                GetWindowLongPtrW, HICON, HMENU, IDC_ARROW, IDI_APPLICATION, IsDialogMessageW,
                IsWindow, KillTimer, LoadCursorW, LoadIconW, MB_ICONERROR, MB_OK, MF_STRING, MSG,
                MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
                SW_HIDE, SW_RESTORE, SW_SHOWNORMAL, SendMessageW, SetForegroundWindow, SetTimer,
                SetWindowLongPtrW, SetWindowTextW, ShowWindow, TPM_RIGHTBUTTON, TrackPopupMenu,
                TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE, WM_COMMAND,
                WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_NCCREATE, WM_NCDESTROY, WM_NULL,
                WM_POWERBROADCAST, WM_TIMER, WNDCLASSW, WS_CHILD, WS_OVERLAPPEDWINDOW, WS_TABSTOP,
                WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, w},
};

const CLASS_NAME: PCWSTR = w!("TrafficMonitorRs.Desktop.v1");
const TITLE: PCWSTR = w!("TrafficMonitor Rust");
const MEMORY_LABEL: i32 = 1001;
const TRAY_MESSAGE: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const OPEN_COMMAND: u16 = 40001;
const EXIT_COMMAND: u16 = 40002;
const SAMPLE_TIMER: usize = 1;
const CONNECTION_CHOICE: u16 = 1200;

struct PopupMenu(HMENU);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        // SAFETY: this menu is owned by the UI thread and is no longer displayed.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

struct DesktopWindow(HWND);

impl Drop for DesktopWindow {
    fn drop(&mut self) {
        // SAFETY: the wrapper only holds this thread's created window; it is destroyed once.
        unsafe {
            if IsWindow(Some(self.0)).as_bool() {
                let _ = DestroyWindow(self.0);
            }
        }
    }
}

struct WindowState {
    memory_label: Cell<HWND>,
    memory_reading: Cell<MemoryReading>,
    monitor: MonitorWorker,
    snapshot: RefCell<Option<BaseSnapshot>>,
    connection_choice: Cell<HWND>,
    connection_items: RefCell<Vec<(NetworkSelection, String)>>,
    metric_labels: Cell<[HWND; 4]>,
    tray_present: Cell<bool>,
    failure: RefCell<Option<String>>,
    popup: HMENU,
    icon: HICON,
    taskbar_created: u32,
}

impl WindowState {
    fn failure(&self, operation: &str, error: impl std::fmt::Display) {
        self.failure.replace(Some(format!("{operation}: {error}")));
    }

    fn refresh_memory(&self, hwnd: HWND) {
        let Some(snapshot) = self.monitor.snapshot() else {
            return;
        };
        self.memory_reading.set(snapshot.memory);
        let texts = [
            snapshot.network_text(),
            snapshot.cpu_text(),
            snapshot.selection_text(),
            format!(
                "采样目标：1 秒；本次间隔：{}；1 KiB = 1024 字节",
                snapshot.interval.map_or_else(
                    || "等待下一次采样".into(),
                    |d| format!("{:.2} 秒", d.as_secs_f64())
                )
            ),
        ];
        let selection_unchanged = self
            .snapshot
            .borrow()
            .as_ref()
            .is_some_and(|previous| previous.selection_text() == texts[2]);
        for (index, (label, text)) in self.metric_labels.get().into_iter().zip(texts).enumerate() {
            if index == 2 && selection_unchanged {
                continue;
            }
            let text = wide(&text);
            // SAFETY: labels belong to this window and the UTF-16 buffer lives through the call.
            let _ = unsafe { SetWindowTextW(label, PCWSTR(text.as_ptr())) };
        }
        let mut items = vec![
            (
                NetworkSelection::Automatic,
                "自动选择（优先 IPv4 外网路由）".into(),
            ),
            (
                NetworkSelection::All,
                "全部连接（不含回环，可含虚拟网卡）".into(),
            ),
        ];
        items.extend(snapshot.interfaces.iter().map(|i| {
            (
                NetworkSelection::Interface(i.id),
                format!("{}{}", i.name, if i.connected { "" } else { "（未连接）" }),
            )
        }));
        if let NetworkSelection::Interface(id) = snapshot.selection {
            if !items
                .iter()
                .any(|(selection, _)| *selection == snapshot.selection)
            {
                items.push((snapshot.selection, format!("已移除连接 ({id})")));
            }
        }
        if *self.connection_items.borrow() != items {
            // SAFETY: combo is this thread's live child; SendMessage copies each string synchronously.
            unsafe {
                SendMessageW(self.connection_choice.get(), CB_RESETCONTENT, None, None);
                for (_, name) in &items {
                    let name = wide(name);
                    SendMessageW(
                        self.connection_choice.get(),
                        CB_ADDSTRING,
                        None,
                        Some(LPARAM(name.as_ptr() as isize)),
                    );
                }
                let selected = items
                    .iter()
                    .position(|(selection, _)| *selection == snapshot.selection)
                    .unwrap_or(0);
                SendMessageW(
                    self.connection_choice.get(),
                    CB_SETCURSEL,
                    Some(WPARAM(selected)),
                    None,
                );
            }
            self.connection_items.replace(items);
        }
        self.snapshot.replace(Some(snapshot));
        let text = wide(&self.memory_reading.get().display_text());
        // SAFETY: the child HWND is created on this thread; text lives through the call.
        if let Err(error) =
            unsafe { SetWindowTextW(self.memory_label.get(), PCWSTR(text.as_ptr())) }
        {
            self.failure("SetWindowTextW", error);
        }
        if self.tray_present.get() {
            let data = self.tray_data(hwnd);
            // SAFETY: updates only this window's registered icon with an owned UTF-16 tooltip.
            if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const data) }.as_bool() {
                self.failure(
                    "tray tooltip",
                    "Shell_NotifyIconW(NIM_MODIFY) returned false",
                );
            }
        }
    }

    fn tray_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>())
                .expect("notify icon structure fits DWORD"),
            hWnd: hwnd,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: self.icon,
            ..Default::default()
        };
        let tip = wide(&format!(
            "TrafficMonitor Rust\n{}\n{}\n{}",
            self.snapshot
                .borrow()
                .as_ref()
                .map_or_else(|| "网速：采样中…".into(), BaseSnapshot::network_text),
            self.snapshot
                .borrow()
                .as_ref()
                .map_or_else(|| "CPU：采样中…".into(), BaseSnapshot::cpu_text),
            self.memory_reading.get().display_text(),
        ));
        for (destination, source) in data.szTip.iter_mut().take(127).zip(tip) {
            *destination = source;
        }
        data
    }

    fn add_tray(&self, hwnd: HWND) -> Result<(), String> {
        let mut data = self.tray_data(hwnd);
        // SAFETY: the initialized icon data references this live window and a shared icon.
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &raw const data) }.as_bool() {
            return Err("Shell_NotifyIconW(NIM_ADD) returned false".to_owned());
        }
        self.tray_present.set(true);
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // SAFETY: NIM_ADD just registered this icon; data contains the requested version.
        if !unsafe { Shell_NotifyIconW(NIM_SETVERSION, &raw const data) }.as_bool() {
            return Err("Shell_NotifyIconW(NIM_SETVERSION) returned false".to_owned());
        }
        Ok(())
    }

    fn remove_tray(&self, hwnd: HWND) {
        if self.tray_present.replace(false) {
            let data = self.tray_data(hwnd);
            // SAFETY: only the notification icon registered for this window/ID is removed.
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &raw const data) };
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep native resource setup, message loop and teardown in lifetime order"
)]
pub fn run() -> Result<(), Box<dyn Error>> {
    let data = UserData::open()?;
    let mut run_log = RunLog::start(&data)?;
    // SAFETY: requesting this process module and system shared icon/cursor requires no ownership transfer.
    let (instance, icon, cursor) = unsafe {
        (
            HINSTANCE(GetModuleHandleW(None)?.0),
            LoadIconW(None, IDI_APPLICATION)?,
            LoadCursorW(None, IDC_ARROW)?,
        )
    };
    // SAFETY: menu construction is synchronous and occurs on its owning UI thread.
    let popup = PopupMenu(unsafe { CreatePopupMenu()? });
    // SAFETY: popup is valid and both string constants outlive the call.
    unsafe {
        AppendMenuW(
            popup.0,
            MF_STRING,
            usize::from(OPEN_COMMAND),
            w!("打开主界面"),
        )?;
        AppendMenuW(popup.0, MF_STRING, usize::from(EXIT_COMMAND), w!("退出"))?;
    }
    // SAFETY: registration copies the stable message string.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    if taskbar_created == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    let state = Box::new(WindowState {
        memory_label: Cell::new(HWND::default()),
        memory_reading: Cell::new(MemoryReading::Unavailable { error_code: 0 }),
        monitor: MonitorWorker::start()?,
        snapshot: RefCell::new(None),
        connection_choice: Cell::new(HWND::default()),
        connection_items: RefCell::new(Vec::new()),
        metric_labels: Cell::new([HWND::default(); 4]),
        tray_present: Cell::new(false),
        failure: RefCell::new(None),
        popup: popup.0,
        icon,
        taskbar_created,
    });
    let class = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        lpszClassName: CLASS_NAME,
        hIcon: icon,
        hCursor: cursor,
        hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
        ..Default::default()
    };
    // SAFETY: class and callback have static identifiers and remain valid throughout the loop.
    if unsafe { RegisterClassW(&raw const class) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: Box keeps state at a stable address until after window destruction; WM_NCDESTROY clears it.
    let window = DesktopWindow(unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS_NAME,
            TITLE,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            680,
            450,
            None,
            None,
            Some(instance),
            Some((&raw const *state).cast()),
        )?
    });
    state.add_tray(window.0)?;
    // SAFETY: window is live, timer ID is private to this window, and no callback is supplied.
    if unsafe { SetTimer(Some(window.0), SAMPLE_TIMER, 250, None) } == 0 {
        return Err(windows::core::Error::from_thread().into());
    }
    let details = wide(&format!(
        "关闭窗口后仍在托盘运行；从托盘可打开或退出。\r\n数据目录：{}\r\n本次日志：{}",
        data.root().display(),
        run_log.path().display()
    ));
    // SAFETY: child creation uses a live parent and copies the UTF-16 text synchronously.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            PCWSTR(details.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            20,
            240,
            620,
            110,
            Some(window.0),
            Some(HMENU(1002_usize as *mut _)),
            Some(instance),
            None,
        )?;
        let _ = ShowWindow(window.0, SW_SHOWNORMAL);
    }
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and this thread owns the unfiltered window loop.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0;
        if result == -1 {
            return Err(windows::core::Error::from_thread().into());
        }
        if result == 0 {
            break;
        }
        // SAFETY: GetMessageW supplied a valid message for this thread.
        unsafe {
            if !IsDialogMessageW(window.0, &raw const message).as_bool() {
                let _ = TranslateMessage(&raw const message);
                DispatchMessageW(&raw const message);
            }
        }
    }
    if let Some(error) = state.failure.borrow_mut().take() {
        return Err(error.into());
    }
    run_log.normal_exit()?;
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn create_metric_controls(hwnd: HWND, state: &WindowState) -> windows::core::Result<()> {
    // SAFETY: all controls are children owned by the current UI thread; creation copies strings.
    unsafe {
        state.connection_choice.set(CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("COMBOBOX"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            20,
            60,
            620,
            220,
            Some(hwnd),
            Some(HMENU(usize::from(CONNECTION_CHOICE) as *mut _)),
            None,
            None,
        )?);
        let mut labels = [HWND::default(); 4];
        for (index, label) in labels.iter_mut().enumerate() {
            *label = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                if index == 2 { w!("EDIT") } else { w!("STATIC") },
                w!("采样中…"),
                WS_CHILD
                    | WS_VISIBLE
                    | if index == 2 {
                        WS_TABSTOP | WINDOW_STYLE((ES_READONLY | ES_AUTOHSCROLL) as u32)
                    } else {
                        WINDOW_STYLE::default()
                    },
                20,
                100 + i32::try_from(index).expect("four labels") * 30,
                620,
                28,
                Some(hwnd),
                Some(HMENU((1201 + index) as *mut _)),
                None,
                None,
            )?;
        }
        state.metric_labels.set(labels);
    }
    Ok(())
}

fn restore(hwnd: HWND) {
    // SAFETY: callback supplies this thread's live top-level window.
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}

fn show_popup(hwnd: HWND, popup: HMENU) {
    let mut point = windows::Win32::Foundation::POINT::default();
    // SAFETY: all handles belong to this UI thread. No state borrow crosses the modal menu loop.
    unsafe {
        if GetCursorPos(&raw mut point).is_err() {
            return;
        }
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(popup, TPM_RIGHTBUTTON, point.x, point.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "keep the window's small set of message handlers in one dispatch"
)]
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: Windows supplies CREATESTRUCTW for WM_NCCREATE; lpCreateParams is our boxed state.
        let creation = unsafe { &*(lp.0 as *const CREATESTRUCTW) };
        // SAFETY: GWLP_USERDATA is reserved here for the stable state pointer.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
    }
    // SAFETY: before WM_NCCREATE and after WM_NCDESTROY userdata is null; otherwise Box is live.
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
    if !pointer.is_null() {
        // SAFETY: run owns state until window destruction. Only shared references escape this lookup;
        // interior mutable borrows are not retained across calls that pump window messages.
        let state = unsafe { &*pointer };
        if message == state.taskbar_created {
            state.tray_present.set(false);
            if let Err(error) = state.add_tray(hwnd) {
                state.failure("tray recovery", error);
                restore(hwnd);
            }
            return LRESULT(0);
        }
        match message {
            WM_CREATE => {
                // SAFETY: parent is being created; Win32 copies the strings. Child ID is a small integer.
                let label = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        w!("内存：采样中…"),
                        WS_CHILD | WS_VISIBLE,
                        20,
                        20,
                        620,
                        30,
                        Some(hwnd),
                        Some(HMENU(MEMORY_LABEL as usize as *mut _)),
                        None,
                        None,
                    )
                };
                match label {
                    Ok(label) => {
                        state.memory_label.set(label);
                        if let Err(error) = create_metric_controls(hwnd, state) {
                            state.failure("create metric controls", error);
                            return LRESULT(-1);
                        }
                        state.refresh_memory(hwnd);
                        return LRESULT(0);
                    }
                    Err(error) => {
                        state.failure("create memory label", error);
                        return LRESULT(-1);
                    }
                }
            }
            WM_TIMER if wp.0 == SAMPLE_TIMER => {
                state.refresh_memory(hwnd);
                return LRESULT(0);
            }
            WM_POWERBROADCAST => {
                // PBT_APMSUSPEND / PBT_APMRESUMESUSPEND / PBT_APMRESUMEAUTOMATIC.
                if matches!(wp.0, 4 | 7 | 18) {
                    state.monitor.reset();
                }
                return LRESULT(1);
            }
            WM_CLOSE => {
                // SAFETY: hiding keeps the window and its tray callback alive; no ownership transfer.
                unsafe {
                    if state.tray_present.get() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                return LRESULT(0);
            }
            TRAY_MESSAGE => {
                let event =
                    u32::try_from(lp.0 & 0xffff).expect("callback event is masked to 16 bits");
                if u32::try_from((lp.0 >> 16) & 0xffff).expect("icon ID is masked to 16 bits")
                    != TRAY_ID
                {
                    return LRESULT(0);
                }
                if event == NIN_SELECT || event == (NIN_SELECT | NINF_KEY) {
                    restore(hwnd);
                } else if event == WM_CONTEXTMENU {
                    show_popup(hwnd, state.popup);
                }
                return LRESULT(0);
            }
            WM_COMMAND => {
                if wp.0 & 0xffff == usize::from(CONNECTION_CHOICE)
                    && (wp.0 >> 16) & 0xffff == CBN_SELCHANGE as usize
                {
                    // SAFETY: retrieving the current index from this live native combo.
                    let index = unsafe {
                        SendMessageW(state.connection_choice.get(), CB_GETCURSEL, None, None)
                    }
                    .0;
                    if let Ok(index) = usize::try_from(index) {
                        if let Some((selection, _)) = state.connection_items.borrow().get(index) {
                            state.monitor.select(*selection);
                        }
                    }
                    return LRESULT(0);
                }
                match u16::try_from(wp.0 & 0xffff).expect("command ID is masked to 16 bits") {
                    OPEN_COMMAND => restore(hwnd),
                    EXIT_COMMAND => {
                        // SAFETY: this command destroys only its own top-level window.
                        if let Err(error) = unsafe { DestroyWindow(hwnd) } {
                            state.failure("DestroyWindow", error);
                        }
                    }
                    _ => {}
                }
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.remove_tray(hwnd);
                // SAFETY: this window owns the timer; this callback is on the loop's thread.
                unsafe {
                    let _ = KillTimer(Some(hwnd), SAMPLE_TIMER);
                    PostQuitMessage(0);
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                // SAFETY: clears the pointer before the owner can release state.
                unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            }
            _ => {}
        }
    }
    // SAFETY: forwards unhandled messages unchanged to the system default procedure.
    unsafe { DefWindowProcW(hwnd, message, wp, lp) }
}

pub fn show_error(message: &str) {
    let message = wide(message);
    // SAFETY: message buffer and title remain valid for the synchronous error dialog.
    unsafe {
        let _ = MessageBoxW(None, PCWSTR(message.as_ptr()), TITLE, MB_OK | MB_ICONERROR);
    }
}
