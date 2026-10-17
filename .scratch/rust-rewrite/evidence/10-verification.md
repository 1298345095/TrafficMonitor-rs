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
