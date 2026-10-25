//! Native settings widgets; validation and formatting stay in the shared display model.
#![allow(unsafe_code, reason = "audited UI-thread native child controls")]
use std::cell::RefCell;
use traffic_monitor_rs::display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::monitor::{DiskSnapshot, GpuSnapshot};
use traffic_monitor_rs::taskbar_target::{TaskbarTarget, TaskbarTargetPreference};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CB_SETDROPPEDWIDTH,
            CBS_DROPDOWNLIST, CreateWindowExW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
            ES_READONLY, GetWindowTextW, HMENU, SendMessageW, SetWindowTextW, WINDOW_EX_STYLE,
            WINDOW_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const APPLY_DISPLAY_SETTINGS: u16 = 40400;
#[derive(Clone, PartialEq, Eq)]
struct TargetChoice {
    preference: TaskbarTargetPreference,
    label: String,
}
impl TargetChoice {
    fn matches(&self, requested: &TaskbarTargetPreference) -> bool {
        match (&self.preference, requested) {
            (TaskbarTargetPreference::Device(left), TaskbarTargetPreference::Device(right)) => {
                left.eq_ignore_ascii_case(right)
            }
            _ => self.preference == *requested,
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
struct GpuChoice {
    device: Option<String>,
    luid: Option<String>,
    session_only: bool,
    label: String,
}
#[derive(Clone, PartialEq, Eq)]
struct DiskChoice {
    device: Option<String>,
    label: String,
}
pub struct SettingsControls {
    items: [HWND; MonitorItem::ALL.len()],
    network: HWND,
    memory: HWND,
    interval: HWND,
    status: HWND,
    gpu: HWND,
    gpu_status: HWND,
    gpu_items: RefCell<Vec<GpuChoice>>,
    disk: HWND,
    disk_status: HWND,
    disk_items: RefCell<Vec<DiskChoice>>,
    target: HWND,
    target_items: RefCell<Vec<TargetChoice>>,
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
        label(parent, l10n::text("任务栏显示设置"), 680, 20, 390, 28)?;
        label(parent, l10n::text("显示器"), 680, 48, 70, 24)?;
        let target = combo(parent, 3501, 760, 48, 305)?;
        let mut target_items = vec![TargetChoice {
            preference: TaskbarTargetPreference::Primary,
            label: l10n::text("主显示器").into(),
        }];
        if let Some(preference) = settings
            .taskbar_target()
            .filter(|target| **target != TaskbarTargetPreference::Primary)
        {
            target_items.push(TargetChoice {
                preference: preference.clone(),
                label: l10n::text("所选显示器不可用；暂用主显示器（保留选择）").into(),
            });
        }
        for choice in &target_items {
            add(target, &choice.label);
        }
        select(target, target_items.len() - 1);
        let extra_height = i32::try_from(MonitorItem::ALL.len().saturating_sub(4))
            .expect("monitor item count")
            * 32;
        let mut items = [HWND::default(); MonitorItem::ALL.len()];
        for (index, item) in items.iter_mut().enumerate() {
            let y = 80 + i32::try_from(index).expect("monitor rows") * 32;
            label(
                parent,
                &l10n::format("第 {0} 项", &[&(index + 1).to_string()]),
                680,
                y,
                70,
                28,
            )?;
            *item = combo(parent, item_control_id(index), 760, y, 305)?;
            add(*item, l10n::text("不显示"));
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
        label(
            parent,
            l10n::text("网速单位"),
            680,
            220 + extra_height,
            80,
            28,
        )?;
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
        label(
            parent,
            l10n::text("内存单位"),
            680,
            260 + extra_height,
            80,
            28,
        )?;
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
        label(
            parent,
            l10n::text("刷新间隔"),
            680,
            300 + extra_height,
            80,
            28,
        )?;
        let interval = control(
            parent,
            w!("EDIT"),
            &settings.refresh_ms().to_string(),
            1506,
            (760, 300 + extra_height, 110, 28),
            WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        )?;
        label(
            parent,
            l10n::text("毫秒 (250–3000)"),
            880,
            300 + extra_height,
            185,
            28,
        )?;
        label(
            parent,
            l10n::text("字节按 1024 换算；比特按 1000 换算。"),
            680,
            338 + extra_height,
            390,
            28,
        )?;
        label(
            parent,
            l10n::text("GPU 设备（自动遵循 Lite 的全部设备口径）"),
            680,
            370 + extra_height,
            390,
            24,
        )?;
        let gpu = combo(parent, 2601, 680, 396 + extra_height, 390)?;
        // SAFETY: width-only message to the owned popup makes duplicate-name IDs readable.
        unsafe { SendMessageW(gpu, CB_SETDROPPEDWIDTH, Some(WPARAM(650)), None) };
        let mut gpu_items = vec![GpuChoice {
            device: None,
            luid: None,
            session_only: false,
            label: l10n::text("自动：全部硬件 GPU").into(),
        }];
        if let Some(id) = settings.gpu_device() {
            gpu_items.push(GpuChoice {
                device: Some(id.into()),
                luid: None,
                session_only: false,
                label: l10n::text("已保存 GPU（等待发现设备）").into(),
            });
        }
        for choice in &gpu_items {
            add(gpu, &choice.label);
        }
        select(gpu, usize::from(settings.gpu_device().is_some()));
        let gpu_status = control(
            parent,
            w!("EDIT"),
            l10n::text("GPU：采样中"),
            2602,
            (680, 430 + extra_height, 390, 64),
            WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        label(
            parent,
            l10n::text("磁盘（_Total 使用 Windows 总计数器）"),
            680,
            500 + extra_height,
            390,
            24,
        )?;
        let disk = combo(parent, 3301, 680, 526 + extra_height, 390)?;
        let mut disk_items = vec![DiskChoice {
            device: None,
            label: l10n::text("_Total：全部物理磁盘").into(),
        }];
        if let Some(key) = settings.disk_device() {
            disk_items.push(DiskChoice {
                device: Some(key.into()),
                label: l10n::text("已保存磁盘（等待发现硬件标识）").into(),
            });
        }
        for choice in &disk_items {
            add(disk, &choice.label);
        }
        select(disk, usize::from(settings.disk_device().is_some()));
        let disk_status = control(
            parent,
            w!("EDIT"),
            l10n::text("磁盘：采样中"),
            3302,
            (680, 560 + extra_height, 390, 64),
            WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        control(
            parent,
            w!("BUTTON"),
            l10n::text("应用并保存"),
            usize::from(APPLY_DISPLAY_SETTINGS),
            (760, 645 + extra_height, 180, 32),
            WS_TABSTOP,
        )?;
        control(
            parent,
            w!("BUTTON"),
            l10n::text("任务栏外观与图形…"),
            42700,
            (680, 690 + extra_height, 390, 30),
            WS_TABSTOP,
        )?;
        let status = control(
            parent,
            w!("EDIT"),
            status,
            1507,
            (680, 730 + extra_height, 390, 100),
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
            disk,
            disk_status,
            disk_items: RefCell::new(disk_items),
            target,
            target_items: RefCell::new(target_items),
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
        let mut choices = self.disk_items.borrow_mut();
        let choice = settings.disk_device().map(str::to_owned);
        let index = choices
            .iter()
            .position(|item| item.device == choice)
            .unwrap_or_else(|| {
                choices.push(DiskChoice {
                    device: choice,
                    label: l10n::text("已保存磁盘（等待发现硬件标识）").into(),
                });
                add(self.disk, &choices.last().expect("inserted choice").label);
                choices.len() - 1
            });
        select(self.disk, index);
        let preference = settings.taskbar_target().cloned().unwrap_or_default();
        let mut targets = self.target_items.borrow_mut();
        let index = targets
            .iter()
            .position(|choice| choice.matches(&preference))
            .unwrap_or_else(|| {
                targets.push(TargetChoice {
                    preference,
                    label: l10n::text("所选显示器不可用；暂用主显示器（保留选择）").into(),
                });
                add(self.target, &targets.last().expect("inserted choice").label);
                targets.len() - 1
            });
        select(self.target, index);
    }
    pub fn read(&self) -> Result<DisplaySettings, String> {
        let mut items = Vec::new();
        for combo in self.items {
            let index = selected(combo)?;
            if index > 0 {
                items.push(
                    *MonitorItem::ALL
                        .get(index - 1)
                        .ok_or(l10n::text("请选择有效的监控项。"))?,
                );
            }
        }
        let network = *NetworkUnit::ALL
            .get(selected(self.network)?)
            .ok_or(l10n::text("请选择网速单位。"))?;
        let memory = *MemoryUnit::ALL
            .get(selected(self.memory)?)
            .ok_or(l10n::text("请选择内存单位。"))?;
        let mut text = [0_u16; 256];
        // SAFETY: owned child and writable stack buffer; no pointers are retained.
        let count = unsafe { GetWindowTextW(self.interval, &mut text) };
        let text = String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)]);
        let refresh = text
            .trim()
            .parse::<u32>()
            .map_err(|_| l10n::text("刷新间隔必须为 250–3000 毫秒的整数。"))?;
        let device = self
            .gpu_items
            .borrow()
            .get(selected(self.gpu)?)
            .ok_or(l10n::text("请选择有效的 GPU。"))?
            .device
            .clone();
        let disk = self
            .disk_items
            .borrow()
            .get(selected(self.disk)?)
            .ok_or(l10n::text("请选择有效的磁盘。"))?
            .device
            .clone();
        let target = self
            .target_items
            .borrow()
            .get(selected(self.target)?)
            .ok_or(l10n::text("请选择有效的任务栏显示器。"))?
            .preference
            .clone();
        DisplaySettings::new(items, network, memory, refresh).map(|s| {
            s.with_gpu_device(device)
                .with_disk_device(disk)
                .with_taskbar_target(Some(target))
        })
    }
    pub fn update_taskbar_targets_with_primary(
        &self,
        targets: &[TaskbarTarget],
        primary: Option<&TaskbarTarget>,
    ) {
        let old = self.target_items.borrow();
        let previous = selected(self.target)
            .ok()
            .and_then(|index| old.get(index))
            .map_or_else(TaskbarTargetPreference::default, |choice| {
                choice.preference.clone()
            });
        let mut choices = vec![TargetChoice {
            preference: TaskbarTargetPreference::Primary,
            label: l10n::text("主显示器").into(),
        }];
        if let Some(primary)=primary.filter(|primary|matches!(&previous,TaskbarTargetPreference::Device(device) if device.eq_ignore_ascii_case(&primary.device))) {
            choices.push(TargetChoice {preference:previous.clone(),label:format!("{} — {}",l10n::text("主显示器"),primary.label)});
        }
        for (index, target) in targets.iter().enumerate() {
            let preference = TaskbarTargetPreference::Device(target.device.clone());
            if preference.secondary_index(targets).is_some() {
                choices.push(TargetChoice {
                    preference,
                    label: format!(
                        "{} {} — {}",
                        l10n::text("副显示器"),
                        index + 1,
                        target.label
                    ),
                });
            }
        }
        let selected_index = choices
            .iter()
            .position(|choice| choice.matches(&previous))
            .unwrap_or_else(|| {
                choices.push(TargetChoice {
                    preference: previous,
                    label: l10n::text("所选显示器不可用；暂用主显示器（保留选择）").into(),
                });
                choices.len() - 1
            });
        let changed = *old != choices;
        drop(old);
        if changed {
            // SAFETY: only the owned combo is reset; strings are copied synchronously.
            unsafe {
                SendMessageW(self.target, CB_RESETCONTENT, None, None);
            }
            for choice in &choices {
                add(self.target, &choice.label);
            }
            select(self.target, selected_index);
            self.target_items.replace(choices);
        }
    }
    pub fn gpu_current_luid(&self) -> Option<String> {
        let items = self.gpu_items.borrow();
        let choice = items.get(selected(self.gpu).ok()?)?;
        // Persist only the descriptor. An explicit LUID disambiguates duplicate
        // hardware for this process, and is forgotten when the application exits.
        choice.session_only.then(|| choice.luid.clone()).flatten()
    }
    pub fn update_gpu(&self, snapshot: &GpuSnapshot) {
        let old = self.gpu_items.borrow();
        let previous = selected(self.gpu)
            .ok()
            .and_then(|index| old.get(index))
            .cloned();
        let mut items = vec![GpuChoice {
            device: None,
            luid: None,
            session_only: false,
            label: l10n::text("自动：全部硬件 GPU").into(),
        }];
        items.extend(snapshot.devices.iter().map(|d| {
            GpuChoice {
                device: Some(d.key.clone()),
                luid: Some(d.id.clone()),
                session_only: snapshot
                    .devices
                    .iter()
                    .filter(|device| device.key == d.key)
                    .count()
                    > 1,
                label: format!("{} ({})", d.name, d.id),
            }
        }));
        let selected_index = previous.as_ref().map_or(0, |previous| {
            let exact = items
                .iter()
                .position(|item| item.device == previous.device && item.luid == previous.luid);
            if let Some(index) = exact {
                // Once a duplicate adapter was explicitly chosen, inventory gaps
                // cannot make its session identity interchangeable with another card.
                items[index].session_only |= previous.session_only;
                return index;
            }
            let matches: Vec<_> = items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.device == previous.device)
                .collect();
            if matches.len() == 1 && !previous.session_only {
                return matches[0].0;
            }
            items.push(GpuChoice {
                device: previous.device.clone(),
                luid: previous.luid.clone(),
                session_only: previous.session_only,
                label: l10n::text("所选 GPU 不可用或存在相同硬件；请重新选择").into(),
            });
            items.len() - 1
        });
        let changed = *old != items;
        drop(old);
        if changed {
            // SAFETY: synchronous message to an owned native combo; strings are copied below.
            unsafe { SendMessageW(self.gpu, CB_RESETCONTENT, None, None) };
            for choice in &items {
                add(self.gpu, &choice.label);
            }
            select(self.gpu, selected_index);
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
    pub fn update_disk(&self, snapshot: &DiskSnapshot) {
        let old = self.disk_items.borrow();
        let previous = selected(self.disk)
            .ok()
            .and_then(|index| old.get(index))
            .cloned();
        let mut items = vec![DiskChoice {
            device: None,
            label: l10n::text("_Total：全部物理磁盘").into(),
        }];
        items.extend(snapshot.devices.iter().map(|device| {
            DiskChoice {
                device: Some(
                    device
                        .key
                        .clone()
                        .unwrap_or_else(|| format!("unidentified:{}", device.instance)),
                ),
                label: if device.key.is_some() {
                    device.instance.clone()
                } else {
                    l10n::format(
                        "{0}（无法恢复硬件标识：{1}）",
                        &[
                            &device.instance,
                            &device
                                .identity_error
                                .as_ref()
                                .map_or_else(|| l10n::text("未知原因").into(), ToString::to_string),
                        ],
                    )
                },
            }
        }));
        let index = previous.as_ref().map_or(0, |previous| {
            items
                .iter()
                .position(|item| item.device == previous.device)
                .unwrap_or_else(|| {
                    items.push(DiskChoice {
                        device: previous.device.clone(),
                        label: l10n::text("所选磁盘已移除或硬件标识不可用；保留选择").into(),
                    });
                    items.len() - 1
                })
        });
        let changed = *old != items;
        drop(old);
        if changed {
            // SAFETY: synchronous message to an owned child; strings below are copied.
            unsafe { SendMessageW(self.disk, CB_RESETCONTENT, None, None) };
            for choice in &items {
                add(self.disk, &choice.label);
            }
            select(self.disk, index);
            self.disk_items.replace(items);
        }
        let text = wide(&snapshot.status_text());
        // SAFETY: child and terminated UTF-16 text live for this synchronous update.
        let _ = unsafe { SetWindowTextW(self.disk_status, PCWSTR(text.as_ptr())) };
    }
}

fn item_control_id(index: usize) -> usize {
    match MonitorItem::ALL.get(index) {
        Some(MonitorItem::Gpu) => return 2600,
        Some(MonitorItem::Disk) => return 3300,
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
        .map_err(|_| l10n::text("请选择列表中的有效值。").into())
}
