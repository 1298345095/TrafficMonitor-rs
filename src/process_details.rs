//! Retained process activity and the sortable projection consumed by native views.
use crate::localization as l10n;
use crate::process_monitor::{
    CaptureState, ConnectionSnapshot, ProcessConnections, ProcessIdentity, ProcessSnapshot,
};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProcessSort {
    #[default]
    Name,
    Pid,
    Started,
    Upload,
    Download,
    UploadTotal,
    DownloadTotal,
}
impl ProcessSort {
    pub const ALL: [Self; 7] = [
        Self::Name,
        Self::Pid,
        Self::Started,
        Self::Upload,
        Self::Download,
        Self::UploadTotal,
        Self::DownloadTotal,
    ];
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProcessDetailsSettings {
    pub version: u32,
    pub width: i32,
    pub height: i32,
    pub sort: ProcessSort,
    pub descending: bool,
    #[serde(default = "default_refresh_ms")]
    pub refresh_ms: u32,
    #[serde(default = "default_history_sort")]
    pub history_sort: ProcessSort,
    #[serde(default = "default_descending")]
    pub history_descending: bool,
}
const fn default_refresh_ms() -> u32 {
    250
}
const fn default_history_sort() -> ProcessSort {
    ProcessSort::DownloadTotal
}
const fn default_descending() -> bool {
    true
}
impl Default for ProcessDetailsSettings {
    fn default() -> Self {
        Self {
            version: 1,
            width: 1050,
            height: 620,
            sort: ProcessSort::Download,
            descending: true,
            refresh_ms: default_refresh_ms(),
            history_sort: default_history_sort(),
            history_descending: true,
        }
    }
}
impl ProcessDetailsSettings {
    /// # Errors
    /// Reports malformed, unsupported or unreadable preferences; missing files use defaults.
    pub fn load(root: &Path) -> io::Result<Self> {
        let bytes = match fs::read(root.join("process-details.json")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let value: Self = serde_json::from_slice(&bytes)?;
        if value.version != 1
            || !(640..=4000).contains(&value.width)
            || !(360..=2400).contains(&value.height)
            || !(100..=2000).contains(&value.refresh_ms)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                l10n::text("ui.the_process_details_settings_version_or_window_size_is_invalid"),
            ));
        }
        Ok(value)
    }
    /// # Errors
    /// Reports the actual write/replace failure without discarding existing preferences.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let path = root.join("process-details.json");
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let result = (|| {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temporary)?;
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, &path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ProcessKey {
    pid: u32,
    born: Option<u64>,
    unresolved_observation: Option<(u64, u64)>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessDetailsRow {
    pub identity: Option<ProcessIdentity>,
    pub name: String,
    pub group: bool,
    pub child: bool,
    pub count: usize,
    pub upload_rate: Option<f64>,
    pub download_rate: Option<f64>,
    pub upload_total: u64,
    pub download_total: u64,
    pub active: bool,
    /// Exact only when all system tables and this lifetime were verified.
    pub connection_count: Option<usize>,
}
#[derive(Clone, Default)]
pub struct ProcessDetailsModel {
    state: Arc<ActivityState>,
    // Local confirmed exits never alter the collector-owned cumulative activity Arc.
    exited: BTreeSet<ProcessKey>,
}
impl ProcessDetailsModel {
    /// Replaces the authoritative retained traffic view while preserving local exit presentation.
    /// The overlay is bounded by the incoming retained members and never accumulates orphan keys.
    pub fn replace_activity(&mut self, activity: Self) {
        self.state = activity.state;
        self.exited
            .retain(|key| self.state.retained.contains_key(key));
    }
    fn instance_key(identity: &ProcessIdentity) -> Option<ProcessKey> {
        Some(ProcessKey {
            pid: identity.pid,
            born: Some(identity.started_at_100ns?),
            unresolved_observation: None,
        })
    }
    /// Records a confirmed native exit for presentation without changing accepted traffic totals.
    pub fn mark_exited(&mut self, identity: &ProcessIdentity) {
        if let Some(key) =
            Self::instance_key(identity).filter(|key| self.state.retained.contains_key(key))
        {
            self.exited.insert(key);
        }
    }
    #[must_use]
    pub fn is_exited(&self, identity: &ProcessIdentity) -> bool {
        Self::instance_key(identity).is_some_and(|key| self.exited.contains(&key))
    }
    /// Exact retained members for metadata display, including collapsed same-name groups.
    #[must_use]
    pub fn members(&self, row: &ProcessDetailsRow) -> Vec<ProcessIdentity> {
        if let Some(identity) = &row.identity {
            return vec![identity.clone()];
        }
        if !row.group {
            return Vec::new();
        }
        self.state
            .retained
            .values()
            .filter(|member| {
                member
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.started_at_100ns.is_some())
            })
            .filter(|member| member.name.to_lowercase() == row.name.to_lowercase())
            .filter_map(|member| member.identity.clone())
            .collect()
    }
    #[must_use]
    pub fn connection_message(&self, identity: &ProcessIdentity) -> String {
        if self.is_exited(identity) {
            return l10n::text("ui.the_selected_process_exited_old_connections_are_hidden_and_cumulative_traffic_is_retaine").into();
        }
        let Some(snapshot) = self.state.connections.as_ref() else {
            return l10n::text(
                "ui.connections_unavailable_not_provided_expired_or_collection_stopped",
            )
            .into();
        };
        if identity.started_at_100ns.is_none() || self.connection_details(identity).is_none() {
            let issue = snapshot
                .processes
                .iter()
                .find(|process| {
                    process.identity.pid == identity.pid
                        && process.identity.started_at_100ns.is_none()
                })
                .and_then(|process| process.path_error.as_ref());
            let mut text = issue.map_or_else(
                || {
                    l10n::text(
                        "ui.connection_identity_unavailable_the_process_exited_its_identity_is_incomplete_it_is_untr",
                    )
                    .into()
                },
                |error| {
                    l10n::format(
                        "ui.connection_identity_unavailable",
                        &[
                            &error.operation,
                            &format!("{:?}", error.windows_error),
                            &error.message,
                        ],
                    )
                },
            );
            for error in &snapshot.errors {
                let _ = write!(
                    text,
                    " {} ({:?}): {}",
                    error.operation, error.windows_error, error.message
                );
            }
            return text;
        }
        let mut text =
            l10n::text("ui.system_connections_across_all_adapters_including_listeners_and_udp_endpoints_refreshed_a").to_owned();
        if snapshot.truncated || !snapshot.errors.is_empty() {
            text.push_str(l10n::text(
                "ui.the_snapshot_is_incomplete_counts_for_missing_members_or_incomplete_row_sets_are_unavail",
            ));
        }
        for error in &snapshot.errors {
            let _ = write!(
                text,
                " {} ({:?}): {}",
                error.operation, error.windows_error, error.message
            );
        }
        text
    }
    #[must_use]
    pub fn connection_details(&self, identity: &ProcessIdentity) -> Option<&ProcessConnections> {
        if self.is_exited(identity) {
            return None;
        }
        identity.started_at_100ns?;
        self.state
            .connections
            .as_ref()?
            .processes
            .iter()
            .find(|process| {
                process.identity.pid == identity.pid
                    && process.identity.started_at_100ns == identity.started_at_100ns
            })
    }
    /// Accumulates each accepted interval on its owner; cloning a display view is inexpensive.
    pub fn update(&mut self, snapshot: Option<&ProcessSnapshot>) {
        Arc::make_mut(&mut self.state).update(snapshot);
    }
    #[must_use]
    pub fn rows(
        &self,
        sort: ProcessSort,
        descending: bool,
        expanded: &BTreeSet<String>,
    ) -> Vec<ProcessDetailsRow> {
        self.state.rows(sort, descending, expanded, &self.exited)
    }
}
#[derive(Clone, Default)]
struct ActivityState {
    retained: BTreeMap<ProcessKey, ProcessDetailsRow>,
    latest: Option<(u64, u64)>,
    connections: Option<ConnectionSnapshot>,
}
impl ActivityState {
    fn update(&mut self, snapshot: Option<&ProcessSnapshot>) {
        self.connections = snapshot.and_then(|snapshot| {
            snapshot
                .connections
                .as_ref()
                .filter(|connections| {
                    snapshot.state == CaptureState::Available
                        && connections.session_id == snapshot.session_id
                        && snapshot
                            .sampled_at_unix_ms
                            .saturating_sub(connections.sampled_at_unix_ms)
                            <= 6500
                })
                .cloned()
        });
        let Some(snapshot) = snapshot else {
            self.invalidate();
            return;
        };
        if snapshot.state != CaptureState::Available || snapshot.interval_ns == 0 {
            self.invalidate();
            return;
        }
        let stamp = (snapshot.session_id, snapshot.sequence);
        if self.latest == Some(stamp) {
            return;
        }
        self.latest = Some(stamp);
        // Incomplete identities are current observations only. Keeping one per interval would
        // grow forever for an inaccessible process while pretending to identify lifetimes.
        self.retained.retain(|key, _| key.born.is_some());
        for row in self.retained.values_mut() {
            row.upload_rate = Some(0.0);
            row.download_rate = Some(0.0);
            row.active = false;
        }
        for traffic in &snapshot.processes {
            let identity = &traffic.identity;
            // An unresolved PID is an interval observation, never a claim about a process lifetime.
            let key = ProcessKey {
                pid: identity.pid,
                born: identity.started_at_100ns,
                unresolved_observation: identity.started_at_100ns.is_none().then_some(stamp),
            };
            let row = self
                .retained
                .entry(key)
                .or_insert_with(|| ProcessDetailsRow {
                    identity: Some(identity.clone()),
                    name: identity.name.clone(),
                    group: false,
                    child: false,
                    count: 1,
                    upload_rate: Some(0.0),
                    download_rate: Some(0.0),
                    upload_total: 0,
                    download_total: 0,
                    active: false,
                    connection_count: None,
                });
            // A later failed query must never erase a name already obtained for this lifetime.
            if !identity.name.is_empty() && !identity.name.starts_with("PID ") {
                row.name.clone_from(&identity.name);
                row.identity = Some(identity.clone());
            }
            row.upload_total = row.upload_total.saturating_add(traffic.upload_bytes);
            row.download_total = row.download_total.saturating_add(traffic.download_bytes);
            row.upload_rate = Some(
                row.upload_rate.unwrap_or_default()
                    + traffic
                        .upload_bytes_per_second(snapshot.interval_ns)
                        .unwrap_or_default(),
            );
            row.download_rate = Some(
                row.download_rate.unwrap_or_default()
                    + traffic
                        .download_bytes_per_second(snapshot.interval_ns)
                        .unwrap_or_default(),
            );
            row.active = traffic.upload_bytes > 0 || traffic.download_bytes > 0;
        }
    }
    fn invalidate(&mut self) {
        self.retained.retain(|key, _| key.born.is_some());
        for row in self.retained.values_mut() {
            row.upload_rate = None;
            row.download_rate = None;
            row.active = false;
        }
    }
    fn apply_exit(exited: &BTreeSet<ProcessKey>, key: &ProcessKey, row: &mut ProcessDetailsRow) {
        if exited.contains(key) {
            row.upload_rate = Some(0.0);
            row.download_rate = Some(0.0);
            row.active = false;
            row.connection_count = None;
        }
    }
    #[must_use]
    pub fn rows(
        &self,
        sort: ProcessSort,
        descending: bool,
        expanded: &BTreeSet<String>,
        exited: &BTreeSet<ProcessKey>,
    ) -> Vec<ProcessDetailsRow> {
        let mut groups: BTreeMap<String, Vec<ProcessDetailsRow>> = BTreeMap::new();
        for (key, row) in &self.retained {
            let mut row = row.clone();
            row.connection_count = self
                .connections
                .as_ref()
                .filter(|connections| connections.errors.is_empty())
                .and_then(|connections| {
                    key.born
                        .and_then(|born| {
                            connections.processes.iter().find(|process| {
                                process.identity.pid == key.pid
                                    && process.identity.started_at_100ns == Some(born)
                                    && process.rows_complete
                            })
                        })
                        .map(|process| process.rows.len())
                });
            Self::apply_exit(exited, key, &mut row);
            let group = key.unresolved_observation.map_or_else(
                || row.name.to_lowercase(),
                |stamp| {
                    format!(
                        "{}\0{}:{}:{}",
                        row.name.to_lowercase(),
                        stamp.0,
                        stamp.1,
                        key.pid
                    )
                },
            );
            groups.entry(group).or_default().push(row);
        }
        let mut groups: Vec<_> = groups
            .into_iter()
            .map(|(key, children)| {
                let mut parent = children[0].clone();
                if children.len() > 1 {
                    parent.identity = None;
                    parent.group = true;
                    parent.count = children.len();
                    parent.upload_total = children
                        .iter()
                        .fold(0_u64, |sum, row| sum.saturating_add(row.upload_total));
                    parent.download_total = children
                        .iter()
                        .fold(0_u64, |sum, row| sum.saturating_add(row.download_total));
                    parent.upload_rate = children.iter().map(|row| row.upload_rate).sum();
                    parent.download_rate = children.iter().map(|row| row.download_rate).sum();
                    parent.active = children.iter().any(|row| row.active);
                    parent.connection_count = children.iter().map(|row| row.connection_count).sum();
                }
                (key, parent, children)
            })
            .collect();
        let compare = |a: &ProcessDetailsRow, b: &ProcessDetailsRow| {
            let result = match sort {
                ProcessSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                ProcessSort::Pid => a
                    .identity
                    .as_ref()
                    .map(|v| v.pid)
                    .cmp(&b.identity.as_ref().map(|v| v.pid)),
                ProcessSort::Started => a
                    .identity
                    .as_ref()
                    .and_then(|v| v.started_at_100ns)
                    .cmp(&b.identity.as_ref().and_then(|v| v.started_at_100ns)),
                ProcessSort::Upload => a
                    .upload_rate
                    .unwrap_or(-1.0)
                    .total_cmp(&b.upload_rate.unwrap_or(-1.0)),
                ProcessSort::Download => a
                    .download_rate
                    .unwrap_or(-1.0)
                    .total_cmp(&b.download_rate.unwrap_or(-1.0)),
                ProcessSort::UploadTotal => a.upload_total.cmp(&b.upload_total),
                ProcessSort::DownloadTotal => a.download_total.cmp(&b.download_total),
            }
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.identity.cmp(&b.identity));
            if descending { result.reverse() } else { result }
        };
        groups.sort_by(|a, b| compare(&a.1, &b.1));
        let mut rows = Vec::new();
        for (key, parent, mut children) in groups {
            let open = parent.group && expanded.contains(&key);
            rows.push(parent);
            if open {
                children.sort_by(compare);
                for mut child in children {
                    child.child = true;
                    rows.push(child);
                }
            }
        }
        rows
    }
}

#[must_use]
#[allow(
    unsafe_code,
    reason = "read-only FILETIME conversion into a fully initialized SYSTEMTIME"
)]
pub fn format_process_start(value: Option<u64>) -> String {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::FileTimeToSystemTime,
    };
    let Some(value) = value else {
        return "身份不可用".into();
    };
    let bytes = value.to_le_bytes();
    let time = FILETIME {
        dwLowDateTime: u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        dwHighDateTime: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
    };
    let mut date = SYSTEMTIME::default();
    // SAFETY: input/output are initialized, correctly sized and live for the synchronous conversion.
    if unsafe { FileTimeToSystemTime(&raw const time, &raw mut date) }.is_err() {
        return "时间不可用".into();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
        date.wYear, date.wMonth, date.wDay, date.wHour, date.wMinute, date.wSecond
    )
}
