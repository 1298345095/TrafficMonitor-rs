# 03 acceptance startup: observer locale and example manifest

Implementation source: `4d6ee5515808dfd240945698c35a0d50b034d765`, based on canonical `e200ff04176015ab76e4c24631325360b6047450` (documentation-only successor of the actual run's `31ef2e4`). No production taskbar change, ticket closure, dependency or acceptance-condition change.

The run01 English diagnostic was rejected by the actual Chinese-only DataRoot guard. The same script also restricted memory view parsing and final log-path extraction to Chinese. One strict bilingual current-log parser now serves both path call sites, requiring exactly one absolute log path and preserving normalized independent-root boundary checks. Numeric brackets still require stable reads and exact matching values; HWND/PID/parent/class and startup deadlines are unchanged.

The normal `skin_desktop_probe` executable reproduced the exact `create taskbar child: 操作成功完成。 (0x00000000)` failure twice on a fresh non-input desktop using the real `TaskbarDisplay::attach` path. Ranked predictions were sent before testing: missing example manifest; layered style/class incompatibility; parent-process ownership; DPI awareness context. Adding only the existing application manifest to Cargo example linking made the same loop pass. `disk_desktop_probe` and `ranking_acceptance` share the desktop path and receive the same build remedy. This establishes the missing shared example-manifest boundary; it is not a product attach regression or a new physical SAB acceptance result.

The opt-in `--private-taskbar-probe` branch runs before ordinary data-root processing. Its launcher enforces eight seconds. It creates only its own shell-shaped fixture hierarchy on a new desktop; no input-desktop switch, ordinary desktop initialization, notification icon, service call or user-data access occurs.

Validation (incremental target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`, jobs 2, locked/offline):

- Actual captured diagnostic replay: RED before / GREEN after. An additional original-source English numeric replay reports RED `await_numeric`.
- `tests/taskbar-observer-localization.ps1`: 16 bilingual path/extraction guards + 10 numeric/race/mismatch checks + one captured diagnostic replay pass (27 checks).
- Existing `tests/taskbar-startup.ps1`: all nine real-window private observer cases pass, including wrong owner, stable mismatch, hung/exited and pending/raced states; pure bracket/DataRoot/reservation guards pass.
- `cargo test --test taskbar_display`: 19 passed, 0 failed/ignored.
- Strict all-target Clippy: pass; final fmt check and normal `cargo build --example skin_desktop_probe`: pass. No broad runtime gate was run.
- Final committed-source regular example private loop: exit 0; EXE SHA256 `607A4D0DFDF1A3C5C2B795BA07F21EAA55291117B6345A6EFEB2A2095BC40CB7`. PE resource #1 was read as data and confirms the existing Windows10 compatibility GUID.

Raw evidence and exact commands are outside the repository under `E:/RIIR/TrafficMonitor-rs-notes/03-fix-startup-*20261025*`; `03-fix-startup-raw-hashes-20261025.csv` lists 34 artifacts (SHA256 `29AC3F2B095A5B6E1BCF2DB7C3244A11331396C25FA970D3C64DB26AA8D43F64`), and `03-fix-startup-source-hashes-20261025.csv` identifies the seven implementation files. RED logs/results were preserved; target binaries remain in the reused disposable target, with no new frozen package/cache. FastCtx background startup failed before launching a build due to an unrelated damaged job record; direct bounded pwsh sessions supplied build/status output without changing that record.

Untested boundaries: no new current-desktop/SAB run, occupants, Explorer restart, DPI/theme transition, service/UAC/network action or original/native user-data operation. Run01 failure/normal-exit cleanup evidence remains in [the prior record](03-notify-width-run01-startup.md). Notification-width and remaining 03 acceptance gaps remain open. Independent Spec/Standards review and integration belong to the root's final gate.
