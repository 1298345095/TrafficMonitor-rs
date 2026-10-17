# Ticket 12 Standards review

Candidate: `ddcd59961410822efa8b5129fa51475471e53ffb`; comparison: `git diff 439af8a8777c18717c8641f1af08b855ae127da7...ddcd59961410822efa8b5129fa51475471e53ffb`. Commit list: `ranking12-review-commits.txt`.

## Documented-standard finding

**[P3] Release partially allocated screenshot resources.** `examples/ranking_acceptance/native.rs:187–191` acquires `dc`, `memory`, and `bitmap`, then executes `if dc.is_invalid() || memory.is_invalid() || bitmap.is_invalid() { return Err(...) }`. If a later allocation fails, earlier successful allocations bypass `ReleaseDC`, `DeleteDC`, and/or `DeleteObject`. This violates ADR 0005's explicit responsibility to implement “资源生命周期管理” and contradicts this function's SAFETY cleanup claim. Use resource owners or release every successfully acquired resource before this early return. This affects the fixture's exceptional allocation path, not production ranking rendering.

## Heuristic judgement call

**Possible Data Clumps.** `src/display_settings.rs:133–137` stores one logical display row across four parallel vectors: `lines`, `width_hints`, `items`, and `process_parts`. The new hunk at 360–362 must update `content.lines[index]`, `content.width_hints[index]`, and `content.process_parts[index]` together. Row reordering/construction now requires preserving four-way positional agreement. A `DisplayRow` containing the item, formatted text, hint, and optional process parts would keep that invariant local. This is an optional Fowler-baseline design suggestion, not a documented-standard breach or an observed runtime failure.

No further actionable standards findings. Production icon ownership transfers once; PID creation time gates lookup; popup fonts/icons/DCs/bitmaps have appropriate native lifetimes. Publisher consumes intervals and performs copy-on-write ranking work before taking the publication mutex. Retained import promotion uses authorized snapshots and rollback rather than reopening original files, consistent with ADR 0002.

Reviewed AGENTS/domain/glossary/applicable ADRs, ticket 12, evidence, and pinned source. Manifest code supports the documented distinction between manifested production/tests and the explicitly linked acceptance example. Earlier unavailable-path desktop evidence is not treated as final positive ETW coverage. No tests, UI, SCM, ETW, Run, DPI, source, or Git mutations were performed. Known foundation Automatic fencing and already-reviewed retention correction are not new ticket 12 findings.
