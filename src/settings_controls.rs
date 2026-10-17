//! Native settings widgets; validation and formatting stay in the shared display model.
#![allow(unsafe_code, reason = "audited UI-thread native child controls")]
use std::cell::RefCell;
use traffic_monitor_rs::display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit};
use traffic_monitor_rs::monitor::GpuSnapshot;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CBS_DROPDOWNLIST,
            CreateWindowExW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY,
            GetWindowTextW, HMENU, SendMessageW, SetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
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
    gpu: HWND,
    gpu_status: HWND,
    gpu_items: RefCell<Vec<(Option<String>, String)>>,
}
impl SettingsControls {
    #[allow(
        clippy::too_many_lines,
        reason = "keep the native settings layout and its initial values together"
    )]
    pub fn create(
        parent: HWND,
        settings: &DisplaySettings,
        status: &str,
    ) -> windows::core::Result<Self> {
        label(parent, "任务栏显示设置", 680, 20, 390, 28)?;
        label(parent, "按下列顺序显示；“不显示”可留空。", 680, 48, 390, 24)?;
        let extra_height = i32::try_from(MonitorItem::ALL.len().saturating_sub(4))
            .expect("monitor item count")
            * 32;
        let mut items = [HWND::default(); MonitorItem::ALL.len()];
        for (index, item) in items.iter_mut().enumerate() {
            let y = 80 + i32::try_from(index).expect("four rows") * 32;
            label(parent, &format!("第 {} 项", index + 1), 680, y, 70, 28)?;
            *item = combo(
                parent,
                if index < 4 { 1500 + index } else { 2600 },
                760,
                y,
                305,
            )?;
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
        label(
            parent,
            "GPU 设备（自动遵循 Lite 的全部设备口径）",
            680,
            370 + extra_height,
            390,
            24,
        )?;
        let gpu = combo(parent, 2601, 680, 396 + extra_height, 390)?;
        let mut gpu_items = vec![(None, "自动：全部硬件 GPU".into())];
        if let Some(id) = settings.gpu_device() {
            gpu_items.push((Some(id.into()), format!("已保存 GPU ({id})")));
        }
        for (_, text) in &gpu_items {
            add(gpu, text);
        }
        select(gpu, usize::from(settings.gpu_device().is_some()));
        let gpu_status = control(
            parent,
            w!("EDIT"),
            "GPU：采样中",
            2602,
            (680, 430 + extra_height, 390, 64),
            WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        control(
            parent,
            w!("BUTTON"),
            "应用并保存",
            usize::from(APPLY_DISPLAY_SETTINGS),
            (760, 505 + extra_height, 180, 32),
            WS_TABSTOP,
        )?;
        let status = control(
            parent,
            w!("EDIT"),
            status,
            1507,
            (680, 550 + extra_height, 390, 100),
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
            gpu,
            gpu_status,
            gpu_items: RefCell::new(gpu_items),
        })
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
        let device = self
            .gpu_items
            .borrow()
            .get(selected(self.gpu)?)
            .ok_or("请选择有效的 GPU。")?
            .0
            .clone();
        DisplaySettings::new(items, network, memory, refresh).map(|s| s.with_gpu_device(device))
    }
    pub fn update_gpu(&self, snapshot: &GpuSnapshot) {
        let old = self.gpu_items.borrow();
        let selected = selected(self.gpu)
            .ok()
            .and_then(|index| old.get(index))
            .and_then(|(id, _)| id.clone());
        let mut items = vec![(None, "自动：全部硬件 GPU".into())];
        items.extend(
            snapshot
                .devices
                .iter()
                .map(|d| (Some(d.id.clone()), format!("{} ({})", d.name, d.id))),
        );
        if let Some(id) = &selected {
            if !items.iter().any(|(choice, _)| choice.as_ref() == Some(id)) {
                items.push((Some(id.clone()), format!("已移除 GPU ({id})")));
            }
        }
        let changed = *old != items;
        drop(old);
        if changed {
            // SAFETY: synchronous message to an owned native combo; strings are copied below.
            unsafe { SendMessageW(self.gpu, CB_RESETCONTENT, None, None) };
            for (_, text) in &items {
                add(self.gpu, text);
            }
            select(
                self.gpu,
                items
                    .iter()
                    .position(|(id, _)| *id == selected)
                    .unwrap_or(0),
            );
            self.gpu_items.replace(items);
        }
        let text = wide(&snapshot.status_text());
        // SAFETY: child and UTF-16 buffer live for this synchronous update.
        let _ = unsafe { SetWindowTextW(self.gpu_status, PCWSTR(text.as_ptr())) };
    }
    pub fn status(&self, message: &str) {
        let text = wide(message);
        // SAFETY: owned child and UTF-16 string live for the synchronous call.
        let _ = unsafe { SetWindowTextW(self.status, PCWSTR(text.as_ptr())) };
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
