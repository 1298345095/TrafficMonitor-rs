//! Connection display data and stable endpoint selection, independent of native controls.
use traffic_monitor_rs::{
    geolocation::{GeoLanguage, GeoResult},
    localization as l10n,
    process_details::ProcessDetailsModel,
    process_monitor::{ConnectionRow, ProcessIdentity, Protocol},
};

pub(super) struct ConnectionProjection {
    pub rows: Vec<ConnectionRow>,
    pub info: String,
}

impl ConnectionProjection {
    pub fn new(model: &ProcessDetailsModel, identity: Option<&ProcessIdentity>) -> Self {
        let mut projection = Self {
            rows: Vec::new(),
            info: l10n::text("ui.expand_a_process_group_then_double_click_a_specific_member_or_select_it_and_open_connect").into(),
        };
        let Some(identity) = identity else {
            return projection;
        };
        projection.info = format!(
            "PID {} — {}\r\n{}",
            identity.pid,
            identity.name,
            model.connection_message(identity)
        );
        if let Some(process) = model.connection_details(identity) {
            projection.rows.clone_from(&process.rows);
            projection.info.push_str(l10n::text("ui.path_2"));
            if let Some(path) = &process.path {
                projection.info.push_str(path);
            } else if let Some(error) = &process.path_error {
                projection.info.push_str(&l10n::format(
                    "ui.unavailable_2",
                    &[
                        &error.operation,
                        &format!("{:?}", error.windows_error),
                        &error.message,
                    ],
                ));
            } else {
                projection
                    .info
                    .push_str(l10n::text("ui.unavailable_no_path_provided"));
            }
        }
        projection
    }
}

/// TCP state changes do not change endpoint selection; PID reuse does change its owner.
pub(super) fn retained_selection(
    previous: Option<&(ProcessIdentity, ConnectionRow)>,
    identity: Option<&ProcessIdentity>,
    rows: &[ConnectionRow],
) -> Option<(ProcessIdentity, ConnectionRow, usize)> {
    let identity = identity?;
    let index = previous
        .filter(|(owner, _)| owner == identity)
        .and_then(|(_, previous)| {
            rows.iter().position(|row| {
                row.protocol == previous.protocol
                    && row.local == previous.local
                    && row.remote == previous.remote
            })
        })
        .or_else(|| (!rows.is_empty()).then_some(0))?;
    Some((identity.clone(), rows[index].clone(), index))
}

pub(super) fn connection_cells(
    rows: &[ConnectionRow],
    locations: &[GeoResult],
    language: GeoLanguage,
) -> Vec<[String; 5]> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| {
            [
                match row.protocol {
                    Protocol::Tcp => "TCP".into(),
                    Protocol::Udp => "UDP".into(),
                },
                row.local_text(),
                row.remote_text(),
                row.state_text().into(),
                locations
                    .get(index)
                    .map(|result| result.text(language))
                    .unwrap_or_default(),
            ]
        })
        .collect()
}
