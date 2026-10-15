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

The **actual package desktop EXE** passed [ordinary-token native smoke](08-release-smoke.json) with PID 46052, no elevation, service Missing before/after, Start error 1060, continuing memory display and normal exit code 0. [Screenshot](08-release-smoke.png) was inspected. Own processes exited and the shared taskbar slot was released. No UAC or SCM mutation was performed. Real installation/cancellation/LocalSystem/start-stop/uninstall acceptance remains pending independent review and the parent's administrator coordination.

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

## Still unverified; ticket remains in progress

No UAC prompt was invoked and no service was installed/started/stopped/deleted by this work. The parent agent received the reviewable package and precise proposed machine changes for coordination. Current host token is limited and SCM create access was previously observed denied (5).

Required next evidence: real UAC cancellation; approved fixed-location installation and actual ACL/SCM inspection; LocalSystem standalone startup/logging; ordinary-token client-to-service pipe connection; request/release/desktop-exit idle state; normal start/stop without UAC; approved uninstall with basic monitoring continuing. The full acceptance checklist remains unchecked until those privileged and cross-token scenarios pass. ETW capture belongs to ticket 09, restart/hang recovery to ticket 14, and login lifecycle to ticket 15.
