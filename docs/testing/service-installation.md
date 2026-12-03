# Optional service installation validation

This package is an implementation-validation build, not evidence that SCM installation has passed. Ordinary desktop startup never installs or starts the service and never calls `runas`. The WinUI service panel is available from the tray menu **可选采集服务…** (desktop command 40300).

The two product binaries are `TrafficMonitor-rs.exe` and `traffic-monitor-service.exe`. Keep both together in the extracted ZIP directory. The service binary also implements the short-lived install/uninstall operation; there is no third product executable.

## Concrete machine changes

- SCM service name: `TrafficMonitorRsCollector`; display name: `TrafficMonitor Rust Collection`.
- Fixed binary: the Windows Program Files known folder plus `TrafficMonitor-rs/traffic-monitor-service.exe` (normally `C:/Program Files/TrafficMonitor-rs/traffic-monitor-service.exe`). SCM receives the quoted path followed by `--service`.
- Account: LocalSystem, own-process noninteractive service, automatic startup. Failure actions restart after two seconds, with a one-day reset period.
- Machine diagnostics: the ProgramData known folder plus `TrafficMonitor-rs/logs`; up to eight collector logs and eight separate maintenance logs, at most 1 MiB per file. Maintenance uses its own `last-maintenance-run` marker and cannot overwrite the collector's `last-service-run`. User configuration/history stay in the desktop user's existing LocalAppData directory. Machine logs survive uninstall.
- Service panic/exception artifacts use `TrafficMonitor-rs/crashes` under that same ProgramData folder, retain at most 16 events, and identify the service role, run, build and log. The package includes matched desktop/service PDBs and CodeView manifests. `PACKAGE.json` records the exact clean source commit, build ID, complete file inventory and hashes; use this rebuilt package rather than the earlier frozen review ZIP.
- Program and diagnostic directories have protected ACLs: SYSTEM and Administrators full control; Users read/execute. Existing directories owned by another principal or containing a reparse point in their path are refused. The installer holds directories without delete sharing while copying and registering.
- Interactive users can query/start/stop this service but cannot reconfigure/delete it. The local pipe `\\.\pipe\TrafficMonitor-rs.Collection.v1` admits interactive users for specific read/write rights, denies remote clients, and excludes pipe-instance creation from the user grant. The server checks the actual client PID, nonzero Windows session, and Interactive token membership. The desktop checks the pipe server PID against SCM.
- Lease/status IPC retains versioned 16-byte messages and eight bounded connections; each request belongs to its live connection. Ticket 09 adds opcode 3 for a bounded JSON process snapshot and service-owned ETW TCP collection. The ticket-08 frozen package does not implement that operation and must be updated before TCP validation. See [TCP validation and accounting](process-tcp.md); offline checks do not establish real LocalSystem capture acceptance.

## Validation sequence requiring Windows administrator consent

Run the desktop normally from the prepared package. Record its token as not elevated. Open the service panel and verify the displayed paths before proceeding.

1. Click **安装（管理员）**, then **No** in the Windows consent dialog. Expect **已取消管理员授权**, the service still missing, and basic metrics still updating. This cancellation must be performed in the real consent dialog; a fixture is not evidence.
2. Click **安装（管理员）** and approve. Expect SCM to contain the quoted fixed path and LocalSystem/automatic configuration. The panel reports **服务已停止** until explicitly started. Verify directory ACLs with `Get-Acl` and registration with `sc.exe qc TrafficMonitorRsCollector` / `sc.exe qfailure TrafficMonitorRsCollector`.
3. Click **启动服务** without elevation. Expect **服务可用：空闲**, an actual service PID and `service-*.log` containing startup and ready/idle records before a collection request. Closing the desktop must leave the service idle, not recording user history.
4. Reopen the ordinary desktop and panel. Click **请求采集**. Expect **已收到采集请求**, request count 1. Click **释放采集请求** and expect idle. Request again and close the panel/exit the desktop; reopen and confirm idle. The service log correlates active request changes through desktop PIDs.
5. Click **停止服务**, then **启动服务**. Basic monitoring must continue throughout. No UAC is expected for these installed-service operations. Unavailable or timeout states must never be presented as zero traffic.
6. Click **卸载（管理员）** and approve. Expect SCM service missing and the fixed executable removed; machine logs remain for diagnosis. The desktop and basic metrics continue. Ordinary startup after uninstall must still avoid UAC.

Stop at a failed step and retain its exact Windows error, UI text, relevant service/desktop logs and SCM state. Do not mark installation, cancellation, LocalSystem execution or uninstall passed without those real results. Ticket 21 adds **更新（管理员）** and the helper's `--update` command. It stages the new binary before stopping, preserves Running/Stopped state, retains the previous binary until startup succeeds, and attempts to restore/restart the previous build after failure. The panel reports failure plus the actual queried SCM state; machine logs retain the maintenance/rollback result. The coordinated update and ZIP validation sequence is in [ZIP maintenance](zip-maintenance.md).

## Non-administrator checks

`cargo test -p traffic-monitor-core --test service` exercises real named-pipe requests, independent connection leases, identity mismatch, malformed protocol, early client exit, and a real restricted token with Interactive membership disabled. `cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs app::lifecycle_tests` exercises the hidden host lifecycle and retained displays on private desktops. The opt-in WinUI lifecycle fixture in [architecture validation](../architecture.md#验证) opens the current service form with fixture replies; it does not install or start a real service. Administrator-consent and real SCM acceptance still use the explicit sequence above.
