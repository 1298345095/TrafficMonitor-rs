//! Metadata-only adapter for the shell roots and monitor interfaces actually used by this view.
use super::{DpiContext, HWND, PCWSTR, failure, rect, w};
use crate::taskbar_target::{TaskbarTarget, TaskbarTargetPreference};
use windows::Win32::{
    Graphics::Gdi::{
        DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE,
        DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITOR_DEFAULTTONULL,
        MONITORINFOEXW, MonitorFromWindow,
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
    // Only adapters with one active monitor interface contribute a proved role; true is primary.
    active_devices: Vec<(String, bool)>,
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
    /// Resolve connected selections once per root; use primary only when none remain.
    #[must_use]
    pub fn selected_roots(
        &self,
        requested: &TaskbarTargetPreference,
        previous: &[super::TaskbarDisplay],
    ) -> Vec<HWND> {
        let mut roots = Vec::new();
        for target in requested.targets() {
            let existing = previous.iter().find(|view| view.target_device.as_ref().is_some_and(|known| matches!(&target, TaskbarTargetPreference::Device(device) if device.eq_ignore_ascii_case(&known.device))));
            let root = existing.map_or_else(
                || self.root_for(&target),
                |view| view.resolve_root(self, &target),
            );
            let connected = match &target {
                TaskbarTargetPreference::Primary => true,
                TaskbarTargetPreference::Device(device) => {
                    root != self.primary
                        || self
                            .primary_device
                            .as_ref()
                            .is_some_and(|primary| primary.device.eq_ignore_ascii_case(device))
                }
                _ => false,
            };
            if connected && !roots.contains(&root) {
                roots.push(root);
            }
        }
        if roots.is_empty() {
            roots.push(self.primary);
        }
        roots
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
        let mut roles = self
            .active_devices
            .iter()
            .filter(|(active, _)| active.eq_ignore_ascii_case(device));
        let secondary_role = matches!(roles.next(), Some((_, false))) && roles.next().is_none();
        let primary_count = self
            .active_devices
            .iter()
            .filter(|(_, primary)| *primary)
            .count();
        if resolved == self.primary
            && !self
                .primary_device
                .as_ref()
                .is_some_and(|primary| primary.device.eq_ignore_ascii_case(device))
            && known.device.eq_ignore_ascii_case(device)
            && secondary_role
            && primary_count == 1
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

fn active_devices() -> Vec<(String, bool)> {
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
            let mut identities = device_identities(&adapter.DeviceName);
            if identities.len() == 1 {
                result.push((
                    identities.remove(0).device,
                    adapter.StateFlags.0 & DISPLAY_DEVICE_PRIMARY_DEVICE.0 != 0,
                ));
            }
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
    fn three_screen_selection_deduplicates_primary_and_only_falls_back_when_all_are_missing() {
        let root = |value| HWND(std::ptr::without_provenance_mut(value));
        let target = |device: &str| TaskbarTarget {
            device: device.into(),
            label: device.into(),
        };
        let mut inventory = TaskbarTargets {
            primary: root(1),
            primary_device: Some(target("P")),
            secondary: vec![(target("A"), root(2)), (target("B"), root(3))],
            active_devices: vec![],
        };
        let all = TaskbarTargetPreference::Selected {
            primary: true,
            devices: vec!["P".into(), "A".into(), "B".into()],
        };
        assert_eq!(
            inventory.selected_roots(&all, &[]),
            vec![root(1), root(2), root(3)]
        );
        let secondary = TaskbarTargetPreference::Selected {
            primary: false,
            devices: vec!["A".into(), "B".into()],
        };
        inventory.secondary.remove(0);
        assert_eq!(inventory.selected_roots(&secondary, &[]), vec![root(3)]);
        inventory.secondary.clear();
        assert_eq!(inventory.selected_roots(&secondary, &[]), vec![root(1)]);
        inventory.secondary = vec![(target("B"), root(4)), (target("A"), root(5))];
        assert_eq!(
            inventory.selected_roots(&secondary, &[]),
            vec![root(5), root(4)]
        );
        assert_eq!(secondary.targets().len(), 2);
    }

    unsafe extern "system" fn resolver_fixture_proc(
        hwnd: HWND,
        message: u32,
        wp: windows::Win32::Foundation::WPARAM,
        lp: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: forwards OS-supplied scalar arguments for private-desktop fixture windows.
        unsafe { super::super::DefWindowProcW(hwnd, message, wp, lp) }
    }

    #[allow(
        clippy::too_many_lines,
        reason = "keep private desktop creation, real lease witness, DPI mismatch and resource disposal in one fixture scope"
    )]
    fn resolver_in_different_caller_context(native: bool) {
        use super::super::{
            Axis, ClassicLease, Reservation, TaskbarFont, create_font, measure,
            native_lease::NativeLease, pid, set_rect, view_state,
        };
        use crate::{display_settings::DisplaySettings, taskbar::TaskbarDisplay};
        use windows::Win32::{
            Foundation::HINSTANCE,
            System::{
                LibraryLoader::GetModuleHandleW,
                StationsAndDesktops::{
                    CloseDesktop, CreateDesktopW, DESKTOP_CONTROL_FLAGS, SetThreadDesktop,
                },
            },
            UI::{
                HiDpi::{
                    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                    DPI_AWARENESS_CONTEXT_UNAWARE, GetDpiForWindow, GetThreadDpiAwarenessContext,
                    SetThreadDpiAwarenessContext,
                },
                WindowsAndMessaging::{
                    CreateWindowExW, DestroyWindow, RegisterClassW, WINDOW_EX_STYLE, WNDCLASSW,
                    WS_CHILD, WS_POPUP, WS_VISIBLE,
                },
            },
        };
        struct ResolverHost {
            desktop: windows::Win32::System::StationsAndDesktops::HDESK,
            primary: Option<HWND>,
            root: Option<HWND>,
        }
        impl Drop for ResolverHost {
            fn drop(&mut self) {
                // SAFETY: these handles belong only to this isolated child-process fixture.
                // Dispose windows before releasing its desktop handle, including on panic.
                unsafe {
                    if let Some(root) = self.root {
                        let _ = DestroyWindow(root);
                    }
                    if let Some(primary) = self.primary {
                        let _ = DestroyWindow(primary);
                    }
                    let _ = CloseDesktop(self.desktop);
                }
            }
        }
        if std::env::var_os("TM_TASKBAR_RESOLVER_FIXTURE_CHILD").is_none() {
            let current = std::thread::current();
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    current.name().unwrap(),
                    "--nocapture",
                    "--test-threads=1",
                ])
                .env("TM_TASKBAR_RESOLVER_FIXTURE_CHILD", "1")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        // SAFETY: every HWND below is created on a new invisible desktop. No SwitchDesktop,
        // user input, display topology edit or input-desktop window is involved.
        unsafe {
            let name = super::super::wide(&format!(
                "TrafficMonitorRs.ResolverDpi.{}",
                std::process::id()
            ));
            let desktop = CreateDesktopW(
                PCWSTR(name.as_ptr()),
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                0x01ff,
                None,
            )
            .unwrap();
            let mut host = ResolverHost {
                desktop,
                primary: None,
                root: None,
            };
            SetThreadDesktop(desktop).unwrap();
            let _creation_context =
                super::super::DpiContext::enter(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)
                    .unwrap();
            let instance = HINSTANCE(GetModuleHandleW(None).unwrap().0);
            for class in [
                w!("Shell_TrayWnd"),
                w!("Shell_SecondaryTrayWnd"),
                w!("ReBarWindow32"),
                w!("MSTaskSwWClass"),
                w!("MSTaskListWClass"),
                w!("Windows.UI.Composition.DesktopWindowContentBridge"),
            ] {
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(resolver_fixture_proc),
                    hInstance: instance,
                    lpszClassName: class,
                    ..Default::default()
                });
            }
            let primary = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_TrayWnd"),
                None,
                WS_POPUP | WS_VISIBLE,
                100,
                200,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .unwrap();
            host.primary = Some(primary);
            let root = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("Shell_SecondaryTrayWnd"),
                None,
                WS_POPUP | WS_VISIBLE,
                100,
                200,
                1000,
                60,
                None,
                None,
                Some(instance),
                None,
            )
            .unwrap();
            host.root = Some(root);
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("ReBarWindow32"),
                None,
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                1000,
                60,
                Some(root),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            let buttons = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("MSTaskSwWClass"),
                None,
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                1000,
                60,
                Some(parent),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            if native {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("MSTaskListWClass"),
                    None,
                    WS_CHILD,
                    0,
                    0,
                    1000,
                    60,
                    Some(buttons),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    w!("Windows.UI.Composition.DesktopWindowContentBridge"),
                    None,
                    WS_CHILD | WS_VISIBLE,
                    0,
                    0,
                    1000,
                    60,
                    Some(root),
                    None,
                    Some(instance),
                    None,
                )
                .unwrap();
            }
            // This is an already-attached resolver fixture. A regular owned child supplies the
            // real live state witness; the resolver does not depend on the graphics backend.
            // Integration tests cover the public composition attachment path.
            let native_lease = native.then(|| NativeLease::discover(root).unwrap().unwrap());
            let view_parent = if native { root } else { parent };
            let dpi_context = GetWindowDpiAwarenessContext(view_parent);
            let dpi = GetDpiForWindow(view_parent);
            let font_spec = TaskbarFont::default();
            let font = create_font(&font_spec).unwrap();
            let content = DisplaySettings::default().content(None);
            let layout = measure(&font.0, dpi, &content, Axis::Horizontal, 60).unwrap();
            let state = view_state(primary, font, font_spec, content, layout);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WS_CHILD | WS_VISIBLE,
                900,
                0,
                100,
                60,
                Some(view_parent),
                None,
                Some(instance),
                None,
            )
            .unwrap();
            windows::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                window,
                windows::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                (&raw const *state) as isize,
            );
            let reservation = if let Some(lease) = native_lease {
                // Metadata-only resolver fixture; real XAML reservation is exercised separately.
                Reservation::Native(lease)
            } else {
                let original_buttons = rect(buttons).unwrap();
                let parent_rect = rect(parent).unwrap();
                let reserved_buttons =
                    Axis::Horizontal.with_end(original_buttons, original_buttons.right - 100);
                set_rect(buttons, parent, reserved_buttons).unwrap();
                Reservation::Classic(ClassicLease {
                    buttons,
                    parent_rect,
                    original_buttons,
                    reserved_buttons,
                    reservation_active: true,
                    trailing_inset: 0,
                    axis: Axis::Horizontal,
                })
            };
            let selected = TaskbarTarget {
                device: "fixture-secondary".into(),
                label: "secondary".into(),
            };
            let display = TaskbarDisplay {
                window,
                ranking_area: None,
                state,
                root,
                parent: view_parent,
                host_pid: pid(root),
                reservation,
                dpi_context,
                dpi,
                target_device: Some(selected.clone()),
            };
            // Controlled external topology isolates the coordinate proof from physical
            // second-monitor availability. Both host leases and ownership reads are real Win32.
            let inventory = TaskbarTargets {
                primary,
                primary_device: Some(TaskbarTarget {
                    device: "fixture-primary".into(),
                    label: "primary".into(),
                }),
                secondary: vec![(
                    TaskbarTarget {
                        device: String::new(),
                        label: String::new(),
                    },
                    root,
                )],
                active_devices: vec![
                    ("fixture-primary".into(), true),
                    (selected.device.clone(), false),
                ],
            };
            let requested = TaskbarTargetPreference::Device(selected.device);
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
            let caller = GetThreadDpiAwarenessContext();
            assert!(
                !AreDpiAwarenessContextsEqual(caller, GetWindowDpiAwarenessContext(root)).as_bool()
            );
            eprintln!(
                "private_resolver_fixture=true; native={native}; host_dpi={}",
                GetDpiForWindow(root)
            );
            assert_eq!(display.resolve_root(&inventory, &requested), root);
            assert!(
                AreDpiAwarenessContextsEqual(caller, GetThreadDpiAwarenessContext()).as_bool(),
                "resolver must restore the caller's DPI context"
            );
            display.detach().unwrap();
        }
    }

    #[test]
    fn classic_resolver_retains_the_host_in_a_different_caller_dpi_context() {
        resolver_in_different_caller_context(false);
    }

    #[test]
    fn native_resolver_retains_the_host_in_a_different_caller_dpi_context() {
        resolver_in_different_caller_context(true);
    }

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
            active_devices: vec![("P".into(), true), ("A".into(), false)],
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
            active_devices: vec![("P".into(), true), ("A".into(), false)],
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

    #[test]
    fn unmapped_root_does_not_override_primary_reassignment_or_unknown_device_role() {
        let primary = HWND(std::ptr::without_provenance_mut(1));
        let old_secondary = HWND(std::ptr::without_provenance_mut(2));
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
                old_secondary,
            )],
            active_devices: vec![("A".into(), true), ("P".into(), false)],
        };
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, old_secondary))),
            primary,
            "missing root mapping must not hide the selected device's current primary role"
        );
        inventory.active_devices = vec![("A".into(), false)];
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, old_secondary))),
            primary,
            "without an unambiguous current primary role, presence alone is insufficient"
        );
        inventory.active_devices =
            vec![("P".into(), true), ("A".into(), false), ("A".into(), true)];
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, old_secondary))),
            primary
        );
        inventory.active_devices = vec![("P".into(), true), ("A".into(), false)];
        assert_eq!(
            inventory.root_for_existing(&requested, Some((&selected, old_secondary))),
            old_secondary,
            "a known connected secondary role still permits the proved temporarily hidden host"
        );
    }
}
