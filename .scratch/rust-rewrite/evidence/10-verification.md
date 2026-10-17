# 10 — UDP, IPv6 and network attribution implementation

Implementation started from integration `316b822` in managed worktree `ticket10-network-protocols`, branch `codex/ticket10-network-protocols`. This is implementation/fixture evidence. No native ETW session, SCM mutation, elevation, desktop/taskbar launch, route change or TUN reconfiguration was performed. The service was uninstalled after the prior coordinated 09/21 verification and was not reinstalled here.

## Implemented boundaries

- Native TDH decoding now accepts exact classic TCP and UDP Send/Recv IPv4/IPv6 records, with payload PID/size, direction, addresses and network-byte-order ports. The original TCP decoder remains available; session ownership, callback lifetime/join and event/buffer-loss identity invalidation remain intact. Unresolved process identities are queried again rather than cached indefinitely.
- Bounded flow rows preserve process identity, TCP/UDP, endpoints, exact interval byte counts and attributed interface. Existing process totals/rate APIs remain. Flow capacity is 256, preserving the 1 MiB frame bound alongside the existing maximum process-name lengths.
- Pipe command 4 carries Automatic/Specific/All plus the LUID. Selection is per connection; it preserves leases and fences prior/crossing sequences. Basic and process monitoring share the OS LUID/default-route enumeration. Native topology changes discard the crossing interval. Unknown/ambiguous address attribution is Interrupted; OS address-table failures are Failed.
- The final policy does not blacklist TUN/virtual traffic. It excludes only non-accounting ETW event kinds; distinct application/proxy/socket/protocol transfers remain distinct. The detailed baseline comparison and pending acceptance are in [the procedure](../../../docs/testing/process-network.md).

## Executed and pending evidence

The native fixture covers all four TCP/UDP × IPv4/IPv6 combinations in both directions through real Windows TDH, then publishes sampler snapshots with literal 12,288-byte observations and measured two-second intervals. This proves the decoder/sampler boundary, not real ETW delivery. The first native red log stopped at an incomplete module; it is not presented as a runtime decoder failure. Subsequent pipe-selection red failed on missing `select_network`, then passed through a real ordinary-permission Windows named pipe. A separate stale-lease regression first returned Available for pre-request data and passed after adding the sequence fence. The TUN-policy regression failed with the initial name/path suppression and passed after its removal; unique TUN/physical/proxy-PID and same-PID distinct endpoint cases are retained.

Raw logs are under `E:/RIIR/TrafficMonitor-rs-notes/ticket10-*`; builds use `build-ticket10` with two jobs and the Windows SDK resource compiler directory set only in the build process. Final verification and exact commits are appended after the last source change. Fixture-only helper reports explicitly say capture was not verified.

Real TCP/UDP × IPv4/IPv6 service delivery, selected-network UI propagation, actual interface/network transitions and real TUN duplicate provenance remain pending. Ticket 10 stays in progress and its acceptance checkboxes are not closed by the fixture results.

## Final implementation handoff

The source commits are `cc07ad0` (protocol/flow/selection core), `2eddf1d` (reviewed TUN transport policy, lease fences, helper and logs), integration merge `62c0f3d` (integration `84fe476`, preserving GPU exports plus the shared interface-table access), and `92111482bda05eeba3511c358de5d36c27851606` (TUN fake-IP ambiguity/transition regressions and preservation of native query error codes). The final tree has no uncommitted source changes.

On the merged tree, `cargo test --offline --all-targets` passed **130 tests** with two existing deliberate manual/crash tests ignored. The final seven focused network tests, strict all-target Clippy (`-D warnings`) and fmt check passed. The final focused suite additionally verifies that the new decoder excludes the control/Copy/Retransmit event kinds. After review, a physical-local-IP/TUN-fake-IP fixture first incorrectly reported Available; the correction reports Interrupted rather than claiming a physical interface, and the topology-change fixture discards the crossing interval then recovers on a fresh sequence.

The selected red/green logs, merged full-suite log, final focused/Clippy/fmt logs and four ordinary-permission transport-only reports are preserved under [10-fixtures](10-fixtures/). All four helper reports contain `transport_passed=true` and `capture_verified=false`, with literal 65,536/32,768 application-byte workloads. These implementation binaries/reports are not a frozen product/service acceptance candidate. Build the helper again from the same reviewed clean integrated source/static-CRT flags as the future package, and record its separate hash/receipt as described in the procedure.

Desktop selection forwarding remains with ticket 15 and the shared controller with ticket 14/11; ticket 10 owns the pipe/service semantics. No separate controller, window worker or second ETW session was added here. No ticket acceptance checkbox was closed and no original configuration/history file was intentionally edited.

The latest integration `4908a34` was merged at `a017e5f` after the checks; that merge contains ticket-28 documentation/evidence only. Final source correction `98af2d582354c1d213b9548c2d7909c13ccc921b` keeps the attribution error text stable while incomplete-flow counts fluctuate, so routine incomplete intervals do not produce one default error-log entry per sample. The counts remain in snapshots. Its seven focused tests and strict all-target Clippy passed; those two logs are included in the fixture directory. No runtime acceptance was added by these final changes.

## Independent spec review correction — select before acquiring a lease

The correction starts from exact immutable foundation `439af8a` (the existing implementation branch fast-forwarded to it). The shared controller selects a network, consumes its acknowledgement, then requests collection. If another lease keeps the session active, `SelectNetwork` fences the current sequence plus one, but the first `Request(true)` previously replaced that stronger fence with the current sequence. The crossing interval could consequently be exposed as Available under the new choice.

A real Windows named-pipe regression keeps one lease active, publishes session 20 / sequence 10, and performs select Specific(10) → selection acknowledgement → Request(true) → request acknowledgement on a second connection. Sequence 10 must remain Starting; the crossing sequence 11 must also remain Starting with no rows/flows and a zero interval; sequence 12 may become Available with the literal 1,000 upload bytes attributed to interface 10. Before the correction, the sequence-11 assertion received Available (preserved `ticket10-select-request-red.log`).

The request now preserves the maximum of the pending selection fence and current snapshot sequence **only when the session IDs match**. Initial same-choice Automatic still accepts the next interval, an active lease's repeated request retains its fence/request count, and a different session resets the old selection fence rather than carrying its sequence into the new session. No controller, snapshot schema, collector, or identity API changed.

All 11 network boundary tests, 10 service tests and four shared-controller tests passed, followed by strict all-target Clippy. The red/green, service/controller and Clippy logs are preserved under [10-fixtures](10-fixtures/). No real ETW, SCM, elevation, UI, or system-network changes were performed; this correction does not close the remaining real protocol/TUN acceptance items.
