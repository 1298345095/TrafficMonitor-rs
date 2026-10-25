//! Metadata-only adapter for the shell roots and monitor interfaces actually used by this view.
use super::{DpiContext, HWND, PCWSTR, failure, rect, w};
use crate::taskbar_target::{TaskbarTarget, TaskbarTargetPreference};
use windows::Win32::{
    Graphics::Gdi::{
        DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICEW,
        EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFOEXW,
        MonitorFromWindow,
    },
    UI::{
        HiDpi::GetWindowDpiAwarenessContext,
        WindowsAndMessaging::{
            EDD_GET_DEVICE_INTERFACE_NAME, FindWindowExW, FindWindowW, GetClassNameW, GetParent,
            IsWindowVisible,
        },
    },
};

/// One primary fallback plus the currently selectable secondary device instances.
pub struct TaskbarTargets {
    primary: HWND,
    primary_device: Option<TaskbarTarget>,
    secondary: Vec<(TaskbarTarget, HWND)>,
    active_devices: Vec<String>,
}
impl TaskbarTargets {
    #[must_use]
    pub fn primary_device(&self) -> Option<&TaskbarTarget> {
        self.primary_device.as_ref()
    }
    #[must_use]
    pub fn choices(&self) -> Vec<TaskbarTarget> {
        self.secondary
            .iter()
            .map(|(target, _)| target.clone())
            .collect()
    }
    #[must_use]
    pub fn root_for(&self, requested: &TaskbarTargetPreference) -> HWND {
        if matches!((requested,&self.primary_device),(TaskbarTargetPreference::Device(requested),Some(primary)) if requested.eq_ignore_ascii_case(&primary.device))
        {
            return self.primary;
        }
        requested
            .secondary_index(&self.choices())
            .map_or(self.primary, |index| self.secondary[index].1)
    }

    pub(super) fn root_for_existing(
        &self,
        requested: &TaskbarTargetPreference,
        previous: Option<(&TaskbarTarget, HWND)>,
    ) -> HWND {
        let resolved = self.root_for(requested);
        let (TaskbarTargetPreference::Device(device), Some((known, root))) = (requested, previous)
        else {
            return resolved;
        };
        if resolved == self.primary
            && !self
                .primary_device
                .as_ref()
                .is_some_and(|primary| primary.device.eq_ignore_ascii_case(device))
            && known.device.eq_ignore_ascii_case(device)
            && self
                .active_devices
                .iter()
                .any(|active| active.eq_ignore_ascii_case(device))
            && self
                .secondary
                .iter()
                .any(|(target, candidate)| *candidate == root && target.device.is_empty())
        {
            root
        } else {
            resolved
        }
    }
}

/// Read current roots each time, so same-count replacements and display renumbering are observed.
/// # Errors
/// Reports a missing primary root; secondary roots without an unambiguous identity are unavailable.
pub fn discover_targets() -> Result<TaskbarTargets, String> {
    // SAFETY: calls read only current-desktop window and monitor metadata into owned buffers.
    unsafe {
        let primary = FindWindowW(w!("Shell_TrayWnd"), None)
            .map_err(|error| failure("find primary taskbar", error))?;
        let primary_device = monitor_identity(primary);
        let mut secondary = Vec::new();
        let mut next = FindWindowExW(None, None, w!("Shell_SecondaryTrayWnd"), None).ok();
        while let Some(root) = next {
            let _context = DpiContext::enter(GetWindowDpiAwarenessContext(root))?;
            let bounds = rect(root)?;
            let mut target = IsWindowVisible(root)
                .as_bool()
                .then(|| monitor_identity(root))
                .flatten()
                .unwrap_or_else(|| TaskbarTarget {
                    device: String::new(),
                    label: String::new(),
                });
            if primary_device
                .as_ref()
                .is_some_and(|primary| primary.device.eq_ignore_ascii_case(&target.device))
            {
                target.device.clear();
            }
            secondary.push((target, root, (bounds.left, bounds.top)));
            next = FindWindowExW(None, Some(root), w!("Shell_SecondaryTrayWnd"), None).ok();
        }
        secondary.sort_by_key(|(_, _, position)| *position);
        Ok(TaskbarTargets {
            primary,
            primary_device,
            secondary: secondary
                .into_iter()
                .map(|(target, root, _)| (target, root))
                .collect(),
            active_devices: active_devices(),
        })
    }
}

pub(super) fn monitor_identity(root: HWND) -> Option<TaskbarTarget> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = u32::try_from(std::mem::size_of::<MONITORINFOEXW>()).ok()?;
    // SAFETY: MONITORINFOEXW extends MONITORINFO and cbSize advertises the full output buffer.
    unsafe {
        GetMonitorInfoW(
            MonitorFromWindow(root, MONITOR_DEFAULTTONULL),
            (&raw mut info).cast(),
        )
    }
    .ok()
    .ok()?;
    let mut identities = device_identities(&info.szDevice);
    (identities.len() == 1).then(|| identities.remove(0))
}

fn active_devices() -> Vec<String> {
    let mut result = Vec::new();
    let mut index = 0;
    loop {
        let mut adapter = DISPLAY_DEVICEW {
            cb: u32::try_from(std::mem::size_of::<DISPLAY_DEVICEW>()).unwrap(),
            ..Default::default()
        };
        // SAFETY: enumerate adapter metadata into an initialized local SDK buffer.
        if !unsafe { EnumDisplayDevicesW(None, index, &raw mut adapter, 0) }.as_bool() {
            break;
        }
        if adapter.StateFlags.0 & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP.0 != 0 {
            result.extend(
                device_identities(&adapter.DeviceName)
                    .into_iter()
                    .map(|target| target.device),
            );
        }
        index += 1;
    }
    result
}

fn device_identities(adapter: &[u16]) -> Vec<TaskbarTarget> {
    let mut identities = Vec::new();
    let mut index = 0;
    loop {
        let mut device = DISPLAY_DEVICEW {
            cb: u32::try_from(std::mem::size_of::<DISPLAY_DEVICEW>()).unwrap(),
            ..Default::default()
        };
        // SAFETY: szDevice is the adapter name returned by GetMonitorInfoW; output is stack-owned.
        if !unsafe {
            EnumDisplayDevicesW(
                PCWSTR(adapter.as_ptr()),
                index,
                &raw mut device,
                EDD_GET_DEVICE_INTERFACE_NAME,
            )
        }
        .as_bool()
        {
            break;
        }
        if device.StateFlags.0 & DISPLAY_DEVICE_ACTIVE.0 != 0 {
            let device_id = utf16(&device.DeviceID);
            if !device_id.is_empty() {
                identities.push(TaskbarTarget {
                    device: device_id,
                    label: format!("{} — {}", utf16(adapter), utf16(&device.DeviceString)),
                });
            }
        }
        index += 1;
    }
    identities
}

fn utf16(value: &[u16]) -> String {
    String::from_utf16_lossy(&value[..value.iter().position(|v| *v == 0).unwrap_or(value.len())])
}

pub(super) fn is_primary(root: HWND) -> bool {
    // SAFETY: borrowed handle metadata only.
    unsafe { FindWindowW(w!("Shell_TrayWnd"), None).ok() == Some(root) }
}
pub(super) fn root_is_current(root: HWND) -> bool {
    if is_primary(root) {
        return true;
    }
    let mut name = [0_u16; 128];
    // SAFETY: top-level secondary root must still be in the current desktop's known-class list.
    unsafe {
        let length = GetClassNameW(root, &mut name);
        if utf16(&name[..usize::try_from(length).unwrap_or(0)]) != "Shell_SecondaryTrayWnd"
            || GetParent(root).is_ok()
        {
            return false;
        }
        let mut next = FindWindowExW(None, None, w!("Shell_SecondaryTrayWnd"), None).ok();
        while let Some(candidate) = next {
            if candidate == root {
                return true;
            }
            next = FindWindowExW(None, Some(candidate), w!("Shell_SecondaryTrayWnd"), None).ok();
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_count_replacement_and_primary_reassignment_keep_the_requested_device() {
        // These scalar fixture handles are only compared, never passed to Win32.
        let primary = HWND(std::ptr::without_provenance_mut(1));
        let second = HWND(std::ptr::without_provenance_mut(2));
        let replacement = HWND(std::ptr::without_provenance_mut(3));
        let target = |device: &str| TaskbarTarget {
            device: device.into(),
            label: device.into(),
        };
        let requested = TaskbarTargetPreference::Device("A".into());
        let mut inventory = TaskbarTargets {
            primary,
            primary_device: Some(target("P")),
            secondary: vec![(target("A"), second)],
            active_devices: vec!["P".into(), "A".into()],
        };
        assert_eq!(inventory.root_for(&requested), second);
        inventory.secondary = vec![(target("B"), replacement)];
        assert_eq!(inventory.root_for(&requested), primary);
        inventory.primary_device = Some(target("A"));
        assert_eq!(inventory.root_for(&requested), primary);
        inventory.primary_device = Some(target("B"));
        inventory.secondary = vec![(target("A"), replacement)];
        assert_eq!(inventory.root_for(&requested), replacement);
        assert_eq!(requested, TaskbarTargetPreference::Device("A".into()));
    }

    #[test]
    fn selected_connected_device_keeps_its_proven_hidden_root_but_removed_device_falls_back() {
        let primary = HWND(std::ptr::without_provenance_mut(1));
        let hidden = HWND(std::ptr::without_provenance_mut(2));
        let selected = TaskbarTarget {
            device: "A".into(),
            label: "A".into(),
        };
        let requested = TaskbarTargetPreference::Device("A".into());
        let mut inventory = TaskbarTargets {
            primary,
            primary_device: None,
            secondary: vec![(
                TaskbarTarget {
                    device: String::new(),
                    label: String::new(),
                },
                hidden,
            )],
            active_devices: vec!["A".into()],
        };
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, hidden))),
            hidden
        );
        inventory.primary_device = Some(selected.clone());
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, hidden))),
            primary
        );
        inventory.primary_device = None;
        assert_eq!(inventory.root_for_existing(&requested, None), primary);
        inventory.active_devices.clear();
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, hidden))),
            primary
        );
    }
}
