//! Freeze source bytes and add host-import outcomes to a format-only INI document.
use super::{HostSettingsImport, ImportedPreference, candidates::parse_bool};
use crate::localization::LanguageSettings;
use std::{io, path::Path};

impl HostSettingsImport {
    /// Reads and freezes the selected source. Import policy is assigned after syntax parsing.
    /// # Errors
    /// Reports the selected source and read/parse reason; never opens it for writing.
    pub fn read(source: &Path) -> io::Result<Self> {
        let document = crate::legacy_ini::Document::read(source)?;
        let entries = document
            .entries
            .into_iter()
            .map(|entry| {
                let status = if entry.effective {
                    pending_status(&entry.section, &entry.key, &entry.value)
                } else {
                    "未生效：重复节/键或原版键格式未匹配；遵循原版空格优先查找，原文保留"
                }
                .to_owned();
                ImportedPreference {
                    section: entry.section,
                    key: entry.key,
                    value: entry.value,
                    status,
                    effective: entry.effective,
                }
            })
            .collect();
        Ok(Self {
            source: document.source,
            source_bytes: document.source_bytes,
            encoding: document.encoding,
            entries,
        })
    }

    pub(crate) fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|entry| entry.effective() && entry.section == section && entry.key == key)
            .map(|entry| entry.value.as_str())
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "legacy value validation and retained-status wording share one table"
)]
fn pending_status(section: &str, key: &str, value: &str) -> &'static str {
    if section.starts_with("skin_") {
        match key {
            "font_name" if value.is_empty() || value.contains('\0') => {
                return "失败：皮肤字体名称无效；原值已保留";
            }
            "font_size" if !value.parse::<i32>().is_ok_and(|v| (1..=200).contains(&v)) => {
                return "失败：皮肤字号须为 1–200；原值已保留";
            }
            "font_style" if !value.parse::<u8>().is_ok_and(|v| v <= 15) => {
                return "失败：皮肤字体样式须为 0–15；原值已保留";
            }
            "text_color"
                if value
                    .split(',')
                    .filter(|v| !v.trim().is_empty())
                    .any(|v| !v.trim().parse::<u32>().is_ok_and(|v| v <= 0x00ff_ffff)) =>
            {
                return "失败：皮肤颜色须为 COLORREF 整数；原值已保留";
            }
            "specify_each_item_color" if parse_bool(value).is_none() => {
                return "失败：皮肤颜色开关须为布尔值；原值已保留";
            }
            _ => {}
        }
    }
    let reason = match (section, key) {
        ("general", "language") if LanguageSettings::from_legacy(value).is_err() => {
            Some("失败：原版语言标记格式无效；原值已保留")
        }
        ("general", "hard_disk_name") if value != "_Total" => Some(
            "未生效：原版磁盘名称只含可复用的设备序号，不能证明硬件身份；请在磁盘设置重新选择，原值保留",
        ),
        ("general", "monitor_time_span")
            if !value
                .parse::<u32>()
                .is_ok_and(|v| (250..=3000).contains(&v)) =>
        {
            Some("失败：刷新间隔须为 250–3000 毫秒；保留当前设置与原值")
        }
        ("general", "check_update_when_start" | "auto_run")
        | ("task_bar" | "config", "show_tool_tip")
        | ("task_bar", "unit_byte" | "show_taskbar_wnd_in_secondary_display")
        | ("notify_tip", "traffic_tip_enable" | "memory_usage_tip_enable")
        | (
            "config",
            "always_on_top"
            | "lock_window_pos"
            | "mouse_penetrate"
            | "show_task_bar_wnd"
            | "hide_main_wnd_when_fullscreen"
            | "hide_main_window"
            | "alow_out_of_border"
            | "show_cpu_memory",
        ) if parse_bool(value).is_none() => {
            Some("失败：须为 true、false 或整数；保留当前设置与原值")
        }
        ("config", "position_x" | "position_y") if value.parse::<i32>().is_err() => {
            Some("失败：悬浮窗坐标须为 32 位整数；保留当前位置与原值")
        }
        ("config", "transparency")
            if !value
                .parse::<u8>()
                .is_ok_and(|v| crate::floating::OPACITY_CHOICES.contains(&v)) =>
        {
            Some("未生效：不透明度仅支持 100、80、60、40%；原值已保留")
        }
        ("task_bar", "tbar_display_item") if value.parse::<u32>().is_err() => {
            Some("失败：监控项掩码须为非负整数；保留当前设置与原值")
        }
        ("task_bar", "secondary_display_index") if value.parse::<u32>().is_err() => {
            Some("失败：副显示器序号须为非负整数；原值已保留")
        }
        ("task_bar", "item_order")
            if value
                .split(',')
                .filter(|v| !v.trim().is_empty())
                .any(|v| v.trim().parse::<usize>().is_err()) =>
        {
            Some("失败：监控项顺序须为逗号分隔的非负整数；保留当前设置与原值")
        }
        ("task_bar", "task_bar_speed_unit" | "memory_display")
            if !matches!(value, "0" | "1" | "2") =>
        {
            Some("失败：原版单位枚举值须为 0、1 或 2；保留当前设置与原值")
        }
        ("notify_tip", "traffic_tip_unit") if !matches!(value, "0" | "1") => {
            Some("失败：流量提醒单位须为 0 (MB) 或 1 (GB)；保留当前设置与原值")
        }
        ("notify_tip", "traffic_tip_value")
            if !value.parse::<u16>().is_ok_and(|v| (1..=32767).contains(&v)) =>
        {
            Some("失败：流量提醒阈值须为 1–32767；保留当前设置与原值")
        }
        ("notify_tip", "memory_tip_value")
            if !value.parse::<u8>().is_ok_and(|v| (1..=100).contains(&v)) =>
        {
            Some("失败：内存提醒阈值须为 1–100%；保留当前设置与原值")
        }
        _ => None,
    };
    reason.unwrap_or("未生效：此值或格式尚未映射；原值已保留")
}
