# 56 tracing staging source audit

2026-10-25. Staging-only follow-up for the user's explicit tracing migration. Tree `C:/Users/ctrls/.codex/worktrees/rewrite-batch-20261025/TrafficMonitor-rs`, branch `codex/rewrite-batch-20261025`, fast-forwarded accepted bb45→canonical `ab9f30bedcfa3e2db7b9b0279f6b3dede49d12ef`→reviewed final `851248c20930717ba17a2f29c91269316d6e9885`. Both fast-forwards were clean, with **zero manual conflict hunks**. No canonical write, build/test or native/system/network operation was performed. Implementations 52/54 and Linux peer changes were excluded; ticket 56 here is only the Windows diagnostics migration.

## Fixed source and preserved evidence

Original implementation `ec3b0146334d5d5313156d2da71f565a33ad0946`, compiled canonical merge `783dd63e482a29527e06a32661b8cee40708a3f7`, and final851 have identical blobs for all eight declared components:

| Path | Git blob |
| --- | --- |
| Cargo.toml |0614abe86124683f267b08a6feb0ff392863f6b4 |
| Cargo.lock |b458e525c6d81a5aeae243e74ad6bf42f5318dfe |
| src/diagnostics.rs |86a1153984e5cc0ff74d6b1981b4d9f8361bcde6 |
| src/diagnostics/pipeline.rs |3113fd0257c8889a9e06ccec0628e126d7c26c57 |
| src/crashes.rs |f1c5ed8b94c850b6764b4d496b0b1fff6095870d |
| tests/diagnostics.rs |7850990a45825dce9f3888d176f8c06210c3b703 |
| tests/crash_artifacts.rs |e9327687aee02d8979ac4c4eb94eb8818b385f40 |
| docs/diagnostics.md |5c7bc57d8ef5a5136e04a9bf05c7d8f99ece1400 |

The [783 manifest](manifest-783dd63.json) author-byte SHA256 is `E7EF6423862FE28E566FE8B80C8E2B0CED794095C510D28F191866333DD721D9`; all11 listed evidence hashes match the original author files. Staging differs only by checkout line endings in `integration-783dd63.md`; normalized content matches. All27 original evidence paths preserve their original Git blobs; original evidence tree remains `50e988d6a89b2d6de1338b879b9b1af5e9e47c6c`. Earlier RunLog, first-batch453-pass receipt, all failed gates and raw records are retained.

Final851 tree is `531874239f2aa0f917c5460e52a53157adf944ae`. Its1156 non-Markdown rows hash to `5F81A0F865540D6C773A98F16AAB6A32F66D5B5EFA3166AD9AF5101C14F67506`: Git `ls-tree -r` order, omit `.md` paths case-insensitively, join UTF-8 rows withLF including finalLF. Logs/JSON evidence intentionally participate in that identity; final851 is not claimed globally non-Markdown-identical to783. This audit-only child must preserve the851 digest.

## Actual pipeline and dependency fit

Source inspection confirms `RunLog::record(Event)` emits typed tracing events through a per-instance Dispatch and dynamic subscriber filter. The schema Layer visits those fields and synchronously invokes flexi's raw `ArcFileLogWriter::write_all`/`flush`; explicit `rotate()` and crate cleanup perform the actual file operations. This is a real event/writer migration. No global subscriber, asynchronous queue or loss acknowledgement was added. Sink locks are released before dispatch; a missing critical receipt or failed write/flush/rotation/cleanup returns an error rather than accepting persistence. Uncertain writer state rejects later events; normal-exit marker update follows successful exit recording.

Cargo.toml exact pins and Cargo.lock resolve tracing 0.1.44, tracing-subscriber 0.3.23 (`std`/`registry`) and flexi_logger 0.31.8 with default features disabled. The [backend research](E:/RIIR/TrafficMonitor-rs-notes/tracing-backend-selection-20261025.md) and [diagnostics contract](../../../../docs/diagnostics.md) explain the mature alternatives and actual gaps: complete-record predictive size limit, compatibility schema/error receipts and cross-run role ownership. These remain thin application policies around the crate writer; no unrelated domain/Win32 behavior is replaced. The pinned flexi version preserves Rust 1.85 compatibility; dependency/license audits and installed 1.85 lib+bins compilation are evidence, not dual-Windows runtime validation.

The public Event/RunLog interface, required correlation fields, operation/event aliases, Windows codes, token/detail escaping limits, persisted debug control, role paths and normal/unfinished semantics remain. Filename change to `<role>-<run>_rCURRENT.log` is deliberate: `path()` returns the actual live file, and the crash regression reader accepts both current and historical names. Default1MiB/eight-per-role cross-run limits and unrelated-file protection remain. The live-path catalogue is process-local, not a new cross-process lease. Emergency crash manifest/dump I/O remains independent because a faulting thread may own or poison the tracing sink; only an explanatory comment was added to that production path.

## Reviewed verification and remaining gate

Initial independent [Spec](E:/RIIR/TrafficMonitor-rs-notes/ticket56-spec-review.md) SHA `54F64C80F8CB60DCEE0AB106D3AF6EFA30A7A4A76436C0E6C1F347E6697E4E5B` and [Standards](E:/RIIR/TrafficMonitor-rs-notes/ticket56-standards-review.md) SHA `3D5D816F8FC0103250E5645F67F7A11E047FE0FAF929F0C8FAFDD72069D40058` are PASS/zero actionable findings on fixedbaseab9→final851.

Read original merged logs: diagnostics unit 3 + diagnostics integration 10 + crash 6 + machine 1 + private menu-exit 2 + runtime finish 3 = **25 selected passes, 0 failures, 1 ignored crash child probe**. Selected strict Clippy/fmt and `cargo +1.85.0 check --locked --lib --bins` reported success on the same eight source blobs. Write/flush failure tests inject at those stages over real files, rather than claim physical disk-full behavior. Earlier red/green and pre-commit manifest snapshots remain distinct.

Root still owns a new full combined gate on this tracing batch. The prior first-batch 453-pass gate is not reused as a pass for changed diagnostics. Ticket 56 remains in-progress, all six AC boxes remain unchecked, count 34/56 (original mainline 31/48). No actual SCM/current-desktop or new physical write/flush/dual-OS validation is claimed, and no worktree or branch was archived.
