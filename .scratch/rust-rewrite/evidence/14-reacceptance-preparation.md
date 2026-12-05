# 14 reacceptance preparation and operation diagnostics

2026-10-17. The ticket14 worktree fast-forwarded cleanly to exact integration `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de` before source work. The coordinator approved only preparation, private tests and the narrow existing-RunLog diagnostic seam. Previous live permissions are exhausted. No new service/ETW/UAC/fault/desktop operation or frozen product package rebuild was performed; source-33 failure verdicts remain unchanged.

## Prepared plan

[The concrete lanes](../../../docs/testing/collection-recovery-reacceptance.md) retain two active clients during faults, ordinary clean-stop activation, configured action ordinals, native process times plus monotonic brackets, operation-level orphan proof and cleanup. They distinguish the private real-pipe disconnect regression from an unperformed installed-service handle break. Any further privileged lane requires fresh coordinator/user approval. The optional fatal-Err pipe blocker is a future probe, not another gate or consent burden in this batch.

## Narrow production diagnostic delta

Existing `&mut RunLog` is borrowed transiently through crate-private `TcpCollector::start_owned` into `Owner::claim` / `failed_start`. No logger, callback, new audit state or framework is retained by the collector. The original lifetime, fixed-name query, exact-GUID checks, native STOP decisions and record-removal conditions are unchanged. New rare default records identify live/unverified lifetime refusal, absent/failed/foreign query, the flushed reclaim attempt, then native STOP status/outcome. Old PID/birth/session and both GUIDs correlate the operation; `old_alive=false` is explicit after the existing lifetime check. Failed-start cleanup is a separate operation with native status and its own session context. Best-effort logging does not gate ownership or native actions.

[Red](14-recovery/ticket14-reclaim-log-red.log) first recorded the missing diagnostic boundary API. [Five final focused tests](14-recovery/ticket14-reclaim-log-green.log) use actual files and the production private boundary: native STOP callbacks read the flushed proof/attempt record before returning 0 or 5; lifetime failure/live owner, query denial/absence, zero and distinct foreign GUIDs never issue STOP or claim reclamation; failed-start cleanup retains its existing clear-on-success / keep-on-failure policy. Native logger control is replaced at the test boundary; no ETW session was queried or stopped. The original current-process lifetime check is read-only. [29 library tests](14-recovery/ticket14-reacceptance-lib.log), [strict all-target Clippy](14-recovery/ticket14-reacceptance-clippy.log) and [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/14-recovery/ticket14-reacceptance-fmt.log) pass. A final test-literal lint cleanup was checked by the five focused tests and strict all-target Clippy.

## Fault-observer delta

The existing external helper keeps its fixed-target injection/identity guards and adds read-only fixed-name ETW QUERY. Schema 2 retains raw SCM exit codes, actual 25 ms requested-poll brackets and achieved maximum gaps, pinned lifetime checks around two owner reads and QUERY, direct-orphan witness count, old process exit FILETIME, and verified replacement process birth FILETIME. No automatic full timing/reclamation PASS is introduced. New-PID/Running observations cannot alone establish SCM delay or an orphan. Operation logs supply direct native STOP evidence when the external sampling window is missed; absence of that evidence remains a gap.

The pure-data test is executable as `pwsh -NoProfile -File tools/tests/collection-fault-observation.ps1`. [Red replay](14-recovery/ticket14-observation-red.log) uses that test with the exact original `a8444cdd` helper in an isolated external fixture directory, reproducing its missing direct-orphan predicate. [Green](14-recovery/ticket14-observation-green.log) checks parsing, compiles only the C# declarations, checks x64 layout and the Rust/actual-session GUID fixture, then rejects live/unknown lifetime brackets, changed/missing owners, query errors, zero/foreign GUIDs and untrusted expected-GUID metadata. It invokes no P/Invoke, timer or fault method. The helper itself was not run.

No final EXE/PDB/ZIP identity is generated here while ticket10 diagnostics may still change the combined source. Live timing, direct orphan operation and any installed-pipe disconnection acceptance remain pending coordination.

## Independent reviews and source convergence

Both immutable reviews of `a8444cdd..432a4bfdc60893079a9ab1ac1d1f7a706155a9cd` passed with zero findings: [Spec](14-recovery/recovery14-reacceptance-spec-review.md), [Standards](14-recovery/recovery14-reacceptance-standards-review.md). Reports are preserved without changing the original external files. Merge `1d1b4223da56736fe63241358cef35acd255d5a3` includes exact integration `222f13d725c2a7daf6f4b98f7a280732962620c9` (reviewed ticket10 provenance). `git diff --exit-code 432a4bf HEAD -- src/process_monitor/etw.rs src/process_monitor/etw/ownership.rs src/service/runtime.rs tools/inject-collection-fault.ps1 tools/tests/collection-fault-observation.ps1` returned 0, preserving all reviewed14 production/harness files.

Because ticket10 adds an optional `ProcessSnapshot` field, the combined candidate ran [all-target compile](14-recovery/ticket14-provenance-convergence-check.log), [five focused ownership tests](14-recovery/ticket14-provenance-convergence-ownership.log) and [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/14-recovery/ticket14-provenance-convergence-fmt.log), all passing. No unrelated full suite, product package build or live actions were repeated. The source-33 timing failure and prior orphan/installed-pipe gaps remain historical failures or unperformed checks; the separate plan remains preparation, not runtime authorization or a new acceptance pass.

## Dedicated integration merge — 2026-10-17

Final `ad7e6874899be2cec73266f2c893299dcad8a3a7` merged without conflicts as
`f7f7f399abe3457947c73e537da8cef765bdc7af`, retaining exact integration
`222f13d7` and ticket10 provenance. The complete merge tree equals the handoff.
The merger separately confirmed all reviewed14 production/harness files and the
reacceptance plan equal immutable `432a4bfd`; both original PASS/zero-finding
review copies match their external hashes.

The merger inspected the original five ownership tests, 29-library-test,
strict Clippy/fmt and pure-data PowerShell evidence, plus the post-convergence
all-target compile/five ownership/fmt results above. Its own source/harness
whitespace, identity and `cargo fmt --all -- --check` passed. No extra full
suite was run for this mechanical merge of unchanged reviewed14 source.

This is preparation and rare operation-level logging, not new machine evidence
or a package identity. Ticket14 stays in-progress, resolved total stays 22 / 48,
and frozen `33f7997d` failure/gap verdicts remain unchanged. No UI/input, SCM,
ETW, fault, UAC or package action occurred in this merger pass.
