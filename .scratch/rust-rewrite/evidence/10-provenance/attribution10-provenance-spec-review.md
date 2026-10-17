# Ticket 10 provenance: independent Spec review

Reviewed immutable candidate `9c3e2b0d05fd1c241699b13f0d79373c2b779f63` against exact base `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de` using the three-dot diff and immutable source. The range contains one commit, `feat: expose bounded opt-in attribution provenance`. No builds, tests or runtime actions were performed.

**Actionable Spec findings: none. Missing narrow-scope requirements or scope creep: none identified.**

The approved scope is “an explicit, one-response diagnostic flag” with ordinary requests, selection, leases, fences and Interrupted verdicts unchanged (`evidence/10-attribution-provenance.md:7`). This is implemented by command 3/byte 5=1, strict reserved-byte validation and per-request dispatch (`service.rs:273–338,541–552`). There is no retained diagnostic connection mode; ordinary serialization omits the optional serde-default field (`process_monitor.rs:124–129`). The selection fence also clears diagnostic payloads.

Both reply modes execute the same classifier and accounting path (`attribution.rs:356–414`). Converting its existing three rejection branches from `None` to typed reasons preserves their priority and predicates. Rejected rows stay outside accepted totals and still produce Interrupted, satisfying spec:37 “中断不能伪装成真实的零流量” and issue 10's explicit unavailable-state requirement. The saved interval and its stored topology are used together; no later topology query reconstructs the decision.

The 32-flow/32-interface/32-address/256-character limits and explicit omission counts cover all added collections/names (`attribution.rs:26–138`); client validation and the existing 1 MiB message cap remain. The helper requests evidence only with its flag, requires an explicit output path, retains global rejected evidence before fixture-row filtering, and leaves the strict predicate unchanged (`network_acceptance.rs:178–182,239–256,314–325`). No disk logger, history, packet framework or default raw logging was added, consistent with spec:81.

Inspected the real-pipe test source and existing focused logs for same-interval equivalence, one-response absence, all three reasons, bounded omissions, Unicode names and malformed flags. The wire-necessity experiment is honestly distinguished from a classifier/runtime red. New actual acceptance is pending; frozen `33f7997d` UDP/IPv4 and TCP/IPv6 failures remain failed/unverified and cannot be reconstructed or cleared by this source change.
