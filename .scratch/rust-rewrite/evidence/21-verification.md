# Ticket 21 implementation and package freeze

Ticket 21 remains **in-progress**: no real UAC, SCM install/update/uninstall or visible desktop launch was performed by this implementer. The coordinated real acceptance sequence is [ZIP maintenance](../../../docs/testing/zip-maintenance.md). Ticket 08's old administrator evidence remains scoped to its frozen build; it is not evidence that this new update operation passed.

## Frozen package

- Clean source: `8eb1cd5b993b69fa710e787de66852343f007608`, tree `5aba04efb8fa8d245a625a04780c248042cce1ae`, including integration `fe7bcb9`.
- BUILD_ID: `0.1.0-8eb1cd5b993b-1792232981181`.
- ZIP: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate3/TrafficMonitor-rs-0.1.0-8eb1cd5b993b-1792232981181-windows-x64.zip`.
- SHA-256: `33A3EF0A93B24BD2BD893DEF73A3A6B72C040C63C09C3A96B5EB07AF9DB6E0E6`.
- Fresh extracted copy: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate3/clean-extraction`.
- Immutable symbol copies: `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate3/symbols/0.1.0-8eb1cd5b993b-1792232981181/{desktop,service}`.
- Compiler: `rustc 1.98.1 (48a229cea 2026-09-01)`; locked/offline x64 MSVC release, `-C target-feature=+crt-static`. Cargo target: `E:/RIIR/TrafficMonitor-rs-notes/build-resume21`.

The [receipt](21-package/receipt.json) inventories all twelve files including PACKAGE itself. [PACKAGE.json](21-package/PACKAGE.json) records build flags, clean source and each payload hash. Both CodeView GUID/age pairs were checked by `archive-symbols.ps1`: desktop `{886485E5-7FE0-4190-ACC2-DC30E535EF4A}` / 1; service `{D214A6B5-0B14-4DD2-9012-2D9A38EB57F1}` / 1. [Desktop](21-package/desktop-symbols.json) and [service](21-package/service-symbols.json) manifests identify the exact EXE/PDB pairs.

Candidate1 failed because Cargo's PDB filenames use underscores, which the script now handles. Candidate2 was rejected for its actual `VCRUNTIME140.dll` import. Neither failed attempt is an installation candidate. Candidate3 uses static CRT and its retained [desktop](21-package/desktop-imports.txt) / [service](21-package/service-imports.txt) import reports contain no unbundled Visual C++ runtime. It includes both product binaries, both PDBs, six symbol metadata files, README and PACKAGE. No disposable probe is distributed.

The script verified all twelve files after fresh extraction; see [raw extraction result](21-package/extraction-verification.json). A copied ZIP with an altered README was rejected for a hash mismatch; see [negative check](21-package/21-tamper-check.json). The extracted service helper's read-only `--status` command returned Missing and exit 0; see [raw result](21-package/21-extracted-service-status.json). This establishes executable loading for the helper, not ordinary desktop/taskbar startup.

## Implemented maintenance behavior and checks

The native service panel retains install/start/stop/uninstall and adds **更新（管理员）** (control 2300); the existing short-lived service executable handles `--update`. Update requires SCM reconfiguration rights and the same verified fixed registration, secures/locks the application directory, copies into a unique create-new sibling before stopping, and retains the prior EXE until the new service reaches Running. An originally stopped service stays stopped. A replacement/start failure attempts to restore/restart the previous build; if recovery fails, the backup is retained and failure is returned. The panel shows failure with actual queried SCM state; an elevated helper also retains stage/rollback details in existing protected machine diagnostics. Ordinary permission failures do not create machine diagnostic directories. Uninstall removes the fixed EXE and its empty installation directory while retaining diagnostics and user data.

The transaction seam was confirmed by the parent before tests were written. [Red](21-package/21-update-red.log) failed because the transaction did not exist; [green](21-package/21-update-green.log) proves failed candidate start restores the prior real file and retries its startup. [Three transaction tests](21-package/21-update-tests.log) additionally cover stopped-state preservation, unrelated history preservation, and stop failure without installed-file replacement or staged leftovers. They use real private temporary files; only SCM stop/start outcomes are supplied at that boundary. They perform no SCM mutation and are not real service-update evidence.

After merging integration through `fe7bcb9`, [format](21-package/21-fmt.log), [all-target check](21-package/21-check.log), [all-target tests](21-package/21-tests.log) and [strict Clippy](21-package/21-clippy.log) exited 0. The all-target test/fmt/Clippy run was on `a53c304` (same Rust production sources as the frozen package); subsequent commits corrected only packaging scripts/docs and the release package exercised those changes. The all-target check was run during the preceding diagnostics-directory guard change; final Clippy also checks that compiled code. Existing ignored crash child entry remains invoked through its parent test. No external downloads were requested.

## Still required

Coordinate the shared taskbar slot for a real ordinary-token launch from fresh extraction, real consent cancellation, install/ACL/hash checks, moving the extracted directory, a Running-service update to a different frozen build, a Stopped-service update, and uninstall with configuration/history/original-file preservation. The parent plans to install this frozen service, update to the later integrated ticket-09 package, validate local TCP collection, then uninstall. Those observations and the running/stopped update distinction must be recorded before ticket 21 is resolved.
