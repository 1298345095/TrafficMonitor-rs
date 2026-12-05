# Ticket 08 verification

## Current release candidate — supersedes the earlier review packages

The administrator-validation candidate is frozen from clean source commit `25d6918505ddf60704ccd3f6c4151ee8c67770a4`, source tree `bef4c4c72d70836da9f5dd43b9d89cce2ffd6e26`, including the agreed integration freeze `d1d3688100438c4c958516dff3f54c1044ec4eda` (03, 07 and 17 included). Subsequent commits in this worktree only add these evidence files. Profile: release, x64 MSVC, `rustc 1.98.1 (48a229cea 2026-09-01)`.

- **BUILD_ID:** `0.1.0-25d6918505dd-1792058334041`; read from the release probe and verified embedded in both archived EXEs.
- **ZIP:** `E:/RIIR/TrafficMonitor-rs-notes/service-validation-08-0.1.0-25d6918505dd-1792058334041.zip`.
- **ZIP SHA-256:** `73E63961290BFB367D05C38724D4B32C3640AD9CD10319550C2632E7F079114F`.
- **Expanded package:** same path without `.zip`; its `README.md` retains the real administrator validation steps, and `PACKAGE.json` records the clean source identity and content hashes.
- **Complete 12-file inventory:** [08-release-package.json](08-release-package.json), including the hash of `PACKAGE.json` itself. Contents are the two product EXEs, their two PDBs, README, PACKAGE, and six symbol manifest/CodeView/PDB-summary files. The disposable crash probe is not distributed.
- **Desktop pair:** GUID `{B0FFFC37-D614-4DF4-85D2-DF36446DC723}`, age 1; hashes in [08-desktop-symbols.json](08-desktop-symbols.json).
- **Service pair:** GUID `{46251E37-E6CB-45C2-AA72-4DA2A58F6C6F}`, age 1; hashes in [08-service-symbols.json](08-service-symbols.json).

`archive-symbols.ps1` checked each EXE/PDB GUID and age and copied the verified pair before packaging. The package was constructed from those immutable archive copies. The old ZIP hash `B5E3…0D14` and intermediate `2A0B…5E00` are historical only and must not be installed. The original old ZIP was renamed `target/service-validation-08-historical.zip`; its expanded folder contains `NOT-FOR-INSTALL.txt`.

The final merged source passed format, all-target check, warnings-as-errors Clippy and [all tests](08-final-tests.log). Besides the nine real pipe/path/log scenarios below, a new service-role panic test passed after first failing without that role setup. Service runtime installs the shared crash handler once after its machine RunLog is created and before the pipe is opened. A separate release [service-role diagnostic probe](08-service-crash-probe.json) passed normal exit and generated a correlated service panic artifact and valid MDMP; **this is a disposable probe, not evidence of an SCM-hosted or LocalSystem run**.

The **actual package desktop EXE** passed [ordinary-token native smoke](08-release-smoke.json) with PID 46052, no elevation, service Missing before/after, Start error 1060, continuing memory display and normal exit code 0. [Screenshot](08-release-smoke.png) was inspected. Own processes exited and the shared taskbar slot was released. That smoke performed no UAC or SCM mutation. The later administrator acceptance and final integration are recorded below.

## Earlier implementation evidence

2026-10-15. Branch `codex/ticket-08-service`; initial base `1ff32b0`, merged integration through `a8f90ba` in `9ced42a`, then through ticket 04 integration `a04a2c2` in `f9fc063`. Format, all-target checks, warnings-as-errors Clippy and all tests passed again after that second merge. This records implemented work and ordinary-token validation; it does not assert successful SCM installation.

## Passed

- `cargo fmt`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, and all repository tests passed after merging the integration branch.
- Nine public-boundary service tests passed using real local Windows named pipes. They cover idle/status, request/release, independent client leases, disconnect, exit before server acceptance, OS-reported server identity mismatch, malformed/oversized frames, restricted-token identity rejection, fixed machine path/quoting, and service log creation independent of desktop user data. The test counts nine because related operations form one observable scenario.
- The restricted-token test calls `CreateRestrictedToken`, disables the Interactive SID, connects with that real token, and confirms the server refuses its request. It does not mock token APIs. Positive round trips use the ordinary interactive token. Server behavior is still pending validation as LocalSystem.
- A failing early-exit test exposed Win32 232 from `ConnectNamedPipe` when a client closed before acceptance. The server now drops only that connection and accepts the next application rather than treating it as a service-wide fatal error.
- `scripts/smoke-service.ps1` passed on the integrated native desktop. [JSON](08-service-smoke.json) records PID 42792, `TokenIsElevated=false`, service state Missing before/after, native Start failure Win32 1060, live memory display, and normal desktop exit code 0. [Screenshot](08-service-smoke.png) records the actual panel and controls. All own desktop processes were exited; no Explorer or original TrafficMonitor process was changed.
- Ordinary startup does not query, install, start or elevate the service as a prerequisite. Only the explicit panel starts its worker. SCM operations and pipe work are off the desktop message thread. UI log events use the current desktop run; service collection-demand logs include actual client PIDs for correlation.
- Installer code was reviewed for fixed known-folder paths, quoted SCM command, protected owner/ACL, reparse rejection, no-delete-sharing directory handles, create-new binary copying, and rollback of the binary on failed copying or SCM registration/configuration. These privileged filesystem operations remain runtime-unverified.

## Historical review package — not for installation

`target/service-validation-08.zip` contains the two debug product executables, their PDBs, exact administrator validation steps, and `SHA256.json`. The expanded package is `target/service-validation-08/`. The source instructions are [service-installation.md](../../../docs/testing/service-installation.md).

The review package is frozen before the ticket 04 integration merge; its identity is the file hashes below, rather than a claim that it is the final combined distribution. ZIP SHA-256: `B5E3A075C554BCC6CA146C72575F0D67E99B28664BC5B8132C94BAB02DCC0D14`. A final combined package will use ticket 07's corrected build/symbol identity convention after that work is integrated.

Package service executable SHA-256: `0F5748F27AD37361D6F7D7C8F82D15123D919EA02E82CFBB76D7540C7AAD5E5A`.

Package desktop executable SHA-256: `412741A59198E765A8BC77BC6627E619129A931DFE814751425BECC9EDA41424`.

The native smoke's earlier binary hash is preserved in its JSON; the package was rebuilt after an installer-failure rollback improvement. No native-UI code changed between that smoke and the package.

## Historical administrator gap at package freeze

At package freeze, no UAC prompt had been invoked and no service had been installed/started/stopped/deleted by the implementer. The parent agent received the reviewable package and precise proposed machine changes for coordination. The host token was limited and SCM create access had been observed denied (5).

The remaining administrator checks at that point were cancellation, installation/ACL/SCM inspection, standalone service logging, cross-token pipe requests, exit-to-idle, ordinary start/stop, and uninstall. The following acceptance closes that gap. ETW capture belongs to ticket 09, restart/hang recovery to ticket 14, and login lifecycle to ticket 15.

## Authorized administrator acceptance — 2026-10-15

The parent agent performed the explicitly authorized real UAC/SCM session with the frozen package above. The merger independently read the original records and copied them without alteration into [08-admin](08-admin/evidence-sha256.json); the linked inventory records the byte size and SHA-256 of each retained raw file. The ZIP SHA-256 was independently recomputed as `73E63961290BFB367D05C38724D4B32C3640AD9CD10319550C2632E7F079114F`.

- [Session JSONL](08-admin/08-admin-session.jsonl): ordinary desktop PID 20516 first observed Missing; the first installation authorization was cancelled, and the panel explicitly reported cancellation while memory readings continued. A second approved installation reached Stopped. Ordinary Start, Request (1), Release (0), another Request (1), desktop exit, and reopening as PID 5188 reached idle (0). Ordinary Stop/Start succeeded. The first uninstall authorization was cancelled; the next was approved. The panel returned Missing with continuing memory readings. PID 5188 exited with code 0; a fresh ordinary PID 44916 again observed Missing and exited with code 0. All observed desktop tokens were non-elevated.
- [Installed SCM configuration](08-admin/08-admin-installed-scm.txt): own-process service, AUTO_START, LocalSystem, and the quoted fixed command `"C:\Program Files\TrafficMonitor-rs\traffic-monitor-service.exe" --service`. The service ACL grants interactive users ordinary control and status access. [Filesystem ACLs](08-admin/08-admin-installed-acl.json) show protected Administrators-owned program and machine diagnostic directories, SYSTEM/Administrators full control, and Users read/execute.
- The parent executed an installed-EXE SHA-256 assertion against `30895BE443E7C43273801CAFC7593DE6932309923FA74E93C381A0666E134038`; the command would throw on mismatch and exited successfully before service startup. This is a retained parent execution observation, **not a separately saved raw hash-output artifact**. The service has since been removed and was not reinstalled to manufacture that artifact. The package manifest and matching runtime BUILD_ID remain separately retained evidence.
- [Runtime observation](08-admin/08-admin-service-runtime.json) records Running PID 10552 in session 0. CIM `GetOwner` returned 2 with null owner, executable and command-line fields; it does not prove a directly observed token owner. LocalSystem is supported by the actual SCM configuration, session-0 runtime and correlated machine logs. Service PIDs 10552 and 37332 both logged the frozen BUILD_ID, machine diagnostic root, crash-handler readiness, idle readiness and normal exit. PID 10552 additionally recorded desktop PID 20516 requesting, releasing, requesting again, then returning to zero on disconnect. These are [raw service and desktop logs](08-admin/evidence-sha256.json).
- PID 20516's first session ExitCode is null because the probe had not opened its process handle in advance. Its desktop normal-exit log, service request returning to zero and successful idle reopening support the exit; no numeric exit code is invented. After that probe correction, PIDs 5188 and 44916 have actual ExitCode 0 records.
- [Uninstalled SCM result](08-admin/08-admin-uninstalled-scm.txt) and [cleanup](08-admin/08-admin-cleanup.json) show SCM 1060, installed EXE absent, both machine service logs retained and zero remaining test processes. This session did not restart Explorer and does not establish or explain ticket 03's separate historical exit fault. Actual ETW, crash/hang recovery, login lifecycle and seven-day stability were not tested here.

## Independent review and final source integration

The fixed source review compared `d1d3688...ecb7f273830dbe0926808c9a65712ed1ce4bf892`; package/source/symbol review and the administrator evidence support the seven ticket-08 acceptance items. Independent Standards review found no documented violation or reportable smell; it additionally found a P2: the panel's Refresh/Connect button sent Release and dropped an active collection lease. Independent Spec review found no other acceptance gap.

The merger fixed Refresh as a separate command which clears the failed/display state while preserving the current request, client and pending reply. A narrow worker test uses the actual worker, PipeClient and a real local PipeServer; only SCM query/manage results and the fixture pipe name are supplied at the seam. With the original button mapping, [red](08-refresh-red.log) failed because refreshing changed server requests from 1 to 0. [Green](08-refresh-green.log) verifies Refresh keeps the lease at 1, simulated authorization cancellation 1223 can be retried by Refresh back to request 1, and explicit Release still returns to 0. The original finding's reviewer independently confirmed the fix and regression. No UAC, SCM operation or visible UI was used for this regression.

Merge commit `d36bd44bd741811392f4719e9d64d643d0c52ca1` preserves the display settings, history import/browsing, network-details and reminder modules and command/navigation wiring. Module-list conflicts retained both sides; duplicate Windows feature entries were removed. The frozen administrator-tested package remains source `25d6918`; it is **not** relabelled as containing the new Refresh fix or the later integrated features.

Final integrated `cargo fmt --all -- --check`, `cargo check --all-targets`, `cargo test --all-targets` and `cargo clippy --all-targets -- -D warnings` all exited 0: 78 tests passed, with the existing crash child entry still ignored and called through its parent test. Logs: [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/08-merger-fmt.log), [check](08-merger-check.log), [tests](08-merger-tests.log), [Clippy](08-merger-clippy.log). Cargo used only the process-local `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration`. These integration checks used fixtures/private desktops and local pipes; the merger did not start a visible desktop/taskbar process, send a notification, invoke UAC, install a service or request the external network.
