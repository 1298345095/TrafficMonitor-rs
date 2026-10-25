# Ticket 52 implementation candidate

Author worktree: `C:/Users/ctrls/.codex/worktrees/ticket52-tray-preferences/TrafficMonitor-rs`.
Base: `21d587a0cbf780c366e72896387efaa0fc7b2b2c`.
This is an implementation and automated evidence handoff, not a resolved ticket or a physical desktop acceptance result. All six original acceptance checkboxes remain unchanged.

## Implemented behavior

- Existing desktop owner and stable notification ID 1 are reused. The main settings window has a native “Tray icon settings” button at `(20,485,220,30)`; the existing context menu also contains the same six-choice submenu, automatic adaptation switch, and actual show/hide state. IDs are 43500/43501/43502 and 43510–43515.
- The six embedded resources use the exact fixed Lite order, without remapping arbitrary ordinals. Resource bytes, names, hashes, and upstream license are recorded in `assets/tray/README.md` and `assets/tray/LICENSE`. The resources are decoded into owned HICONs and released after the desktop window and its notification have been torn down.
- Automatic adaptation reads `SystemUsesLightTheme`, preserving the original 0↔4 and 1↔5 white/black pairs. Icons 2 and 3 do not change. Turning automatic mode off keeps the current effective icon. Changes use the existing bounded taskbar timer and explicit settings action; no collection or new resident process is involved.
- `tray-settings.json` version 1 stores the selected fixed index, automatic mode, and requested show preference independently. A hidden preference is retained while recovery protection temporarily displays the tray. The protection follows the baseline hidden/click-through condition and observes actual taskbar attachment/visibility rather than trusting a requested taskbar setting. A locked but visible floating window remains operable through its context menu.
- Successful Shell operations update observed registration state. Failed ADD/MODIFY/DELETE operations do not become successful state. A successful ADD followed by failed SETVERSION remains registered and retries only the version request; legacy callback decoding remains available until version 4 is accepted. TaskbarCreated invalidates the old registration, retains the preference, and uses the existing timer to restore it. A nested reconstruction cannot commit a stale Shell observation.
- Resource, settings read/save, and Shell failures report concrete outcomes while the ordinary settings/monitor owner stays available. The tray's transient error does not poison the desktop exit result. A successful Shell reconciliation clears only a Shell error; a failed durable save is separately reported as applied but not saved.
- Existing confirmed host snapshots activate exact `notify_icon_selected`, `notify_icon_auto_adapt`, and `show_notify_icon` mappings at startup and after explicit host import. A valid existing native tray preference file wins, including on explicit reimport. Malformed native files are preserved and reported. Invalid old indices or booleans remain in the retained snapshot with explicit failure state. Preference receipts say saved choice, with recovery protection and Shell application reported separately; the original source is never reopened by promotion or written.
- New application-owned UI/status templates have independent English catalog entries. Provider errors, paths, braces, and raw imported values remain literal payloads.

## Automated evidence actually run

Host test process reported Windows `10.0.26200.0` (Environment.OSVersion); no UBR, StartAllBack version, DPI, theme change, Explorer lifecycle, or physical taskbar state was measured by this candidate. Rust `1.98.1 (48a229cea 2026-09-01)`, Cargo `1.98.1 (797e8a9bc 2026-08-05)`.

Build target: `E:/RIIR/TrafficMonitor-rs-notes/build-ticket20-target`; incremental compilation disabled; two build jobs. FastCtx background launch failed on a pre-existing damaged unrelated exit record before launching this build, so these commands used PowerShell 7 sessions with bounded output and external logs.

TDD red evidence:

1. `ticket52-tray-preferences-red.log`: policy/store test fails because tray module does not exist.
2. `ticket52-tray-preferences-red2.log`: Shell registration test fails because registration interface does not exist.
3. `ticket52-tray-preferences-red3b.log`: retained import test fails because promotion interface does not exist. The earlier red3 log also captured an intermediate menu type compile failure, corrected before red3b.
4. `ticket52-tray-preferences-red5.log`: confirmed-import test fails because its tray result field does not exist.

Final targeted result: 46 tests passed, zero failed/ignored across `tray_preferences` (8), `host_settings_import` (21), `floating_import` (4), `localization` (9), and `notifications` (4). Final per-target logs and exact commands are in `manifest.json`. The eight tray tests cover fixed mapping/manual mode, save/reopen and protected hidden choices, accepted vs failed Shell operations and reconstruction, retained snapshot retry/native precedence, fresh import invalid-index/native protection, real native decoding of all six HICON resources, save/read failures and literal paths, and English templates/literal dynamic payloads.

The Shell test is an injected API-boundary fixture. It does **not** call Shell_NotifyIconW or prove physical tray rendering or Explorer recovery. The resource test actually calls CreateIconFromResourceEx and destroys the six returned owned handles; it does not create a visible window or register a notification.

Production binary plus tray-test strict Clippy (`-D warnings`), format check, and whitespace check passed. The author did not run the full suite, the app, a service, external network, current input desktop UI operations, physical Shell mutation, Explorer restart, system-theme/DPI changes, or mouse/UAC actions.

## Concrete physical acceptance still pending

The coordinating agent must arrange the already requested independent Spec/Standards review and authorized physical acceptance of the reviewed composed build. Do not treat the following list as completed:

1. Use a fresh independent app data root, normal user rights, and the reviewed app build. Record build ID, OS/UBR, taskbar implementation/version, actual DPI, and data-root path. Start without a required collector service. Confirm the new main settings button and all six native menu choices are reachable, readable in Chinese and English, and reflect actual selected/visible state. Observe six corresponding tray images.
2. Select both white/black pairs and icons 2/3 in automatic mode. With separately authorized system-theme changes, verify the exact light/dark pairs and invariance of 2/3. Disable automatic adaptation, verify the current icon stays, then verify later theme changes cannot replace the manual selection. Restore any external preference changed during acceptance.
3. Hide the tray with an actually accessible floating window or attached taskbar. Verify the icon disappears and the remaining context menu can restore it. Exercise hidden and click-through floating cases with no usable taskbar attachment: the recovery icon must remain available and hiding must be disabled or specifically rejected. A locked visible floating window should still offer its menu. Confirm no unrequested permanent always-visible preference was saved.
4. Close and reopen settings and restart the reviewed app; verify the independent selected/auto/show preference, protected hidden state, and ordinary monitoring/menu operation. Exercise an authorized Explorer reconstruction and verify at most one icon is restored with the same effective choice and notification clicks still restore settings. Record actual timings and any pending recovery/error state.
5. Explicitly import an owned old-config fixture using index 5, show=false, auto=false; verify exact resource identity, protected actual state vs saved preference, and preserved source bytes. Make an explicit native choice and repeat import; verify the native choice wins. Verify an invalid index has a retained failure rather than being mapped to another image.
6. Use an owned fixture for a blocked independent settings save, and the injected Shell fixture for deterministic ADD/MODIFY/DELETE/SETVERSION failures. For an authorized real Shell failure/outage, record the app's actual diagnostic and recovery/menu behavior. Verify an applied-but-unsaved choice is not reported as durable. Do not count the injected failure fixture as a real Explorer outage.

No Windows 10, alternate Windows 11 build, alternate taskbar layout, multi-monitor matrix, 7-day stability, or completed compatibility claim is made here. Tickets 03 and 64 remain governed by their existing contracts; this candidate does not mark them re-accepted or resolved.
