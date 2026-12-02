//! Child controls and their column schema; the top-level HWND owns their destruction.
use super::{
    ACTION_STATUS, CONNECTION_INFO, CONNECTION_LIST, CONNECTION_TOGGLE, DISABLE, ENABLE,
    GEO_TOGGLE, HISTORY_RANGE, LIST, STATUS, wide,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use traffic_monitor_rs::localization as l10n;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        Graphics::Gdi::{DEFAULT_GUI_FONT, GetStockObject},
        UI::{
            Controls::{
                LVCF_TEXT, LVCF_WIDTH, LVCOLUMNW, LVM_INSERTCOLUMNW, LVM_SETEXTENDEDLISTVIEWSTYLE,
                LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_EX_LABELTIP, LVS_OWNERDATA,
                LVS_REPORT, LVS_SHOWSELALWAYS, SetWindowTheme,
            },
            WindowsAndMessaging::{
                BM_SETCHECK, BS_AUTOCHECKBOX, CB_ADDSTRING, CB_SETCURSEL, CBS_DROPDOWNLIST,
                CreateWindowExW, ES_MULTILINE, ES_READONLY, HMENU, SendMessageW, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_SETFONT, WS_BORDER, WS_CHILD, WS_HSCROLL, WS_TABSTOP, WS_VISIBLE,
                WS_VSCROLL,
            },
        },
    },
    core::{PCWSTR, PWSTR, w},
};

pub(super) const PROCESS_COLUMNS: [(&str, i32); 10] = [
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
];
pub(super) const CONNECTION_COLUMNS: [(&str, i32); 5] = [
    ("ui.protocol", 65),
    ("ui.local_endpoint", 230),
    ("ui.remote_endpoint", 230),
    ("ui.status", 130),
    ("ui.offline_location", 280),
];

#[derive(Default)]
pub(super) struct Controls {
    pub list: Cell<HWND>,
    pub status: Cell<HWND>,
    pub status_label: RefCell<Option<Rc<traffic_monitor_rs::native_status::StatusLabel>>>,
    pub connection_list: Cell<HWND>,
    pub connection_info: Cell<HWND>,
    pub action_status: Cell<HWND>,
}
impl Controls {
    /// The top-level window owner is already installed, so every partial creation failure
    /// destroys the created children before dropping callback state or theme resources.
    #[expect(
        clippy::too_many_lines,
        reason = "child controls are created together under the same parent HWND"
    )]
    pub fn create(&self, hwnd: HWND, geo_enabled: bool) -> windows::core::Result<Option<String>> {
        let mut theme_error = None;
        let status = Rc::new(traffic_monitor_rs::native_status::StatusLabel::create(
            hwnd,
            u16::try_from(STATUS).expect("control ID"),
            l10n::text("ui.waiting_for_a_sample"),
        )?);
        self.status.set(status.hwnd());
        self.status_label.replace(Some(status));
        self.action_status.set(child(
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
        self.connection_info.set(child(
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
            if let Err(error) = SetWindowTheme(geo_toggle, w!(""), w!("")) {
                theme_error = Some(error.to_string());
            }
            SendMessageW(
                geo_toggle,
                BM_SETCHECK,
                Some(WPARAM(usize::from(geo_enabled))),
                None,
            );
        }
        self.connection_list.set(child(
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
        self.list.set(list);
        configure_list(list, &PROCESS_COLUMNS);
        configure_list(self.connection_list.get(), &CONNECTION_COLUMNS);
        Ok(theme_error)
    }
}

fn configure_list(list: HWND, columns: &[(&'static str, i32)]) {
    // SAFETY: the UI owns this new list, and each UTF-16 column buffer lives through its copy.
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
        for (index, (label, width)) in columns.iter().enumerate() {
            let mut title = wide(l10n::text(label));
            let column = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                cx: *width,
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
    }
}

pub(super) fn child(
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
