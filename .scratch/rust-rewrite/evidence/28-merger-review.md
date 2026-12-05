# Ticket 28 independent integration review

2026-10-17. Candidate `f2eb00cceb7a0fdfbd554eca1a63131f96f51053` was merged without conflicts into `codex/rust-rewrite` at `84fe476cf36961f13ff72a28fe162d4998ad426d`, from integration parent `0cb6c2bd05be6aae3e77880b9348ff2e8a536c5d`.

## Standards

No new findings in the ticket 16 integration added after `d4a0d536f1a88263ab95e7ffe6319b4a23660223`. Review compared the integrated `src/host_settings.rs` with the already accepted import implementation at `0cb6c2b` and traced the native settings refresh and monitor selection paths. The candidate's earlier complete Standards/Spec reviews and the corrected empty-inventory selection review were already accepted before this final import review.

The import candidate copies the existing saved GPU descriptor. Its receipt baseline records explicit GPU choices while omitting the default automatic value, preserving compatibility with receipts written before GPU selection existed. Preview includes the actual descriptor. The native settings refresh updates imported display fields without replacing the GPU combo's process-only selection state.

The integration adds no FFI resource allocation. `SetWindowTextW` synchronously consumes the live UTF-16 buffer; the test's hidden parent owns its child controls and is destroyed through its existing guard. The GPU backend's PDH query is owned by `Query`; early failures after query creation drop it, and resetting/replacing it closes counters with the query. DXGI interfaces use the bindings' RAII lifetime. No FFI lifetime or cleanup blocker was found.

## Spec

No new findings. GPU bit 4 and Lite order ordinal 4 become available through the existing import mapping. Tests exercise GPU-only and mixed ordering, partial unsupported values, retained unknown adapter names, preserved original bytes, reopened storage, and a later native descriptor change protected by default reimport. Explicit replacement imports the source interval while preserving the descriptor because the source has no mapped replacement. The hidden native-control test independently keeps explicit duplicate B across import/reopen/`set_settings` and still reads B's 50% fixture value.

Retained acceptance evidence was inspected rather than rerun: `28-native-probe.log` contains ordinary-token real sampling, bounded load response, actual unavailable counters and reset recovery; `28-stable-native.log` contains final descriptor/session identity and sampling-gap recovery; `28-gpu/live/report.json` plus the taskbar screenshot contain native display, restart and reselection observations. [28-verification.md](28-verification.md) explicitly separates fixtures from hardware evidence and identifies physical hotplug, actual OS suspend/resume, multiple simultaneously measurable GPUs and other Windows/driver versions as unverified. Those limitations remain recorded.

## Integration checks

The merged source was checked with `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-resume28`, `CARGO_BUILD_JOBS=2` and process-only `PATH` prefix `D:/Windows Kits/10/bin/10.0.26100.0/x64`. All commands exited 0:

- `cargo test --all-targets`: **123 passed, 0 failed, 2 ignored**. [Raw log](28-merger-all-tests.log). The ignored tests are the existing manual bounded CPU-load observation and the crash-probe child entry (its parent exercises it separately).
- `cargo fmt --all -- --check`: passed with no output. [Raw log](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/28-merger-fmt.log).
- `cargo clippy --all-targets -- -D warnings`: passed. [Raw log](28-merger-clippy.log).

The all-target suite includes eight GPU boundary tests, the five hidden native GPU/settings-control checks, and fourteen host import tests. No additional hardware load, visible UI, service/ETW, UAC, real user-data or system-display operation was performed for this review. Dedicated-merger conclusion: **Standards 0 findings; Spec 0 findings; ticket 28 acceptance evidence is sufficient to resolve within its documented environment and limitations.**
