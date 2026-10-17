# GPU utilization verification

- Worktree: `resume28-gpu`; initial integration `fe7bcb9`; build output outside the repository in `E:/RIIR/TrafficMonitor-rs-notes/build-resume28`.
- Pinned Lite source: `930f17533d6098989ebad62f210aa97d75ef174b:TrafficMonitor/PdhHardwareQuery/GpuUsage.cpp`. It sums process values by the final engine-type name across devices, takes the maximum type, and clamps to 0–100. Automatic mode preserves this aggregate definition. Explicit selection applies the same definition only to the chosen adapter. Percentages have one decimal place, matching existing Rust percentage formatting.
- GPU inventory uses DXGI hardware adapter descriptors; rates use the language-neutral PDH `GPU Engine(*)/Utilization Percentage` counter. A dedicated `gpu-monitor` owner thread performs queries; CPU/network collection and UI only poll copied snapshots. Five-second stale output is unavailable. Query errors, adapter inventory changes, explicit resume reset and intervals over five seconds discard PDH baselines and rebuild. A missing adapter or missing/invalid engine counter never becomes a fake zero.
- Saved `gpu_device` is a DXGI adapter LUID; same-name entries remain distinguishable. Missing saved devices stay selected and unavailable until they return or the user chooses another. LUIDs are scoped to the Windows session/boot; after an OS identity change the old choice may need explicit reselection. The application never guesses a same-name replacement.

## Public boundary tests

`tests/gpu_monitor.rs` covers the Lite aggregation with independently worked values (20 + 15 + 45 = 80 for 3D; selected A = 35), device restriction, saved item/order/cadence/device roundtrip, missing selected adapter and restoration, failed/no/sampling/valid-zero counters, and formatted taskbar content. Red compiler evidence precedes both implementation slices in `28-red.log` and `28-settings-red.log`.

## Native hardware evidence

`cargo run --example gpu_probe` ran as an ordinary effective non-admin token (`effective_admin=false`) and opened no windows. Its own D3D11 device copied two 2048² textures for a bounded six seconds; all resources were released afterwards. It reads no original settings and writes no user settings. Raw output is retained in `28-native-probe.log`.

- DXGI returned an active Intel Iris Xe LUID `luid_0x00000000_0x00016129`, an NVIDIA RTX 4070 Laptop GPU entry and two further Intel entries.
- Three baseline Intel readings were 17.32%, 18.22%, 17.35%.
- The first newly active-process interval reported an invalid counter state; it was not displayed as zero. Subsequent selected Intel load readings were 99.42%, 99.08%, 99.67%, 99.36%, 99.51%.
- The other three adapter entries had no usable PDH engine counters in this session and consistently reported unavailable, including the NVIDIA entry. They were never represented as measured idle hardware.
- Explicit `SystemGpuCounters::reset()` yielded `Sampling`, then 25.72% for the same selected Intel adapter one second later.

This demonstrates real sampling, bounded load response, actual unavailable adapter counters, multi-entry inventory/selection, and query reset recovery. It does not demonstrate two simultaneously measurable physical GPUs, physical hotplug, an actual OS suspend/resume cycle, a reboot with a stable LUID, or other Windows/driver versions. Fixture selection disappearance/reappearance is explicitly a controlled test, not hardware hotplug evidence.

## API evidence

- [PdhGetFormattedCounterArrayW](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcounterarrayw): size-then-fill allocation, successful per-item status, and timed samples for rate counters.
- [PdhAddEnglishCounterW](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw): language-neutral counter registration.
- [GPUs in the Task Manager](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/): GPU engine measurement and WDDM support context. The exact product aggregate is taken from the pinned local Lite source above.
- Context7 `/microsoft/windows-rs` had no relevant PDH/DXGI match; concrete signatures were checked in the installed pinned `windows` 0.62.2 dependency source.
