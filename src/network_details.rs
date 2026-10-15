//! Selection-aware Lite interface details. Windows queries return owned values;
//! generation tokens prevent late replies from restoring a previous connection.
use crate::monitor::{
    BaseSnapshot, InterfaceCounters, InterfaceSessionTraffic, NetworkSelection, Reading,
    SamplingError,
};
use std::{net::Ipv4Addr, time::Duration};

mod public_ip;
mod system;
mod worker;
pub use public_ip::{
    PUBLIC_IPV4_SOURCE, PUBLIC_IPV6_SOURCE, PublicIp, PublicIpLookup, PublicIpResults,
};
pub use system::query_interfaces;
pub use worker::DetailsWorker;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterfaceDetails {
    pub id: u64,
    pub interface_name: String,
    pub description: String,
    pub interface_type: u32,
    pub transmit_bps: u64,
    pub receive_bps: u64,
    pub physical_address: String,
    pub status: String,
    pub ipv4: Vec<(Ipv4Addr, u8)>,
    pub gateways: Vec<Ipv4Addr>,
}

impl InterfaceDetails {
    // Link speeds may change during an unchanged connection. They must refresh
    // the display without invalidating an in-flight public IP lookup.
    fn same_connection(&self, other: &Self) -> bool {
        self.id == other.id
            && self.interface_name == other.interface_name
            && self.physical_address == other.physical_address
            && self.status == other.status
            && self.ipv4 == other.ipv4
            && self.gateways == other.gateways
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailsRequest {
    generation: u64,
    pub interface_ids: Vec<u64>,
}

#[derive(Default)]
pub struct NetworkDetails {
    selection: NetworkSelection,
    interfaces: Vec<InterfaceCounters>,
    effective: Vec<u64>,
    properties: Option<Reading<Vec<InterfaceDetails>>>,
    generation: u64,
    elapsed: Duration,
    base_error: Option<SamplingError>,
    session_traffic: Vec<InterfaceSessionTraffic>,
}

impl NetworkDetails {
    /// Feed each latest base snapshot even while the details window is closed.
    /// The returned request contains only identities that belong to the current choice.
    pub fn observe(&mut self, base: &BaseSnapshot, elapsed: Duration) -> DetailsRequest {
        let selected: Vec<_> = base
            .interfaces
            .iter()
            .filter(|i| match base.selection {
                NetworkSelection::Automatic => base.effective_interfaces.contains(&i.id),
                NetworkSelection::All => !i.loopback,
                NetworkSelection::Interface(id) => id == i.id,
            })
            .cloned()
            .collect();
        let context_changed = self.selection != base.selection
            || self.effective != base.effective_interfaces
            || self
                .interfaces
                .iter()
                .map(|i| (i.id, &i.name, i.connected))
                .ne(selected.iter().map(|i| (i.id, &i.name, i.connected)));
        if context_changed {
            self.generation = self.generation.wrapping_add(1);
            self.properties = Some(Reading::Sampling);
        }
        self.selection = base.selection;
        self.interfaces = selected;
        self.effective.clone_from(&base.effective_interfaces);
        self.elapsed = elapsed;
        self.session_traffic
            .clone_from(&base.interface_session_traffic);
        self.base_error = match &base.network {
            Reading::Unavailable(error) => Some(error.clone()),
            _ => None,
        };
        self.request()
    }

    #[must_use]
    pub fn request(&self) -> DetailsRequest {
        DetailsRequest {
            generation: self.generation,
            interface_ids: self.interfaces.iter().map(|i| i.id).collect(),
        }
    }

    /// Returns false for a reply for a choice that has since changed.
    pub fn complete(
        &mut self,
        request: &DetailsRequest,
        result: Result<Vec<InterfaceDetails>, SamplingError>,
    ) -> bool {
        if *request != self.request() {
            return false;
        }
        if let (Some(Reading::Available(previous)), Ok(current)) = (&self.properties, &result) {
            if previous.len() != current.len()
                || previous
                    .iter()
                    .zip(current)
                    .any(|(old, new)| !old.same_connection(new))
            {
                self.generation = self.generation.wrapping_add(1);
            }
        }
        self.properties = Some(match result {
            Ok(rows) => Reading::Available(rows),
            Err(error) => Reading::Unavailable(error),
        });
        true
    }

    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "keep the fixed Lite field mapping in display order"
    )]
    pub fn display_text(&self) -> String {
        use std::fmt::Write;
        let mode = match self.selection {
            NetworkSelection::Automatic => "自动",
            NetworkSelection::All => "全部（不含回环）",
            NetworkSelection::Interface(_) => "指定连接",
        };
        let mut text = format!(
            "当前网络选择：{mode}\r\n程序已运行：{} 小时 {} 分 {} 秒\r\n",
            self.elapsed.as_secs() / 3600,
            self.elapsed.as_secs() / 60 % 60,
            self.elapsed.as_secs() % 60
        );
        if self.interfaces.is_empty() {
            if let NetworkSelection::Interface(id) = self.selection {
                let _ = writeln!(text, "指定接口 {id} 已移除或不可用。\r");
            } else {
                text.push_str("没有当前可用的所选接口。\r\n");
            }
        }
        if let Some(error) = &self.base_error {
            let _ = writeln!(text, "基础采集不可用：{error}\r");
        }
        for interface in &self.interfaces {
            let _ = write!(
                text,
                "\r\n{} [LUID {}] — {}\r\n连接状态：{}\r\n",
                interface.name,
                interface.id,
                if self.base_error.is_some() {
                    "采集不可用"
                } else if self.effective.contains(&interface.id) {
                    "当前采集"
                } else {
                    "未参与当前采集"
                },
                if interface.connected {
                    "已连接"
                } else {
                    "未连接"
                }
            );
            match &self.properties {
                Some(Reading::Available(rows)) => {
                    if let Some(row) = rows.iter().find(|r| r.id == interface.id) {
                        let _ = write!(
                            text,
                            "接口名：{}\r\n接口描述：{}\r\n连接类型：{}\r\n链路速度：接收 {} Mbps / 发送 {} Mbps\r\n物理地址：{}\r\n接口运行状态：{}\r\n",
                            row.interface_name,
                            row.description,
                            type_text(row.interface_type),
                            row.receive_bps / 1_000_000,
                            row.transmit_bps / 1_000_000,
                            nonempty(&row.physical_address),
                            row.status
                        );
                        let addresses: Vec<_> =
                            row.ipv4.iter().map(|(ip, _)| ip.to_string()).collect();
                        let masks: Vec<_> = row
                            .ipv4
                            .iter()
                            .map(|(_, prefix)| {
                                Ipv4Addr::from(
                                    u32::MAX
                                        .checked_shl(32 - u32::from((*prefix).min(32)))
                                        .unwrap_or(0),
                                )
                                .to_string()
                            })
                            .collect();
                        let gateways: Vec<_> =
                            row.gateways.iter().map(ToString::to_string).collect();
                        let _ = write!(
                            text,
                            "IP 地址 (IPv4)：{}\r\n子网掩码（与地址顺序对应）：{}\r\n默认网关 (IPv4)：{}\r\n",
                            nonempty(&addresses.join("、")),
                            nonempty(&masks.join("、")),
                            nonempty(&gateways.join("、"))
                        );
                    } else {
                        text.push_str("接口详细信息：接口已移除或不再可读；等待基础采集刷新。\r\n");
                    }
                }
                Some(Reading::Unavailable(error)) => {
                    let code = error
                        .windows_error
                        .map_or_else(String::new, |code| format!("；Windows 错误 0x{code:08X}"));
                    let _ = write!(text, "接口详细信息：不可用（{error}{code}）\r\n");
                }
                _ => text.push_str("接口详细信息：正在读取…\r\n"),
            }
            let _ = write!(
                text,
                "已接收字节数：{}\r\n已发送字节数：{}\r\n",
                bytes(interface.download_bytes),
                bytes(interface.upload_bytes)
            );
            if let Some(traffic) = self.session_traffic.iter().find(|t| t.id == interface.id) {
                let _ = write!(
                    text,
                    "自程序启动以来已接收：{}\r\n自程序启动以来已发送：{}\r\n",
                    bytes(traffic.download_bytes),
                    bytes(traffic.upload_bytes)
                );
            } else {
                text.push_str("自程序启动以来流量：等待采样基线\r\n");
            }
        }
        text
    }
}

fn nonempty(value: &str) -> &str {
    if value.is_empty() { "无" } else { value }
}
fn bytes(value: u64) -> String {
    format!("{value} 字节（{} KiB）", value / 1024)
}
fn type_text(value: u32) -> String {
    let name = match value {
        1 => "其他",
        6 => "以太网",
        9 => "令牌环",
        15 => "FDDI",
        23 => "PPP",
        24 => "回环",
        37 => "ATM",
        71 => "Wi-Fi",
        131 => "隧道",
        144 => "IEEE 1394",
        237 => "WiMAX",
        243 => "WWAN GSM",
        244 => "WWAN CDMA",
        _ => "未知",
    };
    format!("{name} ({value})")
}
