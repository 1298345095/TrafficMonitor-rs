# 03 notification-width run01: stopped before occupancy

Source `31ef2e42a40a36cc1d57cbc5ec427c1de09a31cd`. This is a failed startup check, not notification-width acceptance, a crash, or a successful attachment.

## Authorized attempt and actual result

The user approved one roughly one-minute current-StartAllBack run with an independent data root, twelve minimized owned fixture windows, three owned notification icons and taskbar-only screenshots. No logout, Explorer restart, DPI/theme or service operation was authorized in this run. The coordinator invoked the frozen `smoke-taskbar.ps1` with `skin_desktop_probe.exe`, an explicit independent root, `-RecoveryWatchSeconds 20 -ExerciseOccupancy -SkipOccupiedProbe` once.

At `2026-10-25T13:37:07Z`, the script identified Windows `26200.9457`, x64, actual loaded StartAllBack `3.9.27`, taskbar DPI144/150%, and normal-permission fixture PID8060. Diagnostic readiness succeeded. The actual diagnostic text is English and confirms the independent root and its `_rCURRENT.log` path. `Assert-IndependentDataRoot` only matches the Chinese `本次日志：` prefix, so the observer stopped with `Desktop did not confirm its log beneath the explicit independent DataRoot` before entering the occupancy phase. No twelve-window/three-icon fixture or screenshot was created.

Separately, that same diagnostic/log records `Not attached: create taskbar child: 操作成功完成。 (0x00000000)`. The wrapper's environment log reports compatibility-version `6.2.9200`; the observer separately reads actual Windows build26200.9457. These are preserved observations, not a proven shared cause. Do not classify the observer language mismatch as the cause of child creation failure or infer a product-wide attachment regression. Private reproduction and executable-manifest comparison are pending.

The observer exits1. The app's own log records `user_exit`, `exit_requested`, then `normal_exit`; PID8060 is absent in the subsequent process query. The original four legacy paths, existing top-level Rust data files and the two app Run values have identical before/after snapshots. No automatic current-desktop retry was executed. Foreign button geometry was not separately remeasured after cleanup; no successful reservation was reported.

## Exact external evidence

- Frozen package: `E:/RIIR/TrafficMonitor-rs-notes/taskbar-login-preview-31ef2e4-20261025/manifest.json`, SHA256 `C197E0BA0E0A1927A3979127620072742E517CC3F75741C627073B8EBABDD64B`. Main and wrapper embed `0.1.0-31ef2e42a40a-1792934597076`. The wrapper is an independent-root test entry point, not real product login evidence; do not apply autostart from it.
- Raw run directory: `E:/RIIR/TrafficMonitor-rs-notes/taskbar-notify-width-31ef2e4-20261025-run01`. It retains observer JSON/startup trace, the actual app log, failure text, before/after snapshots and coordinator status.
- Thirteen-file inventory: `E:/RIIR/TrafficMonitor-rs-notes/taskbar-notify-width-31ef2e4-run01-inventory.json`, SHA256 `05DEE36FFC562C7A02EE001997BA2736333CB969FA1B2131D0D249E9C8570F1E`.
- Actual-function replay: `E:/RIIR/TrafficMonitor-rs-notes/03-observer-english-captured-red.log` reproduces the independent-root rejection from the captured English diagnostic without opening any window.

03, 32, 49 and all other original ACs/dependencies/counts remain unchanged. Isolated fixes will receive Spec/Standards review before any newly coordinated physical retry.

## Separate Native11 preparation

Before this run, the user agreed to switch temporarily to native Windows11. StartAllBack required logout; the coordinator stopped before any probe capture or logout. The user confirmed restoring its original switch and not logging out. `native11-probe-31ef2e4-20261025/manifest.json` in the external notes records the rebuilt incremental observer and unchanged reviewed probe blobs, SHA256 `D457E205524838C0E2F5100FD48DEB7C0718255079912F7FC13C68EF93EE1F5B`. Only `--help` ran. Native11 embedding remains unimplemented and actual observations remain pending. A later combined15/34 login plan must allow that restoring effective StartAllBack may require another logout/login cycle.
