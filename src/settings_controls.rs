//! Native settings widgets; validation and formatting stay in the shared display model.
#![allow(unsafe_code, reason = "audited UI-thread native child controls")]
use traffic_monitor_rs::display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBS_DROPDOWNLIST, CreateWindowExW,
            ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY, GetWindowTextW, HMENU,
            SendMessageW, SetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_TABSTOP,
            WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const APPLY_DISPLAY_SETTINGS: u16 = 40400;
pub struct SettingsControls {
    items: [HWND; MonitorItem::ALL.len()],
    network: HWND,
    memory: HWND,
    interval: HWND,
    status: HWND,
}
impl SettingsControls {
    pub fn create(
        parent: HWND,
        settings: &DisplaySettings,
        status: &str,
    ) -> windows::core::Result<Self> {
        label(parent, "任务栏显示设置", 680, 20, 390, 28)?;
        label(parent, "按下列顺序显示；“不显示”可留空。", 680, 48, 390, 24)?;
        let mut items = [HWND::default(); MonitorItem::ALL.len()];
        let extra_height =
            i32::try_from(MonitorItem::ALL.len().saturating_sub(4)).expect("monitor rows") * 32;
        for (index, item) in items.iter_mut().enumerate() {
            let y = 80 + i32::try_from(index).expect("monitor rows") * 32;
            label(parent, &format!("第 {} 项", index + 1), 680, y, 70, 28)?;
            *item = combo(parent, item_control_id(index), 760, y, 305)?;
            add(*item, "不显示");
            for choice in MonitorItem::ALL {
                add(*item, choice.label());
            }
            select(
                *item,
                settings.items().get(index).map_or(0, |choice| {
                    MonitorItem::ALL
                        .iter()
                        .position(|item| item == choice)
                        .unwrap_or(0)
                        + 1
                }),
            );
        }
        label(parent, "网速单位", 680, 220 + extra_height, 80, 28)?;
        let network = combo(parent, 1504, 760, 220 + extra_height, 305)?;
        for unit in NetworkUnit::ALL {
            add(network, unit.label());
        }
        select(
            network,
            NetworkUnit::ALL
                .iter()
                .position(|unit| *unit == settings.network_unit())
                .unwrap_or(0),
        );
        label(parent, "内存单位", 680, 260 + extra_height, 80, 28)?;
        let memory = combo(parent, 1505, 760, 260 + extra_height, 305)?;
        for unit in MemoryUnit::ALL {
            add(memory, unit.label());
        }
        select(
            memory,
            MemoryUnit::ALL
                .iter()
                .position(|unit| *unit == settings.memory_unit())
                .unwrap_or(0),
        );
        label(parent, "刷新间隔", 680, 300 + extra_height, 80, 28)?;
        let interval = control(
            parent,
            w!("EDIT"),
            &settings.refresh_ms().to_string(),
            1506,
            (760, 300 + extra_height, 110, 28),
            WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        )?;
        label(parent, "毫秒 (250–3000)", 880, 300 + extra_height, 185, 28)?;
        label(
            parent,
            "字节按 1024 换算；比特按 1000 换算。",
            680,
            338 + extra_height,
            390,
            28,
        )?;
        control(
            parent,
            w!("BUTTON"),
            "应用并保存",
            usize::from(APPLY_DISPLAY_SETTINGS),
            (760, 375 + extra_height, 180, 32),
            WS_TABSTOP,
        )?;
        let status = control(
            parent,
            w!("EDIT"),
            status,
            1507,
            (680, 425 + extra_height, 390, 160),
            WS_TABSTOP
                | WS_VSCROLL
                | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        Ok(Self {
            items,
            network,
            memory,
            interval,
            status,
        })
    }
    pub fn set_settings(&self, settings: &DisplaySettings) {
        for (index, combo) in self.items.iter().enumerate() {
            select(
                *combo,
                settings
                    .items()
                    .get(index)
                    .and_then(|choice| MonitorItem::ALL.iter().position(|item| item == choice))
                    .map_or(0, |index| index + 1),
            );
        }
        select(
            self.network,
            NetworkUnit::ALL
                .iter()
                .position(|unit| *unit == settings.network_unit())
                .unwrap_or(0),
        );
        select(
            self.memory,
            MemoryUnit::ALL
                .iter()
                .position(|unit| *unit == settings.memory_unit())
                .unwrap_or(0),
        );
        let interval = wide(&settings.refresh_ms().to_string());
        // SAFETY: the live edit control copies the borrowed UTF-16 value synchronously.
        let _ = unsafe { SetWindowTextW(self.interval, PCWSTR(interval.as_ptr())) };
    }
    pub fn read(&self) -> Result<DisplaySettings, String> {
        let mut items = Vec::new();
        for combo in self.items {
            let index = selected(combo)?;
            if index > 0 {
                items.push(
                    *MonitorItem::ALL
                        .get(index - 1)
                        .ok_or("请选择有效的监控项。")?,
                );
            }
        }
        let network = *NetworkUnit::ALL
            .get(selected(self.network)?)
            .ok_or("请选择网速单位。")?;
        let memory = *MemoryUnit::ALL
            .get(selected(self.memory)?)
            .ok_or("请选择内存单位。")?;
        let mut text = [0_u16; 256];
        // SAFETY: owned child and writable stack buffer; no pointers are retained.
        let count = unsafe { GetWindowTextW(self.interval, &mut text) };
        let text = String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)]);
        let refresh = text
            .trim()
            .parse::<u32>()
            .map_err(|_| "刷新间隔必须为 250–3000 毫秒的整数。")?;
        DisplaySettings::new(items, network, memory, refresh)
    }
    pub fn status(&self, message: &str) {
        let text = wide(message);
        // SAFETY: owned child and UTF-16 string live for the synchronous call.
        let _ = unsafe { SetWindowTextW(self.status, PCWSTR(text.as_ptr())) };
    }
}

fn item_control_id(index: usize) -> usize {
    match MonitorItem::ALL.get(index) {
        Some(MonitorItem::ProcessUpload) => return 2900,
        Some(MonitorItem::ProcessDownload) => return 2901,
        _ => {}
    }
    if index < 4 {
        1500 + index
    } else {
        2400 + index - 4
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn label(
    parent: HWND,
    text: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> windows::core::Result<HWND> {
    control(
        parent,
        w!("STATIC"),
        text,
        0,
        (x, y, width, height),
        WINDOW_STYLE::default(),
    )
}
fn combo(parent: HWND, id: usize, x: i32, y: i32, width: i32) -> windows::core::Result<HWND> {
    control(
        parent,
        w!("COMBOBOX"),
        "",
        id,
        (x, y, width, 220),
        WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
    )
}
fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    id: usize,
    bounds: (i32, i32, i32, i32),
    style: WINDOW_STYLE,
) -> windows::core::Result<HWND> {
    let text = wide(text);
    // SAFETY: current UI thread owns parent and children; class and text are copied by creation.
    unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            PCWSTR(text.as_ptr()),
            WS_CHILD | WS_VISIBLE | style,
            bounds.0,
            bounds.1,
            bounds.2,
            bounds.3,
            Some(parent),
            Some(HMENU(id as *mut _)),
            None,
            None,
        )
    }
}
fn add(combo: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: combo synchronously copies this UTF-16 buffer.
    unsafe {
        SendMessageW(
            combo,
            CB_ADDSTRING,
            None,
            Some(LPARAM(text.as_ptr() as isize)),
        )
    };
}
fn select(combo: HWND, index: usize) {
    // SAFETY: index-only command to an owned native combo.
    unsafe { SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None) };
}
fn selected(combo: HWND) -> Result<usize, String> {
    // SAFETY: index-only query to an owned native combo.
    usize::try_from(unsafe { SendMessageW(combo, CB_GETCURSEL, None, None) }.0)
        .map_err(|_| "请选择列表中的有效值。".into())
}
