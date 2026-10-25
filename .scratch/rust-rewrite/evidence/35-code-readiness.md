# 35: one selected taskbar — code candidate, physical acceptance pending

2026-10-25. Isolated author branch `codex/ticket35-secondary-taskbar`, created at canonical `1204b5c5f66dcae67eaabbfcc0c97bb2cf76a8d9`. Fixed original remains `930f17533d6098989ebad62f210aa97d75ef174b`. The read-only source preparation is `E:/RIIR/TrafficMonitor-rs-notes/ticket35-36-source-preparation-20261025.md`, SHA256 `DA7F8259BD245ADB8BD91458261A5730613F2B19C8E0A63CD4947CE523A50616` (rechecked). This is code-readiness evidence, not a claim that 33/34/35 or any of 35's six acceptance checkboxes is complete. 36 is outside this change.

## Behavior implemented

The existing native display-settings surface now has one primary/secondary target combo, applied with the existing save action. Native persistence stores an optional taskbar target alongside the other display preferences. The controller resolves the requested target on each reconciliation, so same-count host replacement and display renumbering are observed. Existing content, ranking, fonts, graph history, actions and recovery remain shared.

The saved request and effective fallback are separate. A device missing from the current taskbar inventory, an ambiguous device interface, or an unusable monitor identity yields the primary root. The saved device is retained, a missing selection remains visible in the combo, and another secondary inheriting its display number cannot become the selected device. Reappearance of the same device instance resolves back to it. A selected device that becomes primary remains identified as available on primary; its saved device request stays distinct from the preference to follow primary. Explicitly selecting primary saves primary. The old reservation is cleaned up before a new selected-root view is allocated; attachment failure leaves the old strip released for a later retry.

`NativeLease` now accepts an explicitly selected `Shell_TrayWnd` or top-level `Shell_SecondaryTrayWnd`, preserving primary-root lookup identity, the selected root class, same-process/process-birth checks, bridge ancestry, exclusive occupancy, exact geometry and the owned state-bearing child witness. The native path still requires a horizontal full-root bridge, and classic takes precedence when its real task-list surface is visible. DPI changes rebuild in the target root's awareness context; cleanup uses unchanged host identity and exact lease geometry before restoring. No vertical/autohide expansion or floating fallback was added.

## Device identity and dependency decision

The existing locked Microsoft `windows = 0.62.2` binding already supplies monitor/window enumeration and metadata APIs on the supported Windows 10/11 x64 baseline; no dependency was added. Its local crate metadata declares Rust 1.82 (within this repository's 1.85 requirement) and `MIT OR Apache-2.0`. Context7 was consulted first, then the exact official [EnumDisplayDevicesW documentation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumdisplaydevicesw) confirmed that `EDD_GET_DEVICE_INTERFACE_NAME` returns the OS-registered per-monitor `GUID_DEVINTERFACE_MONITOR` interface in `DeviceID`. `MONITORINFOEXW.szDevice` is used only to query that monitor interface, not as persisted identity.

This uses the supported SDK for enumeration and a small taskbar-specific adapter for the policy the SDK cannot provide: joining a selected shell root to one monitor interface, retaining the user's request, and selecting primary fallback. A general monitor framework would not supply Explorer lease or legacy-import semantics. Handles and display ordinals are never saved as native device identities. Interface identities are device-instance identities; a driver/port change that produces a different instance can require reselection and safely falls back primary. Cloned/ambiguous or unidentified roots are not offered as interchangeable choices. Unidentified entries retain their ordering slots so old ordinals are not shifted onto another device.

## Legacy settings

Both `show_taskbar_wnd_in_secondary_display` and `secondary_display_index` now participate in explicit import and confirmed retained-snapshot promotion. Source bytes and unknown keys remain retained. Promotion never rereads the original file and never overrides an explicit native target. Existing Preserve/Replace reimport behavior protects later native choices.

An old secondary ordinal is explicitly pending until the controller can bind it once against the current ordered taskbar candidates. A valid entry becomes a device-interface request. An absent/ambiguous entry becomes a retained unavailable legacy request with effective primary; it cannot later bind to a different device merely because another display appears. The user can select a current target or explicitly reimport to make a new choice. This deliberately does not copy the original's out-of-range clamp to another remaining secondary.

## Verification boundary

External author logs are under `E:/RIIR/TrafficMonitor-rs-notes/ticket35-*.log`, outside disposable target output. Builds use the exclusively assigned `build-ticket20-target`, `CARGO_INCREMENTAL=1`, and two build jobs. The first persistence test failed against the old implementation because save/reopen dropped the target field; it passed after implementation. New selected-root and native-combo public fixture seams and import APIs also have retained RED/GREEN logs.

Focused suites cover persistence/reopen, exact device identity through renumbering/loss/reappearance, duplicate/unidentified devices, one-time legacy binding without clamping, retained import and Preserve/Replace, source preservation, unavailable combo selection, old-strip release, attachment-failure retry, negative origins, classic/native selected roots, ranking geometry, paint/hit actions and existing host reconstruction/cleanup. A private non-input desktop creates roots with different window awareness contexts and verifies that the owned view follows its selected root. Memory-bitmap rendering at simulated 96/144/192 DPI checks increasing text size and paired process-row halves. A test initially mixed virtualized and physical rectangles across window contexts; its comparison now enters the same target context as production geometry reads.

Accepted canonical `a47344389ff2e38a055ad7612166f4239af5464d` was merged cleanly as `ac3b76c4b526266a19b11eece6c384c6f43f045f`, retaining its exact same-host-PID zero-by-zero `TrayDummySearchControl` exception without changing `NativeLease::exclusive`. Post-merge author gates passed:

| Gate | Result | External log |
| --- | --- | --- |
| Eight focused integration suites | 88 passed, 0 failed, 0 ignored (including 37 taskbar private-desktop checks) | `ticket35-focused-final.log` |
| Pure selected-root topology model | 1 passed, 0 failed; 103 unrelated library tests filtered | `ticket35-topology-final.log` |
| `cargo clippy --all-targets -- -D warnings` | exit 0 | `ticket35-clippy-final.log` |
| `cargo fmt --all -- --check` | exit 0 | `ticket35-fmt-final.log` |
| `git diff --check` | exit 0 | author worktree |

The final clean source commit, ordinary desktop build, executable/PDB/source archive and hashes are recorded in the external immutable candidate handoff. The root full suite is reserved for merger verification.

These are fixtures and simulated DPIs. No real second device, display enumeration, taskbar/Explorer interaction, user settings mutation, DPI change, service action, UAC, network probe or remote-machine query was performed for 35. Actual dual-monitor selection, different physical DPIs, unplug/reappearance, Explorer rebuild timing and applicable native Windows 10/11/StartAllBack versions remain unverified. All six ACs and Blocked by 33/34 remain unchanged; independent Spec/Standards review and merger verification are still required.
