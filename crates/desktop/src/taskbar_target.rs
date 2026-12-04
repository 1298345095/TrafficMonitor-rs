//! Requested taskbar displays, kept distinct from the temporary primary fallback.
use serde::{Deserialize, Serialize};

/// A monitor interface identifies a device instance, independently of its display number.
/// Old ordinals are bound once against the current ordered secondary taskbars; an absent
/// ordinal stays unavailable until the user chooses again or explicitly reimports it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarTargetPreference {
    #[default]
    Primary,
    Device(String),
    LegacySecondary(u32),
    LegacyUnavailable(u32),
    Selected {
        primary: bool,
        devices: Vec<String>,
    },
}

/// Monitor metadata for one taskbar. An empty device preserves an unavailable ordinal slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarTarget {
    pub device: String,
    pub label: String,
}

impl TaskbarTargetPreference {
    /// Expand a selection; legacy single-target settings remain valid.
    #[must_use]
    pub fn targets(&self) -> Vec<Self> {
        if let Self::Selected { primary, devices } = self {
            let mut targets = Vec::new();
            if *primary {
                targets.push(Self::Primary);
            }
            targets.extend(devices.iter().cloned().map(Self::Device));
            targets
        } else {
            vec![self.clone()]
        }
    }

    #[must_use]
    pub fn includes(&self, target: &Self) -> bool {
        self.targets()
            .iter()
            .any(|selected| selected.same_target(target))
    }

    /// Change one checkbox without discarding disconnected device selections.
    #[must_use]
    pub fn with_checked(&self, target: &Self, checked: bool) -> Self {
        let mut targets = self.targets();
        targets.retain(|selected| !selected.same_target(target));
        if checked {
            targets.push(target.clone());
        }
        let primary = targets.contains(&Self::Primary);
        let mut devices: Vec<_> = targets
            .into_iter()
            .filter_map(|target| {
                if let Self::Device(device) = target {
                    Some(device)
                } else {
                    None
                }
            })
            .collect();
        devices.sort_by_key(|device| device.to_ascii_lowercase());
        Self::Selected { primary, devices }
    }

    /// Windows device interface names are case-insensitive; persisted spelling is retained.
    #[must_use]
    pub fn same_target(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Device(a), Self::Device(b)) => a.eq_ignore_ascii_case(b),
            _ => self == other,
        }
    }

    /// A missing or ambiguous device always means effective primary, never another secondary.
    #[must_use]
    pub fn secondary_index(&self, targets: &[TaskbarTarget]) -> Option<usize> {
        let Self::Device(device) = self else {
            return None;
        };
        if device.is_empty() {
            return None;
        }
        let mut matches = targets
            .iter()
            .enumerate()
            .filter(|(_, target)| target.device.eq_ignore_ascii_case(device));
        let (index, _) = matches.next()?;
        matches.next().is_none().then_some(index)
    }

    /// Converts a legacy ordinal to a device exactly once. No clamping or later rebinding.
    #[must_use]
    pub fn bind_legacy(&self, targets: &[TaskbarTarget]) -> Self {
        let Self::LegacySecondary(index) = self else {
            return self.clone();
        };
        usize::try_from(*index)
            .ok()
            .and_then(|index| targets.get(index))
            .map_or_else(
                || Self::LegacyUnavailable(*index),
                |target| {
                    let bound = Self::Device(target.device.clone());
                    if bound.secondary_index(targets).is_some() {
                        bound
                    } else {
                        Self::LegacyUnavailable(*index)
                    }
                },
            )
    }

    /// # Errors
    /// Rejects empty/NUL device identities from damaged settings.
    pub fn validate(&self) -> Result<(), String> {
        let targets = self.targets();
        if targets.is_empty() {
            return Err(crate::localization::text("ui.select_at_least_one_taskbar_display").into());
        }
        for (index, target) in targets.iter().enumerate() {
            if matches!(target, Self::Device(device) if device.is_empty() || device.contains('\0'))
            {
                return Err("invalid taskbar monitor device interface".into());
            }
            if targets[..index]
                .iter()
                .any(|previous| previous.same_target(target))
            {
                return Err("duplicate taskbar monitor device interface".into());
            }
        }
        Ok(())
    }
}

/// Builds display choices while retaining a missing or explicitly selected primary device.
#[must_use]
pub fn choice_labels(
    targets: &[TaskbarTarget],
    primary: Option<&TaskbarTarget>,
    requested: &TaskbarTargetPreference,
) -> Vec<(TaskbarTargetPreference, String)> {
    use crate::localization::text;
    let mut choices = vec![(
        TaskbarTargetPreference::Primary,
        text("ui.primary_display").into(),
    )];
    if let Some((primary, preference)) = primary.and_then(|primary| {
        requested
            .targets()
            .into_iter()
            .find(|target| {
                target.same_target(&TaskbarTargetPreference::Device(primary.device.clone()))
            })
            .map(|preference| (primary, preference))
    }) {
        choices.push((
            preference,
            format!("{} — {}", text("ui.primary_display"), primary.label),
        ));
    }
    for (index, target) in targets.iter().enumerate() {
        let preference = TaskbarTargetPreference::Device(target.device.clone());
        if preference.secondary_index(targets).is_some() {
            choices.push((
                preference,
                format!(
                    "{} {} — {}",
                    text("ui.secondary_display"),
                    index + 1,
                    target.label
                ),
            ));
        }
    }
    for (index, requested) in requested.targets().into_iter().enumerate() {
        if !choices
            .iter()
            .any(|(candidate, _)| candidate.same_target(&requested))
        {
            let label = match &requested {
                TaskbarTargetPreference::Device(_) => crate::localization::format(
                    "ui.taskbar_display_disconnected",
                    &[&(index + 1).to_string()],
                ),
                _ => {
                    text("ui.selected_display_unavailable_using_primary_selection_retained").into()
                }
            };
            choices.push((requested, label));
        }
    }
    choices
}
