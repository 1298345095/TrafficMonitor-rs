# Disk utilization verification

- Worktree `ticket29-disk`, base integration `4908a34`; build target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket29`, jobs 2.
- Pinned Lite source `930f17533d6098989ebad62f210aa97d75ef174b:TrafficMonitor/PdhHardwareQuery/DiskUsage.cpp` uses `PhysicalDisk(*)\% Idle Time`, clamps idle to 0–100, then rounds `100-idle` to an integer. The `_Total` option reads Windows' own `_Total` instance; it does not sum or average our rounded per-device results. `DisplayItem.h` gives disk bit 9 and Lite order ordinal 5. `TrafficMonitor.cpp` loads/saves `[general] hard_disk_name`.
- Persistent named selection uses bus type, vendor, product and hardware serial from the read-only `StorageDeviceProperty` descriptor, encoded as an unambiguous JSON tuple. PDH's number/volume-letter instance is only a current binding. Missing/duplicate identity is unavailable rather than falling back to another physical disk. No serial means the device cannot be safely restored as a named choice; `_Total` remains usable.
- TDD seams already approved in the parent session: public metrics snapshot, settings/store, import/retained receipt, native settings controls and taskbar/floating display binding.

## Checks so far

- First red `E:/RIIR/TrafficMonitor-rs-notes/ticket29-red.log`: missing public disk types.
- First green `ticket29-green1.log`: Lite complement/clamp/rounding and `_Total` versus named counter.
- Second red `ticket29-red2.log`: missing disk display item and persistent device API.
- Second green `ticket29-green2.log`: saved named choice reopens, a different serial at the same instance stays unavailable, the original serial at another number/letter rebinds correctly.
- Third red `ticket29-red3.log`: missing native source API. `ticket29-green3.log` passes first-read/reset baseline and missing/failed/ambiguous versus valid-zero metrics checks.
- Fourth red `ticket29-red4.log`, green `ticket29-green4.log`: hidden owned native controls retain a missing hardware choice until explicit reselection and correctly reload saved choices.
- Fifth red `ticket29-red5.log` reproduces disk being dropped from mask 514/order 5,1. Green import tests apply bit 9/order 5, map the proven `_Total` legacy choice, retain ambiguous legacy instance names, preserve a newer native disk on default reimport, and honor explicit overwrite.
- Sixth red `ticket29-red6.log`, green `ticket29-green6.log`: a pre-disk version-1 receipt promotes disk selection/order and `_Total` when the display group still equals its receipt. The original source path deliberately does not exist. Promotion is idempotent and preserves a newer native disk descriptor. Native save is rolled back if the updated receipt fails to persist.
- Checks are retained under `29-disk/checks/`. After merging latest integration `e4b6ac5` in `7ff13fa`, `cargo test --all-targets -j 2` passes **141 tests, 2 pre-existing ignored**, strict all-target Clippy and formatting pass. No source changes followed those successful checks.

## Native hardware acceptance

The coordinated `disk_probe` helper ran as ordinary effective non-admin PID 51168. It made one `CreateNew` file in `C:/Users/ctrls/AppData/Local/Temp/traffic-monitor-ticket29-20261017-check1/disk-activity.bin`. Maximum file size was **67,108,864 bytes (64 MiB)**; this is not a total-transfer cap. The timed loop plus final flush took **10,003 ms** and counted **15,547,236,352 application-written bytes and 15,547,236,352 application-read bytes**. These are application I/O counts, not measured physical bus traffic. It deleted only its exact owned resolved file and empty directory; both absence and process termination were verified afterwards. Raw output is `29-disk/checks/ticket29-native-probe.log`.

- Actual inventory: Samsung `0 F:` and Solidigm `1 C: D: E:` provided stable serial-based identities. `2 G:` provided no serial; its named choice is explicitly unavailable rather than guessed from its disk number.
- The two valid pre-activity background readings were `_Total` 0%, 1%; Solidigm 1%, 2%; Samsung 0%, 0%. These are measured quiet background intervals, not a claim that other applications were stopped.
- Bounded activity produced `_Total` 9–14% and Solidigm 27–41%; Samsung stayed 0%. The first post-activity sample returned `_Total` 0%, Solidigm 1%; the next five background Solidigm readings were 2%, 2%, 1%, 3%, 4%.
- Explicit reset and a six-second sampling gap both returned `Sampling`, then recovered valid readings on the next timed sample. Intentionally absent hardware always returned unavailable.

## Integrated native desktop

`29-desktop-smoke.ps1` drove the full desktop through `examples/disk_desktop_probe.rs`, which calls the existing `run_with_data` boundary with an independent evidence root. It did not open or overwrite actual user data. The successful store was `E:/RIIR/TrafficMonitor-rs-notes/ticket29-ui-data-03`; all three task-owned attempt directories were verified as ordinary directories, their logs were copied under `29-disk/desktop-attempt-01` through `03`, then those exact directories were removed. No build cache was removed.

- Successful PIDs 27416 and 19660 exited normally. Logs report Windows `10.0.26200` and attached taskbar DPI **144**, child=true, visible=true. Build ID `0.1.0-7ff13faf9ca2-1792237989751`.
- All seven items rendered together. The actual taskbar crop `29-disk/live/taskbar-seven-items.png` was visually checked: upload/download, CPU/memory, CPU frequency/GPU, and integer disk percentage are readable. `floating-disk.png` shows the same disk binding. `29-settings.png` shows all seven native settings rows plus device, status and Apply/save feedback.
- `_Total` displayed 2%; selecting Solidigm displayed 1%. Selecting actual `G:` without a stable identity displayed unavailable while CPU/GPU remained numeric. Reselecting Solidigm recovered 1%; restart restored the saved hardware descriptor and 1% without needing a transient disk-number preference.
- `29-disk/live/report.json` retains window text, choices, saved JSON, diagnostic unavailable/available transitions and executable SHA-256. The screenshot fixture uses a thread-local DPI context for capture only; no global DPI setting, Explorer, system disk/network setting, device state, SCM/ETW or UAC change was made.
- First fixture attempt reached the parent before child controls were created; the harness now waits for its owned combo. Second attempt used a standalone example without the production manifest, logging OS 6.2.9200 and failing layered taskbar child creation. Relinking only the fixture with the **same root `app.manifest` that `build.rs` embeds in the production binary** fixed it; no production code change was made for that fixture issue. Failed-attempt logs are retained separately. Exact command: `cargo rustc --example disk_desktop_probe -j 2 -- -C link-arg=/MANIFEST:EMBED -C link-arg=/MANIFESTINPUT:C:/Users/ctrls/.codex/worktrees/ticket29-disk/TrafficMonitor-rs/app.manifest`.
- EXE/PDB archives are in `E:/RIIR/TrafficMonitor-rs-notes/ticket29-artifacts`; hashes are copied to `29-disk/artifact-hashes.json`. Desktop EXE SHA-256 `37154DAB6AF0B562FA41183CB3FE602A6A820765AB2D9CCBE1A770609882DB43`. Both actual fixture process IDs and the workload process had terminated before releasing the desktop slot.

Physical hotplug, real suspend/resume, reboot and other Windows/storage driver combinations remain unverified until explicitly exercised. Controlled fixture disappearance/reappearance does not count as hardware hotplug.

## API evidence

- [STORAGE_DEVICE_DESCRIPTOR](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ns-winioctl-storage_device_descriptor) defines the descriptor size and optional serial/vendor/product offsets; absent serial cannot establish persistent identity.
- [Calling DeviceIoControl](https://learn.microsoft.com/en-us/windows/win32/devio/calling-deviceiocontrol) demonstrates a physical-drive handle with zero desired access and shared read/write for a read-only information query.
- Context7 `/websites/microsoft_github_io_windows-docs-rs_doc_windows` supplied the `STORAGE_PROPERTY_QUERY` binding; exact signatures were verified in installed `windows` 0.62.2 source. No tools, packages or system settings were installed or changed.
