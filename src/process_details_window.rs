//! UI-thread-owned virtual process table; the desktop owns collection and retained activity.
#![allow(
    unsafe_code,
    reason = "audited native common-control and window ownership"
)]
#![deny(unsafe_op_in_unsafe_fn)]
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    mem::size_of,
    path::PathBuf,
    rc::Rc,
};
pub(crate) use traffic_monitor_rs::native_metric_label as metric_label;
use traffic_monitor_rs::{
    diagnostics::{Event, Level, RunLog},
    geolocation::update::GeoUpdateManager,
    geolocation::{GeoCache, GeoLanguage, GeoPaths, GeoResult, GeoSettings},
    localization as l10n,
    process_actions::{
        Action, ActionOutcome, ActionRequest, ActionResult, ActionTarget, ActionWorker,
    },
    process_details::{
        ProcessDetailsModel, ProcessDetailsRow, ProcessDetailsSettings, ProcessSort,
        format_process_start,
    },
    process_history::HistoryRange,
    process_monitor::{ConnectionRow, ProcessIdentity, ProcessMonitorHandle, Protocol},
    process_ranking::{ProcessRankingSettings, RankingColorMode},
    process_signatures::{
        ProcessSignatureCache, SignatureResult, SignatureTarget, signature_group_text,
    },
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            COLOR_WINDOW, COLOR_WINDOWTEXT, CreateSolidBrush, DEFAULT_GUI_FONT, DT_CALCRECT,
            DT_WORDBREAK, DeleteObject, DrawTextW, FillRect, GetDC, GetStockObject, GetSysColor,
            GetSysColorBrush, HBRUSH, HDC, HFONT, HGDIOBJ, InvalidateRect, RDW_ALLCHILDREN,
            RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, ReleaseDC, ScreenToClient,
            SelectObject, SetBkColor, SetTextColor,
        },
        UI::{
            Controls::{
                HDF_SORTDOWN, HDF_SORTUP, HDI_FORMAT, HDITEMW, HDM_GETITEMW, HDM_SETITEMW,
                ICC_LISTVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, LVCF_TEXT,
                LVCF_WIDTH, LVCOLUMNW, LVHITTESTINFO, LVIF_TEXT, LVM_GETHEADER, LVM_GETNEXTITEM,
                LVM_INSERTCOLUMNW, LVM_SETBKCOLOR, LVM_SETCOLUMNW, LVM_SETCOLUMNWIDTH,
                LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETITEMCOUNT, LVM_SETTEXTBKCOLOR,
                LVM_SETTEXTCOLOR, LVM_SUBITEMHITTEST, LVN_COLUMNCLICK, LVN_GETDISPINFOW,
                LVN_ITEMCHANGED, LVN_KEYDOWN, LVN_ODSTATECHANGED, LVNI_SELECTED,
                LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_EX_LABELTIP, LVS_OWNERDATA,
                LVS_REPORT, LVS_SHOWSELALWAYS, LVSICF_NOINVALIDATEALL, LVSICF_NOSCROLL, NM_DBLCLK,
                NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
            },
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::EnableWindow,
            WindowsAndMessaging::{
                AppendMenuW, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_GETCURSEL,
                CB_SETCURSEL, CBN_SELCHANGE, CBS_DROPDOWNLIST, CREATESTRUCTW, CW_USEDEFAULT,
                CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
                ES_MULTILINE, ES_READONLY, GW_OWNER, GWLP_USERDATA, GetClientRect, GetDlgItem,
                GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
                HMENU, IDC_ARROW, IDYES, IsDialogMessageW, IsIconic, IsWindow, IsZoomed, KillTimer,
                LoadCursorW, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO, MF_GRAYED, MF_SEPARATOR,
                MF_STRING, MINMAXINFO, MSG, MessageBoxW, MoveWindow, PostMessageW, RegisterClassW,
                SW_HIDE, SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SendMessageW,
                SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
                ShowWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CTLCOLORBTN,
                WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED,
                WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETFONT, WM_GETMINMAXINFO, WM_NCCREATE,
                WM_NCDESTROY, WM_NOTIFY, WM_SETFONT, WM_SETTINGCHANGE, WM_SIZE, WM_THEMECHANGED,
                WM_TIMER, WNDCLASSW, WS_BORDER, WS_CHILD, WS_CLIPCHILDREN, WS_HSCROLL,
                WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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
const GEO_TOGGLE: usize = 2808;
const ACTION_STATUS: i32 = 2807;
const HISTORY_RANGE: i32 = 2809;
const REFRESH_TIMER: usize = 2810;
// Desktop lifecycle commands persist the user's preference before changing the shared lease.
const ENABLE_COLLECTION: usize = 42102;
const DISABLE_COLLECTION: usize = 42103;

fn geo_language() -> GeoLanguage {
    if l10n::is_chinese() {
        GeoLanguage::Chinese
    } else {
        GeoLanguage::English
    }
}

/// Native menu and confirmation are external UI boundaries, replaced only by controlled fixtures.
pub trait ActionDialogs {
    fn choose(&self, hwnd: HWND, target: &ActionTarget, point: POINT) -> Option<Action>;
    fn confirm_end(&self, hwnd: HWND, target: &ActionTarget) -> bool;
}
struct NativeActionDialogs;
struct OwnedMenu(HMENU);
impl Drop for OwnedMenu {
    fn drop(&mut self) {
        // SAFETY: this object uniquely owns its popup menu and destroys it after tracking ends.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}
impl ActionDialogs for NativeActionDialogs {
    fn choose(&self, hwnd: HWND, target: &ActionTarget, point: POINT) -> Option<Action> {
        // SAFETY: UI thread owns parent/menu; owned target and UTF-16 strings survive modal dispatch.
        unsafe {
            let menu = OwnedMenu(CreatePopupMenu().ok()?);
            let title = wide(&format!(
                "{} — PID {}",
                target.identity.name, target.identity.pid
            ));
            AppendMenuW(menu.0, MF_STRING | MF_GRAYED, 0, PCWSTR(title.as_ptr())).ok()?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null()).ok()?;
            AppendMenuW(
                menu.0,
                MF_STRING,
                1,
                PCWSTR(wide(l10n::text("ui.open_file_location")).as_ptr()),
            )
            .ok()?;
            AppendMenuW(
                menu.0,
                MF_STRING,
                2,
                PCWSTR(wide(l10n::text("ui.properties")).as_ptr()),
            )
            .ok()?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, PCWSTR::null()).ok()?;
            let (flags, label) = if target.identity.started_at_100ns.is_some() {
                (MF_STRING, "结束此进程实例…")
            } else {
                (MF_STRING | MF_GRAYED, "结束进程（创建身份不可用）")
            };
            let label = wide(l10n::text(label));
            AppendMenuW(menu.0, flags, 3, PCWSTR(label.as_ptr())).ok()?;
            match TrackPopupMenu(
                menu.0,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                None,
                hwnd,
                None,
            )
            .0
            {
                1 => Some(Action::LocateFile),
                2 => Some(Action::Properties),
                3 => Some(Action::Terminate { confirmed: false }),
                _ => None,
            }
        }
    }
    fn confirm_end(&self, hwnd: HWND, target: &ActionTarget) -> bool {
        let text = wide(&l10n::format(
            "ui.end_this_process_instance_of_pid_started_unsaved_data_may_be_lost",
            &[
                &target.identity.name,
                &target.identity.pid.to_string(),
                &format_process_start(target.identity.started_at_100ns),
            ],
        ));
        // SAFETY: UI-owned parent and frozen owned target; no RefCell borrow crosses MessageBox's loop.
        unsafe {
            MessageBoxW(
                Some(hwnd),
                PCWSTR(text.as_ptr()),
                PCWSTR(wide(l10n::text("ui.end_selected_process")).as_ptr()),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
            ) == IDYES
        }
    }
}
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
#[derive(Clone, Copy, PartialEq, Eq)]
struct Layout {
    width: i32,
    height: i32,
    dpi: i32,
    status_height: i32,
    connections: bool,
    historical: bool,
}
struct State {
    color_mode: Cell<RankingColorMode>,
    dark: Cell<bool>,
    theme_brushes: Option<[ThemeBrush; 2]>,
    theme_error: RefCell<Option<String>>,
    history_range: Cell<Option<HistoryRange>>,
    rendered_sort: Cell<Option<(bool, ProcessSort, bool)>>,
    rendered_cells: RefCell<Vec<[String; 10]>>,
    status_text: RefCell<String>,
    last_layout: Cell<Option<Layout>>,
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
    geo_settings: Cell<GeoSettings>,
    geo_update_owner: RefCell<Option<Rc<RefCell<Option<GeoUpdateManager>>>>>,
    geolocation: RefCell<Option<GeoCache>>,
    geo_worker_error: Option<String>,
    connection_geo: RefCell<Vec<GeoResult>>,
    geo_selection: RefCell<Option<(ProcessIdentity, ConnectionRow)>>,
    connection_info_text: RefCell<String>,
    geo_diagnostic: RefCell<Option<String>>,
    signatures: RefCell<Option<ProcessSignatureCache>>,
    signature_text: RefCell<Vec<String>>,
    signature_log: RefCell<Option<Rc<RefCell<RunLog>>>>,
    signature_logged: RefCell<BTreeMap<SignatureTarget, SignatureResult>>,
    actions: RefCell<ActionWorker>,
    action_dialogs: Rc<dyn ActionDialogs>,
    action_feedback: RefCell<String>,
    action_dirty: Cell<bool>,
    action_status: Cell<HWND>,
}
#[cfg(test)]
thread_local! { static FAIL_THEME_BRUSH: Cell<bool> = const { Cell::new(false) }; }
/// Private native fixture seam: fail only this view's new theme-brush allocations.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "only the focused theme-failure native fixture uses this seam"
)]
pub fn with_theme_brush_failure_for_test<T>(operation: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            FAIL_THEME_BRUSH.set(self.0);
        }
    }
    let _reset = Reset(FAIL_THEME_BRUSH.replace(true));
    operation()
}
struct ThemeBrush(HBRUSH);
impl ThemeBrush {
    fn new(color: u32) -> windows::core::Result<Self> {
        #[cfg(test)]
        if FAIL_THEME_BRUSH.get() {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_OUTOFMEMORY,
                "private theme brush allocation failure",
            ));
        }
        // SAFETY: the returned brush is uniquely owned and retained until HWND destruction.
        let brush = unsafe { CreateSolidBrush(COLORREF(color)) };
        if brush.is_invalid() {
            Err(windows::core::Error::from_thread())
        } else {
            Ok(Self(brush))
        }
    }
}
impl Drop for ThemeBrush {
    fn drop(&mut self) {
        // SAFETY: synchronous brush uses never retain a DC selection; fallback or final teardown
        // drops this owned brush only after those calls return.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}
pub struct ProcessDetailsWindow {
    hwnd: HWND,
    state: Box<State>,
}
impl ProcessDetailsWindow {
    #[allow(
        dead_code,
        reason = "the desktop attaches its updater; standalone fixtures may omit it"
    )]
    pub fn set_geo_updates(&self, owner: Rc<RefCell<Option<GeoUpdateManager>>>) {
        self.state.geo_update_owner.replace(Some(owner));
    }
    /// Called by the desktop after applying settings or installing a current database generation.
    #[allow(
        dead_code,
        reason = "the desktop synchronizes its updater; standalone fixtures may omit it"
    )]
    pub fn sync_geolocation(&self, enabled: bool, reload: bool) {
        let changed = self.state.geo_settings.get().enabled != enabled;
        if !changed && !reload {
            return;
        }
        self.state.geo_settings.set(GeoSettings { enabled });
        {
            let mut cache = self.state.geolocation.borrow_mut();
            if let Some(cache) = cache.as_mut() {
                cache.set_enabled(enabled);
                if reload {
                    cache.reload(GeoPaths::in_root(&self.state.root));
                }
            }
        }
        self.state.geo_diagnostic.replace(None);
        if !enabled {
            self.state.connection_geo.borrow_mut().clear();
        }
        // SAFETY: no updater/cache/model borrow remains while the owned checkbox or layout reenters.
        unsafe {
            if let Ok(control) = GetDlgItem(Some(self.hwnd), i32::try_from(GEO_TOGGLE).expect("id"))
            {
                SendMessageW(
                    control,
                    BM_SETCHECK,
                    Some(WPARAM(usize::from(enabled))),
                    None,
                );
            }
        }
        if changed {
            self.state.apply_dpi(self.hwnd);
        }
        if self.state.visible.get() {
            self.state.render(self.hwnd);
        }
    }
    /// Borrowed native window handle, valid until this owner is dropped.
    #[allow(
        dead_code,
        reason = "standalone hosts use the handle to bound their own window lifetime"
    )]
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }
    #[allow(
        dead_code,
        reason = "desktop attaches its run log; standalone window fixtures may omit it"
    )]
    pub fn set_log(&self, log: Rc<RefCell<RunLog>>) {
        self.state.signature_log.replace(Some(log));
    }
    pub fn create(
        parent: HWND,
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
    ) -> windows::core::Result<Self> {
        let actions = ActionWorker::start().map_err(|error| {
            windows::core::Error::new(windows::Win32::Foundation::E_FAIL, error.to_string())
        })?;
        Self::create_with_actions(
            parent,
            root,
            model,
            monitor,
            actions,
            Rc::new(NativeActionDialogs),
        )
    }
    #[allow(
        clippy::too_many_lines,
        reason = "native control construction and ownership are kept together"
    )]
    pub fn create_with_actions(
        parent: HWND,
        root: PathBuf,
        model: Rc<RefCell<ProcessDetailsModel>>,
        monitor: ProcessMonitorHandle,
        actions: ActionWorker,
        action_dialogs: Rc<dyn ActionDialogs>,
    ) -> windows::core::Result<Self> {
        let _dpi_context = DpiContext::enter()?;
        let loaded = ProcessDetailsSettings::load(&root);
        let mut error = loaded
            .as_ref()
            .err()
            .map(|e| l10n::format("ui.could_not_read_settings", &[&e.to_string()]));
        let settings = loaded.unwrap_or_default();
        let theme_loaded = ProcessRankingSettings::load(&root);
        if let Err(failure) = &theme_loaded {
            let detail = l10n::format(
                "ui.could_not_read_the_process_theme_following_the_system_for_now",
                &[&failure.to_string()],
            );
            error = Some(
                error.map_or_else(|| detail.clone(), |previous| format!("{previous} {detail}")),
            );
        }
        let color_mode = theme_loaded.unwrap_or_default().color_mode;
        let theme_brushes = ThemeBrush::new(0x00f9_f9f9)
            .and_then(|light| Ok([light, ThemeBrush::new(0x0020_2020)?]));
        let theme_error = theme_brushes.as_ref().err().map(ToString::to_string);
        let geo_loaded = GeoSettings::load(&root);
        if let Err(failure) = &geo_loaded {
            let detail = l10n::format(
                "ui.could_not_read_location_settings",
                &[&failure.to_string()],
            );
            error = Some(
                error.map_or_else(|| detail.clone(), |previous| format!("{previous} {detail}")),
            );
        }
        let geo_settings = geo_loaded.unwrap_or(GeoSettings { enabled: false });
        let geolocation = GeoCache::start(GeoPaths::in_root(&root), geo_settings.enabled);
        let geo_worker_error = geolocation.as_ref().err().map(ToString::to_string);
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
            color_mode: Cell::new(color_mode),
            dark: Cell::new(color_mode.is_dark()),
            theme_brushes: theme_brushes.ok(),
            theme_error: RefCell::new(theme_error),
            history_range: Cell::new(None),
            rendered_sort: Cell::new(None),
            rendered_cells: RefCell::new(Vec::new()),
            status_text: RefCell::new(String::new()),
            last_layout: Cell::new(None),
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
            geo_settings: Cell::new(geo_settings),
            geo_update_owner: RefCell::new(None),
            geolocation: RefCell::new(geolocation.ok()),
            geo_worker_error,
            connection_geo: RefCell::new(Vec::new()),
            geo_selection: RefCell::new(None),
            connection_info_text: RefCell::new(String::new()),
            geo_diagnostic: RefCell::new(None),
            signatures: RefCell::new(ProcessSignatureCache::start().ok()),
            signature_text: RefCell::new(Vec::new()),
            signature_log: RefCell::new(None),
            signature_logged: RefCell::new(BTreeMap::new()),
            actions: RefCell::new(actions),
            action_dialogs,
            action_feedback: RefCell::new(
                l10n::text("ui.right_click_a_specific_member_to_locate_its_file_view_properties_or_end_that_process_ins").into(),
            ),
            action_status: Cell::new(HWND::default()),
            action_dirty: Cell::new(true),
        });
        // SAFETY: state is boxed at a stable address and outlives the HWND until Drop destroys it.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class.lpszClassName,
                PCWSTR(wide(l10n::text("ui.trafficmonitor_rust_live_process_details")).as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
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
        let mut window = Self { hwnd, state };
        window.state.status.set(child(
            hwnd,
            "STATIC",
            l10n::text("ui.waiting_for_a_sample"),
            STATUS,
            WS_CHILD | WS_VISIBLE,
        )?);
        metric_label::install(window.state.status.get())?;
        window.state.action_status.set(child(
            hwnd,
            "EDIT",
            "",
            ACTION_STATUS,
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_VSCROLL
                | WINDOW_STYLE(ES_MULTILINE as u32 | ES_READONLY as u32),
        )?);
        let range = child(
            hwnd,
            "COMBOBOX",
            "",
            HISTORY_RANGE,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        )?;
        // SAFETY: this owned combo copies each live UTF-16 label synchronously.
        unsafe {
            for label in [
                "ui.real_time",
                "ui.today_2",
                "ui.yesterday_2",
                "ui.3_days",
                "ui.7_days",
                "ui.30_days",
            ] {
                SendMessageW(
                    range,
                    CB_ADDSTRING,
                    None,
                    Some(LPARAM(wide(l10n::text(label)).as_ptr() as isize)),
                );
            }
            SendMessageW(range, CB_SETCURSEL, Some(WPARAM(0)), None);
        }
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.enable_monitoring"),
            i32::try_from(ENABLE).expect("control id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        )?;
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.stop_monitoring"),
            i32::try_from(DISABLE).expect("control id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        )?;
        child(
            hwnd,
            "BUTTON",
            l10n::text("ui.connections"),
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
        let geo_toggle = child(
            hwnd,
            "BUTTON",
            l10n::text("ui.offline_location"),
            i32::try_from(GEO_TOGGLE).expect("control id"),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )?;
        // SAFETY: the UI owns this checkbox; the message contains only the persisted scalar state.
        unsafe {
            // An empty public theme association lets the native checkbox honor
            // CTLCOLOR colors; no undocumented dark-mode theme names are used.
            if let Err(error) =
                windows::Win32::UI::Controls::SetWindowTheme(geo_toggle, w!(""), w!(""))
            {
                window.state.theme_brushes = None;
                window.state.theme_error.replace(Some(error.to_string()));
            }
            SendMessageW(
                geo_toggle,
                BM_SETCHECK,
                Some(WPARAM(usize::from(geo_settings.enabled))),
                None,
            );
        }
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
                ("ui.process_double_click_to_expand_a_group", 250),
                ("PID", 75),
                ("ui.start_time", 205),
                ("ui.upload_b_s", 110),
                ("ui.download_b_s", 110),
                ("ui.total_upload_b", 125),
                ("ui.total_download_b", 125),
                ("ui.status", 190),
                ("ui.connections_all_adapters", 150),
                ("ui.offline_signature_publisher", 320),
            ]
            .into_iter()
            .enumerate()
            {
                let mut title = wide(l10n::text(label));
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
                ("ui.protocol", 65),
                ("ui.local_endpoint", 230),
                ("ui.remote_endpoint", 230),
                ("ui.status", 130),
                ("ui.offline_location", 280),
            ]
            .into_iter()
            .enumerate()
            {
                let mut title = wide(l10n::text(label));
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
        if let Err(error) = window.apply_color_mode(color_mode) {
            if window.state.theme_error.borrow().is_none() {
                window.state.theme_error.replace(Some(error.to_string()));
            }
            window.state.theme_brushes = None;
            // Apply the readable system palette even if the requested cosmetic update failed.
            let _ = window.apply_color_mode(color_mode);
        }
        // This view owns its theme fonts; its auxiliary status labels share the retained native
        // text renderer used by the standard dialogs without replacing those theme fonts.
        metric_label::install_children(hwnd)?;
        // SAFETY: the live window owns this periodic timer; no callback or borrowed buffer escapes.
        if unsafe { SetTimer(Some(hwnd), REFRESH_TIMER, settings.refresh_ms, None) } == 0 {
            return Err(windows::core::Error::from_thread());
        }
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
    #[cfg(test)]
    pub(crate) fn disable_process_lookups_for_test(&self) {
        self.state.signatures.replace(None);
    }
    /// Apply the one already saved process theme without changing collection or view state.
    pub fn apply_color_mode(&self, mode: RankingColorMode) -> windows::core::Result<()> {
        self.state.apply_color_mode(self.hwnd, mode)
    }
    #[allow(
        dead_code,
        reason = "desktop import uses the actual destination window DPI; standalone view fixtures may omit imports"
    )]
    pub fn dpi(&self) -> u32 {
        // SAFETY: this UI thread owns the live destination HWND.
        unsafe { GetDpiForWindow(self.hwnd).max(96) }
    }
    #[allow(
        dead_code,
        reason = "desktop applies confirmed import preferences; standalone view fixtures may omit imports"
    )]
    pub fn reload_settings(&self) -> std::io::Result<()> {
        let settings = ProcessDetailsSettings::load(&self.state.root)?;
        self.apply_settings(&settings)
    }
    #[allow(
        dead_code,
        reason = "desktop applies already loaded worker results without filesystem operations on dispatch"
    )]
    pub fn apply_settings(&self, settings: &ProcessDetailsSettings) -> std::io::Result<()> {
        let _dpi_context = DpiContext::enter().map_err(std::io::Error::other)?;
        self.state.settings.replace(settings.clone());
        // SAFETY: this UI thread owns the live window; dimensions are validated outer DIPs.
        unsafe {
            if SetTimer(Some(self.hwnd), REFRESH_TIMER, settings.refresh_ms, None) == 0 {
                return Err(std::io::Error::other(windows::core::Error::from_thread()));
            }
            let dpi = i32::try_from(GetDpiForWindow(self.hwnd).max(96)).unwrap_or(96);
            SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                settings.width * dpi / 96,
                settings.height * dpi / 96,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOZORDER,
            )
            .map_err(std::io::Error::other)?;
        }
        self.state.render(self.hwnd);
        Ok(())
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
                let _ = KillTimer(Some(self.hwnd), REFRESH_TIMER);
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
    fn theme_colors(&self) -> (u32, u32) {
        if self.theme_brushes.is_none() {
            // SAFETY: reads borrowed Windows system colors; no resource is allocated.
            unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
        } else if self.dark.get() {
            (0x0020_2020, 0x00f0_f0f0)
        } else {
            (0x00f9_f9f9, 0x001e_1e1e)
        }
    }
    fn theme_brush(&self) -> HBRUSH {
        self.theme_brushes.as_ref().map_or_else(
            // SAFETY: borrowed system brush is never owned or deleted by this window.
            || unsafe { GetSysColorBrush(COLOR_WINDOW) },
            |brushes| brushes[usize::from(self.dark.get())].0,
        )
    }
    fn apply_color_mode(&self, hwnd: HWND, mode: RankingColorMode) -> windows::core::Result<()> {
        // Keep the requested preference even when only the native fallback is available.
        self.color_mode.set(mode);
        // Preflight every destination before publishing colors. Custom brushes, when
        // available, are already owned; the native fallback borrows its system brush.
        if !unsafe { IsWindow(Some(hwnd)) }.as_bool()
            || [
                self.list.get(),
                self.connection_list.get(),
                self.status.get(),
                self.connection_info.get(),
                self.action_status.get(),
            ]
            .into_iter()
            .any(|control| !unsafe { IsWindow(Some(control)) }.as_bool())
        {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_HANDLE,
                l10n::text("ui.the_process_details_window_is_unavailable_for_theme_application"),
            ));
        }
        self.dark.set(mode.is_dark());
        let (background, text) = self.theme_colors();
        let background = isize::try_from(background).expect("24-bit COLORREF fits LPARAM");
        let text = isize::try_from(text).expect("24-bit COLORREF fits LPARAM");
        // SAFETY: scalar colors sent to live owned controls. No RefCell guard is
        // held across these synchronous, potentially reentrant native calls.
        unsafe {
            for list in [self.list.get(), self.connection_list.get()] {
                SendMessageW(list, LVM_SETBKCOLOR, None, Some(LPARAM(background)));
                SendMessageW(list, LVM_SETTEXTBKCOLOR, None, Some(LPARAM(background)));
                SendMessageW(list, LVM_SETTEXTCOLOR, None, Some(LPARAM(text)));
                InvalidateRect(Some(list), None, true).ok()?;
            }
            for control in [
                self.status.get(),
                self.connection_info.get(),
                self.action_status.get(),
            ] {
                InvalidateRect(Some(control), None, true).ok()?;
            }
            for id in [
                HISTORY_RANGE,
                i32::try_from(ENABLE).expect("control ID"),
                i32::try_from(DISABLE).expect("control ID"),
                i32::try_from(CONNECTION_TOGGLE).expect("control ID"),
                i32::try_from(GEO_TOGGLE).expect("control ID"),
            ] {
                let control = GetDlgItem(Some(hwnd), id)?;
                InvalidateRect(Some(control), None, true).ok()?;
            }
            InvalidateRect(Some(hwnd), None, true).ok()?;
        }
        if let Some(error) = self.theme_error.borrow().as_ref() {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_FAIL,
                error.clone(),
            ));
        }
        Ok(())
    }
    fn apply_dpi(&self, hwnd: HWND) {
        let Ok(_dpi_context) = DpiContext::enter() else {
            return;
        };
        // SAFETY: all children belong to this UI-thread window; each font remains live until
        // it has been replaced on every child. The last font is released after window destruction.
        unsafe {
            let native_dpi = GetDpiForWindow(hwnd).max(96);
            let dpi = i32::try_from(native_dpi).unwrap_or(96);
            if let Ok(font) = traffic_monitor_rs::native_ui_font::create_message_font(native_dpi) {
                for id in [
                    LIST,
                    STATUS,
                    ACTION_STATUS,
                    HISTORY_RANGE,
                    i32::try_from(ENABLE).expect("control id"),
                    i32::try_from(DISABLE).expect("control id"),
                    i32::try_from(CONNECTION_TOGGLE).expect("control id"),
                    CONNECTION_INFO,
                    CONNECTION_LIST,
                    i32::try_from(GEO_TOGGLE).expect("control id"),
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
            for (index, width) in [65, 230, 230, 130, 280].into_iter().enumerate() {
                let width = if index == 4 && !self.geo_settings.get().enabled {
                    0
                } else {
                    width
                };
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
        let result = self.actions.borrow_mut().poll();
        if let Some(result) = result {
            self.action_result(&result);
        }
        let settings = self.settings.borrow();
        let historical = self.history_range.get();
        let sorting = if historical.is_some() {
            (true, settings.history_sort, settings.history_descending)
        } else {
            (false, settings.sort, settings.descending)
        };
        let history = self.monitor.history_snapshot();
        let rows = if let Some(range) = historical {
            if history.as_ref().is_none_or(|view| {
                view.range != range
                    || view.sort != settings.history_sort
                    || view.descending != settings.history_descending
            }) {
                self.monitor.query_history(
                    range,
                    settings.history_sort,
                    settings.history_descending,
                );
                Vec::new()
            } else {
                history
                    .as_ref()
                    .map_or_else(Vec::new, |view| view.rows.clone())
            }
        } else {
            self.model
                .borrow()
                .rows(settings.sort, settings.descending, &self.expanded.borrow())
        };
        drop(settings);
        if historical.is_none() {
            self.render_signatures(&rows);
        } else {
            self.signature_text.replace(Vec::new());
        }
        self.render_rows(rows, sorting);
        let snapshot = self.monitor.snapshot();
        let mut text = if historical.is_some() {
            l10n::text("ui.process_traffic_history_grouped_by_process_name_average_rates_use_the_selected_calendar")
                .to_owned()
        } else {
            l10n::format(
                "ui.confirmed_identities_with_traffic_remain_for_this_application_run_incomplete_identities",
                &[&snapshot.text],
            )
        };
        if let Some(error) = history.as_ref().and_then(|view| view.error.as_ref()) {
            text.push_str(&l10n::format("ui.history_recording_failed", &[error]));
        }
        if historical.is_some() && history.is_none() {
            text.push_str(l10n::text("ui.history_recording_is_unavailable"));
        }
        if historical.is_some() && snapshot.refresh.lost_intervals > 0 {
            text.push_str(&l10n::format(
                "ui.delivery_lost_intervals_totals_include_only_admitted_data_2",
                &[&snapshot.refresh.lost_intervals.to_string()],
            ));
        }
        if let Some(error) = self.error.borrow().as_ref() {
            text.push_str(l10n::text("ui.settings_2"));
            text.push_str(error);
        }
        if let Some(error) = self.theme_error.borrow().as_ref() {
            text.push_str(&l10n::format(
                "ui.process_theme_not_applied_using_native_colors_for_now",
                &[error],
            ));
        }
        let status_changed = *self.status_text.borrow() != text;
        self.status_text.replace(text.clone());
        let action_text = self
            .action_dirty
            .replace(false)
            .then(|| wide(&self.action_feedback.borrow()));
        // SAFETY: UI thread owns these labels; strings live through each synchronous copy.
        unsafe {
            if status_changed {
                let _ = metric_label::update(self.status.get(), &text);
            }
            if let Some(action_text) = action_text {
                let _ = SetWindowTextW(self.action_status.get(), PCWSTR(action_text.as_ptr()));
            }
        }
        self.render_connections();
        self.layout(hwnd);
    }
    fn render_rows(&self, rows: Vec<ProcessDetailsRow>, sorting: (bool, ProcessSort, bool)) {
        let cells: Vec<_> = rows
            .iter()
            .enumerate()
            .map(|(index, row)| {
                std::array::from_fn(|column| {
                    self.row_text(row, index, i32::try_from(column).expect("column"))
                })
            })
            .collect();
        let changed = *self.rendered_cells.borrow() != cells;
        let count_changed = self.rows.borrow().len() != rows.len();
        let count = rows.len();
        // Keep precise current identities/rates for actions and sorting even when rounding
        // produces the same display. Historical averages change as the current day advances.
        self.rows.replace(rows);
        self.rendered_cells.replace(cells);
        // SAFETY: no model/cell borrow survives these synchronous owner-data notifications.
        unsafe {
            if count_changed {
                SendMessageW(
                    self.list.get(),
                    LVM_SETITEMCOUNT,
                    Some(WPARAM(count)),
                    Some(LPARAM(
                        isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL)
                            .expect("list flags"),
                    )),
                );
            }
            if changed {
                let _ = InvalidateRect(Some(self.list.get()), None, false);
            }
        }
        if self.rendered_sort.replace(Some(sorting)) != Some(sorting) {
            self.rate_headers(sorting.0);
            self.sort_indicator();
        }
    }
    fn row_text(&self, row: &ProcessDetailsRow, index: usize, column: i32) -> String {
        if self.history_range.get().is_some() && matches!(column, 2 | 7 | 8 | 9) {
            if column == 7 {
                l10n::text("ui.history").into()
            } else {
                "—".into()
            }
        } else if column == 9 {
            self.signature_text
                .borrow()
                .get(index)
                .cloned()
                .unwrap_or_else(|| l10n::text("ui.pending").into())
        } else if column == 7
            && row
                .identity
                .as_ref()
                .is_some_and(|identity| self.model.borrow().is_exited(identity))
        {
            l10n::text("ui.exited_cumulative_traffic_retained").into()
        } else {
            cell(
                row,
                column,
                self.expanded.borrow().contains(&row.name.to_lowercase()),
            )
        }
    }
    fn rate_headers(&self, historical: bool) {
        let labels = if historical {
            ["ui.average_upload_b_s", "ui.average_download_b_s"]
        } else {
            ["ui.upload_b_s", "ui.download_b_s"]
        };
        for (index, label) in labels.into_iter().enumerate() {
            let mut title = wide(l10n::text(label));
            let column = LVCOLUMNW {
                mask: LVCF_TEXT,
                pszText: PWSTR(title.as_mut_ptr()),
                ..Default::default()
            };
            // SAFETY: UI owns this list and the column text remains live for the synchronous copy.
            unsafe {
                SendMessageW(
                    self.list.get(),
                    LVM_SETCOLUMNW,
                    Some(WPARAM(index + 3)),
                    Some(LPARAM((&raw const column) as isize)),
                );
            }
        }
    }
    fn action_result(&self, result: &ActionResult) {
        if matches!(
            result.outcome,
            ActionOutcome::Terminated | ActionOutcome::AlreadyExited
        ) {
            self.model
                .borrow_mut()
                .mark_exited(&result.request.target.identity);
        }
        self.action_feedback.replace(result.text());
        self.action_dirty.set(true);
        let log = self.signature_log.borrow().clone();
        if let Some(log) = log {
            let (operation, code) = match &result.outcome {
                ActionOutcome::Failed {
                    operation,
                    windows_error,
                    ..
                } => (operation.as_str(), *windows_error),
                _ => (result.request.action.operation(), None),
            };
            let details = format!(
                "pid={} born={:?} native_operation={} path={:?} {}",
                result.request.target.identity.pid,
                result.request.target.identity.started_at_100ns,
                operation,
                result.request.target.path,
                result.outcome.text()
            );
            if let Ok(mut log) = log.try_borrow_mut() {
                let _ = log.record(Event {
                    level: if matches!(
                        result.outcome,
                        ActionOutcome::Failed { .. }
                            | ActionOutcome::IdentityChanged
                            | ActionOutcome::IdentityUnavailable
                            | ActionOutcome::PathUnavailable(_)
                    ) {
                        Level::Warning
                    } else {
                        Level::Info
                    },
                    module: "process-actions",
                    operation: result.request.action.operation(),
                    result: result.outcome.result(),
                    windows_error: code,
                    details: &details,
                });
            }
        }
    }
    fn context_menu(&self, hwnd: HWND, index: i32, point: POINT) {
        if self.history_range.get().is_some() {
            self.action_feedback
                .replace(l10n::text("ui.history_is_grouped_by_process_name_process_actions_and_live_connections_are_unavailable").into());
            self.action_dirty.set(true);
            self.render(hwnd);
            return;
        }
        let row = usize::try_from(index)
            .ok()
            .and_then(|index| self.rows.borrow().get(index).cloned());
        let Some(row) = row else {
            return;
        };
        let target = { ActionTarget::from_row(&self.model.borrow(), &row) };
        let target = match target {
            Ok(target) => target,
            Err(message) => {
                self.action_feedback.replace(message);
                self.action_dirty.set(true);
                self.render(hwnd);
                return;
            }
        };
        // Both boundaries may pump native messages; only owned values cross these calls.
        let Some(mut action) = self.action_dialogs.choose(hwnd, &target, point) else {
            return;
        };
        if matches!(action, Action::Terminate { .. }) {
            let confirmed = self.action_dialogs.confirm_end(hwnd, &target);
            action = Action::Terminate { confirmed };
        }
        let request = ActionRequest { target, action };
        if matches!(action, Action::Terminate { confirmed: false }) {
            self.action_result(&ActionResult {
                request,
                outcome: ActionOutcome::Cancelled,
            });
        } else {
            // Record the frozen user request before the worker can perform its native effect.
            self.action_result(&ActionResult {
                request: request.clone(),
                outcome: ActionOutcome::Requested,
            });
            let submitted = self.actions.borrow_mut().submit(request.clone());
            match submitted {
                Ok(()) => {}
                Err(message) => self.action_result(&ActionResult {
                    request,
                    outcome: ActionOutcome::Failed {
                        operation: "提交后台操作".into(),
                        windows_error: None,
                        message,
                    },
                }),
            }
        }
        self.render(hwnd);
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
        let identity = self.connection_identity.borrow().clone();
        let mut text =
            l10n::text("ui.expand_a_process_group_then_double_click_a_specific_member_or_select_it_and_open_connect").to_owned();
        let mut rows = Vec::new();
        if let Some(identity) = identity.as_ref() {
            let model = self.model.borrow();
            text = format!(
                "PID {} — {}\r\n{}",
                identity.pid,
                identity.name,
                model.connection_message(identity)
            );
            if let Some(process) = model.connection_details(identity) {
                rows.clone_from(&process.rows);
                text.push_str(l10n::text("ui.path_2"));
                if let Some(path) = &process.path {
                    text.push_str(path);
                } else if let Some(error) = &process.path_error {
                    text.push_str(&l10n::format(
                        "ui.unavailable_2",
                        &[
                            &error.operation,
                            &format!("{:?}", error.windows_error),
                            &error.message,
                        ],
                    ));
                } else {
                    text.push_str(l10n::text("ui.unavailable_no_path_provided"));
                }
            }
        }
        self.connection_rows.replace(rows);
        self.render_connection_geo(identity.as_ref(), &mut text);
        let changed = *self.connection_info_text.borrow() != text;
        if changed {
            self.connection_info_text.replace(text.clone());
        }
        let count = self.connection_rows.borrow().len();
        // SAFETY: UI-thread-owned children; all strings live through synchronous calls.
        unsafe {
            if changed {
                let text = wide(&text);
                let _ = SetWindowTextW(self.connection_info.get(), PCWSTR(text.as_ptr()));
            }
            SendMessageW(
                self.connection_list.get(),
                LVM_SETITEMCOUNT,
                Some(WPARAM(count)),
                Some(LPARAM(
                    isize::try_from(LVSICF_NOINVALIDATEALL | LVSICF_NOSCROLL).expect("flags"),
                )),
            );
            let _ = InvalidateRect(Some(self.connection_list.get()), None, false);
        }
    }
    fn render_connection_geo(&self, identity: Option<&ProcessIdentity>, text: &mut String) {
        let rows = self.connection_rows.borrow();
        let addresses: Vec<_> = rows
            .iter()
            .filter_map(|row| row.remote)
            .map(|endpoint| endpoint.ip())
            .collect();
        let results = {
            let mut cache = self.geolocation.borrow_mut();
            if let Some(cache) = cache.as_mut() {
                cache.refresh(&addresses);
            }
            rows.iter()
                .map(|row| {
                    if !self.geo_settings.get().enabled || row.remote.is_none() {
                        return GeoResult::Disabled;
                    }
                    let address = row.remote.expect("checked endpoint").ip();
                    cache.as_ref().map_or_else(
                        || GeoResult::Unavailable {
                            error: self.geo_worker_error.clone().unwrap_or_else(|| {
                                l10n::text("ui.background_lookup_unavailable").into()
                            }),
                        },
                        |cache| cache.result(address),
                    )
                })
                .collect::<Vec<_>>()
        };
        self.record_geolocation(&results);
        let selected = identity.and_then(|identity| {
            let previous = self.geo_selection.borrow();
            let index = previous
                .as_ref()
                .filter(|(owner, _)| owner == identity)
                .and_then(|(_, previous)| {
                    rows.iter().position(|row| {
                        row.protocol == previous.protocol
                            && row.local == previous.local
                            && row.remote == previous.remote
                    })
                })
                .or_else(|| (!rows.is_empty()).then_some(0));
            index.map(|index| (identity.clone(), rows[index].clone(), index))
        });
        if self.geo_settings.get().enabled {
            if let Some((_, row, index)) =
                selected.as_ref().filter(|(_, row, _)| row.remote.is_some())
            {
                text.push_str(&l10n::format(
                    "ui.remote_location",
                    &[&row.remote_text(), &results[*index].text(geo_language())],
                ));
            }
        }
        self.geo_selection
            .replace(selected.map(|(owner, row, _)| (owner, row)));
        self.connection_geo.replace(results);
    }
    fn record_geolocation(&self, results: &[GeoResult]) {
        if results
            .iter()
            .all(|result| matches!(result, GeoResult::Pending | GeoResult::Disabled))
        {
            return;
        }
        let failures: BTreeSet<_> = results
            .iter()
            .filter(|result| {
                matches!(
                    result,
                    GeoResult::FamilyMissing(_)
                        | GeoResult::InvalidDatabase { .. }
                        | GeoResult::Unavailable { .. }
                )
            })
            .map(|result| result.text(GeoLanguage::Chinese))
            .collect();
        let status = if failures.is_empty() {
            "离线归属地可用".into()
        } else {
            failures.iter().cloned().collect::<Vec<_>>().join("; ")
        };
        if self.geo_diagnostic.borrow().as_ref() == Some(&status) {
            return;
        }
        let paths = GeoPaths::in_root(&self.root);
        if self.record_geo_event(Event {
            level: if failures.is_empty() {
                Level::Info
            } else {
                Level::Warning
            },
            module: "connection-geolocation",
            operation: "lookup",
            result: if failures.is_empty() {
                "ready"
            } else {
                "unavailable"
            },
            windows_error: None,
            details: &format!(
                "{status}; ipv4={} ipv6={}",
                paths.ipv4.display(),
                paths.ipv6.display()
            ),
        }) {
            self.geo_diagnostic.replace(Some(status));
        }
    }
    fn record_geo_event(&self, event: Event<'_>) -> bool {
        let log = self.signature_log.borrow();
        let Some(log) = log.as_ref() else {
            return false;
        };
        let Ok(mut log) = log.try_borrow_mut() else {
            return false;
        };
        log.record(event).is_ok()
    }
    fn select_geolocation(&self, index: isize) {
        let selected = usize::try_from(index)
            .ok()
            .and_then(|index| self.connection_rows.borrow().get(index).cloned());
        let selection = self.connection_identity.borrow().clone().zip(selected);
        if *self.geo_selection.borrow() == selection {
            return;
        }
        self.geo_selection.replace(selection);
        self.render_connections();
    }
    fn toggle_geolocation(&self, hwnd: HWND) {
        // SAFETY: this UI-owned checkbox supplies only a scalar state; no RefCell borrow crosses native calls.
        let enabled = unsafe {
            GetDlgItem(Some(hwnd), i32::try_from(GEO_TOGGLE).expect("control id"))
                .is_ok_and(|control| SendMessageW(control, BM_GETCHECK, None, None).0 == 1)
        };
        let candidate = GeoSettings { enabled };
        let owner = self.geo_update_owner.borrow().clone();
        let result = if let Some(owner) = owner {
            let mut owner = owner.borrow_mut();
            if let Some(manager) = owner.as_mut() {
                let mut settings = manager.settings().clone();
                settings.enabled = enabled;
                manager.save_settings(settings)
            } else {
                candidate.save(&self.root)
            }
        } else {
            candidate.save(&self.root)
        };
        match result {
            Ok(()) => {
                self.geo_settings.set(candidate);
                if let Some(cache) = self.geolocation.borrow_mut().as_mut() {
                    cache.set_enabled(enabled);
                }
                self.geo_diagnostic.replace(None);
                self.record_geo_event(Event {
                    level: Level::Info,
                    module: "connection-geolocation",
                    operation: "display_switch",
                    result: "saved",
                    windows_error: None,
                    details: &format!("enabled={enabled}"),
                });
            }
            Err(error) => {
                self.record_geo_event(Event {
                    level: Level::Error,
                    module: "connection-geolocation",
                    operation: "display_switch",
                    result: "failed",
                    windows_error: error.raw_os_error(),
                    details: &error.to_string(),
                });
                self.error.replace(Some(l10n::format(
                    "ui.could_not_save_location_settings",
                    &[&error.to_string()],
                )));
                // SAFETY: restore the checkbox to the actual retained setting after persistence failed.
                unsafe {
                    if let Ok(control) =
                        GetDlgItem(Some(hwnd), i32::try_from(GEO_TOGGLE).expect("control id"))
                    {
                        SendMessageW(
                            control,
                            BM_SETCHECK,
                            Some(WPARAM(usize::from(self.geo_settings.get().enabled))),
                            None,
                        );
                    }
                }
            }
        }
        self.apply_dpi(hwnd);
        self.render(hwnd);
    }
    fn sort_indicator(&self) {
        let settings = self.settings.borrow().clone();
        let (sort, descending) = if self.history_range.get().is_some() {
            (settings.history_sort, settings.history_descending)
        } else {
            (settings.sort, settings.descending)
        };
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
                if ProcessSort::ALL.get(index) == Some(&sort) {
                    item.fmt.0 |= if descending {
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
                l10n::format(
                    "ui.could_not_save",
                    &[
                        &self.root.join("process-details.json").display().to_string(),
                        &error.to_string(),
                    ],
                )
            }));
    }
    fn status_height(&self, width: i32, minimum: i32) -> i32 {
        // SAFETY: layout runs on the owning UI thread. The status buffer/font and RECT
        // remain live through synchronous measurement; the borrowed font is restored
        // and the acquired status DC is released before returning, with no fallible exits.
        unsafe {
            let status = self.status.get();
            let mut text = vec![0; usize::try_from(GetWindowTextLengthW(status)).unwrap_or(0) + 1];
            let count = usize::try_from(GetWindowTextW(status, &mut text)).unwrap_or(0);
            if count == 0 {
                return minimum;
            }
            text.truncate(count);
            let dc = GetDC(Some(status));
            if dc.is_invalid() {
                return minimum;
            }
            let font = HGDIOBJ(SendMessageW(status, WM_GETFONT, None, None).0 as *mut _);
            let previous = SelectObject(dc, font);
            let mut bounds = RECT {
                right: width.max(1),
                ..Default::default()
            };
            let height = DrawTextW(dc, &mut text, &raw mut bounds, DT_CALCRECT | DT_WORDBREAK);
            SelectObject(dc, previous);
            ReleaseDC(Some(status), dc);
            minimum.max(height)
        }
    }
    fn layout(&self, hwnd: HWND) {
        if self.list.get().is_invalid() {
            return;
        }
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
            let status_height = self.status_height(rect.right - 2 * margin, scale(52));
            let layout = Layout {
                width: rect.right,
                height: rect.bottom,
                dpi,
                status_height,
                connections: self.connection_open.get(),
                historical: self.history_range.get().is_some(),
            };
            if self.last_layout.replace(Some(layout)) == Some(layout) {
                return;
            }
            self.position_controls(hwnd, rect, dpi, status_height);
        }
    }
    fn position_controls(&self, hwnd: HWND, rect: RECT, dpi: i32, status_height: i32) {
        let scale = |value| value * dpi / 96;
        let margin = scale(12);
        // SAFETY: the UI owner measured these bounds and still owns every child control.
        unsafe {
            let status_growth = status_height - scale(52);
            let buttons_y = scale(68) + status_growth;
            let actions_top = scale(100) + status_growth;
            let top = scale(156) + status_growth;
            let _ = MoveWindow(
                self.status.get(),
                margin,
                margin,
                rect.right - 2 * margin,
                status_height,
                false,
            );
            for (id, x) in [
                (ENABLE, 12),
                (DISABLE, 168),
                (CONNECTION_TOGGLE, 324),
                (GEO_TOGGLE, 480),
            ] {
                if let Ok(control) = GetDlgItem(Some(hwnd), i32::try_from(id).expect("id")) {
                    let width = if id == GEO_TOGGLE { 132 } else { 144 };
                    let _ =
                        MoveWindow(control, scale(x), buttons_y, scale(width), scale(28), false);
                    if id == CONNECTION_TOGGLE {
                        let _ = EnableWindow(control, self.history_range.get().is_none());
                    }
                }
            }
            if let Ok(control) = GetDlgItem(Some(hwnd), HISTORY_RANGE) {
                let _ = MoveWindow(control, margin, actions_top, scale(300), scale(220), false);
            }
            let _ = MoveWindow(
                self.action_status.get(),
                scale(324),
                actions_top,
                rect.right - scale(336),
                scale(48),
                false,
            );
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
                false,
            );
            let info_top = top + main_height + scale(4);
            let connection_top = info_top + scale(64) + scale(4);
            let _ = MoveWindow(
                self.connection_info.get(),
                margin,
                info_top,
                rect.right - 2 * margin,
                scale(64),
                false,
            );
            let _ = MoveWindow(
                self.connection_list.get(),
                margin,
                connection_top,
                rect.right - 2 * margin,
                (rect.bottom - margin - connection_top).max(1),
                false,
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
                let text = wide(l10n::text(if self.connection_open.get() {
                    "ui.hide_connections"
                } else {
                    "ui.connections"
                }));
                let _ = SetWindowTextW(button, PCWSTR(text.as_ptr()));
            }
            // A growing status moves controls across each other's former bounds. Repaint the
            // completed layout together so copied child pixels cannot survive in another control.
            let _ = RedrawWindow(
                Some(hwnd),
                None,
                None,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }
    fn toggle(&self, hwnd: HWND, index: i32) {
        if self.history_range.get().is_some() {
            return;
        }
        let row = usize::try_from(index)
            .ok()
            .and_then(|index| self.rows.borrow().get(index).cloned());
        if let Some(row) = row {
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
            || l10n::text("ui.multiple_processes").into(),
            |identity| format_process_start(identity.started_at_100ns),
        ),
        3 => row.upload_rate.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |rate| format!("{rate:.0}"),
        ),
        4 => row.download_rate.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |rate| format!("{rate:.0}"),
        ),
        5 => row.upload_total.to_string(),
        6 => row.download_total.to_string(),
        8 => row.connection_count.map_or_else(
            || l10n::text("ui.unavailable").into(),
            |count| count.to_string(),
        ),
        _ => l10n::text(
            if row
                .identity
                .as_ref()
                .is_some_and(|identity| identity.started_at_100ns.is_none())
            {
                "ui.incomplete_identity_current_interval_only"
            } else if row.upload_rate.is_none() {
                "ui.sampling_unavailable_record_retained"
            } else if row.active {
                "ui.traffic_in_this_interval"
            } else {
                "ui.no_traffic_this_interval_record_retained"
            },
        )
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
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                if let Err(error) = state.apply_color_mode(hwnd, state.color_mode.get()) {
                    if state.theme_error.borrow().is_none() {
                        state.error.replace(Some(l10n::format(
                            "ui.could_not_apply_the_process_theme",
                            &[&error.to_string()],
                        )));
                    }
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => {
                let mut bounds = RECT::default();
                if GetClientRect(hwnd, &raw mut bounds).is_ok() {
                    FillRect(HDC(wp.0 as *mut _), &raw const bounds, state.theme_brush());
                    return LRESULT(1);
                }
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
                let (background, text) = state.theme_colors();
                let dc = HDC(wp.0 as *mut _);
                SetTextColor(dc, COLORREF(text));
                SetBkColor(dc, COLORREF(background));
                return LRESULT(state.theme_brush().0 as isize);
            }
            WM_TIMER if wp.0 == REFRESH_TIMER => {
                if state.visible.get() {
                    state.render(hwnd);
                }
                return LRESULT(0);
            }
            WM_CONTEXTMENU if wp.0 == state.list.get().0 as usize => {
                let keyboard = lp.0 == -1;
                let coordinates = lp.0.to_le_bytes();
                let mut point = POINT {
                    x: i32::from(i16::from_le_bytes([coordinates[0], coordinates[1]])),
                    y: i32::from(i16::from_le_bytes([coordinates[2], coordinates[3]])),
                };
                let index = if keyboard {
                    let mut rect = RECT::default();
                    let _ = GetWindowRect(state.list.get(), &raw mut rect);
                    point = POINT {
                        x: rect.left + 24,
                        y: rect.top + 24,
                    };
                    i32::try_from(
                        SendMessageW(
                            state.list.get(),
                            LVM_GETNEXTITEM,
                            Some(WPARAM(usize::MAX)),
                            Some(LPARAM(isize::try_from(LVNI_SELECTED).expect("flags"))),
                        )
                        .0,
                    )
                    .unwrap_or(-1)
                } else {
                    let mut hit = LVHITTESTINFO {
                        pt: point,
                        ..Default::default()
                    };
                    if !ScreenToClient(state.list.get(), &raw mut hit.pt).as_bool() {
                        return LRESULT(0);
                    }
                    i32::try_from(
                        SendMessageW(
                            state.list.get(),
                            LVM_SUBITEMHITTEST,
                            None,
                            Some(LPARAM((&raw mut hit) as isize)),
                        )
                        .0,
                    )
                    .unwrap_or(-1)
                };
                state.context_menu(hwnd, index, point);
                return LRESULT(0);
            }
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
                if wp.0 & 0xffff == HISTORY_RANGE as usize
                    && (wp.0 >> 16) & 0xffff == CBN_SELCHANGE as usize
                {
                    let selected = GetDlgItem(Some(hwnd), HISTORY_RANGE).map_or(0, |control| {
                        SendMessageW(control, CB_GETCURSEL, None, None).0
                    });
                    state.history_range.set(
                        usize::try_from(selected)
                            .ok()
                            .and_then(|index| index.checked_sub(1))
                            .and_then(|index| HistoryRange::ALL.get(index))
                            .copied(),
                    );
                    state.connection_open.set(false);
                    state.connection_identity.replace(None);
                    state.action_feedback.replace(
                        l10n::text(if state.history_range.get().is_some() {
                            "ui.history_is_grouped_by_process_name_process_actions_and_live_connections_are_unavailable"
                        } else {
                            "ui.right_click_a_specific_member_to_locate_its_file_view_properties_or_end_that_process_ins"
                        })
                        .into(),
                    );
                    state.action_dirty.set(true);
                    state.render(hwnd);
                    return LRESULT(0);
                }
                if wp.0 & 0xffff == CONNECTION_TOGGLE {
                    if state.history_range.get().is_some() {
                        return LRESULT(0);
                    }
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
                if wp.0 & 0xffff == GEO_TOGGLE {
                    state.toggle_geolocation(hwnd);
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
                if header.idFrom == CONNECTION_LIST as usize
                    && matches!(header.code, LVN_ITEMCHANGED | LVN_ODSTATECHANGED)
                {
                    let selected = SendMessageW(
                        state.connection_list.get(),
                        LVM_GETNEXTITEM,
                        Some(WPARAM(usize::MAX)),
                        Some(LPARAM(isize::try_from(LVNI_SELECTED).expect("flags"))),
                    )
                    .0;
                    state.select_geolocation(selected);
                    return LRESULT(0);
                }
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
                                3 => row.state_text().into(),
                                4 => usize::try_from(info.item.iItem)
                                    .ok()
                                    .and_then(|index| {
                                        state
                                            .connection_geo
                                            .borrow()
                                            .get(index)
                                            .map(|result| result.text(geo_language()))
                                    })
                                    .unwrap_or_default(),
                                _ => String::new(),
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
                                if let Some(text) = usize::try_from(info.item.iItem)
                                    .ok()
                                    .zip(usize::try_from(info.item.iSubItem).ok())
                                    .and_then(|(row, column)| {
                                        state
                                            .rendered_cells
                                            .borrow()
                                            .get(row)
                                            .and_then(|cells| cells.get(column))
                                            .cloned()
                                    })
                                {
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
                                if state.history_range.get().is_some() {
                                    settings.history_descending = settings.history_sort == sort
                                        && !settings.history_descending;
                                    settings.history_sort = sort;
                                } else {
                                    settings.descending =
                                        settings.sort == sort && !settings.descending;
                                    settings.sort = sort;
                                }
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
