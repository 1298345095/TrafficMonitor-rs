//! Native message decoding and typed view operations; pointers stay within this adapter.
use super::{
    CONNECTION_LIST, CONNECTION_TOGGLE, DISABLE, DISABLE_COLLECTION, ENABLE, ENABLE_COLLECTION,
    GEO_TOGGLE, HISTORY_RANGE, LIST, REFRESH_TIMER, State,
};
use traffic_monitor_rs::{
    localization as l10n, process_details::ProcessSort, process_history::HistoryRange,
};
use windows::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{HDC, ScreenToClient, SetBkColor, SetTextColor, ValidateRect},
    UI::{
        Controls::{
            LVHITTESTINFO, LVIF_TEXT, LVM_GETNEXTITEM, LVM_SUBITEMHITTEST, LVN_COLUMNCLICK,
            LVN_GETDISPINFOW, LVN_ITEMCHANGED, LVN_KEYDOWN, LVN_ODSTATECHANGED, LVNI_SELECTED,
            NM_DBLCLK, NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVDISPINFOW, NMLVKEYDOWN,
        },
        WindowsAndMessaging::{
            CB_GETCURSEL, CBN_SELCHANGE, CREATESTRUCTW, DefWindowProcW, GW_OWNER, GWLP_USERDATA,
            GetDlgItem, GetWindow, GetWindowLongPtrW, GetWindowRect, MINMAXINFO, PostMessageW,
            SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos,
            ShowWindow, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CTLCOLORBTN, WM_CTLCOLOREDIT,
            WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
            WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCCREATE, WM_NCDESTROY, WM_NOTIFY, WM_PAINT,
            WM_SETTINGCHANGE, WM_SIZE, WM_THEMECHANGED, WM_TIMER,
        },
    },
};

#[allow(
    clippy::too_many_lines,
    reason = "native notification dispatch kept adjacent to pointer lifetime proof"
)]
pub(super) unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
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
                if let Err(error) = state.apply_color_mode(hwnd, state.theme.color_mode.get()) {
                    if state.theme.error.borrow().is_none() {
                        state.presentation.error.replace(Some(l10n::format(
                            "ui.could_not_apply_the_process_theme",
                            &[&error.to_string()],
                        )));
                    }
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND | WM_PAINT => {
                if let Err(error) = state.present_background(hwnd) {
                    tracing::warn!(%error, "details background paint failed");
                    // Retain the class's system background if the GPU cannot submit a frame.
                    return DefWindowProcW(hwnd, message, wp, lp);
                }
                if message == WM_ERASEBKGND {
                    return LRESULT(1);
                }
                let _ = ValidateRect(Some(hwnd), None);
                return LRESULT(0);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
                let (background, text) = state.theme.colors();
                let dc = HDC(wp.0 as *mut _);
                SetTextColor(dc, COLORREF(text));
                SetBkColor(dc, COLORREF(background));
                return LRESULT(state.theme.brush().0 as isize);
            }
            WM_TIMER if wp.0 == REFRESH_TIMER => {
                if state.presentation.visible.get() {
                    state.render(hwnd);
                }
                return LRESULT(0);
            }
            WM_CONTEXTMENU if wp.0 == state.controls.list.get().0 as usize => {
                open_context_menu(state, hwnd, lp);
                return LRESULT(0);
            }
            WM_SIZE => {
                state.layout(hwnd);
                if let Err(error) = state.present_background(hwnd) {
                    tracing::warn!(%error, "details background resize failed");
                }
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let bounds = &mut *(lp.0 as *mut MINMAXINFO);
                let (width, height) = state.minimum_size(hwnd);
                bounds.ptMinTrackSize.x = width;
                bounds.ptMinTrackSize.y = height;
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
            WM_COMMAND => return handle_command(state, hwnd, wp),
            WM_NOTIFY => {
                if let Some(result) = handle_notification(state, hwnd, lp) {
                    return result;
                }
            }
            WM_CLOSE => {
                state.connections.close();
                state.connections.clear_rows();
                state.save(hwnd);
                state.presentation.visible.set(false);
                let _ = ShowWindow(hwnd, SW_HIDE);
                return LRESULT(0);
            }
            WM_DESTROY => {
                state.save(hwnd);
            }
            WM_NCDESTROY => {
                state.background.borrow_mut().detach();
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, message, wp, lp)
    }
}

fn selected_row(list: HWND) -> i32 {
    // SAFETY: the UI owns this list; the message carries only selection flags.
    i32::try_from(unsafe {
        SendMessageW(
            list,
            LVM_GETNEXTITEM,
            Some(WPARAM(usize::MAX)),
            Some(LPARAM(isize::try_from(LVNI_SELECTED).expect("list flags"))),
        )
        .0
    })
    .unwrap_or(-1)
}

fn open_context_menu(state: &State, hwnd: HWND, position: LPARAM) {
    let keyboard = position.0 == -1;
    let coordinates = position.0.to_le_bytes();
    let mut point = POINT {
        x: i32::from(i16::from_le_bytes([coordinates[0], coordinates[1]])),
        y: i32::from(i16::from_le_bytes([coordinates[2], coordinates[3]])),
    };
    // SAFETY: this UI-owned list consumes live stack hit-test/rectangle buffers synchronously.
    let index = unsafe {
        if keyboard {
            let mut rect = RECT::default();
            let _ = GetWindowRect(state.controls.list.get(), &raw mut rect);
            point = POINT {
                x: rect.left + 24,
                y: rect.top + 24,
            };
            selected_row(state.controls.list.get())
        } else {
            let mut hit = LVHITTESTINFO {
                pt: point,
                ..Default::default()
            };
            if !ScreenToClient(state.controls.list.get(), &raw mut hit.pt).as_bool() {
                return;
            }
            i32::try_from(
                SendMessageW(
                    state.controls.list.get(),
                    LVM_SUBITEMHITTEST,
                    None,
                    Some(LPARAM((&raw mut hit) as isize)),
                )
                .0,
            )
            .unwrap_or(-1)
        }
    };
    state.context_menu(hwnd, index, point);
}

fn handle_command(state: &State, hwnd: HWND, wp: WPARAM) -> LRESULT {
    let command = wp.0 & 0xffff;
    if command == HISTORY_RANGE as usize && (wp.0 >> 16) & 0xffff == CBN_SELCHANGE as usize {
        // SAFETY: this UI-owned combo supplies its scalar selection index.
        let selected = unsafe {
            GetDlgItem(Some(hwnd), HISTORY_RANGE).map_or(0, |control| {
                SendMessageW(control, CB_GETCURSEL, None, None).0
            })
        };
        let range = usize::try_from(selected)
            .ok()
            .and_then(|index| index.checked_sub(1))
            .and_then(|index| HistoryRange::ALL.get(index))
            .copied();
        state.select_history(hwnd, range);
    } else if command == CONNECTION_TOGGLE {
        state.toggle_connections(hwnd, selected_row(state.controls.list.get()));
    } else if command == GEO_TOGGLE {
        state.toggle_geolocation(hwnd);
    } else if let Some(command) = match command {
        ENABLE => Some(ENABLE_COLLECTION),
        DISABLE => Some(DISABLE_COLLECTION),
        _ => None,
    } {
        // SAFETY: the owner receives a scalar command and controls the collection lease.
        unsafe {
            if let Ok(owner) = GetWindow(hwnd, GW_OWNER) {
                let _ = PostMessageW(Some(owner), WM_COMMAND, WPARAM(command), LPARAM(0));
            }
        }
    }
    LRESULT(0)
}

/// `notification` is a native WM_NOTIFY buffer valid for this synchronous dispatch.
unsafe fn handle_notification(state: &State, hwnd: HWND, notification: LPARAM) -> Option<LRESULT> {
    // SAFETY: the notification header discriminates the concrete common-control payload;
    // no payload pointer or borrowed text escapes the native callback.
    unsafe {
        let header = &*(notification.0 as *const NMHDR);
        if header.idFrom == CONNECTION_LIST as usize {
            match header.code {
                LVN_ITEMCHANGED | LVN_ODSTATECHANGED => {
                    state.select_geolocation(
                        selected_row(state.controls.connection_list.get()) as isize
                    );
                }
                LVN_GETDISPINFOW => {
                    let info = &mut *(notification.0 as *mut NMLVDISPINFOW);
                    let text = state.connections.text(info.item.iItem, info.item.iSubItem);
                    supply_text(info, text);
                }
                _ => return None,
            }
            return Some(LRESULT(0));
        }
        if header.idFrom != LIST as usize {
            return None;
        }
        match header.code {
            LVN_GETDISPINFOW => {
                let info = &mut *(notification.0 as *mut NMLVDISPINFOW);
                let text = state.table.text(info.item.iItem, info.item.iSubItem);
                supply_text(info, text);
            }
            LVN_COLUMNCLICK => {
                let info = &*(notification.0 as *const NMLISTVIEW);
                if let Some(sort) = usize::try_from(info.iSubItem)
                    .ok()
                    .and_then(|index| ProcessSort::ALL.get(index))
                    .copied()
                {
                    state.select_sort(hwnd, sort);
                }
            }
            NM_DBLCLK => {
                let info = &*(notification.0 as *const NMITEMACTIVATE);
                state.toggle(hwnd, info.iItem);
            }
            LVN_KEYDOWN => {
                let info = &*(notification.0 as *const NMLVKEYDOWN);
                if info.wVKey == 13 {
                    state.toggle(hwnd, selected_row(state.controls.list.get()));
                }
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

/// `info` is a live LVN_GETDISPINFOW payload whose writable buffer is sized by cchTextMax.
unsafe fn supply_text(info: &mut NMLVDISPINFOW, text: Option<String>) {
    if !info.item.mask.contains(LVIF_TEXT)
        || info.item.pszText.is_null()
        || info.item.cchTextMax <= 0
    {
        return;
    }
    let Some(text) = text else {
        return;
    };
    let text: Vec<_> = text.encode_utf16().collect();
    let count = text
        .len()
        .min(usize::try_from(info.item.cchTextMax - 1).unwrap_or(0));
    // SAFETY: the checked native buffer has at least count + 1 UTF-16 units; text is
    // independently owned and copied synchronously, with one unit reserved for NUL.
    unsafe {
        std::ptr::copy_nonoverlapping(text.as_ptr(), info.item.pszText.0, count);
        *info.item.pszText.0.add(count) = 0;
    }
}
