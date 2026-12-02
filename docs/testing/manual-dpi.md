# Taskbar and process-details manual DPI acceptance

This is prepared acceptance tooling, not completed real scaling evidence. The user has renewed willingness to coordinate actual system scaling. Two authorized attempts stopped at observer preconditions before READY, so neither changed scaling; the current gap is the observer gate and subsequent coordinated execution, not a current user deferral. No Explorer restart, service/ETW action, Run registration, user import or legacy write belongs to this procedure. Use only an explicitly coordinated window and frozen, reviewed source/binaries. The details table contains clearly labeled synthetic rows; the taskbar uses the production desktop against a separate explicit data root.

`examples/process_details_acceptance.rs EVIDENCE` retains its existing timed default stages. Optional `EVIDENCE --manual-dpi [SECONDS]` requires a fresh evidence directory, defaults to 180 seconds, and accepts 30–240 seconds. It keeps one details HWND alive, pumps the production window, and records its actual DPI/awareness, physical geometry, minimum tracking size, font height, eight column widths, row count, scroll positions and child contexts. It requires a stable 120-DPI baseline followed by 15 seconds at 144 DPI on that same visible PMv2 window; no synthetic DPI message is sent. The fixture does not change scaling or override awareness at window creation. A scoped PMv2 context is used only after creation for physical-coordinate queries/resizes, then restored before production factory calls.

After the watch, the mode checks the logical 640×360 minimum at the current DPI, native font/minimum geometry, Name sorting and both scroll directions. It closes and destroys the original HWND, saves an independent preference copy, creates a new production details window from those preferences, and checks physical size plus actual native sort direction. Preferences and both copies remain below the evidence root. `manual-dpi.jsonl` ends with the observed-transition and combined native/store results; a timeout/cancel/failure remains failed, even if some useful rows were captured. A native pass is not a substitute for reviewing actual pixels/usability.

`scripts/smoke-taskbar.ps1` preserves its default behavior. Optional `-DataRoot ABSOLUTE_PATH` supplies one explicit root to a reviewed `skin_desktop_probe`, `disk_desktop_probe` or `ranking_acceptance` executable using production `desktop::run_with_data`; it verifies that the desktop reports its log under that root. For a paired DPI watch, provide both `-DetailsProcessId` and `-DetailsExecutable`, plus `-DataRoot`. The observer pins the original details process lifetime/image hash and initial HWND, and records that window's actual awareness/DPI/bounds every 250 ms alongside existing taskbar geometry events. It does not render details screenshots or operate the other process's lifecycle. In particular, no synchronous `PrintWindow` call can block its taskbar sampling/deadlines. Its existing taskbar child uniqueness/bounds/reservation, native menu/open and normal-exit checks remain in place. `result=passed` alone does not prove a DPI change: inspect both raw traces and the details result.

## Private preflight

Focused pure tests exercise the optional CLI deadline and transition-proof rules:

```powershell
$ErrorActionPreference = 'Stop'
$env:CARGO_BUILD_JOBS = '2'
$env:CARGO_TARGET_DIR = 'E:/RIIR/TrafficMonitor-rs-notes/build-dpi-tooling'
cargo test --locked --offline --example process_details_acceptance
```

The deliberately ignored native preflight runs only when explicitly requested. It spawns a one-shot child on a new invisible desktop, establishes an unaware caller/owner, queries the unchanged production factory's actual window/child contexts, then exercises the native minimum/scroll/preferences/recreate path. It never calls `SwitchDesktop`, changes system DPI, enables collection or claims a real transition:

```powershell
cargo test --locked --offline --example process_details_acceptance private_preflight_observes_production_awareness_and_recreates_saved_preferences -- --ignored --nocapture
```

The preflight exposed DPI-unaware/96-DPI details and controls on `a8444cdd`; after the independently reviewed production correction integrated in `c17c803f`, that creation path is PMv2 from the same unaware caller. Actual 125%→150% remains a separate manual gate. Pin final tooling source/hash/symbols after review; test executables built from uncommitted tooling are not frozen acceptance artifacts.

## Future coordinated run, at most eight minutes

Before this block is authorized, root must retain a clean source/tree, both EXE SHA256 values and matched PDB GUID+age, actual manifests/build flags and script hashes. Use the same reviewed production source for both probes. Keep all evidence/stores on E:. The example should inherit production's awareness behavior; do not add an example-only DPI bootstrap or a manifest DPI declaration that masks a production gap.

The following is an example of the **future** ordinary launch sequence; the paths represent the frozen artifacts. It performs no scaling operation itself. Do not run it as part of building/testing:

```powershell
$ErrorActionPreference = 'Stop'
$dpiTools = 'E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-tools-FROZEN'
$dpiEvidence = 'E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-run-FRESH'
New-Item -ItemType Directory -Path $dpiEvidence | Out-Null
$dpiDetails = Start-Process -FilePath "$dpiTools/process_details_acceptance.exe" -ArgumentList @("$dpiEvidence/details", '--manual-dpi', '240') -PassThru -WindowStyle Hidden
# Wait for details/stage.txt = manual-dpi-ready and retain its pinned PID/hash.
# Root then starts the existing taskbar observer and coordinates the user's setting changes.
& pwsh -NoProfile -File "$dpiTools/smoke-taskbar.ps1" -Executable "$dpiTools/skin_desktop_probe.exe" -DataRoot "$dpiEvidence/taskbar-store" -Report "$dpiEvidence/taskbar.json" -RecoveryWatchSeconds 180 -SkipOccupiedProbe -DetailsProcessId $dpiDetails.Id -DetailsExecutable "$dpiTools/process_details_acceptance.exe"
# After its bounded hold the details fixture performs its store/recreate checks and exits itself.
```

Record the actual original monitor/scale, Windows/StartAllBack version and initial Run/legacy hashes read-only. Read both windows' actual initial DPI from their ready/observation records; historical 150% is not a current measurement. A fresh taskbar store defaults to collection/login disabled; do not open service actions, login Apply or import controls. After `RECOVERY_WATCH_READY`, the user establishes 125% if needed, confirms an actual 120-DPI baseline, then changes that same monitor to 150% while both process lifetimes remain alive. Keep 150% long enough for the observed 15-second target and the details fixture's end-of-hold minimum/store/recreate checks. Review readable complete numeric units, unique unclipped taskbar child, unchanged valid reservation, native menu/open routing, details columns/buttons/grouping and scrolling. Root separately captures the visible owned details/taskbar windows at both stable DPI stages using the existing coordinated screenshot facility, outside this observer's sampling thread. Retain capture time, actual HWND DPI and identity; occlusion invalidates pixel evidence, and missing captures leave visual acceptance pending. Native geometry records alone do not prove readable pixels or physical mouse usability. Restore the original scale after the bounded checks/normal exits, or take no extra action if it already equals 150%. At most three real changes are included: establish 125%, target 150%, restore original. No intentional Explorer restart is included.

On cancellation or failure, preserve raw records and close only these owned windows normally; do not retry scaling until green. Verify the taskbar process's exit code/child removal/current-generation reservation restore and the details process's exit code, then retain independent preferences/logs and read-only Run/legacy comparisons. Actual scaling, notification-width change and ticket closure require later independent evidence review.

The separate notification-width gap can reuse the existing clearly labeled own NotifyIcons only in a separately coordinated stage at constant DPI. User promotion of those own icons from overflow, actual stable `TrayNotifyWnd` width change, during-change monitor usability, visibility restoration and own-icon removal are the needed observations. Creating three hidden icons, opening overflow, or comparing widths across different DPI does not satisfy that gate. No new notification knob or automated cursor/settings action is added here.

## Observer startup boundary

The first coordinated attempt with source `4421e6d4` stopped before `RECOVERY_WATCH_READY`: the observer's `WM_GETTEXT` query for diagnostic child 1002 failed. No scale change or pixel capture occurred. The desktop logged ordinary exit and `detach Ok(Restored)`; the separate details fixture was then closed normally and recorded the interrupted/manual-unverified result. The live failure did not retain the queried child HWND, so its cause cannot be claimed as a proven missing child or attributed to foreground occlusion.

A private-desktop native reproduction establishes the readiness gap: the real controller can exist while its real `STATIC` child 1002 is still absent. The frozen discovery/300-ms/text boundary fails with `WM_GETTEXT failed`; the same binding reads the text after child creation, including with an overlapping private control. This supports replacing parent-only readiness, without proving the unrecorded live target was zero.

The observer now waits for the original process's actual direct child 1002 and validates its PID, parent and `STATIC` class before reading it. The original ten-second startup deadline covers discovery and readiness; a native read uses at most two seconds and never exceeds the remaining budget. Only an absent child is polled. Wrong identity, process exit, a failed/timed-out read and the existing independent-DataRoot confirmation remain hard failures. Readiness phases retain actual HWNDs/PIDs, elapsed time and native read errors in the report and its `.startup.json` sidecar, including when startup fails before the main report exists. This does not change any product code or establish actual DPI acceptance.

The narrow regression executes the **actual** observer native binding/readiness function against real window/control lifetimes on invisible private desktops. Delayed child creation must become ready; a controller from the wrong process and a valid but stalled target must fail. It starts no visible fixture and never calls `SwitchDesktop`:

```powershell
pwsh -NoProfile -File crates/desktop/tests/taskbar-startup.ps1
```

The updated-observer attempt then passed diagnostic readiness but stopped before READY at an independent initial-memory assertion: the taskbar said `内存 不可用`, while desktop1001 said `内存：采样中…`. Both raw records and cleanup are retained separately from the first failure. Neither attempt changed scaling or captured pixels. These are the product's distinct initial texts before numeric sampling, not proof of a broken worker or a DPI failure.

The complete pre-ready gate now requires three consecutive exact numeric matches at the original1100-ms spacing, within the same original ten-second startup deadline. Each observation brackets desktopD1→taskbarV1→taskbarV2→desktopD2. Text that changes across a bracket is recorded as `read_race`; stable nonnumeric text is `await_numeric`. Neither state passes, and either resets the consecutive sample count. Persistent races/sampling/unavailable data fail at the deadline. Stable numeric disagreement, native read error, process exit and identity change fail immediately. This is observable bracket stability, not an atomic producer snapshot. Geometry keeps its one-second limit and is additionally capped by the remaining startup budget; DataRoot and reservation checks are unchanged.

The same private command now exercises actual native ownership/text/geometry functions and all pre-ready predicates: delayed and already-ready numeric data, persistent sampling/unavailable, changing native brackets, stable numeric disagreement, wrong owner, stalled UI and exited process. It checks the three sample timestamps, deadline exhaustion, independent-root rejection and clipped/gapped reservation rejection. The private host is synthetic; these results do not prove real Explorer/StartAllBack usability or an actual scale transition. Both historical runtime directories and the original binary/symbol provenance remain immutable; any later script-only bundle must identify its separate source commit honestly.
