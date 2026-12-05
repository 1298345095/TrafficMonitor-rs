# Ticket 21 independent review and integration

Reviewed fixed base `01ca895847b0ef111ba714d1ff8dee6e03ba76c5` against initial candidate `ebf0b19d402b743647b284ba93d6543f86c04225`. Two independent reviewers examined Standards and Spec separately. No service, UAC, ETW or visible desktop mutation was performed during this review or its integration checks.

## Standards

One P2 was found: maintenance called `RunLog::start_service` and `normal_exit`, sharing `last-service-run` with the live collector. A running update therefore falsely reported an unfinished collector exit, replaced its marker with the helper's normal-exit marker, and could hide a later collector's missing exit. This contradicted the specification's requirement to identify service failure/recovery runs and preserve a missing normal-exit observation. No other concrete documented-standard violation, actionable baseline smell or new FFI soundness defect was found.

The implementer corrected this in `19e4af44ca3e8338a502273ca2a5f94b5fbb20ea`: the shared maintenance boundary now uses a distinct `maintenance` role, `last-maintenance-run`, and role-filtered retention. The merger independently inspected the narrow fix and behavioral regression. Successful and failed maintenance preserve the actual active collector marker byte-for-byte; maintenance retains both outcomes, and a later collector start still detects its prior unfinished run. The regression passed again in the combined suite. The initial package remains historical and is not an installation candidate.

## Spec

No additional implementation defect or scope creep was found. Required ordinary-token desktop startup from fresh extraction and coordinated real installation, Update cancellation, moved-extraction/fixed-path operation, cross-build Running update, uninstall and data preservation observations remain pending. Ticket 08's administrator evidence belongs to its older build. Ticket 21 correctly stays **in-progress**; private filesystem transaction tests and package loading do not establish real maintenance acceptance.

## Independent package verification

The corrected frozen candidate is `9adec80cc10c71fbed98cdf460ead47112532c11`; its package source is `19e4af44ca3e8338a502273ca2a5f94b5fbb20ea`, tree `dd5ec3f11a714083625ae2a7cdbd6182da908acd`, BUILD_ID `0.1.0-19e4af44ca3e-1792233645411`. The merger read the ZIP bytes directly, checked all twelve entries against the external receipt and the eleven-payload-file PACKAGE manifest, and compared every entry with clean extraction. The source tree, source README, unique embedded BUILD_IDs, symbol manifest hashes, raw LLVM EXE CodeView/PDB GUID+age pairs and actual imports also matched. Neither binary imports a separate Visual C++ runtime. [Raw independent result](21-merger/merger-independent-verification.json).

ZIP SHA-256: `AAEF48D0519D4220CB3A08347B410428A8BEAA1A5F772A2917D25EAD34804F8C`. The archive remains at `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate5/TrafficMonitor-rs-0.1.0-19e4af44ca3e-1792233645411-windows-x64.zip`. These checks launched neither product executable.

## Integration

Merge `c0844127fcec5fb9a7608e5a3ece7fab735af413` integrated candidate `9adec80` without conflicts. On that merged source, `cargo fmt --all -- --check`, locked/offline all-target check and tests, and locked/offline all-target Clippy with `-D warnings` all exited 0. The suite passed 90 tests; the existing ignored crash child entry is invoked through its parent test. Checks used process-local `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-integration` and `CARGO_BUILD_JOBS=2`.

Raw logs: [format](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/21-merger/21-merger-fmt.log), [check](21-merger/21-merger-check.log), [tests](21-merger/21-merger-tests.log), [Clippy](21-merger/21-merger-clippy.log). This evidence-only follow-up does not relabel the frozen package as containing a later source commit or complete pending acceptance.
