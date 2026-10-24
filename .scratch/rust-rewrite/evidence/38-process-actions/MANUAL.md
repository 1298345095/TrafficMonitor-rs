# Ticket 38 — concrete visible Shell fixture (not launched)

Source: `794318a9816535313649d27d4f7763ad89ded376`; BuildID `0.1.0-794318a98165-1792816231746`.

- EXE: `E:/RIIR/TrafficMonitor-rs-notes/manual-actions-794318a-20261023/process_actions_manual.exe`, 3,256,320 bytes, SHA256 `3525e8a8cf00aceb924dae22ec5f81fcea52b864e3039e4aae62d0f618ac3d3f`.
- PDB: same directory, `process_actions_manual.pdb`, 56,668,160 bytes, SHA256 `c2bfaad515161dc7442252c10c4f5bfe7acbb668f001cec3116de7d5d22c23c8`.
- Matching inventory: `artifacts.json`. No rebuild is needed to run this exact package.

## Fresh coordination before launch

This is a real visible standalone details window and its file commands may open/reuse Explorer or a Windows properties sheet. Root should coordinate one bounded session with the user, who can see the window and approve the named fixture actions. The helper is currently unexecuted.

Use the exact EXE with arguments:

```text
--root E:/RIIR/TrafficMonitor-rs-notes/manual-actions-794318a-run-01
```

The run directory must be fresh and nonexistent; the program creates it and never opens normal application data. Do not use the already-existing package directory as `--root`.

## What starts and what to observe

1. The helper starts exactly two child copies of itself with `--inert-child`, hidden from console creation. They wait on their own stdin, do no network/CPU workload, and are the only rows supplied to the standalone production details window. It records exact PID / creation FILETIME, source BuildID, executable path and scope in `fixture.json` before showing the window. Displayed traffic 13/7 is explicit fixture data, not real network measurement.
2. The ordinary desktop process has no elevation verb or collection request. Its inert owner does not handle enable/disable collection commands. The existing controller may perform its read-only SCM query; no service is installed, started, configured or leased by this helper.
3. The table begins as one same-name aggregate, `ticket38-owned-inert-fixture.exe`. Double-click to expand it, then choose a concrete member by the exact PID from `fixture.json`. Right-clicking the aggregate must only explain member selection. Right-clicking empty list space must not target a previous selection.

## Bounded visible acceptance stages

1. **Locate file:** right-click one exact member, choose 定位文件. Observe Explorer selecting the frozen package's `process_actions_manual.exe`, and record the target path / selected filename. API return or adapter success alone does not complete this observation.
2. **Properties:** on the same explicit member choose 文件属性. Observe the actual Windows properties sheet for that same EXE and record its filename/path. Close that sheet normally so any in-process modal Shell handler can return and the feedback can complete. The main details UI should remain usable while the Shell worker is busy.
3. **Cancel:** choose 结束此进程实例, compare the confirmation's name/PID/creation time to `fixture.json`, and choose No. Record the cancelled feedback; both exact children remain alive.
4. **End one owned instance:** choose that same explicit member again and confirm Yes once. Record that exact PID/birth exited, the second manifest child still lives, feedback says ended, and that member retains 13 upload / 7 download in this fixture. There is no process-tree or group action. Do not choose an unrelated application/process.
5. Preserve screenshots/observations and the helper's independent logs under the fresh run directory. Record the actual token/context used; no elevation retry is required or supplied. The automated evidence separately covers missing/deleted path, birth mismatch/unknown birth, early normal exit and controlled code5 failure rendering. It does not claim an unrelated real process was used as a denial specimen.

## Closing and cleanup

Close the properties sheet opened for this fixture and handle the Explorer page/window normally with the user. Close the standalone details window with its X. Its loop observes the hidden details HWND within 200 ms, destroys its own windows/controller, records normal exit and closes the remaining child's stdin so that inert child exits normally. A 3-second cleanup fallback can kill only its retained `std::process::Child` handle, never a newly resolved or unrelated PID.

The run folder/logs/manifest are preserved. Verify both exact manifest children and the helper have exited. No Explorer restart, user application termination, service cleanup, real DPI transition, trust-store/ACL change, test traffic or CPU benchmark is part of this session.
