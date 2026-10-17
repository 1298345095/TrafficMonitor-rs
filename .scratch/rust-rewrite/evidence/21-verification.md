# Ticket 21 implementation and package freeze

Ticket 21 remains **in-progress**: no real UAC, SCM install/update/uninstall or visible desktop launch was performed by this implementer. The coordinated real acceptance sequence is [ZIP maintenance](../../../docs/testing/zip-maintenance.md). Ticket 08's old administrator evidence remains scoped to its frozen build; it is not evidence that this new update operation passed.

Independent two-axis review, the corrected package byte verification and combined integration checks are recorded in [21 merger review](21-merger-review.md). Real maintenance acceptance remains pending.

## Current corrected candidate5

Independent Standards review's P2 is fixed in clean source `19e4af44ca3e8338a502273ca2a5f94b5fbb20ea`, tree `dd5ec3f11a714083625ae2a7cdbd6182da908acd`, including root `01ca895`. Maintenance now uses `RunLog::start_maintenance`, `maintenance-*.log` and `last-maintenance-run`, with its own retention limit. It never changes `last-service-run`.

- BUILD_ID: `0.1.0-19e4af44ca3e-1792233645411`.
- ZIP: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate5/TrafficMonitor-rs-0.1.0-19e4af44ca3e-1792233645411-windows-x64.zip`.
- ZIP SHA-256: `AAEF48D0519D4220CB3A08347B410428A8BEAA1A5F772A2917D25EAD34804F8C`.
- Clean extraction: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate5/clean-extraction`.
- Archived symbols: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate5/symbols/0.1.0-19e4af44ca3e-1792233645411/{desktop,service}`.
- Build: locked/offline x64 MSVC release, static CRT, `rustc 1.98.1 (48a229cea 2026-09-01)`; process-local `CARGO_BUILD_JOBS=2`, target `E:/RIIR/TrafficMonitor-rs-notes/build-resume21`.

[Receipt](21-marker-package/receipt.json) inventories all twelve files. [PACKAGE](21-marker-package/PACKAGE.json) records exact clean source, build flags and hashes. The checked desktop EXE/PDB pair is `{884EAA01-126E-43AE-81C4-08510E1E696A}` / 1; service is `{A07B593E-E908-40C4-9F9E-4125EBE08DCE}` / 1. Both [desktop](21-marker-package/desktop-imports.txt) and [service](21-marker-package/service-imports.txt) dependency reports passed the unbundled-runtime check. All twelve [fresh extraction hashes](21-marker-package/extraction-verification.json) passed, and the actual extracted helper's read-only [status command](21-marker-package/extracted-service-status.json) returned Missing / exit 0.

The regression invokes the same `record_maintenance` boundary as real management against actual private temporary log/marker files. [Red](21-marker-package/21-maintenance-marker-red.log) reproduced the collector marker being overwritten by a normal helper marker. [Green](21-marker-package/21-maintenance-marker-green.log) confirms an active collector marker remains byte-identical after both successful and failed maintenance, both outcomes are retained in distinct maintenance logs/marker without false collector previous-exit events, and a subsequent collector start still detects the prior collector's missing orderly exit. Only SCM outcomes are fixture values; no real SCM operation is performed. [All-target tests](21-marker-package/21-marker-tests.log) passed 90 tests; [strict Clippy](21-marker-package/21-marker-clippy.log) and [format check](21-marker-package/21-marker-fmt.log) exited 0. The production fix was frozen after those checks and candidate5 was built from its clean commit.

Candidate4 and its earlier raw materials below are preserved as historical evidence, including an external `HISTORICAL-NOT-FOR-INSTALL.txt` beside that old archive. The original old ZIP, receipt and raw evidence were not changed. Only candidate5 is eligible for the coordinated real maintenance acceptance. Ticket 21 stays in-progress until that acceptance is recorded.

## Historical candidate4 — superseded after review

Independent review found that candidate4's maintenance helper used the collector's run marker. It must not be installed: a helper could overwrite an active collector's `last-service-run` and hide or misreport a missing collector exit. The corrected source uses a separate maintenance role/marker. A behavioral regression reproduced the old marker mutation, then confirmed successful/failed maintenance both preserve the collector marker byte-for-byte and later collector missing-exit detection remains intact. The old package and raw evidence below remain historical; the corrected package freeze is recorded separately after verification.

- Clean source: `2d9a177f92ef6c0b4937c279df65b369471f02e2`, tree `0774885dcc410f151a268dbbdad590d2e276e2ba`, including integration `ffc0afb`.
- BUILD_ID: `0.1.0-2d9a177f92ef-1792233194108`.
- ZIP: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate4/TrafficMonitor-rs-0.1.0-2d9a177f92ef-1792233194108-windows-x64.zip`.
- SHA-256: `3ABA3D55F74639485F2E1638542D5166A567EC0CCBFD8ADEB0D2D823029E2B10`.
- Fresh extracted copy: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate4/clean-extraction`.
- Immutable symbol copies: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate4/symbols/0.1.0-2d9a177f92ef-1792233194108/{desktop,service}`.
- Compiler: `rustc 1.98.1 (48a229cea 2026-09-01)`; locked/offline x64 MSVC release, `-C target-feature=+crt-static`. Cargo target: `E:/RIIR/TrafficMonitor-rs-notes/build-resume21`.

The [receipt](21-package/receipt.json) inventories all twelve files including PACKAGE itself. [PACKAGE.json](21-package/PACKAGE.json) records build flags, clean source and each payload hash. Both CodeView GUID/age pairs were checked by `archive-symbols.ps1`: desktop `{9B4EE980-3F56-4517-B554-402BCAB175DD}` / 1; service `{4C6743A7-5F22-47E6-BA24-9EAF82FE91DA}` / 1. [Desktop](21-package/desktop-symbols.json) and [service](21-package/service-symbols.json) manifests identify the exact EXE/PDB pairs.

Candidate1 failed because Cargo's PDB filenames use underscores, which the script now handles. Candidate2 was rejected for its actual `VCRUNTIME140.dll` import. Neither failed attempt is an installation candidate. Candidate3 passed static-CRT packaging, then candidate4 superseded it to include the clarified live-history preservation and focused real-acceptance guide. Candidate4 is now historical because of the maintenance-marker finding above. Its retained [desktop](21-package/desktop-imports.txt) / [service](21-package/service-imports.txt) import reports contain no unbundled Visual C++ runtime. It includes both product binaries, both PDBs, six symbol metadata files, README and PACKAGE. No disposable probe is distributed.

The script verified all twelve files after fresh extraction; see [raw extraction result](21-package/extraction-verification.json). A copied ZIP with an altered README was rejected for a hash mismatch; see [negative check](21-package/21-tamper-check.json). The extracted service helper's read-only `--status` command returned Missing and exit 0; see [raw result](21-package/21-extracted-service-status.json). This establishes executable loading for the helper, not ordinary desktop/taskbar startup.

## Implemented maintenance behavior and checks

The native service panel retains install/start/stop/uninstall and adds **更新（管理员）** (control 2300); the existing short-lived service executable handles `--update`. Update requires SCM reconfiguration rights and the same verified fixed registration, secures/locks the application directory, copies into a unique create-new sibling before stopping, and retains the prior EXE until the new service reaches Running. An originally stopped service stays stopped. A replacement/start failure attempts to restore/restart the previous build; if recovery fails, the backup is retained and failure is returned. The panel shows failure with actual queried SCM state; an elevated helper also retains stage/rollback details in existing protected machine diagnostics. Ordinary permission failures do not create machine diagnostic directories. Uninstall removes the fixed EXE and its empty installation directory while retaining diagnostics and user data.

The transaction seam was confirmed by the parent before tests were written. [Red](21-package/21-update-red.log) failed because the transaction did not exist; [green](21-package/21-update-green.log) proves failed candidate start restores the prior real file and retries its startup. [Three transaction tests](21-package/21-update-tests.log) additionally cover stopped-state preservation, unrelated history preservation, and stop failure without installed-file replacement or staged leftovers. They use real private temporary files; only SCM stop/start outcomes are supplied at that boundary. They perform no SCM mutation and are not real service-update evidence.

After merging integration through `fe7bcb9`, [format](21-package/21-fmt.log), [all-target check](21-package/21-check.log), [all-target tests](21-package/21-tests.log) and [strict Clippy](21-package/21-clippy.log) exited 0. The all-target test/fmt/Clippy run was on `a53c304` (same Rust production sources as the frozen package); 89 tests passed, and the existing ignored crash child entry remains invoked through its parent test. Subsequent commits corrected only packaging scripts/docs and merged later root evidence/smoke-script changes; the release package exercised the packaging changes. The all-target check was run during the preceding diagnostics-directory guard change; final Clippy also checks that compiled code. No external downloads were requested.

## Still required

Coordinate the shared taskbar slot for a real ordinary-token launch from fresh extraction, real Update consent cancellation, install/ACL/hash checks, moving the extracted directory, a Running-service update to a different frozen build, and uninstall with configuration/history/original-file preservation. The parent plans to install this frozen service, update to the later integrated ticket-09 package, validate local TCP collection, then uninstall. Prior install/uninstall cancellation is already retained by ticket 08. Originally-Stopped behavior has transaction/SCM-contract coverage; an additional real Stopped update is optional and must be distinguished if performed. Live history may legitimately grow during monitoring: preserve configuration and pre-existing history contributions rather than demanding byte-identical actively written history; original legacy files must remain unchanged. Required real observations must be retained before ticket 21 is resolved.
