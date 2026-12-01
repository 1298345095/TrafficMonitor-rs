//! Owns native popup menus and builds their command hierarchy.

use super::{
    CRASHES_CONTROL, EXIT_COMMAND, LOGS_CONTROL, OPEN_COMMAND, OPEN_TASK_MANAGER, TRAY_AUTO,
    TRAY_ICON_FIRST, TRAY_SHOW, native::wide,
};
use crate::{
    geolocation_settings_window::OPEN_GEO_DATABASE,
    help_window::OPEN_HELP,
    history_import_window::OPEN_HISTORY_IMPORT,
    history_window::OPEN_HISTORY,
    host_settings_window::OPEN_HOST_SETTINGS_IMPORT,
    network_details_window::OPEN_NETWORK_DETAILS,
    notification_window::OPEN_NOTIFICATIONS,
    process_details_window::OPEN_PROCESS_DETAILS,
    process_import_window::OPEN_PROCESS_IMPORT,
    process_ranking_window::{OPEN_PROCESS_RANKING, OPEN_RANKING_OPTIONS},
};
use traffic_monitor_rs::{
    floating::{
        ALLOW_OUTSIDE_FLOATING, FULLSCREEN_FLOATING, LOCK_FLOATING, MOUSE_THROUGH_FLOATING,
        OPACITY_FLOATING, RECOVER_FLOATING, SHOW_FLOATING, SHOW_TASKBAR, TOPMOST_FLOATING,
    },
    localization,
    skins::{CHOOSE_SKIN, LARGE_SKIN},
};
use windows::{
    Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_POPUP, MF_STRING,
    },
    core::PCWSTR,
};

pub(crate) struct PopupMenu(pub(crate) HMENU);
impl Drop for PopupMenu {
    fn drop(&mut self) {
        // SAFETY: this menu is owned by the UI thread and is no longer displayed.
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

pub(crate) fn create_tray_menu(parent: HMENU) -> windows::core::Result<HMENU> {
    // SAFETY: the fixed submenu is created on the calling UI thread, with strings copied by Win32.
    let tray_owner = PopupMenu(unsafe { CreatePopupMenu()? });
    let tray_menu = tray_owner.0;
    // SAFETY: the temporary menu is owned here and each string survives its synchronous copy;
    // Win32 rejects an invalid parent before transferring any submenu ownership.
    unsafe {
        for (command, label) in [
            (TRAY_ICON_FIRST, "ui.default_tray_icon_white"),
            (TRAY_ICON_FIRST + 1, "ui.tray_icon_1_white"),
            (TRAY_ICON_FIRST + 2, "ui.tray_icon_2_blue"),
            (TRAY_ICON_FIRST + 3, "ui.tray_icon_3_application_icon"),
            (TRAY_ICON_FIRST + 4, "ui.tray_icon_4_black"),
            (TRAY_ICON_FIRST + 5, "ui.tray_icon_5_black"),
            (TRAY_AUTO, "ui.adapt_tray_icon_to_system_theme"),
            (TRAY_SHOW, "ui.show_tray_icon"),
        ] {
            let label = wide(localization::text(label));
            AppendMenuW(
                tray_menu,
                MF_STRING,
                usize::from(command),
                PCWSTR(label.as_ptr()),
            )?;
        }
        AppendMenuW(
            parent,
            MF_POPUP,
            tray_menu.0 as usize,
            PCWSTR(wide(localization::text("ui.tray_icon_settings")).as_ptr()),
        )?;
    }
    // Successful attachment transfers submenu destruction to the parent. Until then every `?`
    // retains this guard, including a failed item insertion or failed parent attachment.
    std::mem::forget(tray_owner);
    Ok(tray_menu)
}

fn append_menu_items(menu: HMENU, items: &[(u16, &'static str)]) -> windows::core::Result<()> {
    for &(command, text) in items {
        let text = wide(localization::text(text));
        // SAFETY: the caller owns this live menu; Win32 copies the label synchronously.
        unsafe {
            AppendMenuW(menu, MF_STRING, usize::from(command), PCWSTR(text.as_ptr()))?;
        }
    }
    Ok(())
}

fn append_menu_group(
    parent: HMENU,
    text: &'static str,
    items: &[(u16, &'static str)],
) -> windows::core::Result<HMENU> {
    // SAFETY: the menu and all children are owned by the current UI thread.
    let group = PopupMenu(unsafe { CreatePopupMenu()? });
    append_menu_items(group.0, items)?;
    let text = wide(localization::text(text));
    // SAFETY: attachment transfers the child menu to parent only on success.
    unsafe {
        AppendMenuW(parent, MF_POPUP, group.0.0 as usize, PCWSTR(text.as_ptr()))?;
    }
    let handle = group.0;
    std::mem::forget(group);
    Ok(handle)
}

pub(crate) fn create_desktop_menu() -> windows::core::Result<(PopupMenu, HMENU)> {
    // SAFETY: construction and ownership transfer stay on the UI thread.
    let menu = PopupMenu(unsafe { CreatePopupMenu()? });
    append_menu_items(
        menu.0,
        &[
            (OPEN_NETWORK_DETAILS, "ui.connection_details"),
            (OPEN_HISTORY, "ui.traffic_history"),
        ],
    )?;
    append_menu_group(
        menu.0,
        "ui.process_monitoring",
        &[
            (OPEN_PROCESS_DETAILS, "ui.live_process_details"),
            (OPEN_PROCESS_RANKING, "ui.top_5_processes"),
            (
                OPEN_RANKING_OPTIONS,
                "ui.ranking_and_transparent_area_options",
            ),
            (crate::service_panel::OPEN, "可选采集服务…"),
        ],
    )?;
    // SAFETY: separators carry no command or borrowed data.
    unsafe {
        AppendMenuW(
            menu.0,
            windows::Win32::UI::WindowsAndMessaging::MF_SEPARATOR,
            0,
            None,
        )?;
    }
    append_menu_items(
        menu.0,
        &[
            (SHOW_FLOATING, "ui.show_main_window"),
            (SHOW_TASKBAR, "ui.show_taskbar_window"),
        ],
    )?;
    let floating = append_menu_group(
        menu.0,
        "ui.floating_window",
        &[
            (TOPMOST_FLOATING, "ui.always_on_top"),
            (MOUSE_THROUGH_FLOATING, "ui.mouse_penetrate"),
            (LOCK_FLOATING, "ui.lock_position"),
            (FULLSCREEN_FLOATING, "ui.hide_in_full_screen"),
        ],
    )?;
    append_menu_group(
        floating,
        "ui.opacity",
        &[
            (OPACITY_FLOATING, "100%"),
            (OPACITY_FLOATING + 1, "80%"),
            (OPACITY_FLOATING + 2, "60%"),
            (OPACITY_FLOATING + 3, "40%"),
        ],
    )?;
    append_menu_items(
        floating,
        &[
            (ALLOW_OUTSIDE_FLOATING, "ui.allow_outside_screen_bounds"),
            (RECOVER_FLOATING, "ui.restore_position_and_mouse_access"),
        ],
    )?;
    let other = append_menu_group(
        menu.0,
        "ui.other_functions",
        &[
            (CHOOSE_SKIN, "ui.change_skin"),
            (LARGE_SKIN, "切换皮肤大小布局"),
            (OPEN_NOTIFICATIONS, "ui.traffic_and_memory_reminders"),
        ],
    )?;
    let tray = create_tray_menu(other)?;
    append_menu_items(menu.0, &[(OPEN_COMMAND, "ui.options")])?;
    append_menu_group(
        menu.0,
        "ui.tools",
        &[
            (OPEN_TASK_MANAGER, "ui.task_manager"),
            (OPEN_HOST_SETTINGS_IMPORT, "导入原版配置…"),
            (OPEN_HISTORY_IMPORT, "导入原版历史流量…"),
            (OPEN_PROCESS_IMPORT, "导入进程监控设置与历史…"),
            (OPEN_GEO_DATABASE, "ui.geolocation_databases"),
            (LOGS_CONTROL, "ui.open_log_folder"),
            (CRASHES_CONTROL, "ui.run_and_crash_records"),
        ],
    )?;
    append_menu_items(menu.0, &[(OPEN_HELP, "ui.help_and_version_2")])?;
    // SAFETY: the parent owns all attached submenus and the final separator.
    unsafe {
        AppendMenuW(
            menu.0,
            windows::Win32::UI::WindowsAndMessaging::MF_SEPARATOR,
            0,
            None,
        )?;
    }
    append_menu_items(menu.0, &[(EXIT_COMMAND, "退出")])?;
    Ok((menu, tray))
}
