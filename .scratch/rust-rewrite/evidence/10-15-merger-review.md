# 10 / 11 / 12 / 14 / 15 integration verification

Runtime integration commit: `231a85e17f801338c1ec8f7ff8d745bacabcc56f` on
`codex/rust-rewrite`. Dedicated merger; no actual desktop, service, UAC, ETW,
network load, disk load, Run registration, login/logout, system DPI or original
user-data changes were performed in this integration pass. Automated native
tests use their existing private fixtures.

## Reviewed inputs and preserved ancestry

- Integration started at `4533c9df5a76a08895fa7b72eed0720b0cc310a1`, including
  independently accepted disk ticket 29 and its seven built-in display items.
- Combined foundation final `1d43049e2faca7bd67add5057bfaa150d8f8bdf1` merged
  without conflicts as `66413762c7c07bc59675168546cadabd091ce54f`. This retains
  final network fence `5d04a21259d70ba094dff14ea01ffe0918143c07`, retained
  activity correction `12cf8d307d22cf9894ce80a2361cfe8b347efbac`, shared
  Install/Update recovery policy and login/startup integration.
- Ranking candidate `ddcd59961410822efa8b5129fa51475471e53ffb` plus its direct
  child fixture cleanup `88899f841f11613cb1827bc947b41a3f0bf0a6a3` merged as
  `231a85e`; branches were merged, not replaced or cherry-picked.

## Independent review status

Original reports remain unchanged. Later reports close source findings; they do
not close separately pending real-machine acceptance.

| Axis / original finding | Original report | Final disposition |
| --- | --- | --- |
| Foundation Standards: 0 | [Standards](foundation-review/foundation-standards-review.md) | No findings |
| Foundation Spec P2 #1: selection crossing interval | [Spec](foundation-review/foundation-spec-review.md) | **Closed by source** at `5d04a21`: [final narrow PASS](foundation-review/foundation-fence-final-review.md); the [first partial review](foundation-review/foundation-fence-fix-review.md) is preserved |
| Foundation Spec P2 #2: short-lived process lost while UI coalesces | [Spec](foundation-review/foundation-spec-review.md) | **Closed by source** at `12cf8d3`, final `af63bd0`: [retention PASS](foundation-review/foundation-retention-fix-review.md) |
| Service upgrade recovery policy delta | [Narrow Standards review](foundation-review/foundation-upgrade-policy-review.md) | PASS; actual SCM upgrade/policy verification remains pending |
| Ranking Standards P3: partial screenshot allocation leak | [Standards](12-review/ranking12-standards-review.md) | **Closed by source** at `88899f8`: [cleanup PASS](12-review/ranking12-cleanup-fix-review.md) |
| Ranking Spec: 0 | [Spec](12-review/ranking12-spec-review.md) | No findings |

The optional DisplayContent parallel-vector Data Clumps suggestion remains a
nonblocking design judgement, not an unresolved documented-standard finding.
Original immutable commit lists are stored beside the reports.

## Integration resolution and gate

Two conflict files combined additive display work: `MonitorItem::ALL` now has
all nine items; GPU keeps control ID 2600, Disk 3300, and process upload/download
2900/2901. The auto-merges preserve login/floating/disk/process retained-import
promotion and the latest network fence plus worker-owned retained/ranking
summaries. Numeric process fields and item-specific taskbar messages remain in
the ranking renderer. No ticket-25 implementation was included.

The first all-target compilation exposed one missing path module declaration in
`examples/disk_desktop_probe.rs`, which embeds the desktop source. Adding
`process_ranking_window` fixed the example build. The first strict Clippy pass
then found the combined `display_candidate` at 106/100 lines. A local allowance
with an explicit reason keeps one import candidate and its applied receipt keys
together, matching nearby import-method practice. This lint-only annotation
changes no runtime behavior; the passing full test result remains applicable.
Source whitespace checks passed. Raw historical fixture logs retain their
original whitespace.

- `cargo test --all-targets`: **183 passed, 0 failed, 2 existing intentional
  ignored**, across 53 target summaries.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --all-targets -- -D warnings`: PASS after the local allowance.
- Target directory `E:/RIIR/TrafficMonitor-rs-notes/build-ticket14`, jobs 2;
  Windows SDK `D:/Windows Kits/10/bin/10.0.26100.0/x64` added only to the build
  process PATH. No machine tool configuration changed.

Logs, including the initial failed compile/lint and final passing runs, are in
[10-15-merger](10-15-merger/). Tested runtime source is preserved by the merge
commit; subsequent ticket/evidence changes are documentation only.

## Ticket status and acceptance boundary

Ticket 12 is resolved after the two-axis review, P3 correction review, combined
gate and per-criterion evidence recorded in its [Answer](../issues/12-process-taskbar-ranking.md).
Positive long/same-name rates and icon identity behavior use controlled private
native fixtures and real asynchronous icon lookup. Actual StartAllBack evidence
covers disabled/unavailable taskbar clicks, both directions, Close/reopen and
orderly exit. No final combined-build live positive ETW/Top 5 render is claimed;
that remains part of subsequent integration acceptance (ticket 22/runtime batch).

Tickets 10 / 11 / 14 / 15 remain **in-progress**: actual ETW four-combination and
TUN/network-switch acceptance; the user-deferred actual DPI transition; real
SCM/collector crash, stall and disconnect; and Run/login/logout/session lifecycle
acceptance remain pending respectively. Service remains uninstalled according
to the prior coordinated state; this merger did not query or change it. Current
resolved count is **20 / 48**. Tickets 22, 23 and 48 remain incomplete. Full-spec
review against `6d2e1bd` is still the final project gate, not this frontier gate.
