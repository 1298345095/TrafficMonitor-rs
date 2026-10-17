# GPU utilization verification

- Worktree: `resume28-gpu`; initial integration `fe7bcb9`; build output outside the repository in `E:/RIIR/TrafficMonitor-rs-notes/build-resume28`.
- Pinned Lite source: `930f17533d6098989ebad62f210aa97d75ef174b:TrafficMonitor/PdhHardwareQuery/GpuUsage.cpp`. It sums process values by the final engine-type name across devices, takes the maximum type, and clamps to 0–100. Automatic mode preserves this aggregate definition. Explicit selection applies the same definition only to the chosen adapter. Percentages have one decimal place, matching existing Rust percentage formatting.
- GPU inventory uses DXGI hardware adapter descriptors; rates use the language-neutral PDH `GPU Engine(*)/Utilization Percentage` counter. A dedicated `gpu-monitor` owner thread performs queries; CPU/network collection and UI only poll copied snapshots. Five-second stale output is unavailable. Query errors, adapter inventory changes, explicit resume reset and intervals over five seconds discard PDH baselines and rebuild. A missing adapter or missing/invalid engine counter never becomes a fake zero.
- Saved `gpu_device` is the concrete DXGI vendor/device/subsystem/revision/description key. A unique matching descriptor binds to its current PDH LUID even after Windows changes that LUID. If identical descriptors occur, a user can explicitly select a current LUID for this process only. That override is never persisted because Windows may reuse LUIDs after reboot. On the next launch an ambiguous descriptor remains unavailable until explicit reselection. A missing explicit duplicate selection never jumps to another identical card.

## Public boundary tests

`tests/gpu_monitor.rs` covers the Lite aggregation with independently worked values (20 + 15 + 45 = 80 for 3D; selected A = 35), device restriction, saved item/order/cadence/device roundtrip, missing selected adapter and restoration, changed-LUID unique descriptor rebinding, ambiguous descriptors, explicit session disambiguation, failed/no/sampling/valid-zero counters, and formatted taskbar content. Red evidence precedes the implementation slices in `28-red.log`, `28-settings-red.log` and `28-stable-red.log`. An invisible native settings-control fixture verifies ambiguity, explicit A/B choice and keeping a removed explicit B unavailable while identical A remains; see `28-native-settings.log`.

## Native hardware evidence

`cargo run --example gpu_probe` ran as an ordinary effective non-admin token (`effective_admin=false`) and opened no windows. Its own D3D11 device copied two 2048² textures for a bounded six seconds; all resources were released afterwards. It reads no original settings and writes no user settings. Raw output is retained in `28-native-probe.log`.

- DXGI returned an active Intel Iris Xe LUID `luid_0x00000000_0x00016129`, an NVIDIA RTX 4070 Laptop GPU entry and two further Intel entries.
- Three baseline Intel readings were 17.32%, 18.22%, 17.35%.
- The first newly active-process interval reported an invalid counter state; it was not displayed as zero. Subsequent selected Intel load readings were 99.42%, 99.08%, 99.67%, 99.36%, 99.51%.
- The other three adapter entries had no usable PDH engine counters in this session and consistently reported unavailable, including the NVIDIA entry. They were never represented as measured idle hardware.
- Explicit `SystemGpuCounters::reset()` yielded `Sampling`, then 25.72% for the same selected Intel adapter one second later.

`28-stable-native.log` repeats native inventory and explicit current-session binding under the final stable-descriptor model without another GPU load. A six-second sampling gap yields `Sampling` and the next one-second interval recovers a valid Intel reading. The three Intel entries have identical descriptors, exercising the actual session ambiguity handled by the UI.

This demonstrates real sampling, bounded load response, actual unavailable adapter counters, multi-entry inventory/selection, explicit query reset and elapsed-gap recovery. It does not demonstrate two simultaneously measurable physical GPUs, physical hotplug, an actual OS suspend/resume cycle, a reboot, or other Windows/driver versions. Fixture selection disappearance/reappearance is explicitly a controlled test, not hardware hotplug evidence.

## Integrated native desktop

After merging integration `9c6e5c8` (including ticket 27's dynamic taskbar columns), `28-gpu/desktop-smoke.ps1` launched ordinary-user desktop PIDs 38784 and 28428, both exiting normally. `28-gpu/live/report.json` contains executable SHA-256, actual native control and taskbar observations, GPU availability log transitions, and byte-for-byte original-settings restoration confirmation.

- All six monitor items rendered together; `taskbar-six-items.png` is an actual taskbar crop, visually inspected for readable upload/download, CPU/memory, frequency/GPU columns. `28-settings.png` shows all six settings rows plus GPU selection/status and save confirmation inside the window.
- Selecting the actual first Intel entry displayed 24.4% GPU. Selecting the actual NVIDIA entry showed unavailable counters while CPU remained numeric; selecting Intel again recovered its percentage.
- The saved JSON contains the stable Intel descriptor and no LUID. Restart restored all six item choices and the descriptor; because the three Intel descriptors are identical, it explicitly displayed unavailable and asked for reselection. Explicit current-session Intel selection recovered a real percentage.
- An initial harness attempt selected before enumeration populated the native combo and consequently left automatic mode active. It restored the original settings on failure; the final harness waits for inventory before selecting. This was a test synchronization correction, not hardware failure evidence.
- No system DPI, Explorer, service, UAC or original application data changes were made. The harness's thread-local DPI awareness is only for accurate screenshot coordinates.

## Independent review correction: empty inventory

The review found that explicit duplicate GPU B lost its session identity after an empty inventory. When only identical A returned, Apply could silently rebind the descriptor to A. The native-control regression now drives B → empty inventory → A → Apply arguments, requires B to remain selected/unavailable, and verifies only an explicit user selection adopts A. A session-only marker stays with the selection and its placeholder instead of being reconstructed from current inventory counts. `28-gap-red.log` records the failure and `28-gap-green.log` records the passing GPU/native-control tests. This is an invisible deterministic fixture; no GPU device was disabled or removed.

## Ticket 16 import integration

After merging integration `37d6ba014deee214202553c4fc1e612065d72845`, display reconstruction preserves the current native GPU descriptor because no pinned Lite adapter-choice preference maps to the new descriptor. The importer already maps GPU's legacy bit 4 and Lite order ordinal 4; including `MonitorItem::Gpu` activates those mappings. Unsupported mask bits/order ordinals remain partially applied and retained. An unrecognized source adapter name is retained as pending and never guessed into a descriptor.

- `28-import-choice-red.log` reproduces a lost native descriptor (`None` rather than `same-descriptor`) when importing only the refresh interval. The green native-control test imports, reopens the store, reloads the controls through `set_settings`, and verifies the saved descriptor plus current explicit B binding still yield 50%. No actual window was shown or device changed.
- `28-import-baseline-red.log` reproduces reimport failing to protect a newer native GPU choice. The fixed receipt baseline includes an explicit descriptor, so default reimport preserves the display group after that choice changes. Explicit overwrite applies the source interval while retaining the GPU descriptor because the source does not map a replacement. Preview reports the current choice. Automatic/default selection is omitted from the baseline so older receipts without a GPU field remain comparable.
- `tests/host_settings_import.rs` independently verifies bit 4, ordinal 4, item order and reopened storage, unknown GPU-name retention, and existing default/explicit reimport policy. The native test is in `tests/gpu_settings_controls.rs`; combined results are in `28-import-green.log`.
- The pinned Lite GPU collector has no adapter selection key. The test's `general.gpu_device` is deliberately an unrecognized preference, exercising retention rather than claiming it is a supported original key.
- Final integrated checks: all targets **123 passed, 2 ignored**, strict all-target Clippy and formatting passed. See `28-final-all-tests.log`, `28-import-clippy.log`, and `28-import-green.log`. The ignored checks retain their pre-existing platform/permission requirements; no additional live GPU, UI, service or system mutation was performed for this import correction.

## API evidence

- [PdhGetFormattedCounterArrayW](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcounterarrayw): size-then-fill allocation, successful per-item status, and timed samples for rate counters.
- [PdhAddEnglishCounterW](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw): language-neutral counter registration.
- [GPUs in the Task Manager](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/): GPU engine measurement and WDDM support context. The exact product aggregate is taken from the pinned local Lite source above.
- Context7 `/microsoft/windows-rs` had no relevant PDH/DXGI match; concrete signatures were checked in the installed pinned `windows` 0.62.2 dependency source.
