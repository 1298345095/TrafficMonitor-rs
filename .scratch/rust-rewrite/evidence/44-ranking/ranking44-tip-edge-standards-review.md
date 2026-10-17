# Ticket 44 native-tooltip edge — Standards review

Base: `c17c803f1801dd3476d6becd46ad74757d751a68`.

Candidate: `41fef0ac0caad6e3b711151aa39bf918e75d03d7`.

Comparison: `git diff c17c803f1801dd3476d6becd46ad74757d751a68...41fef0ac0caad6e3b711151aa39bf918e75d03d7`.

Production fix: `664a3c44582a6b8b80b9221061babd87a8201d8a`; strict capture preparation: `f8ced73a94d4c8acd888b72f3ad44e8b664818e1`.

**PASS — zero actionable documented-standard violations or Fowler-baseline findings.**

`src/process_ranking_window/native_tip.rs` extracts the existing resource adapter with cohesive native-tooltip ownership. Its HWND owner is established before fallible tool registration, so failure invokes destruction. The UTF-16 buffer remains owned through native use and is released after tooltip destruction; local TOOLINFO and monitor/rectangle outputs remain valid for synchronous calls. Added unsafe blocks explain pointer/resource lifetimes, consistent with ADR 0005 and unsafe-checker documentation requirements.

The controller retains its scoped physical DPI context across observation, work-area lookup and placement. The adapter measures actual native window dimensions, uses the shared pure placement function before activation, and repeats measurement/placement afterward for first activation and changed text. Native errors propagate through the existing observation Result rather than inventing geometry. The extracted module owns native resource mechanics; the public geometry function has a concrete test/adapter caller and is not speculative infrastructure.

The new native regression uses the production adapter on a non-input desktop and checks retained text, changed extent, stable repeated placement, hiding, destruction and DPI restoration. The v3 helper rejects off-monitor captures before copying pixels, also checks anchor work-area containment and owned hit-test points, and retains the prior v2 failure artifacts and qualification. This review does not convert those failed/clipped observations into a live pass.

Reviewed fixed source/tests, repository/domain/ADR rules and unsafe guidance. Supplied targeted results were not rerun; full gate and actual reacceptance remain separate. No builds, UI/input, native execution, SCM or source changes performed. Original ticket 44 Standards and font-closure reports remain unchanged.
