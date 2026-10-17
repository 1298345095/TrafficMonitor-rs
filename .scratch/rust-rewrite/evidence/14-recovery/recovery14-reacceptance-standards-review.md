# Ticket 14 reacceptance preparation — Standards review

Base: `a8444cdd3652a50cad2b1ab5983b727bc5f5b7de`.

Candidate: `432a4bfdc60893079a9ab1ac1d1f7a706155a9cd`.

Commits: `069f2ae0be7b123a042eda29c42250513d41b3d5`, `432a4bfdc60893079a9ab1ac1d1f7a706155a9cd`.

Comparison: `git diff a8444cdd3652a50cad2b1ab5983b727bc5f5b7de...432a4bfdc60893079a9ab1ac1d1f7a706155a9cd`.

**PASS — zero actionable documented-standard violations or Fowler-baseline findings.**

`src/process_monitor/etw/ownership.rs` borrows the existing `RunLog` transiently through crate-private startup. No logger or callback lifetime is retained by the collector. The extracted native boundary retains owned, aligned `Properties` storage and the fixed logger name. Lifetime failure/live-owner refusal still precedes QUERY; exact-GUID proof still precedes STOP. Native statuses and record-removal decisions retain their earlier meanings, including failed-start cleanup. Ignored logging errors cannot replace those control results. The narrow closure parameters test the actual decision boundary without introducing a public framework. Operation records distinguish absence, refusal, attempt and native outcome; existing `RunLog::record` flushes before returning.

`tools/inject-collection-fault.ps1` adds fixed-name QUERY only. Its x64 properties layout, output allocation lifetime and finally-based release are consistent with native ownership requirements. GUID derivation matches Rust's session XOR. The old process handle remains pinned across the liveness/owner/QUERY brackets; the new replacement handle is closed in `finally`. Existing fault guards and suspend restoration are unchanged. Raw exit codes, actual sample brackets and maximum gaps remain observations, not automatic timing/reclamation acceptance. The direct-orphan predicate requires both dead-lifetime brackets, matching owner identities and successful exact-GUID QUERY.

Reviewed repository/domain/ADR 0005–0007, Cargo and unsafe guidance, immutable source/tests and preparation evidence. No additional actionable smell: the two cleanup paths have distinct lifetime and record policies. Supplied focused/library and pure-data test results were not rerun. No builds, P/Invoke, UI/input, SCM, ETW or fault actions performed; actual reacceptance remains pending coordination.
