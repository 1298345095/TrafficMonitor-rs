# Ticket 14 reacceptance preparation: independent Spec review

Reviewed immutable candidate `432a4bfdc60893079a9ab1ac1d1f7a706155a9cd` against exact base `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`; commits `069f2ae0be7b123a042eda29c42250513d41b3d5` and `432a4bfdc60893079a9ab1ac1d1f7a706155a9cd`. No builds, scripts, native queries, UI, service, ETW or fault actions were executed.

**Actionable Spec findings: none. Missing narrow-scope requirements or scope creep: none identified.**

Ticket 14:23 requires “记录故障类别、尝试及最终结果”; spec:79 requires correlated operation/result/Windows-error fields, and spec:81 rejects default per-packet/per-sample logging. The transient existing `RunLog` borrow adds rare ownership records without retained logging machinery (`etw.rs:99–115`, `ownership.rs:36–263`). Existing dead-lifetime checks, fixed logger query, exact-GUID gate, STOP status propagation and owner-file removal policies remain equivalent to base. Proof/query and attempt are flushed before native STOP; outcome records preserve raw native status. Failed-start cleanup is separately named and retains its previous clear-on-success/foreign/absent, retain-on-failure behavior.

The helper adds read-only fixed-name QUERY and observation fields, without altering injection targets or methods. Its direct-orphan predicate requires both pinned-lifetime brackets dead, both owner reads matching the old PID/birth/session, successful QUERY and the independently derived exact old GUID (`inject-collection-fault.ps1:19–26`). A new PID/GUID alone cannot qualify. Schema 2 retains raw SCM exits, sample brackets, achieved maximum gaps and native process exit/replacement birth times; requested 25 ms polling is not called achieved timing or an automatic full PASS.

The prepared lanes preserve two active clients, fresh heartbeat/baseline checks, actual failure-action ordinal accounting and cleanup. They distinguish private real-pipe disconnect coverage from unperformed installed-handle break acceptance. The fatal-Err blocker is explicitly optional future work, not a new gate. Missing operation logs or witnesses remain an evidence gap.

Inspected five focused test paths/existing logs and the pure-data PowerShell test: native STOP/query calls are injected in the former; the latter compiles declarations and exercises data predicates only. Reported 29 library tests/strict Clippy/fmt are private gates, not live acceptance. Frozen source-33 timing failure, direct orphan gap and remaining live checks stay open; preparation grants no runtime authorization.
