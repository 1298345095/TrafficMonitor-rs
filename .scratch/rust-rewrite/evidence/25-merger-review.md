# Ticket 25 integration review

2026-10-17. Dedicated merger on `codex/rust-rewrite`, starting from clean
`46cef420588016385fe995ee4e3376e6b9e32443`.

- Immutable reviewed source: `bf2ee34875de92cc1ad0ab33333a3e785f614f59`, compared
  against `8ba04ae7979820addb1c71a38e7a1453db2e123a`.
- Final handoff: `ce292ca239c67e516622cbd6a4f915740c7b0e06`; its tail changes
  only evidence and includes the latest integration documentation. Source,
  tests, examples, manifests and build files equal the reviewed source.
- Merge: `0849ad2b1cfd8043b6390148312a7f63f91e9e6d`, no conflicts; its entire
  tree equals the handoff candidate. All existing ancestry, claims and evidence
  are preserved.

Independent [Standards review](25-ini-skins/skin25-standards-review.md) and
[Spec review](25-ini-skins/skin25-spec-review.md) each report **0 actionable
findings**. Their originals are copied unchanged. Review includes scoped PMv2
restoration/native ownership and import rollback, and confirms that the typed
display records preserve disk/process taskbar semantics. No global manifest
policy or collector was added.

Merger checks on this exact source:

- `cargo fmt --all -- --check`: PASS.
- Offline focused integration gate: **39 passed, 0 failed, 0 ignored**, covering
  `legacy_skins`, `process_ranking`, `floating_window`, `host_settings_import`
  and private `desktop_exit` fixtures. Logs: `25-ini-skins/checks/ticket25-merger-*`.
- Source equality and source/metadata whitespace checks: PASS.

The author's full all-target suite at `5aab976` was **188 passed, 0 failed,
2 existing intentional ignored**. The final relative-path correction has
preserved red/green and 39-test evidence; final reviewed source also passed
strict all-target Clippy and binary build. These results were inspected and
retained; no extra full-suite run is claimed after the evidence-only tail.

[Implementation and actual evidence](ticket25-ini-skins.md) covers original
skin11 small/large and skin03 large at observed 144 DPI/PMv2, font/color/label
overrides, switching, errors and restart with independent data. The merger
inspected retained skin11-large and restarted skin03-override captures. An
independent baseline-GDI comparison found zero differing background pixels
outside text rectangles; this is not whole-window identity to an executed C++
binary. Actual-run and final-build EXE/PDB/source artifacts remain separately
identified in that note and `25-ini-skins/artifacts.json`.

All six ticket-25 criteria are satisfied by those actual observations and
targeted reader/import/native/persistence regressions; see its per-criterion
[Answer](../issues/25-legacy-ini-skins.md). Ticket 25 is resolved, total
**21 / 48**. Newly unblocked 26 is claimed for a dedicated implementer; its
acceptance boxes remain unchecked. XML/PNG, actual multi-monitor/system-DPI
transitions and seven-day trial remain unclaimed.

No actual desktop, service, UAC, ETW, network, disk, Run or system-DPI actions
were performed by this merger. The coordinator's separately active service
batch and frozen package at `33f7997d` are unaffected; this skin merge is not a
new claim about that package or about tickets 10 / 14 / 15 / 22.
