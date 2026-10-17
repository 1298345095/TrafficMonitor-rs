# Ticket 44: prepared second actual interaction step

**Prepared only. No current-desktop launch or physical input has occurred.**
The coordinator must arrange user availability before executing this step.
Ticket 44 remains in progress until qualified actual checks are accepted.

## Immutable boundary

The managed ticket-44 worktree fast-forwarded to exact released integration
`a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`, retaining ticket 26. There are no
production Rust, example, manifest, dependency or build-script changes relative
to that integration. The only Rust delta is two private fixture assertions:
the actual production ranking tooltip's `GW_OWNER` is its expected parent,
and the hidden list-view sibling has a different owner.

The old failed attempt is unchanged. Its script
`ticket44-current-desktop.ps1` retains SHA-256
`FC61A20B918143EDBB899F27D7A437468B7FC4EDAF6553D3D798873DE8E01139`,
and source `17a2dbe` / binary `AAC2EB5D…` / first failure / original screenshots
remain preserved in their original locations and `actual-17a2dbe/`.

The replacement is `ticket44-current-desktop-v2.ps1` plus
`ticket44-native-v2.cs`. The external selector uses only ordinary HWND metadata:
fixture PID, unique `GW_OWNER == main controller`, and required visibility.
It never passes a caller-process TOOLINFO pointer across processes or allocates
remote process memory. Private preflight verifies that the owner-selected HWND
is the same tracking tool with `TTM_ENUMTOOLSW` parent/uId=1, using an in-process
buffer. A real list-view creates the unrelated hidden tooltip sibling.

`v2-private-preflight.log` records successful visible selection, tooltip hit
testing, destruction of all owned windows, restoration of the worker's desktop
and closing of its newly created invisible desktop. It never switches the input
desktop or mutates physical input. The exact production tooltip owner assertions
also pass in `v2-production-owner.log`; `v2-focused.log` has 22 passed tests.
Strict all-target Clippy, formatting and whitespace checks pass. No full-suite
claim is added for this script/test-only delta.

## Proposed one-store step, at most 60 seconds of input

Use the frozen corrected fixture and a fresh independent directory:
`E:/RIIR/TrafficMonitor-rs-notes/ticket44-v2-live-store` (absent at preparation).
The fixture seeds CPU/memory-only visible rows, a 120-logical-pixel transparent
area, normal floating window, Light ranking color, no login startup and process
collection disabled. It reports its PID before moving the pointer.

1. Check before-400-ms hidden state, floating hover, pointer traversal and
   300-ms leave grace; capture the Light popup and inspect its background pixel.
2. Hover the transparent area without visible process rows. Select the **visible
   owner-qualified tracking tooltip**, require both popup and tip screenshots to
   pass five owned interior-point checks, and require disjoint physical bounds.
   Record anchor-monitor work area, popup bounds and all four footer bounds.
3. Click the owned area to pin, move away and verify it remains visible; click
   again to unpin/hide. The helper checks ownership before moving and before
   clicking, and stops on occlusion rather than raising windows.
4. Explicitly open the product's ordinary Options window, choose Dark, apply and
   close. This **normal Options activation may change foreground focus**; it is
   expected user impact for real theme switching. The helper never calls an
   external `SetForegroundWindow` or changes global topmost state. Hover again,
   verify a Dark background pixel and capture the popup/placement.
5. Right-click the owned area. Verify popup dismissal and the owned UI thread's
   native menu mode, then cancel that menu. Save the resulting ranking settings.

A real stopwatch checks the 60-second deadline before input, waits, commands and
checks. Own commands use `SendMessageTimeout` with abort/error/block flags and at
most one second (or remaining time). No capture accepts another application's
pixels: all five target points must resolve to the intended owned window or its
children. Native tooltip owner/visibility is checked separately. Any failed
condition aborts; there is no automatic retry.

Finally, release any mouse button pressed by this helper, restore the original
physical pointer and helper-thread DPI context **before** waiting up to ten
seconds for ordinary Exit command 40002. Record input elapsed time separately
from cleanup time, normal exit code and removal of the transparent child. Report
any failure or remaining process; do not force-kill it or change the scene.

Expected user impact is one own fixture, floating/taskbar/popup/menu and a brief
normal Options activation, plus temporary pointer movement. No forced focus,
external topmost override, system DPI/scaling, SCM/service, ETW/UAC, login/Run,
network settings or user data/preferences changes are included. Current desktop
DPI and unavailable/disabled service state are observations only. This step does
not claim positive live Top-5 rates or basic metric correctness.

## Execution receipt

The final frozen source, executable/helper SHA-256 values and literal invocation
are recorded in the canonical `ticket44-v2-ready.json` receipt after the clean
fixture build. The coordinator must review that receipt and explicitly release
the desktop slot before the invocation is run. Private preflight can be rerun
without launching the fixture:

```powershell
pwsh -NoProfile -File .scratch/rust-rewrite/evidence/44-ranking/ticket44-current-desktop-v2.ps1 -PrivatePreflight
```
