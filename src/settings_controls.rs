//! Native settings widgets; validation and formatting stay in the shared display model.
#![allow(unsafe_code, reason = "audited UI-thread native child controls")]
use std::cell::RefCell;
use traffic_monitor_rs::display_settings::{DisplaySettings, MemoryUnit, MonitorItem, NetworkUnit};
use traffic_monitor_rs::localization as l10n;
use traffic_monitor_rs::monitor::{CpuUsageMethod, DiskSnapshot, GpuSnapshot, Reading};
use traffic_monitor_rs::native_ui_dpi::create_window;
use traffic_monitor_rs::taskbar_target::{TaskbarTarget, TaskbarTargetPreference};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CB_SETDROPPEDWIDTH,
            CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_READONLY,
            GetWindowTextW, HMENU, SendMessageW, SetWindowTextW, WINDOW_EX_STYLE, WINDOW_STYLE,
            WS_CHILD, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
        },
    },
    core::{PCWSTR, w},
};

pub const APPLY_DISPLAY_SETTINGS: u16 = 40400;
pub const CPU_USAGE_METHOD_CONTROL: u16 = 3502;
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
    cpu_usage_method: HWND,
    status: HWND,
    gpu: HWND,
    gpu_status: HWND,
    gpu_items: RefCell<Vec<GpuChoice>>,
    disk: HWND,
    disk_status: HWND,
    disk_items: RefCell<Vec<DiskChoice>>,
    target: HWND,
    target_items: RefCell<Vec<TargetChoice>>,
    taskbar_widgets: Vec<HWND>,
    hardware_widgets: Vec<HWND>,
}
impl SettingsControls {
    pub fn taskbar_widgets(&self) -> &[HWND] {
        &self.taskbar_widgets
    }
    pub fn hardware_widgets(&self) -> &[HWND] {
        &self.hardware_widgets
    }
    #[allow(
        clippy::too_many_lines,
        reason = "declarative grouped settings and their initial persisted values"
    )]
    pub fn create(
        parent: HWND,
        settings: &DisplaySettings,
        status: &str,
    ) -> windows::core::Result<Self> {
        let mut taskbar = ControlGroup::new(parent);
        taskbar.label(l10n::text("ui.display"), (20, 80, 70, 26))?;
        let target = taskbar.combo(3501, 100, 80, 610)?;
        let mut target_items = vec![TargetChoice {
            preference: TaskbarTargetPreference::Primary,
            label: l10n::text("ui.primary_display").into(),
        }];
        if let Some(preference) = settings
            .taskbar_target()
            .filter(|target| **target != TaskbarTargetPreference::Primary)
        {
            target_items.push(TargetChoice {
                preference: preference.clone(),
                label: l10n::text(
                    "ui.selected_display_unavailable_using_primary_selection_retained",
                )
                .into(),
            });
        }
        for choice in &target_items {
            add(target, &choice.label);
        }
        select(target, target_items.len() - 1);
        taskbar.group(
            l10n::text("ui.display_items_and_order"),
            (20, 122, 704, 230),
        )?;
        let mut items = [HWND::default(); MonitorItem::ALL.len()];
        let rows = MonitorItem::ALL.len().div_ceil(2);
        for (index, item) in items.iter_mut().enumerate() {
            let column = i32::try_from(index / rows).expect("two display columns");
            let row = i32::try_from(index % rows).expect("display item row");
            let x = 32 + column * 356;
            let y = 150 + row * 31;
            taskbar.label(
                &l10n::format("ui.item_2", &[&(index + 1).to_string()]),
                (x, y, 55, 24),
            )?;
            *item = taskbar.combo(item_control_id(index), x + 58, y, 260)?;
            add(*item, l10n::text("ui.hidden"));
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
        taskbar.group(l10n::text("ui.units_and_refresh"), (20, 364, 704, 130))?;
        taskbar.label(l10n::text("ui.speed_unit_2"), (32, 391, 70, 26))?;
        let network = taskbar.combo(1504, 106, 391, 240)?;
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
        taskbar.label(l10n::text("ui.memory_unit"), (388, 391, 70, 26))?;
        let memory = taskbar.combo(1505, 462, 391, 244)?;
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
        taskbar.label(l10n::text("ui.interval"), (32, 431, 70, 26))?;
        let interval = taskbar.control(
            w!("EDIT"),
            &settings.refresh_ms().to_string(),
            1506,
            (106, 431, 105, 28),
            WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        )?;
        taskbar.label(l10n::text("ui.ms_250_3000"), (224, 431, 185, 26))?;
        taskbar.label(
            l10n::text("ui.bytes_use_1024_bits_use_1000"),
            (32, 465, 660, 24),
        )?;
        taskbar.control(
            w!("BUTTON"),
            l10n::text("ui.taskbar_appearance_and_graphs_2"),
            42700,
            (20, 506, 250, 30),
            WS_TABSTOP,
        )?;
        taskbar.control(
            w!("BUTTON"),
            l10n::text("ui.apply_and_save"),
            usize::from(APPLY_DISPLAY_SETTINGS),
            (500, 550, 120, 32),
            WS_TABSTOP,
        )?;
        let status = taskbar.control(
            w!("EDIT"),
            status,
            1507,
            (20, 550, 460, 36),
            WS_TABSTOP
                | WS_VSCROLL
                | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;

        let mut hardware = ControlGroup::new(parent);
        hardware.label(l10n::text("ui.cpu_usage_method"), (500, 108, 224, 24))?;
        let cpu_usage_method =
            hardware.combo(usize::from(CPU_USAGE_METHOD_CONTROL), 500, 134, 224)?;
        for method in CpuUsageMethod::ALL {
            add(cpu_usage_method, method.label());
        }
        select(
            cpu_usage_method,
            CpuUsageMethod::ALL
                .iter()
                .position(|method| *method == settings.cpu_usage_method())
                .unwrap_or(0),
        );
        hardware.group(l10n::text("ui.gpu_monitoring"), (20, 170, 704, 150))?;
        hardware.label(l10n::text("ui.gpu_to_monitor"), (32, 193, 680, 24))?;
        let gpu = hardware.combo(2601, 32, 222, 680)?;
        // SAFETY: width-only message to the owned dropdown keeps duplicate-name IDs readable.
        unsafe {
            SendMessageW(gpu, CB_SETDROPPEDWIDTH, Some(WPARAM(680)), None);
        }
        let mut gpu_items = vec![GpuChoice {
            device: None,
            luid: None,
            session_only: false,
            label: l10n::text("ui.automatic_all_hardware_gpus").into(),
        }];
        if let Some(id) = settings.gpu_device() {
            gpu_items.push(GpuChoice {
                device: Some(id.into()),
                luid: None,
                session_only: false,
                label: l10n::text("ui.saved_gpu_waiting_for_discovery").into(),
            });
        }
        for choice in &gpu_items {
            add(gpu, &choice.label);
        }
        select(gpu, usize::from(settings.gpu_device().is_some()));
        let gpu_status = hardware.control(
            w!("EDIT"),
            l10n::text("ui.gpu_sampling"),
            2602,
            (32, 258, 680, 50),
            WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        hardware.group(l10n::text("ui.disk_monitoring"), (20, 330, 704, 150))?;
        hardware.label(
            l10n::text("ui.disk_to_monitor_active_time"),
            (32, 353, 680, 24),
        )?;
        let disk = hardware.combo(3301, 32, 382, 680)?;
        let mut disk_items = vec![DiskChoice {
            device: None,
            label: l10n::text("ui.total_all_physical_disks").into(),
        }];
        if let Some(key) = settings.disk_device() {
            disk_items.push(DiskChoice {
                device: Some(key.into()),
                label: l10n::text("ui.saved_disk_waiting_for_hardware_id").into(),
            });
        }
        for choice in &disk_items {
            add(disk, &choice.label);
        }
        select(disk, usize::from(settings.disk_device().is_some()));
        let disk_status = hardware.control(
            w!("EDIT"),
            l10n::text("ui.disk_sampling"),
            3302,
            (32, 418, 680, 50),
            WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32),
        )?;
        for label in [gpu_status, disk_status, status] {
            traffic_monitor_rs::native_metric_label::install(label)?;
        }
        traffic_monitor_rs::native_ui_font::apply(parent)?;
        Ok(Self {
            items,
            network,
            memory,
            interval,
            cpu_usage_method,
            status,
            gpu,
            gpu_status,
            gpu_items: RefCell::new(gpu_items),
            disk,
            disk_status,
            disk_items: RefCell::new(disk_items),
            target,
            target_items: RefCell::new(target_items),
            taskbar_widgets: taskbar.widgets,
            hardware_widgets: hardware.widgets,
        })
    }
    pub fn set_settings(&self, settings: &DisplaySettings) {
        select(
            self.cpu_usage_method,
            CpuUsageMethod::ALL
                .iter()
                .position(|method| *method == settings.cpu_usage_method())
                .unwrap_or(0),
        );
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
                    label: l10n::text("ui.saved_disk_waiting_for_hardware_id").into(),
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
                    label: l10n::text(
                        "ui.selected_display_unavailable_using_primary_selection_retained",
                    )
                    .into(),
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
                        .ok_or(l10n::text("ui.select_a_valid_monitor_item"))?,
                );
            }
        }
        let network = *NetworkUnit::ALL
            .get(selected(self.network)?)
            .ok_or(l10n::text("ui.select_a_speed_unit"))?;
        let memory = *MemoryUnit::ALL
            .get(selected(self.memory)?)
            .ok_or(l10n::text("ui.select_a_memory_unit"))?;
        let mut text = [0_u16; 256];
        // SAFETY: owned child and writable stack buffer; no pointers are retained.
        let count = unsafe { GetWindowTextW(self.interval, &mut text) };
        let text = String::from_utf16_lossy(&text[..usize::try_from(count).unwrap_or(0)]);
        let refresh = text
            .trim()
            .parse::<u32>()
            .map_err(|_| l10n::text("ui.the_interval_must_be_an_integer_from_250_to_3000_ms"))?;
        let device = self
            .gpu_items
            .borrow()
            .get(selected(self.gpu)?)
            .ok_or(l10n::text("ui.select_a_valid_gpu"))?
            .device
            .clone();
        let disk = self
            .disk_items
            .borrow()
            .get(selected(self.disk)?)
            .ok_or(l10n::text("ui.select_a_valid_disk"))?
            .device
            .clone();
        let target = self
            .target_items
            .borrow()
            .get(selected(self.target)?)
            .ok_or(l10n::text("ui.select_a_valid_taskbar_display"))?
            .preference
            .clone();
        let cpu_usage_method = *CpuUsageMethod::ALL
            .get(selected(self.cpu_usage_method)?)
            .ok_or(l10n::text("ui.unrecognized_cpu_usage_method"))?;
        DisplaySettings::new(items, network, memory, refresh).map(|s| {
            s.with_cpu_usage_method(cpu_usage_method)
                .with_gpu_device(device)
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
            label: l10n::text("ui.primary_display").into(),
        }];
        if let Some(primary)=primary.filter(|primary|matches!(&previous,TaskbarTargetPreference::Device(device) if device.eq_ignore_ascii_case(&primary.device))) {
            choices.push(TargetChoice {preference:previous.clone(),label:format!("{} — {}",l10n::text("ui.primary_display"),primary.label)});
        }
        for (index, target) in targets.iter().enumerate() {
            let preference = TaskbarTargetPreference::Device(target.device.clone());
            if preference.secondary_index(targets).is_some() {
                choices.push(TargetChoice {
                    preference,
                    label: format!(
                        "{} {} — {}",
                        l10n::text("ui.secondary_display"),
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
                    label: l10n::text(
                        "ui.selected_display_unavailable_using_primary_selection_retained",
                    )
                    .into(),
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
    /// Reuses the controller's taskbar inventory without sharing native controls with `WinUI`.
    pub fn taskbar_choices(&self) -> Vec<(TaskbarTargetPreference, String)> {
        self.target_items
            .borrow()
            .iter()
            .map(|choice| (choice.preference.clone(), choice.label.clone()))
            .collect()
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
            label: l10n::text("ui.automatic_all_hardware_gpus").into(),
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
                label: l10n::text("ui.the_gpu_is_unavailable_or_ambiguous_select_it_again").into(),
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
        let _ = traffic_monitor_rs::native_metric_label::update(
            self.gpu_status,
            &hardware_status(&snapshot.percent, "ui.current_usage", 1),
        );
    }
    pub fn status(&self, message: &str) {
        let _ = traffic_monitor_rs::native_metric_label::update(self.status, message);
    }
    pub fn update_disk(&self, snapshot: &DiskSnapshot) {
        let old = self.disk_items.borrow();
        let previous = selected(self.disk)
            .ok()
            .and_then(|index| old.get(index))
            .cloned();
        let mut items = vec![DiskChoice {
            device: None,
            label: l10n::text("ui.total_all_physical_disks").into(),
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
                        "ui.hardware_identity_unavailable",
                        &[
                            &device.instance,
                            &device.identity_error.as_ref().map_or_else(
                                || l10n::text("ui.unknown_cause").into(),
                                ToString::to_string,
                            ),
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
                        label: l10n::text("ui.the_disk_was_removed_or_its_hardware_id_is_unavailable_the_choice_is_retained").into(),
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
        let _ = traffic_monitor_rs::native_metric_label::update(
            self.disk_status,
            &hardware_status(&snapshot.percent, "ui.current_active_time", 0),
        );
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
fn hardware_status(reading: &Reading<f64>, label: &'static str, precision: usize) -> String {
    match reading {
        Reading::Sampling => l10n::text("ui.sampling_2").into(),
        Reading::Available(value) => l10n::format(label, &[&format!("{value:.precision$}%")]),
        Reading::Unavailable(error) => {
            l10n::format("ui.currently_unavailable", &[&error.to_string()])
        }
    }
}

struct ControlGroup {
    parent: HWND,
    widgets: Vec<HWND>,
}
impl ControlGroup {
    fn new(parent: HWND) -> Self {
        Self {
            parent,
            widgets: Vec::new(),
        }
    }
    fn label(&mut self, text: &str, bounds: (i32, i32, i32, i32)) -> windows::core::Result<()> {
        self.control(w!("STATIC"), text, 0, bounds, WINDOW_STYLE::default())?;
        Ok(())
    }
    fn group(&mut self, text: &str, bounds: (i32, i32, i32, i32)) -> windows::core::Result<()> {
        self.control(
            w!("BUTTON"),
            text,
            0,
            bounds,
            WINDOW_STYLE(windows::Win32::UI::WindowsAndMessaging::BS_GROUPBOX as u32),
        )?;
        Ok(())
    }
    fn combo(&mut self, id: usize, x: i32, y: i32, width: i32) -> windows::core::Result<HWND> {
        let window = combo(self.parent, id, x, y, width)?;
        self.widgets.push(window);
        Ok(window)
    }
    fn control(
        &mut self,
        class: PCWSTR,
        text: &str,
        id: usize,
        bounds: (i32, i32, i32, i32),
        style: WINDOW_STYLE,
    ) -> windows::core::Result<HWND> {
        let window = control(self.parent, class, text, id, bounds, style)?;
        self.widgets.push(window);
        Ok(window)
    }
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
        create_window(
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
        .map_err(|_| l10n::text("ui.select_a_valid_entry_from_the_list").into())
}
