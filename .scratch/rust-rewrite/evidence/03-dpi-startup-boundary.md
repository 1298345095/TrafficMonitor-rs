# DPI observer startup boundary — actual attempt stopped, private correction

The accepted frozen tools were built from clean `4421e6d46d1433eef604585d41b84cc3b238a0ec`, BuildID `0.1.0-4421e6d46d14-1792247536219`. The first coordinated attempt is retained at `E:/RIIR/TrafficMonitor-rs-notes/manual-dpi-runtime-4421e6d4`; it was not retried or relabeled as DPI acceptance.

## Actual attempt and cleanup

- Read-only original state: actual DPI 144/150%, monitor 65537 at `(0,0)-(2560,1600)`, StartAllBack 3.9.27, Windows build 26200.9457. `TrafficMonitor-rs` Run value absent.
- Details PID 13552, creation UTC `2026-10-17T14:36:34.5170962Z`, actual HWND 8260312 and all children PMv2/144 DPI. Its independent preferences and synthetic rows stayed under the dedicated runtime root.
- Observer PID 48768, creation UTC `14:36:34.7736817Z`; its frozen `smoke-taskbar.ps1` SHA256 was `3C296E73C340EC2EFEFA2324464272DF0052A0DEFC92D8FD75B6C061B738DEE7`.
- The observer failed at line 291 with `Exception calling "Text" with "1" argument(s): "WM_GETTEXT failed"`. Its raw stderr is GBK, preserved unchanged as `observer.stderr.log`. No ready line, scale change or visible-pixel capture occurred. The live queried controller/child HWNDs and native error were not recorded; their identities cannot be reconstructed from that exception.
- Desktop PID 37552 logged attachment at `14:36:36.161Z`, tray registration at `.467Z`, ready at `.471Z`, ordinary exit request at `.474Z`, detach `Ok(Restored)` at `.493Z`, and normal exit at `.967Z`. These adjacent timestamps are a readiness-race clue, not proof that live child 1002 was absent.
- After the stop, the original details lifetime/path/hash was verified and its own `WM_CLOSE` posted. It exited with code 1, retaining `manual_end passed=false` and `actual_120_to_144_observed=false`; no normal-zero exit is claimed for that interrupted fixture.
- `state-after.json` at UTC `14:38:23.2878846Z` records all three PIDs absent and both owned details/taskbar children absent. Actual DPI remains 144. Task buttons end at x2193, equal to the current host right edge, and the desktop logged restoration. Exact prelaunch button bounds were not retained before the failed observer, so a byte-for-byte geometry comparison is unavailable.
- Four legacy file hashes, native `host-traffic.json` hash and absent Run value match the before state. No SCM, Explorer restart, login, import or legacy write was requested. The actual 125%→150% gate remains pending.

## Red-capable private loop

The loop uses the literal frozen `TaskbarSmokeNative.FindOwned`, `GetDlgItem` and `Text` declarations against real Win32 parent/control lifetimes on an invisible private desktop. It never calls `SwitchDesktop` or reopens the visible acceptance fixtures.

```powershell
pwsh -NoProfile -File E:/RIIR/TrafficMonitor-rs-notes/diagnose-dpi-observer-private.ps1 -OutputRoot E:/RIIR/TrafficMonitor-rs-notes/dpi-observer-private-red-covered
```

Observed exit 1: after the original 300-ms boundary, controller 15466910/PID 22464 exists but real child 1002 is zero; the actual binding throws `WM_GETTEXT failed`. A separate instrumented same-signature repeat returns zero/error 1400. At 756 ms the real child 14621484 exists and the same frozen binding returns the expected diagnostic text. An overlapping private `STATIC` control 9177726 has verified sibling z-order above that child; the ready text remains identical. This is a native readiness/occlusion negative control, not pixels or a real DPI transition. The visible private prototype defers remaining native resources to its one-shot process exit, explicitly recorded in `observations.json`.

Ranked falsifiable candidates retained before the correction:

1. Missing diagnostic child after controller-only readiness: actual child is zero before creation and the same read succeeds once it exists. The private loop demonstrates this failure mode; live target remains unproven.
2. Unresponsive UI: a valid same-PID child produces a native timeout rather than readiness. It must remain a hard failure.
3. Wrong/reused controller identity: controller/child ownership or lifetime differs; the readiness check must reject it before reading.
4. Interop/integrity boundary: a valid responsive target could still fail across a process/token boundary. The private regression uses real cross-process reads at ordinary inherited integrity; it does not excuse other failures.

## Narrow correction and checks

The tooling fix is based on integration `5b92d58669c74d7f52cf71a6576c4073d0a8cb61` and changes no product code. It replaces the fixed 300-ms parent-only assumption with the actual direct owned `STATIC` child/read predicate under the original ten-second deadline. A native read is capped at the lesser of two seconds and the remaining startup budget. Only missing-child readiness is polled; identity mismatch, exit, native error/timeout and DataRoot mismatch remain hard failures. Startup trace sidecars retain actual HWND/PID/phase/elapsed/read error even before the full report exists.

```powershell
pwsh -NoProfile -File tests/taskbar-startup.ps1 -OutputRoot E:/RIIR/TrafficMonitor-rs-notes/dpi-observer-startup-green-1
```

The regression loads the actual candidate function/native declaration and invokes them in fresh PowerShell child processes whose initial desktop is the fixture's invisible desktop. It uses real delayed controls and process ownership, not mocked handles or return values. Initial run: PASS in 6.93 seconds; delayed child ready in 802 ms, wrong-owner rejected in 25 ms, and valid stalled target failed in 432 ms with native error 1460 and a 382-ms native timeout under the 400-ms remaining budget. Final narrow run at `E:/RIIR/TrafficMonitor-rs-notes/dpi-observer-startup-final` passed in 7.10 seconds: delayed ready 737 ms, wrong-owner rejection 30 ms, valid hung rejection 433 ms/native error 1460 with 381-ms native budget. Per-case native ownership/phase records are retained in `summary.json`; both PowerShell parsers and diff-whitespace checks pass. All fixture processes are bounded; no current-desktop scaling/input or product rerun belongs to these checks. The broad 224-test gate and dual EXEs were not rebuilt for this script correction.
