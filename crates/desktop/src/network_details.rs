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
        if let (Some(Reading::Available(previous)), Ok(current)) = (&self.properties, &result)
            && (previous.len() != current.len()
                || previous
                    .iter()
                    .zip(current)
                    .any(|(old, new)| !old.same_connection(new)))
        {
            self.generation = self.generation.wrapping_add(1);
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
        use crate::localization as l10n;
        let mode = l10n::text(match self.selection {
            NetworkSelection::Automatic => "ui.auto",
            NetworkSelection::All => "ui.all_excluding_loopback",
            NetworkSelection::Interface(_) => "ui.selected_interface",
        });
        let mut text = l10n::format(
            "ui.network_selection_application_uptime_h_min_s",
            &[
                mode,
                &(self.elapsed.as_secs() / 3600).to_string(),
                &(self.elapsed.as_secs() / 60 % 60).to_string(),
                &(self.elapsed.as_secs() % 60).to_string(),
            ],
        );
        if self.interfaces.is_empty() {
            if let NetworkSelection::Interface(id) = self.selection {
                text.push_str(&l10n::format(
                    "ui.selected_interface_was_removed_or_is_unavailable",
                    &[&id.to_string()],
                ));
            } else {
                text.push_str(l10n::text(
                    "ui.no_selected_interface_is_currently_available",
                ));
            }
        }
        if let Some(error) = &self.base_error {
            text.push_str(&l10n::format(
                "ui.basic_collection_unavailable",
                &[&error.to_string()],
            ));
        }
        for interface in &self.interfaces {
            text.push_str(&l10n::format(
                "ui.luid_connection_state",
                &[
                    &interface.name,
                    &interface.id.to_string(),
                    l10n::text(if self.base_error.is_some() {
                        "ui.collection_unavailable"
                    } else if self.effective.contains(&interface.id) {
                        "ui.currently_collecting"
                    } else {
                        "ui.not_selected_for_collection"
                    }),
                    l10n::text(if interface.connected {
                        "ui.connected"
                    } else {
                        "ui.disconnected"
                    }),
                ],
            ));
            match &self.properties {
                Some(Reading::Available(rows)) => {
                    if let Some(row) = rows.iter().find(|r| r.id == interface.id) {
                        text.push_str(&l10n::format("ui.interface_name_description_connection_type_link_speed_receive_mbps_transmit_mbps_physica", &[&row.interface_name, &row.description, &type_text(row.interface_type), &(row.receive_bps/1_000_000).to_string(), &(row.transmit_bps/1_000_000).to_string(), nonempty(&row.physical_address), &row.status]));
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
                        text.push_str(&l10n::format("ui.ip_addresses_ipv4_subnet_masks_in_address_order_default_gateways_ipv4", &[nonempty(&addresses.join("、")), nonempty(&masks.join("、")), nonempty(&gateways.join("、"))]));
                    } else {
                        text.push_str(l10n::text(
                            "ui.interface_details_the_interface_was_removed_or_is_unreadable_waiting_for_a_basic_refresh",
                        ));
                    }
                }
                Some(Reading::Unavailable(error)) => {
                    let code = error.windows_error.map_or_else(String::new, |code| {
                        l10n::format("ui.windows_error_0x", &[&format!("{code:08X}")])
                    });
                    text.push_str(&l10n::format(
                        "ui.interface_details_unavailable",
                        &[&error.to_string(), &code],
                    ));
                }
                _ => text.push_str(l10n::text("ui.interface_details_reading")),
            }
            text.push_str(&l10n::format(
                "ui.bytes_received_bytes_sent",
                &[
                    &bytes(interface.download_bytes),
                    &bytes(interface.upload_bytes),
                ],
            ));
            if let Some(traffic) = self.session_traffic.iter().find(|t| t.id == interface.id) {
                text.push_str(&l10n::format(
                    "ui.received_since_application_start_sent_since_application_start",
                    &[&bytes(traffic.download_bytes), &bytes(traffic.upload_bytes)],
                ));
            } else {
                text.push_str(l10n::text(
                    "ui.traffic_since_application_start_waiting_for_a_sampling_baseline",
                ));
            }
        }
        text
    }
}

fn nonempty(value: &str) -> &str {
    if value.is_empty() {
        crate::localization::text("ui.none")
    } else {
        value
    }
}
fn bytes(value: u64) -> String {
    crate::localization::format(
        "ui.bytes_kib",
        &[&value.to_string(), &(value / 1024).to_string()],
    )
}
fn type_text(value: u32) -> String {
    let name = match value {
        1 => "ui.other",
        6 => "ui.ethernet",
        9 => "ui.token_ring",
        15 => "FDDI",
        23 => "PPP",
        24 => "ui.loopback",
        37 => "ATM",
        71 => "Wi-Fi",
        131 => "ui.tunnel",
        144 => "IEEE 1394",
        237 => "WiMAX",
        243 => "WWAN GSM",
        244 => "WWAN CDMA",
        _ => "ui.unknown",
    };
    format!("{} ({value})", crate::localization::text(name))
}
