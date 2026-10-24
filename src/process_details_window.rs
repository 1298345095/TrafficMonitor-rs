//! UI-thread-owned virtual process table; the desktop owns collection and retained activity.
#![allow(
    unsafe_code,
    reason = "audited native common-control and window ownership"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::fmt::Write as _;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    path::PathBuf,
    rc::Rc,
};
use traffic_monitor_rs::{
    diagnostics::{Event, Level, RunLog},
    process_details::{
        ProcessDetailsModel, ProcessDetailsRow, ProcessDetailsSettings, ProcessSort,
        format_process_start,
    },
    process_monitor::{ConnectionRow, ProcessIdentity, ProcessMonitorHandle, Protocol},
    process_signatures::{
        ProcessSignatureCache, SignatureResult, SignatureTarget, signature_group_text,
    },
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, CreateFontIndirectW, DEFAULT_CHARSET, DEFAULT_GUI_FONT, DeleteObject,
            GetStockObject, HBRUSH, HFONT, InvalidateRect, LOGFONTW,
        },
        UI::{
            Controls::{
                HDF_SORTDOWN, HDF_SORTUP, HDI_FORMAT, HDITEMW, HDM_GETITEMW, HDM_SETITEMW,
                ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LVCF_TEXT,
                LVCF_WIDTH, LVCOLUMNW, LVIF_TEXT, LVM_GETHEADER, LVM_GETNEXTITEM,
                LVM_INSERTCOLUMNW, LVM_SETCOLUMNWIDTH, LVM_SETEXTENDEDLISTVIEWSTYLE,
                LVM_SETITEMCOUNT, LVN_COLUMNCLICK, LVN_GETDISPINFOW, LVN_KEYDOWN, LVNI_SELECTED,
                LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_EX_LABELTIP, LVS_OWNERDATA,
                LVS_REPORT, LVS_SHOWSELALWAYS, LVSICF_NOINVALIDATEALL, LVSICF_NOSCROLL, NM_DBLCLK,
                NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
            },
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
                ES_MULTILINE, ES_READONLY, GW_OWNER, GWLP_USERDATA, GetClientRect, GetDlgItem,
                GetWindow, GetWindowLongPtrW, GetWindowRect, HMENU, IDC_ARROW, IsDialogMessageW,
                IsIconic, IsWindow, IsZoomed, LoadCursorW, MINMAXINFO, MSG, MoveWindow,
                PostMessageW, RegisterClassW, SW_HIDE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
                SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
                WM_DESTROY, WM_DPICHANGED, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCCREATE,
                WM_NCDESTROY, WM_NOTIFY, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_BORDER, WS_CHILD,
                WS_HSCROLL, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

pub const OPEN_PROCESS_DETAILS: u16 = 41700;
const LIST: i32 = 2800;
const STATUS: i32 = 2801;
const ENABLE: usize = 2802;
const DISABLE: usize = 2803;
const CONNECTION_TOGGLE: usize = 2804;
const CONNECTION_INFO: i32 = 2805;
const CONNECTION_LIST: i32 = 2806;
// Desktop lifecycle commands persist the user's preference before changing the shared lease.
const ENABLE_COLLECTION: usize = 42102;
const DISABLE_COLLECTION: usize = 42103;
struct DpiContext(DPI_AWARENESS_CONTEXT);
impl DpiContext {
    fn enter() -> windows::core::Result<Self> {
        // SAFETY: changes only this UI thread and retains its prior context for restoration.
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.0.is_null() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(previous))
        }
    }
}
impl Drop for DpiContext {
    fn drop(&mut self) {
        // SAFETY: restores the same UI thread's context captured by enter.
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}
struct State {
    model: Rc<RefCell<ProcessDetailsModel>>,
    monitor: ProcessMonitorHandle,
    settings: RefCell<ProcessDetailsSettings>,
    root: PathBuf,
    expanded: RefCell<BTreeSet<String>>,
    rows: RefCell<Vec<ProcessDetailsRow>>,
    visible: Cell<bool>,
    error: RefCell<Option<String>>,
    list: Cell<HWND>,
    status: Cell<HWND>,
    font: Cell<HFONT>,
    connection_open: Cell<bool>,
    connection_identity: RefCell<Option<ProcessIdentity>>,
    connection_rows: RefCell<Vec<ConnectionRow>>,
    connection_list: Cell<HWND>,
    connection_info: Cell<HWND>,
    signatures: RefCell<Option<ProcessSignatureCache>>,
    signature_text: RefCell<Vec<String>>,
    signature_log: RefCell<Option<Rc<RefCell<RunLog>>>>,
    signature_logged: RefCell<BTreeMap<SignatureTarget, SignatureResult>>,
}
pub struct ProcessDetailsWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl ProcessDetailsWindow {
    #[allow(
        dead_code,
        reason = "desktop attaches its run log; standalone window fixtures may omit it"
    )]
    pub fn set_log(&self, log: Rc<RefCell<RunLog>>) {
        self.state.signature_log.replace(Some(log));
    }
    #[allow(
        clippy::too_many_lines,
        reason = "native control construction and ownership are kept together"
    )]
    pub fn create(
        parent: HWND,
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
    ) -> windows::core::Result<Self> {
        let _dpi_context = DpiContext::enter()?;
        let loaded = ProcessDetailsSettings::load(&root);
        let error = loaded.as_ref().err().map(|e| format!("设置读取失败：{e}"));
        let settings = loaded.unwrap_or_default();
        let controls = INITCOMMONCONTROLSEX {
            dwSize: u32::try_from(size_of::<INITCOMMONCONTROLSEX>()).expect("common controls size"),
            dwICC: ICC_LISTVIEW_CLASSES,
        };
        // SAFETY: common-control initialization structure is initialized and lives for this call.
        if !unsafe { InitCommonControlsEx(&raw const controls) }.as_bool() {
            return Err(windows::core::Error::from_thread());
        }
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            lpszClassName: w!("TrafficMonitorRs.ProcessDetails.v1"),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            // SAFETY: shared system cursor is not owned by this window.
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
            ..Default::default()
        };
        // SAFETY: static class name/callback; reusing the same class after a prior window is safe.
        unsafe {
            RegisterClassW(&raw const class);
        }
        let state = Box::new(State {
            model,
            monitor,
            settings: RefCell::new(settings.clone()),
            root,
            expanded: RefCell::new(BTreeSet::new()),
            rows: RefCell::new(Vec::new()),
            visible: Cell::new(false),
            error: RefCell::new(error),
            list: Cell::new(HWND::default()),
            status: Cell::new(HWND::default()),
            font: Cell::new(HFONT::default()),
            connection_open: Cell::new(false),
            connection_identity: RefCell::new(None),
            connection_rows: RefCell::new(Vec::new()),
            connection_list: Cell::new(HWND::default()),
            connection_info: Cell::new(HWND::default()),
            signatures: RefCell::new(ProcessSignatureCache::start().ok()),
            signature_text: RefCell::new(Vec::new()),
            signature_log: RefCell::new(None),
            signature_logged: RefCell::new(BTreeMap::new()),
        });
        // SAFETY: state is boxed at a stable address and outlives the HWND until Drop destroys it.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                w!("TrafficMonitor Rust — 实时进程详情"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                settings.width,
                settings.height,
                Some(parent),
                None,
                None,
                Some((&raw const *state).cast()),
            )?
        };
        let window = Self { hwnd, state };
        window.state.status.set(child(
            hwnd,
            "STATIC",
            "等待采样…",
            STATUS,
            WS_CHILD | WS_VISIBLE,
        )?);
        child(
            hwnd,
            "BUTTON",
            "启用进程监控",
            i32::try_from(ENABLE).expect("control id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        )?;
        child(
            hwnd,
            "BUTTON",
            "停止进程监控",
            i32::try_from(DISABLE).expect("control id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        )?;
        child(
            hwnd,
            "BUTTON",
            "连接详情",
            i32::try_from(CONNECTION_TOGGLE).expect("id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        )?;
        window.state.connection_info.set(child(
            hwnd,
            "EDIT",
            "",
            CONNECTION_INFO,
            WS_CHILD
                | WS_BORDER
                | WS_VSCROLL
                | WS_TABSTOP
                | WINDOW_STYLE(ES_MULTILINE as u32 | ES_READONLY as u32),
        )?);
        window.state.connection_list.set(child(
            hwnd,
            "SysListView32",
            "",
            CONNECTION_LIST,
            WS_CHILD
                | WS_TABSTOP
                | WS_BORDER
                | WS_HSCROLL
                | WS_VSCROLL
                | WINDOW_STYLE(LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS),
        )?);
        let list = child(
            hwnd,
            "SysListView32",
            "",
            LIST,
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_BORDER
                | WS_HSCROLL
                | WS_VSCROLL
                | WINDOW_STYLE(LVS_REPORT | LVS_OWNERDATA | LVS_SHOWSELALWAYS),
        )?;
        window.state.list.set(list);
        // SAFETY: synchronous messages target the newly created list; column buffers outlive calls.
        unsafe {
            SendMessageW(
                list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                Some(WPARAM(0)),
                Some(LPARAM(
                    isize::try_from(LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP)
                        .expect("list flags"),
                )),
            );
            for (index, (label, width)) in [
                ("进程（双击展开同名进程）", 250),
                ("PID", 75),
                ("启动时间", 205),
                ("上传 B/s", 110),
                ("下载 B/s", 110),
                ("累计上传 B", 125),
                ("累计下载 B", 125),
                ("状态", 190),
                ("连接数（所有网卡）", 150),
                ("离线签名分类 / 发布者", 320),
            ]
            .into_iter()
            .enumerate()
            {
                let mut title = wide(label);
                let column = LVCOLUMNW {
                    mask: LVCF_TEXT | LVCF_WIDTH,
                    cx: width,
                    pszText: PWSTR(title.as_mut_ptr()),
                    ..Default::default()
                };
                SendMessageW(
                    list,
                    LVM_INSERTCOLUMNW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const column) as isize)),
                );
            }
            let connections = window.state.connection_list.get();
            SendMessageW(
                connections,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                Some(WPARAM(0)),
                Some(LPARAM(
                    isize::try_from(LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP)
                        .expect("flags"),
                )),
            );
            for (index, (label, width)) in [
                ("协议", 65),
                ("本地端点", 230),
                ("远端端点", 230),
                ("状态", 130),
            ]
            .into_iter()
            .enumerate()
            {
                let mut title = wide(label);
                let column = LVCOLUMNW {
                    mask: LVCF_TEXT | LVCF_WIDTH,
                    cx: width,
                    pszText: PWSTR(title.as_mut_ptr()),
                    ..Default::default()
                };
                SendMessageW(
                    connections,
                    LVM_INSERTCOLUMNW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const column) as isize)),
                );
            }
        }
        // SAFETY: the top-level window captures PMv2 independently of its unaware owner.
        // Restore saved outer DIPs using its actual monitor DPI exactly once, after HWND creation.
        unsafe {
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                settings.width * dpi / 96,
                settings.height * dpi / 96,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            )?;
        }
        window.state.apply_dpi(hwnd);
        window.layout();
        Ok(window)
    }
    pub fn show(&self) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        self.state.visible.set(true);
        self.refresh();
        // SAFETY: HWND is owned and live on this UI thread.
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }
    pub fn refresh(&self) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        if self.state.visible.get() {
            self.state.render(self.hwnd);
        }
    }
    pub fn handle_message(&self, message: &MSG) -> bool {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return false;
        };
        // SAFETY: dialog navigation is synchronous for this owned live top-level HWND.
        self.state.visible.get() && unsafe { IsDialogMessageW(self.hwnd, message) }.as_bool()
    }
    fn layout(&self) {
        self.state.layout(self.hwnd);
    }
}
impl Drop for ProcessDetailsWindow {
    fn drop(&mut self) {
        // SAFETY: this wrapper destroys its HWND before its boxed callback state is released.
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
fn child(
    parent: HWND,
    class: &str,
    title: &str,
    id: i32,
    style: WINDOW_STYLE,
) -> windows::core::Result<HWND> {
    let class = wide(class);
    let title = wide(title);
    // SAFETY: parent is UI-owned; strings are live for creation; IDs are private to this parent.
    unsafe {
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            0,
            0,
            10,
            10,
            Some(parent),
            Some(HMENU(usize::try_from(id).unwrap_or_default() as *mut _)),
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
impl State {
    fn apply_dpi(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        // SAFETY: all children belong to this UI-thread window; each font remains live until
        // it has been replaced on every child. The last font is released after window destruction.
        unsafe {
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            let mut description = LOGFONTW {
                lfHeight: -(14 * dpi / 96),
                lfWeight: 400,
                lfCharSet: DEFAULT_CHARSET,
                ..Default::default()
            };
            for (target, value) in description
                .lfFaceName
                .iter_mut()
                .zip("Segoe UI".encode_utf16())
            {
                *target = value;
            }
            let font = CreateFontIndirectW(&raw const description);
            if !font.is_invalid() {
                for id in [
                    LIST,
                    STATUS,
                    i32::try_from(ENABLE).expect("control id"),
                    i32::try_from(DISABLE).expect("control id"),
                    i32::try_from(CONNECTION_TOGGLE).expect("control id"),
                    CONNECTION_INFO,
                    CONNECTION_LIST,
                ] {
                    if let Ok(child) = GetDlgItem(Some(hwnd), id) {
                        SendMessageW(
                            child,
                            WM_SETFONT,
                            Some(WPARAM(font.0 as usize)),
                            Some(LPARAM(1)),
                        );
                    }
                }
                let old = self.font.replace(font);
                if !old.is_invalid() {
                    let _ = DeleteObject(old.into());
                }
            }
            for (index, width) in [250, 75, 205, 110, 110, 125, 125, 190, 150, 320]
                .into_iter()
                .enumerate()
            {
                SendMessageW(
                    self.list.get(),
                    LVM_SETCOLUMNWIDTH,
                    Some(WPARAM(index)),
                    Some(LPARAM((width * dpi / 96) as isize)),
                );
            }
            for (index, width) in [65, 230, 230, 130].into_iter().enumerate() {
                SendMessageW(
                    self.connection_list.get(),
                    LVM_SETCOLUMNWIDTH,
                    Some(WPARAM(index)),
                    Some(LPARAM((width * dpi / 96) as isize)),
                );
            }
        }
    }
    fn render(&self, hwnd: HWND) {
        let settings = self.settings.borrow();
        let rows =
            self.model
                .borrow()
                .rows(settings.sort, settings.descending, &self.expanded.borrow());
        self.render_signatures(&rows);
        self.rows.replace(rows);
        let snapshot = self.monitor.snapshot();
        let mut text = format!(
            "{}\r\n有过流量的已确认身份保留于本次应用运行；身份不完整的条目只展示当前区间。",
            snapshot.text
        );
        if let Some(error) = self.error.borrow().as_ref() {
            text.push_str(" 设置：");
            text.push_str(error);
        }
        let text = wide(&text);
        // SAFETY: UI thread owns controls; virtual item count refers to the retained row vector.
        unsafe {
            let _ = SetWindowTextW(self.status.get(), PCWSTR(text.as_ptr()));
            SendMessageW(
                self.list.get(),
                LVM_SETITEMCOUNT,
                Some(WPARAM(self.rows.borrow().len())),
                Some(LPARAM(
                    isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL).expect("list flags"),
                )),
            );
            let _ = InvalidateRect(Some(self.list.get()), None, false);
        }
        self.sort_indicator();
        self.render_connections();
        self.layout(hwnd);
    }
    fn render_signatures(&self, rows: &[ProcessDetailsRow]) {
        let model = self.model.borrow();
        let members: Vec<Vec<_>> = rows.iter().map(|row| model.members(row)).collect();
        let target = |identity: &ProcessIdentity| {
            model
                .connection_details(identity)
                .and_then(|process| process.path.as_ref())
                .map(|path| SignatureTarget {
                    identity: identity.clone(),
                    path: path.into(),
                })
        };
        let targets: Vec<_> = members.iter().flatten().filter_map(target).collect();
        let mut cache = self.signatures.borrow_mut();
        if let Some(cache) = cache.as_mut() {
            cache.refresh(&targets, std::time::Instant::now());
            self.log_signatures(cache, &targets);
        }
        self.signature_text.replace(
            members
                .iter()
                .map(|members| {
                    let results: Vec<_> = members
                        .iter()
                        .map(|identity| {
                            target(identity)
                                .and_then(|target| {
                                    cache.as_ref().map(|cache| cache.result(&target))
                                })
                                .unwrap_or_else(|| SignatureResult::Unavailable {
                                    operation: "进程身份、路径或验证线程不可用".into(),
                                    status: None,
                                })
                        })
                        .collect();
                    signature_group_text(&results)
                })
                .collect(),
        );
    }
    fn log_signatures(&self, cache: &ProcessSignatureCache, targets: &[SignatureTarget]) {
        let log = self.signature_log.borrow();
        let Some(log) = log.as_ref() else {
            return;
        };
        let Ok(mut log) = log.try_borrow_mut() else {
            return;
        };
        let current: BTreeSet<_> = targets.iter().take(512).cloned().collect();
        let mut logged = self.signature_logged.borrow_mut();
        logged.retain(|target, _| current.contains(target));
        for target in current {
            let signature = cache.result(&target);
            if matches!(signature, SignatureResult::Pending)
                || logged.get(&target) == Some(&signature)
            {
                continue;
            }
            let (category, operation, status, failed) = match &signature {
                SignatureResult::Verified {
                    microsoft: true, ..
                } => ("verified-microsoft", "verify", Some(0), false),
                SignatureResult::Verified { .. } => ("verified-other", "verify", Some(0), false),
                SignatureResult::Unsigned => ("unsigned", "verify", None, false),
                SignatureResult::Invalid { operation, status } => {
                    ("invalid", operation.as_str(), Some(*status), true)
                }
                SignatureResult::Unavailable { operation, status } => {
                    ("unavailable", operation.as_str(), *status, true)
                }
                SignatureResult::Pending => continue,
            };
            let details = format!(
                "pid={} born={:?} {}",
                target.identity.pid,
                target.identity.started_at_100ns,
                signature.text()
            );
            if log
                .record(Event {
                    level: if failed { Level::Warning } else { Level::Info },
                    module: "process-signatures",
                    operation,
                    result: category,
                    windows_error: status,
                    details: &details,
                })
                .is_ok()
            {
                logged.insert(target, signature);
            }
        }
    }
    fn render_connections(&self) {
        let identity = self.connection_identity.borrow();
        let mut text = "请展开同名进程，再双击具体成员或选择成员后打开连接详情。".to_owned();
        self.connection_rows.borrow_mut().clear();
        if let Some(identity) = identity.as_ref() {
            let model = self.model.borrow();
            text = format!(
                "PID {} — {}\r\n{}",
                identity.pid,
                identity.name,
                model.connection_message(identity)
            );
            if let Some(process) = model.connection_details(identity) {
                self.connection_rows.replace(process.rows.clone());
                text.push_str("\r\n路径：");
                if let Some(path) = &process.path {
                    text.push_str(path);
                } else if let Some(error) = &process.path_error {
                    let _ = write!(
                        text,
                        "不可用 — {} ({:?}) {}",
                        error.operation, error.windows_error, error.message
                    );
                } else {
                    text.push_str("不可用：未提供路径。");
                }
            }
        }
        // SAFETY: UI-thread-owned children; all strings live through synchronous calls.
        unsafe {
            let text = wide(&text);
            let _ = SetWindowTextW(self.connection_info.get(), PCWSTR(text.as_ptr()));
            SendMessageW(
                self.connection_list.get(),
                LVM_SETITEMCOUNT,
                Some(WPARAM(self.connection_rows.borrow().len())),
                Some(LPARAM(
                    isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL).expect("flags"),
                )),
            );
            let _ = InvalidateRect(Some(self.connection_list.get()), None, false);
        }
    }
    fn sort_indicator(&self) {
        let settings = self.settings.borrow();
        // SAFETY: synchronous header messages and initialized stack item buffers.
        unsafe {
            let header = HWND(SendMessageW(self.list.get(), LVM_GETHEADER, None, None).0 as *mut _);
            for index in 0..9 {
                let mut item = HDITEMW {
                    mask: HDI_FORMAT,
                    ..Default::default()
                };
                SendMessageW(
                    header,
                    HDM_GETITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw mut item) as isize)),
                );
                item.fmt.0 &= !(HDF_SORTUP.0 | HDF_SORTDOWN.0);
                if ProcessSort::ALL.get(index) == Some(&settings.sort) {
                    item.fmt.0 |= if settings.descending {
                        HDF_SORTDOWN.0
                    } else {
                        HDF_SORTUP.0
                    };
                }
                SendMessageW(
                    header,
                    HDM_SETITEMW,
                    Some(WPARAM(index)),
                    Some(LPARAM((&raw const item) as isize)),
                );
            }
        }
    }
    fn save(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        let mut rect = RECT::default();
        // SAFETY: writable RECT receives the live window's bounds; minimized/maximized size isn't persisted.
        unsafe {
            if !IsIconic(hwnd).as_bool()
                && !IsZoomed(hwnd).as_bool()
                && GetWindowRect(hwnd, &raw mut rect).is_ok()
            {
                let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
                let mut settings = self.settings.borrow_mut();
                settings.width = ((rect.right - rect.left) * 96 / dpi).clamp(640, 4000);
                settings.height = ((rect.bottom - rect.top) * 96 / dpi).clamp(360, 2400);
            }
        }
        self.error
            .replace(self.settings.borrow().save(&self.root).err().map(|error| {
                format!(
                    "保存 {} 失败：{error}",
                    self.root.join("process-details.json").display()
                )
            }));
    }
    fn layout(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        let mut rect = RECT::default();
        // SAFETY: bounds/child handles belong to this window; sizes remain positive at the minimum size.
        unsafe {
            if GetClientRect(hwnd, &raw mut rect).is_err() {
                return;
            }
            let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
            let scale = |value| value * dpi / 96;
            let margin = scale(12);
            let top = scale(104);
            let _ = MoveWindow(
                self.status.get(),
                margin,
                margin,
                rect.right - 2 * margin,
                scale(52),
                true,
            );
            for (id, x) in [(ENABLE, 12), (DISABLE, 168), (CONNECTION_TOGGLE, 324)] {
                if let Ok(control) = GetDlgItem(Some(hwnd), i32::try_from(id).expect("id")) {
                    let _ = MoveWindow(control, scale(x), scale(68), scale(144), scale(28), true);
                }
            }
            let available = (rect.bottom - top - margin).max(1);
            let main_height = if self.connection_open.get() {
                (available - scale(72)) / 2
            } else {
                available
            };
            let _ = MoveWindow(
                self.list.get(),
                margin,
                top,
                rect.right - 2 * margin,
                main_height.max(1),
                true,
            );
            let info_top = top + main_height + scale(4);
            let connection_top = info_top + scale(64) + scale(4);
            let _ = MoveWindow(
                self.connection_info.get(),
                margin,
                info_top,
                rect.right - 2 * margin,
                scale(64),
                true,
            );
            let _ = MoveWindow(
                self.connection_list.get(),
                margin,
                connection_top,
                rect.right - 2 * margin,
                (rect.bottom - margin - connection_top).max(1),
                true,
            );
            let visible = if self.connection_open.get() {
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNA
            } else {
                SW_HIDE
            };
            let _ = ShowWindow(self.connection_info.get(), visible);
            let _ = ShowWindow(self.connection_list.get(), visible);
            if let Ok(button) =
                GetDlgItem(Some(hwnd), i32::try_from(CONNECTION_TOGGLE).expect("id"))
            {
                let text = wide(if self.connection_open.get() {
                    "收起连接详情"
                } else {
                    "连接详情"
                });
                let _ = SetWindowTextW(button, PCWSTR(text.as_ptr()));
            }
        }
    }
    fn toggle(&self, hwnd: HWND, index: i32) {
        if let Some(row) = usize::try_from(index)
            .ok()
            .and_then(|index| self.rows.borrow().get(index).cloned())
        {
            if row.group {
                let key = row.name.to_lowercase();
                if !self.expanded.borrow_mut().remove(&key) {
                    self.expanded.borrow_mut().insert(key);
                }
            } else {
                self.connection_identity.replace(row.identity);
                self.connection_open.set(true);
            }
            self.render(hwnd);
        }
    }
}
impl Drop for State {
    fn drop(&mut self) {
        // SAFETY: ProcessDetailsWindow destroys all child controls before releasing boxed State.
        unsafe {
            if !self.font.get().is_invalid() {
                let _ = DeleteObject(self.font.get().into());
            }
        }
    }
}
fn cell(row: &ProcessDetailsRow, column: i32, expanded: bool) -> String {
    match column {
        0 => {
            if row.group {
                format!(
                    "{} {} ({})",
                    if expanded { "▼" } else { "▶" },
                    row.name,
                    row.count
                )
            } else if row.child {
                format!("    {}", row.name)
            } else {
                row.name.clone()
            }
        }
        1 => row
            .identity
            .as_ref()
            .map_or_else(|| "—".into(), |identity| identity.pid.to_string()),
        2 => row.identity.as_ref().map_or_else(
            || "多个进程".into(),
            |identity| format_process_start(identity.started_at_100ns),
        ),
        3 => row
            .upload_rate
            .map_or_else(|| "不可用".into(), |rate| format!("{rate:.0}")),
        4 => row
            .download_rate
            .map_or_else(|| "不可用".into(), |rate| format!("{rate:.0}")),
        5 => row.upload_total.to_string(),
        6 => row.download_total.to_string(),
        8 => row
            .connection_count
            .map_or_else(|| "不可用".into(), |count| count.to_string()),
        _ => if row
            .identity
            .as_ref()
            .is_some_and(|identity| identity.started_at_100ns.is_none())
        {
            "身份不完整；仅本区间"
        } else if row.upload_rate.is_none() {
            "采样不可用；保留记录"
        } else if row.active {
            "本区间有流量"
        } else {
            "本区间无流量；保留记录"
        }
        .into(),
    }
}
#[allow(
    clippy::too_many_lines,
    reason = "native notification dispatch kept adjacent to pointer lifetime proof"
)]
unsafe extern "system" fn procedure(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: NCCREATE supplies our boxed State; GWLP_USERDATA remains valid until wrapper destroys HWND.
    unsafe {
        if message == WM_NCCREATE {
            let creation = &*(lp.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
        let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        if pointer.is_null() {
            return DefWindowProcW(hwnd, message, wp, lp);
        }
        let state = &*pointer;
        match message {
            WM_SIZE => {
                state.layout(hwnd);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let bounds = &mut *(lp.0 as *mut MINMAXINFO);
                let dpi = i32::try_from(GetDpiForWindow(hwnd).max(96)).unwrap_or(96);
                bounds.ptMinTrackSize.x = 640 * dpi / 96;
                bounds.ptMinTrackSize.y = 360 * dpi / 96;
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let bounds = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
                state.apply_dpi(hwnd);
                state.layout(hwnd);
                return LRESULT(0);
            }
            WM_EXITSIZEMOVE => {
                state.save(hwnd);
                return LRESULT(0);
            }
            WM_COMMAND => {
                if wp.0 & 0xffff == CONNECTION_TOGGLE {
                    if state.connection_open.replace(!state.connection_open.get()) {
                        state.connection_identity.replace(None);
                        state.render_connections();
                        state.layout(hwnd);
                    } else {
                        let selected = SendMessageW(
                            state.list.get(),
                            LVM_GETNEXTITEM,
                            Some(WPARAM(usize::MAX)),
                            Some(LPARAM(isize::try_from(LVNI_SELECTED).expect("flags"))),
                        )
                        .0;
                        state.toggle(hwnd, i32::try_from(selected).unwrap_or(-1));
                        state.render_connections();
                        state.layout(hwnd);
                    }
                    return LRESULT(0);
                }
                let command = match wp.0 & 0xffff {
                    ENABLE => Some(ENABLE_COLLECTION),
                    DISABLE => Some(DISABLE_COLLECTION),
                    _ => None,
                };
                if let Some(command) = command {
                    if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                        let _ = PostMessageW(Some(owner), WM_COMMAND, WPARAM(command), LPARAM(0));
                    }
                }
                return LRESULT(0);
            }
            WM_NOTIFY => {
                let header = &*(lp.0 as *const NMHDR);
                if header.idFrom == CONNECTION_LIST as usize && header.code == LVN_GETDISPINFOW {
                    let info = &mut *(lp.0 as *mut NMLVDISPINFOW);
                    if info.item.mask.contains(LVIF_TEXT)
                        && !info.item.pszText.is_null()
                        && info.item.cchTextMax > 0
                    {
                        if let Some(row) = usize::try_from(info.item.iItem)
                            .ok()
                            .and_then(|index| state.connection_rows.borrow().get(index).cloned())
                        {
                            let text = match info.item.iSubItem {
                                0 => {
                                    if row.protocol == Protocol::Tcp {
                                        "TCP".into()
                                    } else {
                                        "UDP".into()
                                    }
                                }
                                1 => row.local_text(),
                                2 => row.remote_text(),
                                _ => row.state_text().into(),
                            };
                            let text: Vec<_> = text.encode_utf16().collect();
                            let count = text
                                .len()
                                .min(usize::try_from(info.item.cchTextMax - 1).unwrap_or(0));
                            std::ptr::copy_nonoverlapping(
                                text.as_ptr(),
                                info.item.pszText.0,
                                count,
                            );
                            *info.item.pszText.0.add(count) = 0;
                        }
                    }
                    return LRESULT(0);
                }
                if header.idFrom == LIST as usize {
                    match header.code {
                        LVN_GETDISPINFOW => {
                            let info = &mut *(lp.0 as *mut NMLVDISPINFOW);
                            if info.item.mask.contains(LVIF_TEXT)
                                && !info.item.pszText.is_null()
                                && info.item.cchTextMax > 0
                            {
                                if let Some(row) = usize::try_from(info.item.iItem)
                                    .ok()
                                    .and_then(|index| state.rows.borrow().get(index).cloned())
                                {
                                    let text = if info.item.iSubItem == 9 {
                                        usize::try_from(info.item.iItem)
                                            .ok()
                                            .and_then(|index| {
                                                state.signature_text.borrow().get(index).cloned()
                                            })
                                            .unwrap_or_else(|| "待定".into())
                                    } else {
                                        cell(
                                            &row,
                                            info.item.iSubItem,
                                            state
                                                .expanded
                                                .borrow()
                                                .contains(&row.name.to_lowercase()),
                                        )
                                    };
                                    let text: Vec<_> = text.encode_utf16().collect();
                                    let count = text.len().min(
                                        usize::try_from(info.item.cchTextMax - 1).unwrap_or(0),
                                    );
                                    std::ptr::copy_nonoverlapping(
                                        text.as_ptr(),
                                        info.item.pszText.0,
                                        count,
                                    );
                                    *info.item.pszText.0.add(count) = 0;
                                }
                            }
                            return LRESULT(0);
                        }
                        LVN_COLUMNCLICK => {
                            let info = &*(lp.0 as *const NMLISTVIEW);
                            if let Some(sort) = usize::try_from(info.iSubItem)
                                .ok()
                                .and_then(|index| ProcessSort::ALL.get(index))
                                .copied()
                            {
                                let mut settings = state.settings.borrow_mut();
                                settings.descending = settings.sort == sort && !settings.descending;
                                settings.sort = sort;
                                drop(settings);
                                state.save(hwnd);
                                state.render(hwnd);
                            }
                            return LRESULT(0);
                        }
                        NM_DBLCLK => {
                            let info = &*(lp.0 as *const NMITEMACTIVATE);
                            state.toggle(hwnd, info.iItem);
                            return LRESULT(0);
                        }
                        LVN_KEYDOWN => {
                            let info = &*(lp.0 as *const NMLVKEYDOWN);
                            if info.wVKey == 13 {
                                let selected = SendMessageW(
                                    state.list.get(),
                                    LVM_GETNEXTITEM,
                                    Some(WPARAM(usize::MAX)),
                                    Some(LPARAM(
                                        isize::try_from(LVNI_SELECTED).expect("list flags"),
                                    )),
                                )
                                .0;
                                state.toggle(hwnd, i32::try_from(selected).unwrap_or(-1));
                            }
                            return LRESULT(0);
                        }
                        _ => {}
                    }
                }
            }
            WM_CLOSE => {
                state.connection_open.set(false);
                state.connection_identity.replace(None);
                state.connection_rows.borrow_mut().clear();
                state.save(hwnd);
                state.visible.set(false);
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.save(hwnd);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}
