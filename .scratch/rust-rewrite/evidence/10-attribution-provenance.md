# Bounded attribution provenance — source-only follow-up

## Reason and scope

Based on integration `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`. Frozen `33f7997d` UDP/IPv4 sequence14 and TCP/IPv6 sequence13 failed strict acceptance with 18/15 unattributed aggregate flow rows. The old reports discarded those rows and historical attribution inputs, so neither unrelated traffic nor a classifier defect could be established. Those actual results remain failed/unverified; this change cannot reconstruct them.

The approved change adds an explicit, one-response diagnostic flag to the existing snapshot request. Ordinary controller requests, logs, sampling, network selection, leases, sequence fences and Interrupted verdicts are unchanged. There is no packet trace, separate session, automatic persistence or capture framework. Only private named pipes, existing native TDH/callback fixtures and injected service boundaries were exercised; no product UI, SCM, elevation, actual ETW session or network/configuration action was performed.

## Public behavior

- `PipeClient::request_snapshot_with_attribution_diagnostics()` uses command3/byte5=1; all subsequent bytes must be zero. Unsupported bits disconnect the requester. Existing command3/byte5=0 remains unchanged.
- `ProcessSnapshot.attribution_diagnostics` is optional, serde-default and absent from ordinary serialized replies. Opt-in replies retain the same session/sequence/time/interval/selection/effective interfaces and accepted rows/totals/state/error as ordinary replies for that interval.
- Both modes call the same classifier. It now describes its existing rejection as `NoExactConnectedAddress`, `MultipleExactInterfaces` or `TunnelPrefixConflict`. Rejected rows remain outside accepted flow/process totals and still make the interval Interrupted.
- Diagnostic evidence contains rejected identity/birth/name, protocol, endpoints and upload/download bytes, plus the stored topology used for that exact classification. Caps are 32 rejected aggregate rows, 32 interfaces, 32 addresses/interface and 256 name characters. Omitted row/interface/address/name counts remain explicit. A truncated topology cannot be claimed to replay every decision. The existing 1MiB message bound and client validation remain in force.
- The helper's `--attribution-diagnostics` flag preserves global evidence before narrowing accepted rows to fixture PIDs. Its strict acceptance predicate is unchanged. Sensitive raw process names/endpoints/interface addresses must stay in explicitly selected external reports; developer guidance is in `docs/testing/process-network.md`. No personal runtime payload is committed.

## Verification

The first red test failed because the public opt-in method did not exist. A second, explicit wire-necessity experiment temporarily sent the ordinary snapshot flag from that method: the real-pipe assertion failed on absent evidence (`Null` versus expected omitted-count0). That experiment is not presented as a native classifier failure or as an original-source runtime red. Restoring the opt-in made the same real-pipe path pass.

The final 14 network tests, 10 service tests, two sampler/native-decoder tests and 15 process-monitor library tests passed (**41 focused tests**). They cover same-interval ordinary/diagnostic equivalence, all three classifier reasons, literal omission counts (65 unknown rows →32 retained/33 omitted;40×40 topology addresses →32×32 retained/576 omitted), Unicode name truncation, ordinary-response absence after the diagnostic reply, unsupported flag disconnect, existing TUN/selection/loss/identity semantics and controller retention/recovery behavior. Strict offline all-target Clippy and fmt check passed. Logs are in [10-provenance](10-provenance/).

No actual acceptance item is closed. A separately reviewed new service/helper package and coordinated runtime observation are still required to gather rejected-flow provenance on this machine. No new package or actual run was created here.

## Dedicated integration merge — 2026-10-17

Reviewed candidate `9c3e2b0d05fd1c241699b13f0d79373c2b779f63` is a direct child
of exact root `a8444cdd`. It merged without conflicts as
`6d506706a7a6342835db557ac415ea178b094da6`; the complete merge tree equals the
reviewed candidate. Independent [Spec](10-provenance/attribution10-provenance-spec-review.md)
and [Standards](10-provenance/attribution10-provenance-standards-review.md)
reports both have zero findings; copies were hash-compared with their unchanged
external originals.

The merger inspected the preserved 41 focused passes and strict all-target
Clippy/fmt evidence, and passed its own source whitespace, tree equality and
`cargo fmt --all -- --check`. No full suite was repeated for this identical,
conflict-free source. Ordinary replies, classification verdicts and rejection
accounting remain as reviewed; this is bounded opt-in evidence, not relaxed
acceptance or a reconstruction of the old discarded rows.

Ticket 10 remains in-progress, all actual acceptance checks retain their prior
status, and the frozen `33f7997d` UDP/IPv4 and TCP/IPv6 windows remain
failed/unverified. Resolved total stays 22 / 48. This merger performed no UI,
input, SCM, UAC, ETW, network, package build or other runtime action.
