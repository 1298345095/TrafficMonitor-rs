//! One requested taskbar target, kept distinct from the effective primary fallback.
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
}

/// Monitor metadata for one taskbar. An empty device preserves an unavailable ordinal slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskbarTarget {
    pub device: String,
    pub label: String,
}

impl TaskbarTargetPreference {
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
        if matches!(self, Self::Device(device) if device.is_empty() || device.contains('\0')) {
            return Err("invalid taskbar monitor device interface".into());
        }
        Ok(())
    }
}
