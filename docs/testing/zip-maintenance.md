# ZIP distribution and service maintenance

Ticket 21's package is a Windows x64 ZIP containing both product executables, their matched PDBs, symbol manifests, this guide and a content manifest. The desktop runs with the current user's ordinary token. Opening the desktop does not install, update or elevate the service. User settings and history remain in `%LOCALAPPDATA%/TrafficMonitor-rs`, independently of the extracted ZIP and machine service location.

## Build and clean extraction

From a clean source commit, run `tools/package.ps1 -OutputRoot <fresh-absolute-directory> -TargetDirectory <cargo-build-directory>`. The script builds the locked release binaries offline with a static MSVC C runtime (`-C target-feature=+crt-static`), checks their embedded build identity and EXE/PDB GUID+age pairs, and packages only the verified archive copies. It rejects an unbundled Visual C++ runtime import. `PACKAGE.json` records the source commit/tree, compiler, target, build flags, build identity, file sizes and hashes. The script extracts the ZIP to a new directory and checks the inventory and each hash before returning. Retain the ZIP, external ZIP receipt, and symbol archive together.

Run `TrafficMonitor-rs.exe` from the extracted directory. The two EXEs must stay together so the explicit service operations can locate the maintenance helper. Open **可选采集服务…** from the tray menu. Installation and update copy the service to the Program Files known folder plus `TrafficMonitor-rs/traffic-monitor-service.exe`; moving or deleting the extracted ZIP directory later does not change the registered service path. Installation, update and uninstall request administrator consent only when chosen. Start/stop and daily collection use the already installed service without another elevation request.

## Coordinated real Windows validation

This sequence changes the machine service and requires the task owner's coordination of the desktop/taskbar slot. Isolated tests and successful packaging do not establish these results. Record the package receipt, displayed service status, exact Windows error, SCM configuration, installed file hashes, desktop/service logs and both user-data hashes before and after each step.

1. From a fresh extraction with no installed service, start the desktop normally. Record a non-elevated token, visible changing basic metrics, and service Missing. Cancel a real installation consent dialog and verify the same conditions.
2. Approve installation from this extraction. Inspect `sc.exe qc TrafficMonitorRsCollector`, the protected directory ACLs, and the installed EXE hash against `PACKAGE.json`. Start the service normally and record its actual PID/build log.
3. Copy or move the extracted package to a second fresh directory. Confirm ordinary startup and the already installed service still use the fixed Program Files path.
4. With the service running, cancel a real **更新（管理员）** dialog; record the unchanged installed hash and actual running PID/state. Approve update from a package with a different recorded service build. Verify the previous process stops, the installed hash changes to this package's service hash, a new PID reaches Running and its machine log reports the new BUILD_ID. Basic desktop metrics must continue throughout.
5. Stop the service, update again, and confirm it remains Stopped with the expected installed hash. Start it normally and verify the new build. A failed update must display failure and actual SCM state; it must never display successful update solely because a helper launched.
6. Approve uninstall. Verify SCM 1060, the fixed service EXE and empty installation directory absent, diagnostics retained, user settings/history and original TrafficMonitor files unchanged. Exit/reopen the extracted desktop normally and verify no UAC and continuing basic metrics.

If any step fails, preserve that failure and stop the administrator sequence. Do not mark the real update/extraction acceptance complete until the coordinated observations are retained.
