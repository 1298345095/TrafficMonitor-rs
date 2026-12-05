# 27: CPU frequency implementation and verification

Original candidate code: `93982db`; merged integration `01ca895` through `4a62045`. Ticket remains **in-progress** for an accepted actual idle comparison. Ticket16's frequency import was subsequently integrated and verified as recorded in the ticket. The one later quiet-slot attempt below did not meet its predeclared CPU threshold; historical observations retain their original identities.

## Reading and ownership

- Pinned Lite `930f17533d6098989ebad62f210aa97d75ef174b`, `PdhHardwareQuery/CpuFreq.cpp`: `\Processor Information(_Total)\% Processor Performance / 100 × max(PROCESSOR_POWER_INFORMATION.MaxMhz) / 1000`. `Common.cpp::FreqToString` displays two decimal places in GHz. Rust uses that same metric and PDH formatting flag, and the existing formatter's label/space convention (`CPU频率 3.36 GHz`). This is a total performance-derived estimate using the highest nominal clock; it is not a per-core clock, maximum boost clock, or hardware-cycle measurement. Hybrid cores and tools using other intervals/counters can differ.
- Local `windows` 0.62.2 binding source was inspected. Context7 supplied the windows-rs reference but not detailed PDH guidance; official [PDH formatting documentation](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcountervalue), [power query documentation](https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-callntpowerinformation), and [processor power structure](https://learn.microsoft.com/en-us/windows/win32/power/processor-power-information-str) supplied the call/status/buffer requirements.
- The existing `base-monitor` worker owns the query and its counter. Queries run outside the snapshot mutex and UI thread. A read failure closes the query, reports unavailable with the native code, then opens a new query/baseline before publishing a fresh value. The existing stale snapshot path also invalidates frequency. Existing transition logging records `cpu_frequency_sample`; successful ordinary desktop runs are in [desktop.json](27-frequency/desktop.json).
- No service, elevation, provider installation, system power policy changes, or counter/provider configuration changes were used. Multiple processor groups are explicitly unavailable rather than returning a partial group as a whole-system value.

## Public behavior and red/green evidence

- Display/settings seam: select `MonitorItem::CpuFrequency`, preserve item order and the `cpu-frequency` JSON key through a new store/load, render `4.125 → 4.12 GHz`, failure → `不可用`, recovery to valid zero → `0.00 GHz`. [Red](27-frequency/27-red-display.log), [green](27-frequency/27-green-display.log).
- Native sampling seam: first collection is sampling, a later ordinary-permission read returns a finite frequency. [Red](27-frequency/27-red-native.log), [green](27-frequency/27-green-native.log).
- Private native fixture/public observation: remove only the test query's own PDH counter, then observe `SystemCounters → BaseMonitor → DisplaySettings`. The actual failure was `PdhCollectQueryData: 0x800007D5`, native code `-2147481643`; subsequent baseline and a fresh `3.1282692841150266 GHz` replaced it. No machine/provider setting was changed. [Native failure/recovery](27-frequency/27-native-failure.log).
- Five selected items originally panicked at fixed column index 2. The native private desktop test reproduces this through `TaskbarDisplay::attach` and then verifies the five labels, a wider third column, fit within the host reservation, and full reservation restoration. Layout now sizes columns from the actual monitor-item catalog and sums preceding column widths. [Red](27-frequency/27-red-five-columns.log), [green](27-frequency/27-green-five-columns.log). The existing recovery/ownership behavior is preserved.

## Actual desktop

Exclusive slots were coordinated with the parent and ticket 24. Owned ordinary processes `44116`/`31484`, then `33864`/`36636`, exited normally. Selecting frequency in the fifth native settings slot saved at 750 ms and rendered a numeric GHz reading in the real embedded taskbar; restart restored the selection. The original display-settings file was absent and was absent again after the script's finally block. No Explorer restart, display/DPI preference change, or unrelated process termination was performed.

The first capture name `27-taskbar.png` inadvertently selected the helper's desktop PrintWindow branch/DPI context. That cropped image was rejected. The corrected `taskbar-frequency.png` uses actual screen pixels under the per-monitor capture context and was visually inspected: the full `CPU频率 3.36 GHz` is visible. [Taskbar image](27-frequency/taskbar-frequency.png), [native settings image](27-frequency/settings.png), [report](27-frequency/desktop.json), [reproduction script](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/27-frequency/desktop-smoke.ps1). This visible build precedes the final documentation commit; its exact binary SHA is in the report. The final checked executable/PDB hashes and external paths are separately recorded in [final-binary.json](27-frequency/final-binary.json).

## Load and reference observations

On the i9-13900H (14 physical / 20 logical processors), Windows `Win32_Processor.MaxClockSpeed` reports 2600 MHz. An independent PowerShell `Get-Counter` observation returned valid total performance percentages; the exact samples are in [reference-pdh.json](27-frequency/27-reference-pdh.json), with CPU metadata in [reference-cpu.json](27-frequency/27-reference-cpu.json). This counter has the same total performance definition as the pinned Lite implementation; the PowerShell sampling interval and timestamp do not exactly align with Rust samples. A separate CIM `Win32_PerfFormattedData_Counters_ProcessorInformation` observation returned performance 132% and `ProcessorFrequency=2260 MHz`; that separate frequency counter is not the chosen Lite formula and was not treated as an equality oracle.

The bounded probe added 20 computation threads for **at most 3 seconds**. In the first run, no-added-load CPU was 44.2–57.7% with 2.846–3.165 GHz. Added load reached 99.6–100% CPU with 3.511–3.569 GHz; the boundary sample was 61.7% / 3.388 GHz. After load, other work still consumed 48.7–73.0% with 3.157–3.614 GHz. [Exact observation](27-frequency/27-load-observation.log). A second opportunity still measured 74–89% before added load and 92–94% afterward ([record](27-frequency/27-quieter-observation.log)). Neither is claimed to be idle. The ignored manual test can be rerun without desktop access after compilers/other work settle:

`cargo test --test cpu_frequency observe_frequency_before_during_and_after_bounded_cpu_load -- --ignored --nocapture`

## Final checks and remaining integration

After merging the latest integration tip: formatting, all-target check, strict all-target Clippy, all tests (**90 passed, 2 ignored**), and ordinary debug build passed. The ignored tests are the existing crash probe and the explicit manual bounded-load observation. Logs are [fmt](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/27-frequency/27-final-fmt.log), [check](27-frequency/27-final-check.log), [Clippy](27-frequency/27-final-clippy.log), [tests](27-frequency/27-final-tests.log), and [build](27-frequency/27-final-build.log). A previous full run's fixed-2300ms history assertion failed under concurrent compiler load; the isolated test and final full suite passed. One linker attempt could not start `rc.exe`; final commands used the installed SDK bin on that command's PATH and `CARGO_BUILD_JOBS=2`, without changing global configuration.

Ticket 16 is implementing explicit legacy item mapping: frequency bit **11**, Lite ordinal **7**, through key `cpu-frequency`. It preserves raw unsupported fields. Its merge must apply the imported frequency selection/order and retain unresolved formatting fields through the existing store; no parallel skin/floating compatibility interface was added. Ticket 24 consumes the existing shared display content. Ticket 28 was informed of the appended variant, unchanged four-item defaults, generic column sizing, and native control ID 2400 (GPU's reserved controls start at 2600).

## Later single quiet-slot attempt — 2026-10-17

Source `c2cab0d` is based on exact integration `5b92d586` and adds only one
diagnostic print before the existing ordinary-frequency assertion. Its offline,
two-job, test-only no-run build passed; product code/Cargo.lock/assertion did not
change. The subsequently authorized single run returned valid Rust frequency
**3.1257605752386644GHz**, normal Exit0 and PID31716-absent cleanup. Independent
five one-second CPU samples were **13.4701–23.1757%**, exceeding the **predeclared
all-five ≤10%** idle threshold. No retry, ignored20-thread load or GUI ran;
the quiet slot was released. This does not replace the earlier44–94% non-idle
observations with an idle claim.

The raw reference sample-set `Timestamp.ToUniversalTime()` values disagree with
the external UTC call envelope. Those raw fields are unmodified and explicitly
not accepted as verified UTC or a synchronization proof; no cause is guessed.
Exact source/build/EXE/PDB hashes, external UTC start/end, original timestamp
values, counter statuses, numeric reference estimates and separate interval
limitations are in [the qualified quiet observation](27-frequency/quiet-c2cab0d/qualification.md).
The idle condition remains unchecked, ticket27 in-progress and resolved count23/48.
