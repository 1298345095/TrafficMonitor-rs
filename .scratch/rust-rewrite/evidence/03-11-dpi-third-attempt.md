# Third manual DPI attempt — READY reached; actual transition pending

This record covers the single authorized attempt on 2026-10-17 in `E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-23609f7d`. The user was willing to perform the real 125% → 150% check. Both owned fixtures reached READY at the existing 150% scale, but no 120-DPI stage occurred. The user reported entering the custom-scaling page, then finding the ordinary percentage dropdown disabled with sign-out required; the user confirmed the current scale remained 150%. This system-settings condition was reported by the user, not independently inspected by the harness. The coordinator instructed no sign-out and ended this attempt. Actual DPI transition acceptance for tickets 03/11 remains pending that condition being resolved; this attempt is neither an application-preparation failure nor a user deferral.

## Frozen identity

- Binary source: `4421e6d46d1433eef604585d41b84cc3b238a0ec`; embedded Build ID: `0.1.0-4421e6d46d14-1792247536219`.
- Observer/document source: `23609f7daa6f882d712192f554a0e7129065a46c`; observer SHA256: `07EC54D48D07B815DB922A93F634B981CDF7FBBF5EE4CA40FAAD20324F04B4CC`.
- Mixed-source bundle receipt: [receipt.json](E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-tools-23609f7d/receipt.json), SHA256 `40F87710B5B1E2E9453405AACC4B03694EF3ADDF4766C63B268D108C173569ED`. Its production-input equality and retained EXE/PDB/static proofs were checked before launch; no rebuild was performed for the observer fixes.
- ZIP SHA256: `FC5299FE6BD90C451BB9AA811CA3AF311D0E88B84D7414D76FAC9960D5FDC6C5`. The receipt, ZIP and all seven clean-extracted files were verified before this one launch.
- Capture helper SHA256: `3EB7804518B80DC29FB8E69E7D6323E8D7827756DA4AB76163E452C09E9D70A5`. It was not invoked.

## Observed sequence (UTC)

| Event | Time / identity | Evidence |
| --- | --- | --- |
| Baseline | 15:27:35.4353752; DPI 144 (150%); monitor 65537, bounds `(0,0)-(2560,1600)`; OS 26200.9457/25H2; StartAllBack 3.9.27 | `state-before.json` |
| Details launch | PID 46136; start 15:27:35.4919928; HWND 11344906; actual DPI 144 | `launch.json`, `ready.json` |
| Observer launch | PID 45308; start 15:27:35.7589026 | `launch.json` |
| Taskbar launch | PID 30008; start 15:27:36.7359822; HWND 7477338; actual DPI 144 | `ready.json` |
| READY | 15:27:39.6884971; details remaining 235.8005 seconds, observer remaining lower bound 176.0474 seconds | `ready.json`, `observer.stdout.log` |
| Normal close posted | 15:29:21.8115252, **102.1230281 seconds after READY** | `planned-stop.json`, `state-after.json` |
| Taskbar detach / normal exit | 15:29:21.999 / 15:29:22.009; `Ok(Restored)` | `taskbar-store/logs/desktop-1792250856855-30008-0.log` |
| Original handles all exited | 15:29:22.0992046 | `original-handle-exits.json` |
| Cleanup verification | 15:30:32.8794282; actual DPI still 144 | `state-after.json` |

The planned human-response window was 60 seconds after READY; the scale instruction was canceled when no actual 120-DPI baseline had been established. **That response limit is not the actual close time:** normal close was posted at the later time above. Baseline through final cleanup verification took about 177.444 seconds, within the overall eight-minute bound.

The observer recorded the diagnostic child initially absent, then found the correct owned child and read its text. The initial nonnumeric memory pair was retained as `await_numeric`; three matching numeric brackets followed at elapsed 77, 1181 and 2289 ms. The original readiness checks completed before `RECOVERY_WATCH_READY`. See `taskbar.json.startup.json`; no pre-READY software error occurred in this attempt.

The details harness retained 411 observations, all DPI 144. `coordinator-states.jsonl` recorded the original pinned pair at 144/144; no 120-DPI pair was recorded. No capture stage was released or executed, and `capture_files` is empty. The details rows were synthetic and used independent preferences; this does not establish real DPI layout, screenshot, sorting/reopen-after-transition, or NotifyTrayWnd-width acceptance.

## Stop and cleanup interpretation

Normal close intentionally interrupted the manual harness. Details exited 1 with `manual_end.passed=false` and `actual_120_to_144_observed=false`; its visibility/awareness guard was evaluated after the close. The observer then exited 1 with `Pinned details fixture exited during the taskbar watch`. Those retained failures describe cancellation of incomplete acceptance, not an observed scaling failure or loss of awareness. The taskbar desktop exited normally with code 0.

At final verification, all three owned PIDs were absent, both owned target HWNDs were zero, and taskbar buttons had exactly their original bounds `(74,1540)-(2193,1600)` under the same taskbar root 265126. All four legacy-file hashes and the original native host-history hash were unchanged; the product Run value remained absent. Separate fixture preferences were retained as evidence. No automatic scaling, sign-out, Explorer restart, service action, focus/input manipulation, or retry was performed. Earlier attempts and their raw failures remain unchanged.

## Raw evidence and integration wording

Raw directory: [manual-dpi-runtime-23609f7d](E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-23609f7d). The 22-file inventory [raw-file-hashes.json](E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-23609f7d/raw-file-hashes.json) has SHA256 `E2478EF5EFB5FCAC8B4C78A61DA70FF719DBD85808DAEAFE6D0931A02D3049CE`. This summary omits user-profile paths and unrelated window contents; raw baseline files remain local.

Suggested current-status wording: **The third coordinated attempt passed startup readiness at 150% and cleaned up completely. No actual 125% stage or capture occurred because the user reported the Windows custom-scaling state disabled the normal percentage dropdown and required sign-out. The user remains willing; actual 125% → 150% acceptance is pending resolution of that system state. Do not mark tickets 03/11 resolved on this evidence.**
