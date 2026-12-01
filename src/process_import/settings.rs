use super::{at, invalid, read_source};
use crate::localization as l10n;
use crate::{
    process_details::{ProcessDetailsSettings, ProcessSort},
    process_ranking::{ProcessRankingSettings, RankingColorMode},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
#[derive(Clone, Copy)]
pub enum SettingsPolicy {
    PreserveNative,
    ReplaceNative,
}
pub struct ProcessSettingsImport {
    source: PathBuf,
    bytes: Vec<u8>,
    values: serde_json::Map<String, Value>,
    window_dpi: Option<u32>,
}
impl ProcessSettingsImport {
    /// # Errors
    /// Reports a non-object, malformed JSON or a source read failure.
    pub fn read(path: &Path) -> io::Result<Self> {
        let (source, bytes) = read_source(path, 1024 * 1024)?;
        let values = serde_json::from_slice::<Value>(&bytes)
            .map_err(|e| at(path, e))?
            .as_object()
            .cloned()
            .ok_or_else(|| at(path, invalid("settings must be a JSON object")))?;
        if !values.keys().any(|key| {
            matches!(
                key.as_str(),
                "sort_col"
                    | "sort_asc"
                    | "refresh_ms"
                    | "transparent_width"
                    | "popup_enabled"
                    | "show_speed_items"
                    | "color_mode"
                    | "win_w"
                    | "win_h"
                    | "geo_proxy"
                    | "geo_update_days"
                    | "geo_enabled"
                    | "debug_logs"
                    | "lang"
            )
        }) {
            return Err(at(
                path,
                invalid("unrecognized ProcessNetMonitor settings structure"),
            ));
        }
        Ok(Self {
            source,
            bytes,
            values,
            window_dpi: None,
        })
    }
    #[must_use]
    pub fn summary(&self) -> String {
        l10n::format(
            "ui.json_settings_fields_source_bytes",
            &[
                &self.source.display().to_string(),
                &self.values.len().to_string(),
                &self.bytes.len().to_string(),
            ],
        )
    }
}
struct Plan {
    writes: BTreeMap<String, Value>,
    statuses: BTreeMap<String, String>,
}
impl ProcessSettingsImport {
    /// Freezes the destination window's DPI for physical-pixel to native outer-DIP conversion.
    #[must_use]
    pub fn with_window_dpi(mut self, dpi: u32) -> Self {
        self.window_dpi = Some(dpi);
        self
    }
    #[must_use]
    pub fn source_bytes(&self) -> &[u8] {
        &self.bytes
    }
    /// # Errors
    /// Reports invalid native preferences; performs no writes.
    pub fn preview(&self, root: &Path, policy: SettingsPolicy) -> io::Result<String> {
        let plan = self.plan(root, policy)?;
        Ok(format!(
            "{}\n{}",
            self.summary(),
            plan.statuses
                .iter()
                .map(|(key, status)| format!("{key}: {status}"))
                .collect::<Vec<_>>()
                .join("\n")
        ))
    }
    /// Saves native groups and retains every original value with its actual status.
    /// # Errors
    /// Reports a destination failure; successful prior groups remain valid and retryable.
    pub fn commit(&self, root: &Path, policy: SettingsPolicy) -> io::Result<String> {
        let mut plan = self.plan(root, policy)?;
        let mut baselines = BTreeMap::new();
        for (file, value) in &plan.writes {
            match write_json(&root.join(file), value) {
                Ok(()) => {
                    baselines.insert(file.clone(), value.clone());
                }
                Err(error) => {
                    for status in plan
                        .statuses
                        .values_mut()
                        .filter(|s| s.contains(file.as_str()))
                    {
                        *status = l10n::format("ui.not_applied_save", &[file, &error.to_string()]);
                    }
                }
            }
        }
        let report = plan
            .statuses
            .iter()
            .map(|(key, status)| format!("{key}: {status}"))
            .collect::<Vec<_>>()
            .join("\n");
        write_json(
            &root.join("process-import-settings.json"),
            &json!({"version":1,"source":self.source,"source_bytes":self.bytes,"values":self.values,"window_dpi":self.window_dpi,"statuses":plan.statuses,"baselines":baselines,"refresh_data_file":self.values.contains_key("refresh_ms").then_some(crate::process_refresh::FILE)}),
        )?;
        Ok(report)
    }
    #[allow(
        clippy::too_many_lines,
        reason = "pinned independent settings map explicitly to concrete native files and retained statuses"
    )]
    fn plan(&self, root: &Path, policy: SettingsPolicy) -> io::Result<Plan> {
        let receipt = match fs::read(root.join("process-import-settings.json")) {
            Ok(bytes) => serde_json::from_slice::<Value>(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Value::Null,
            Err(e) => return Err(e),
        };
        let mut writes = BTreeMap::new();
        let mut statuses = BTreeMap::new();
        for (key, value) in &self.values {
            let mut ranking = ProcessRankingSettings::default();
            let mut details = ProcessDetailsSettings::default();
            let mapped: Option<(&str, io::Result<Value>)> = match key.as_str() {
                "transparent_width" => Some((
                    "process-ranking-settings.json",
                    bounded(value, 0, 500).map(|n| {
                        ranking.transparent_width = u16::try_from(n).expect("bounded");
                        json!(ranking)
                    }),
                )),
                "popup_enabled" | "show_speed_items" => Some((
                    "process-ranking-settings.json",
                    boolean(value).map(|b| {
                        if key == "popup_enabled" {
                            ranking.popup_enabled = b;
                        } else {
                            ranking.native_tooltip_enabled = b;
                        }
                        json!(ranking)
                    }),
                )),
                "color_mode" => Some((
                    "process-ranking-settings.json",
                    bounded(value, 0, 2).map(|n| {
                        ranking.color_mode = match n {
                            1 => RankingColorMode::Dark,
                            2 => RankingColorMode::Light,
                            _ => RankingColorMode::System,
                        };
                        json!(ranking)
                    }),
                )),
                "refresh_ms" => Some((
                    "process-refresh.json",
                    bounded(value, 100, 2000).map(|n| {
                        json!(crate::process_refresh::ProcessRefreshSettings {
                            version: 1,
                            refresh_ms: u32::try_from(n).expect("bounded"),
                            origin: crate::process_refresh::RefreshOrigin::Imported,
                        })
                    }),
                )),
                "win_w" | "win_h" => Some((
                    "process-details.json",
                    window_size(value, self.window_dpi, key == "win_w").map(|n| {
                        if key == "win_w" {
                            details.width = n;
                        } else {
                            details.height = n;
                        }
                        json!(details)
                    }),
                )),
                "sort_col" => Some((
                    "process-details.json",
                    sort_columns(value).map(|(live, history)| {
                        let mut candidate = json!(details);
                        for (key, sort) in [("sort", live), ("history_sort", history)] {
                            if let Some(sort) = sort {
                                candidate[key] = json!(sort);
                            } else {
                                candidate
                                    .as_object_mut()
                                    .expect("native settings object")
                                    .remove(key);
                            }
                        }
                        candidate
                    }),
                )),
                "sort_asc" => Some((
                    "process-details.json",
                    sort_directions(value).map(|(live, history)| {
                        details.descending = !live;
                        details.history_descending = !history;
                        json!(details)
                    }),
                )),
                "geo_enabled" => Some((
                    "geolocation-settings.json",
                    boolean(value).map(|enabled| json!({"version":1,"enabled":enabled})),
                )),
                "geo_proxy"=>Some(("geolocation-settings.json",value.as_str().ok_or_else(||invalid("expected proxy string")).and_then(|proxy|{let settings=crate::geolocation::update::GeoUpdateSettings{proxy:proxy.into(),..Default::default()};settings.validate()?;Ok(json!({"version":1,"enabled":true,"proxy":settings.proxy,"update_days":7}))}))),
                "geo_update_days"=>Some(("geolocation-settings.json",bounded(value,1,365).map(|days|json!({"version":1,"enabled":true,"proxy":"","update_days":days})))),
                "lang" => Some((
                    "language-settings.json",
                    value
                        .as_str()
                        .ok_or_else(|| invalid("expected language string"))
                        .and_then(|s| {
                            if s == "auto" {
                                Ok(crate::localization::LanguageSettings::default())
                            } else {
                                crate::localization::LanguageSettings::for_language(s)
                            }
                        })
                        .map(|s| json!({"version":1,"language":s.requested(),"legacy_alias":null})),
                )),
                _ => None,
            };
            let Some((file, candidate)) = mapped else {
                statuses.insert(
                    key.clone(),
                    l10n::text("ui.not_applied_feature_has_no_equivalent_native_setting_original_value_retained").into(),
                );
                continue;
            };
            let candidate = match candidate {
                Ok(candidate) => candidate,
                Err(error) => {
                    statuses.insert(
                        key.clone(),
                        l10n::format(
                            "ui.not_applied_original_value_retained",
                            &[&error.to_string()],
                        ),
                    );
                    continue;
                }
            };
            let native_error = match file {
                "process-ranking-settings.json" => ProcessRankingSettings::load(root).err(),
                "process-details.json" => ProcessDetailsSettings::load(root).err(),
                "process-refresh.json" => {
                    crate::process_refresh::ProcessRefreshSettings::load(root)
                        .err()
                        .filter(|error| error.kind() != io::ErrorKind::NotFound)
                }
                "geolocation-settings.json" => {
                    crate::geolocation::update::GeoUpdateSettings::load(root).err()
                }
                "language-settings.json" => {
                    crate::localization::LanguageStore::new(root).load().err()
                }
                _ => None,
            };
            if let Some(error) = native_error {
                statuses.insert(
                    key.clone(),
                    l10n::format(
                        "ui.not_applied_existing_native_file_retained",
                        &[&root.join(file).display().to_string(), &error.to_string()],
                    ),
                );
                continue;
            }
            let existing = match fs::read(root.join(file)) {
                Ok(bytes) => Some(serde_json::from_slice::<Value>(&bytes)?),
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => {
                    statuses.insert(
                        key.clone(),
                        l10n::format(
                            "ui.not_applied_2",
                            &[&root.join(file).display().to_string(), &e.to_string()],
                        ),
                    );
                    continue;
                }
            };
            let changed = existing
                .as_ref()
                .is_some_and(|current| receipt["baselines"].get(file) != Some(current));
            // Explicit native intent wins even when its value equals the import baseline.
            let native_refresh = key == "refresh_ms"
                && crate::process_refresh::ProcessRefreshSettings::load(root).is_ok_and(
                    |settings| settings.origin == crate::process_refresh::RefreshOrigin::Native,
                );
            if native_refresh {
                statuses.insert(
                    key.clone(),
                    l10n::text("ui.protected_process_data_refresh_has_an_explicit_native_choice_the_imported_value_is_retai").into(),
                );
                continue;
            }
            if matches!(policy, SettingsPolicy::PreserveNative) && changed {
                statuses.insert(
                    key.clone(),
                    l10n::format("ui.protected_existing_native_choice_in_explicit_replacenative_confirmation_required", &[file]),
                );
                continue;
            }
            let fields: &[&str] = match key.as_str() {
                "transparent_width" => &["transparent_width"],
                "popup_enabled" => &["popup_enabled"],
                "show_speed_items" => &["native_tooltip_enabled"],
                "color_mode" => &["color_mode"],
                "refresh_ms" => &["refresh_ms", "origin"],
                "win_w" => &["width"],
                "win_h" => &["height"],
                "sort_col" => &["sort", "history_sort"],
                "sort_asc" => &["descending", "history_descending"],
                "geo_enabled" => &["enabled"],
                "geo_proxy" => &["proxy"],
                "geo_update_days" => &["update_days"],
                "lang" => &["language", "legacy_alias"],
                _ => &[],
            };
            let target = writes.entry(file.into()).or_insert_with(|| {
                existing.unwrap_or_else(|| {
                    if file == "process-details.json" {
                        json!(ProcessDetailsSettings::default())
                    } else {
                        candidate.clone()
                    }
                })
            });
            for field in fields {
                if let Some(value) = candidate.get(*field) {
                    target[*field] = value.clone();
                }
            }
            if key == "refresh_ms" {
                // Keep the existing details repaint preference usable, while the independently
                // saved data choice above now also reaches the actual service publisher.
                if let Ok(existing) = ProcessDetailsSettings::load(root) {
                    let details = writes
                        .entry("process-details.json".into())
                        .or_insert_with(|| json!(existing));
                    details["refresh_ms"] = candidate["refresh_ms"].clone();
                }
            }
            if key == "sort_col"
                && (candidate.get("sort").is_none() || candidate.get("history_sort").is_none())
            {
                statuses.insert(
                    key.clone(),
                    l10n::format(
                        "ui.partially_applied_not_applied_category_connection_unknown_column_has_no_native_equivalen",
                        &[
                            file,
                            if candidate.get("sort").is_none() {
                                l10n::text("ui.real_time_sort")
                            } else {
                                ""
                            },
                            if candidate.get("history_sort").is_none() {
                                l10n::text("ui.history_sort")
                            } else {
                                ""
                            },
                        ],
                    ),
                );
                continue;
            }
            let detail = if key == "color_mode" {
                l10n::text("ui.shared_theme_for_details_and_ranking")
            } else if key == "refresh_ms" {
                l10n::text(
                    "ui.data_completion_period_in_milliseconds_saved_pending_collector_service_confirmation_lega",
                )
            } else if key == "win_w" || key == "win_h" {
                l10n::text(
                    "ui.legacy_physical_pixels_converted_to_outer_dips_using_fixed_preview_destination_dpi",
                )
            } else if file == "geolocation-settings.json" || file == "language-settings.json" {
                l10n::text("ui.saved_for_next_application_start_import_performs_no_network_work")
            } else {
                ""
            };
            statuses.insert(key.clone(), l10n::format("ui.applied_2", &[file, detail]));
        }
        Ok(Plan { writes, statuses })
    }
}
fn bounded(value: &Value, min: u64, max: u64) -> io::Result<u64> {
    value
        .as_u64()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| invalid(format!("expected integer {min}..{max}")))
}
fn window_size(value: &Value, dpi: Option<u32>, width: bool) -> io::Result<i32> {
    let dpi = dpi
        .filter(|dpi| (96..=768).contains(dpi))
        .ok_or_else(|| invalid("destination window DPI unavailable; physical size retained"))?;
    let pixels = bounded(value, 1, 32000)?;
    let dips = pixels * 96 / u64::from(dpi);
    if !(if width { 640..=4000 } else { 360..=2400 }).contains(&dips) {
        return Err(invalid("converted window size outside native range"));
    }
    i32::try_from(dips).map_err(io::Error::other)
}
fn boolean(value: &Value) -> io::Result<bool> {
    value.as_bool().ok_or_else(|| invalid("expected boolean"))
}
fn sort_columns(value: &Value) -> io::Result<(Option<ProcessSort>, Option<ProcessSort>)> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or_else(|| invalid("expected two sort columns"))?;
    let live = match a[0].as_u64() {
        Some(1) => Some(ProcessSort::Name),
        Some(3) => Some(ProcessSort::Download),
        Some(4) => Some(ProcessSort::Upload),
        _ => None,
    };
    let hist = match a[1].as_u64() {
        Some(1) => Some(ProcessSort::Name),
        Some(3) => Some(ProcessSort::DownloadTotal),
        Some(4) => Some(ProcessSort::UploadTotal),
        Some(5) => Some(ProcessSort::Download),
        Some(6) => Some(ProcessSort::Upload),
        _ => None,
    };
    Ok((live, hist))
}
fn sort_directions(value: &Value) -> io::Result<(bool, bool)> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 2)
        .ok_or_else(|| invalid("expected two sort directions"))?;
    Ok((boolean(&a[0])?, boolean(&a[1])?))
}
fn write_json(path: &Path, value: &Value) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut created = false;
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        created = true;
        file.write_all(&serde_json::to_vec_pretty(value)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(temporary);
    }
    result.map_err(|e| at(path, e))
}
