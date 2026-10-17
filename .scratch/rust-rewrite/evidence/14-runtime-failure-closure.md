# 14 runtime fatal-stop recovery boundary

The [original independent Standards report](14-recovery/recovery14-scm-delay-standards-original.md) is preserved verbatim, including its P2 finding against frozen `2114c6e`. Its source remains `E:/RIIR/TrafficMonitor-rs-notes/recovery14-scm-delay-standards-review.md`; no review result was overwritten. Root's [separate original Spec review](14-recovery/recovery14-scm-delay-spec-original.md) had zero findings. This note records the author's correction and evidence; the later independent disposition is recorded below.

## Finding and boundary

The controller correctly stopped issuing ordinary Start after failed stopped status, but the runtime could still report `SERVICE_STOPPED` with a nonzero error when its loop returned `Err`. With the default non-crash failure flag false, that reported stop does not queue recovery. Clients could therefore wait indefinitely. Changing this flag during Update is insufficient for the current boot: Microsoft's [SERVICE_FAILURE_ACTIONS_FLAG](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actions_flag) documents both the false/true distinction and the next-system-start activation boundary. Context7 returned no exact flag documentation; direct Microsoft documentation supplied the decision-critical facts.

The runtime completion branch now attempts the existing flushed `service/run failed` diagnostic, then aborts its own service process without reporting `SERVICE_STOPPED`. The installed [failure actions](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsw) therefore cover this failure form without a new flag, reboot, installation change or client delay timer. Normal completion still reports stopped with code 0. If diagnostics are unavailable, fatal exit still occurs; there is no guarantee that an unavailable log can record the cause or that abort creates a dump.

## Red / green at the production finish seam

The old completion branch was first extracted without changing its behavior into private `runtime::finish`, called by the real `run` path. Only native status reporting and fatal process termination are injectable in unit tests; no production fault command was added. Command `cargo test --lib service::runtime::tests` ran two tests: the normal-stop case passed and the failed-runtime case [failed](14-recovery/ticket14-runtime-finish-red.log) because the old branch reported stopped with error 109 instead of taking fatal exit.

After the correction, three focused tests pass: a real service `RunLog` contains the raw failure code and remains marked unfinished before the fatal callback; successful completion after real `normal_exit` reports stopped 0 and retains its normal marker; unavailable diagnostics still take fatal exit without reporting stopped. This tests the actual production completion decision and file flush ordering, rather than mirroring the controller's status enum. Native callbacks are replaced at the boundary: the tests neither abort the test process nor register a service, and do not prove native SCM timing.

The existing clean0/never-started1077 activation and failed-stop client behavior remain unchanged. All actual 14 restart timing and orphan acceptance gaps remain pending coordinated validation. No additional SCM, ETW, desktop, UAC, reboot or live fault operation was performed for this correction.

## Independent closure and final convergence

The [narrow Standards re-review](14-recovery/recovery14-runtime-failure-closure-review.md) passed exact `5b009d2..f574f226c7cf420e133a5bf25c49d476bdb08462`, resolving the preserved P2 with no new findings. Merge `250b9701a54ab5f5f29f4f1f07dab0716986408f` includes exact root `6f2b5436c667ab5cb3307722a3b9e20ec6960842` runtime evidence. `git diff --exit-code f574f22 HEAD -- src tests examples` confirmed source equality; no suite was repeated for this documentation-only merge. The frozen correction's three focused runtime regressions, all 25 library tests, strict all-target Clippy and formatting check pass. Live timing and orphan reacceptance are still pending and the historical source-33 failure is preserved.

## Dedicated integration merge — 2026-10-17

Handoff `6c8a360270a97afbd792cadb176e81cb78a36619` merged without conflicts into
`codex/rust-rewrite` as `6fea8748c97538d8f6d3dd9dc158b9d261e48863`, preserving
root `6f2b543` and existing skin/ranking ancestry. The entire merge tree equals
the handoff; source/tests/examples/manifests/build files equal independently
reviewed `f574f226`. The handoff tail adds evidence only. The original Spec
review's 0 findings, original Standards P2, and final narrow PASS remain
unchanged; the final closure copy was hash-compared with its external original.

The merger inspected the existing 25-library-test, three focused runtime
regression, strict all-target Clippy and formatting logs. Its own source
whitespace, exact-source/tree equality and `cargo fmt --all -- --check` passed.
No test suite was repeated for a conflict-free merge with no new integration
source. This closes the reported source P2, not machine recovery acceptance.

Ticket 14 remains in-progress; the frozen `33f7997d` ExitProcess delay failure
and direct orphan-reclamation gap remain unchanged. No new package, live SCM,
UI, UAC, ETW, fault or other runtime action occurred in this merger pass.
Resolved total remains 21 / 48.
