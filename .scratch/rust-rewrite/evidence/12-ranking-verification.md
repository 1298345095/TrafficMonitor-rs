# 12: taskbar process items and Top 5 verification

Candidate branch: `codex/ticket12-ranking`. The shared controller foundation includes
`439af8a` and the worker-owned retained-activity correction `12cf8d3`.
Independent final review is coordinated by the parent agent; the ticket remains
in progress until that review completes.

## Implemented contract

- `MonitorItem::ProcessUpload` / `ProcessDownload` persist as `process-upload` /
  `process-download`; native selection controls use 2900 / 2901. All taskbar
  columns derive from `MonitorItem::ALL.len().div_ceil(2)`.
- `ProcessRanking` maintains at most 512 identities. Confirmed lifetimes use
  PID plus creation FILETIME. Unverified identities are current-interval
  observations and never carry names or smoothing into a later interval.
- The pinned ProcessNetMonitor `45e192bad3ee275c5986f3a3194b2a8230a226a8`
  reference is `plugin/src/plugin_main.cpp:445–508` and `plugin_main.h:63`:
  alpha 0.3, absent-interval decay 0.7, zero-rate fallback score `EMA * 0.5`,
  retention through 30 idle intervals. Smoothing affects ordering only. A
  valid empty interval displays actual zero; interrupted/unavailable intervals
  expose no live rate. Duplicate or replayed intervals cannot age/revive history.
- The existing process-monitor worker consumes each accepted interval before
  latest-view coalescing and publishes `ProcessMonitorView.ranking` as an
  immutable, cheaply cloned Arc-backed model. The UI never advances ranking
  history from its timer. No raw-snapshot queue, extra collector, IPC connection,
  or per-window collection lease was added.
- Accepted non-Available snapshots reach worker summaries with their typed
  capture state. The public `view.tcp` remains Available-only. This preserves
  the distinction between interruption and an unavailable connection without
  parsing displayed strings or exposing invalid rates.
- Taskbar names are elided independently from right-aligned measured numeric
  fields. A name change does not resize the reservation. Upload/download row
  clicks post scalar messages to the desktop's retained native Top 5 window.
- The Top 5 window has fixed dimensions, both direction sections, PID-prefixed
  names, Close/X and details entries, and a persistent taskbar-name checkbox.
  `process-ranking-settings.json` version 1 stores `show_process_name`.
- Shell icon lookup runs on one bounded non-IPC cache worker. A path is queried
  only after matching the snapshot's creation FILETIME; missing/mismatched
  identities use a generic icon. Owned icons/fonts/DCs/bitmaps are released by
  their owners; the shared system fallback icon is borrowed.

## Import and retained-receipt behavior

The pinned plugin's `GetItemId` at `plugin_main.cpp:285–287` returns `SpdUp01` /
`SpdDn01`. The pinned host's `CommonData.cpp:117–138` serializes
`[task_bar] plugin_display_item` as comma-separated exact IDs. Only these two
IDs map to the corresponding native bindings. Unknown plugin IDs, including
`TransparentArea`, remain retained/pending. Runtime-dependent plugin ordering
ordinals are not guessed.

The existing explicit import/receipt path applies those selections and preserves
newer native changes. Built-in-only masks/order changes preserve native process
bindings. `promote_retained_process_display` applies an older receipt only when
the current native display group still equals its recorded baseline. It reads
the already-authorized retained snapshot, never reopens the original path,
preserves device/formatting fields through `with_items`, and restores the native
settings if receipt persistence fails so retry remains possible.

## Automated evidence

Tests use the public ranking/settings boundaries, actual Win32 windows on private
invisible desktops, a real local named-pipe fixture, and a real query of the test
process's creation time/icon. They do not install/start the real service or ETW.

- Same-name identities, upload/download ordering, current zero, 30-round expiry,
  duplicate intervals, reconnect replay, new sessions, immutable publications,
  current-only unverified identities, saved item order and checkbox preferences.
- Native long-name taskbar width, row-specific click messages, fixed popup bounds,
  native paint, Close/reopen and checkbox save/reload.
- Own-process icon lookup succeeds; the same PID with an incorrect creation
  FILETIME is rejected rather than inheriting an icon.
- Exact plugin import, unknown-ID reporting, older receipt promotion,
  newer-native-choice protection, receipt-save failure rollback and retry.
- The real-pipe unpolled-UI regression reads only the final ranking projection
  after prior accepted intervals: recent names survive with a current zero,
  reused/unverified PID history is retired, held publications stay immutable,
  interruption hides rates, and collection stop publishes Idle.

Final current source checks: `cargo test --all-targets` passed **169 tests**,
0 failed, 2 intentional ignored probes; `cargo clippy --all-targets -- -D warnings`
passed; `cargo fmt --all -- --check` passed. Logs are copied into `12-ranking/`
beside this note. Earlier red/green
logs are preserved with their actual outcomes.

A native paint fixture caught exit `0xc000041d`; LLDB located `DrawTextW`'s
ellipsis path reading an empty Rust Vec buffer. Empty labels are now omitted.
The same native fixture paints successfully; the failing log and debugger trace
are retained.

Builds use `CARGO_TARGET_DIR=E:/notes/build-ticket12`, `CARGO_BUILD_JOBS=2`; SDK
bin path `D:/Windows Kits/10/bin/10.0.26100.0/x64` was added only to the relevant
build process. No machine PATH/SDK settings were changed.

## Actual current desktop: disabled/service-unavailable path

The parent granted an exclusive desktop slot. The fixture was
`E:/notes/build-ticket12/debug/examples/ranking_acceptance.exe`, using explicit
independent data roots under `E:/notes/ticket12-live-store-*`.

The in-process driver posts `WM_LBUTTONUP` to this process's actual
`TrafficMonitorRs.Taskbar.v1` child, exercising the production row hit handler
and desktop routing. It does not bypass that path to open the popup.

The first attempt (37532) and controlled unmanifested driver attempt (29292)
could not create the layered taskbar child. The same runtime fixture source,
linked with the production `app.manifest`, passed (8532). The fixture-only link
command was:

```text
cargo rustc --example ranking_acceptance -- -C link-arg=/MANIFEST:EMBED -C link-arg=/MANIFESTINPUT:<worktree>/app.manifest
```

Production main/test executables already receive that manifest from `build.rs`;
no production manifest policy was changed for this fixture. The failed attempts
and paired red/green logs remain under `E:/notes`.

Final visual capture run **44352**, data root
`E:/notes/ticket12-live-store-physical`, recorded:

- Actual StartAllBack child attachment at DPI 144.
- Upload and download row clicks opened/reopened the popup; stable native bounds
  and a working Close entry.
- Explicit disabled/unavailable labels, a readable name checkbox/details/Close
  entry, and full taskbar numeric/status fields. The parent independently
  inspected both full screenshots.
- `exit_requested` → taskbar `detach Ok(Restored)` → `normal_exit`; subsequent
  process queries found 37532 / 29292 / 8532 / 44352 all absent.
- Collection remained unrequested and the real service remained uninstalled.
  No UAC, SCM, ETW, real user preferences, user imports, Explorer restart or
  system DPI change occurred. Only the capture worker temporarily used physical
  coordinate awareness and restored its own thread context.

The live fixture build identifies itself as `0.1.0-f7c9df5925af-1792237314278`;
it was built from the working tree later recorded by `570b0c4`. It predates the
final shared-worker correction. Those later changes have real-pipe/private
native regression coverage; this is not a claim that the final combined build
performed a new live ETW run.

Canonical copies (raw originals remain unchanged under `E:/notes`):

- `E:/RIIR/TrafficMonitor-rs-notes/12-ranking-actual/ranking-live-popup.bmp`
- `E:/RIIR/TrafficMonitor-rs-notes/12-ranking-actual/ranking-live-popup-download.bmp`
- `E:/RIIR/TrafficMonitor-rs-notes/12-ranking-actual/ranking-live-taskbar.bmp`
- `E:/RIIR/TrafficMonitor-rs-notes/12-ranking-actual/ranking-live-result.json`
- `E:/RIIR/TrafficMonitor-rs-notes/12-ranking-actual/desktop-1792237324490-44352-0.log`

Positive process rates and long/same-name rows were exercised with controlled
valid snapshots/private native windows. Identity-matched icon lookup was
separately exercised at the real asynchronous cache boundary, including wrong-
birth rejection. The real service/TCP provider has the separate ticket 09
evidence; this ticket did not perform a new positive live capture or claim a
live positive Top 5 render while the service was uninstalled.

## Independent review correction

The standards review of frozen `ddcd599` identified one P3 exceptional-path leak
in the acceptance fixture's screenshot allocation. A private RAII owner now takes
each successfully acquired screen DC, memory DC, bitmap and selected-object
restoration responsibility immediately. Failed later acquisitions release earlier
resources; cleanup restores the borrowed object and destroys the memory DC before
deleting the bitmap, including an unsuccessful explicit restoration path.

`cargo check --example ranking_acceptance`, strict example Clippy, formatting and
`git diff --check` passed after this narrow fix. Their logs are preserved in
`12-ranking/ticket12-cleanup-*.log`. No UI, service or ETW run was performed for
this correction. Optional display-row consolidation remains outside this fix.
