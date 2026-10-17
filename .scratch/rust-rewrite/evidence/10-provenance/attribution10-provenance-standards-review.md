# Ticket 10 attribution provenance — Standards review

Base: `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`.

Candidate: `9c3e2b0d05fd1c241699b13f0d79373c2b779f63` (single commit, `feat: expose bounded opt-in attribution provenance`).

Comparison: `git diff a8444cdd3652a50cad2b1ab5983b727bc5f5b7de...9c3e2b0d05fd1c241699b13f0d79373c2b779f63`.

**PASS — zero actionable documented-standard violations or Fowler-baseline findings.**

`src/process_monitor/attribution.rs` keeps classification in one `locate`/`select_interval` path for ordinary and diagnostic replies. The new reason enum describes existing rejection branches. Evidence copies owned flow identities and topology values; no IP Helper allocation or raw pointer escapes. Adding serde derives does not make deserialized topology reach the native query's pointer traversal. The response caps are enforced while constructing evidence and checked by `PipeClient::receive_snapshot`; name truncation counts Unicode characters and omission counters expose discarded evidence.

`src/service.rs` accepts only snapshot command 3's exact flag 0 or 1 with zero reserved bytes. The opt-in is taken from the current request, with no persistent per-connection flag. Selection, lease and sequence handling remain shared; the stale-sequence fence also clears diagnostics. The stored topology and snapshot are used in the same synchronous server pass, and existing message-size and authenticated-pipe boundaries remain intact. No new native resource owner or callback lifetime is introduced, consistent with ADR 0005's resource-lifecycle responsibility and ADR 0007's two-process boundary.

Reviewed AGENTS, domain/glossary, issue conventions, applicable ADRs, Cargo rules, unsafe guidance, changed source/tests, and `10-attribution-provenance.md`. Supplied real-pipe/decoder/limit test logs support the stated source scope; builds, tests, UI, SCM and ETW were not run here. No actual acceptance item is certified by this review, and the author explicitly preserves the frozen package's failed/unverified windows.
