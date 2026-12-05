# Ticket 29 independent integration review

2026-10-17. The reviewed command was `git diff e4b6ac548b28775d4ec2f66e0b13e06e213c545b...757abc24a3b29475d0ae8eb0c77837618cfc86f3`. Both references were resolved and the diff was nonempty before two independent GPT-6.1 Sol reviewers ran in parallel. Candidate commits were `13010bc` (ordinary-user disk sampling and saved selection), `7ff13fa` (latest integration merge), and `757abc2` (hardware and native desktop evidence). The candidate merged without conflicts into `codex/rust-rewrite` at `ae34f3c7577d79c1fb33dfcffb7bd0d4951110f6`.

## Standards

The independent reviewer found no runtime or FFI soundness blocker. Two documented metadata breaches were reported: the ticket's `Status: claimed` was outside its canonical triage labels, and two new dated execution comments preceded acceptance criteria instead of appending under Comments (`docs/agents/issue-tracker.md:11`). The merger restored `ready-for-agent` and moved those comments under Comments; `Progress` records resolution separately.

Three nonblocking Fowler judgment calls were retained: partial-application classification is duplicated between ordinary import and retained disk promotion (`src/host_settings.rs`); the disk worker repeats GPU's mailbox/stale-snapshot lifecycle shape (`src/monitor/disk/worker.rs`); and disk inventory combo rebuilding resembles GPU's control update (`src/settings_controls.rs`). These are potential later extraction opportunities, not documented-standard violations. No unrelated runtime refactor was added to this ticket.

Native FFI inspection found owning destructors, eight-byte aligned initialized storage, native count/offset bounds, terminated-string checks, synchronous pointer lifetimes, and guarded union access. PDH query failure paths close the owned query and counters; physical-drive handles request no data read/write access and close after synchronous descriptor queries. Driver/runtime behavior, especially physical hotplug and suspend recovery, remains outside source-only assurance.

## Spec

No implementation blocker or scope creep was found. Source inspection confirms the fixed Lite clamp/complement/round calculation, Windows `_Total` counter, hardware identity matching with missing/duplicate identities unavailable, independent sampling worker, seven-item display binding, persisted selection, and legacy bit 9/order ordinal 5 import with retained-value promotion and rollback. Unknown original named devices remain retained and unapplied rather than being guessed from reusable disk indices.

The independent report explicitly qualified the requirement “磁盘新增、移除或休眠恢复后更新设备与采样状态，缺失设备不冒充有效零值。” Fixtures and reset/gap checks support the logical behavior; physical hotplug and actual OS suspend/resume remain unverified, as disclosed in [29-verification.md](29-verification.md). This is a validation limitation, not a demonstrated implementation defect. The requirement is accepted at the logical/public-boundary level within the documented environment; it is not recorded as successful physical hotplug or suspend testing.

The desktop evidence supports ordinary-user selection, unavailable-state display, recovery and application restart. All three retained screenshots were independently viewed and the [report](29-disk/live/report.json) inspected. Taskbar DPI 144 was measured for its scoped context; neither report claims all windows are per-monitor DPI aware. Actual PIDs 27416 and 19660 exited normally and the independent stores were removed, with exact EXE/PDB artifacts archived externally as described in the owner evidence.

The ordinary-user controlled disk probe used a maximum 64 MiB file for 10,003 ms, with 15,547,236,352 application-written bytes and the same application-read count; the file size is not a total-transfer cap and the counts are not physical bus traffic. No workload was repeated for this review. Physical hotplug, real suspend/resume, reboot and other OS/storage-driver combinations remain unverified.

## Integration checks

The merger's gate ran against the merged root checkout at `ae34f3c7577d79c1fb33dfcffb7bd0d4951110f6`, using `CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs-notes/build-ticket29`, jobs 2, and process-only PATH prefix `D:/Windows Kits/10/bin/10.0.26100.0/x64`. All commands exited 0:

- `cargo test --all-targets -j 2`: **141 passed, 0 failed, 2 existing ignored**. [Raw log](29-merger-all-tests.log).
- `cargo fmt --all -- --check`: passed without output. [Raw log](https://github.com/1298345095/TrafficMonitor-rs/blob/bd4cf2f48a132a0924158a5d41507784f0e0c16d/.scratch/rust-rewrite/evidence/29-merger-fmt.log).
- `cargo clippy --all-targets -j 2 -- -D warnings`: passed. [Raw log](29-merger-clippy.log).

The two ignored tests are the pre-existing manual bounded CPU-load observation and crash-probe child entry. Only ticket/index/review documentation changed after the successful runtime gate; no source changed.

The review performed no new visible desktop, controlled disk-load, service/SCM, UAC, ETW, system-display, Run-key or actual user-data operation. Existing hidden native-control tests remain part of the integration suite.

Review summary: Standards reported 2 metadata breaches (corrected) and 3 nonblocking heuristic observations; Spec reported 0 implementation findings and the explicit hardware-validation limitation above. Neither axis identified a runtime blocker.
