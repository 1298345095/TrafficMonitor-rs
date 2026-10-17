# Ticket 44 integration review — 2026-10-17

**Source corrections merged; ticket remains in-progress.** Dedicated merge
`f694e179afa58935ce648866390b84c4d244888d` integrates author handoff
`a46d1f28f927cbc3310a64cf31927326cfcb0992` into root `99f5b640` without conflicts.
The full merge tree equals the handoff. Production source, examples, manifest
and build files equal reviewed `aff675a641f7b9aba90d199044584dc95bb740fe`.
The later test-only tooltip diagnostic is the same as `e3ec1d1`; the final
`a46d1f2` tail adds documentation only. Existing recovery/skin/ranking ancestry
and the frozen service batch evidence are preserved.

| Axis | Preserved original | Narrow source disposition |
| --- | --- | --- |
| Spec P2: small work area / high-DPI overflow | [Original](44-ranking/ranking44-spec-review.md) | [PASS](44-ranking/ranking44-spec-closure-review.md) for fix `04116b6`: uniform density fits the complete popup/footer to the physical work area, while retaining actual monitor-DPI margins |
| Standards P3: replacement font lost during partial layout failure | [Original](44-ranking/ranking44-standards-review.md) | [PASS](44-ranking/ranking44-standards-closure-review.md) for fix `3157334`: both popup/options finish fallible placement before font publication and retain the old owner until all controls switch |

All four reports are copied unchanged and hash-compared with their external
originals. These dispositions close the reported source findings, not actual
desktop interaction acceptance.

The merger inspected final all-target logs: **207 passed, 0 failed, 2 existing
intentional ignored**, across 56 target summaries. Final strict all-target
Clippy and the private tooltip diagnostic pass are retained in
`44-ranking/`. Its own source/tree equality, source whitespace and
`cargo fmt --all -- --check` passed. No full suite was repeated for this
conflict-free merge of the same production code and tested diagnostic.

The [qualified actual evidence](44-ranking-interactions-verification.md) belongs
to immutable old source `17a2dbe`, EXE SHA-256
`AAC2EB5D21A2B39181C46632727901684B3D8F3A327194EA9AA6C9454E9ED14A`.
Its failed native-tooltip coexistence check remains failed. Private reproduction
establishes a last-class-match tooltip-HWND lookup ambiguity; it does not
retroactively establish actual coexistence. Actual pin/unpin, forced-dark and
context-menu steps were not reached. Synthetic/private DPI tests do not claim
an actual system-DPI transition. Actual screenshots show disabled/unavailable
states, not successful basic sampling or positive live Top 5 rates.

The separately archived corrected fixture from `e3ec1d1`, EXE SHA-256
`A5393C42CA1832E2D9A92ACE264F35BCD081EDF2991BB83A887AE28D9336432D`, remains
**unexecuted**. It is not substituted for the old actual run. The preserved
`actual-17a2dbe` evidence tree is `40708194785decdb43a520d704c7702416be8b83`;
no actual record was changed during this merge.

Ticket 44's Progress stays in-progress and all acceptance boxes stay unchecked;
resolved total remains **21 / 48**. This merger performed no actual desktop,
pointer/input, SCM, UAC, ETW, network or system-DPI action.
