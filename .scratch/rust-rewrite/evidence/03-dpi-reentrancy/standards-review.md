# Fix03 DPI callback reentrancy — Standards / FFI review

Reviewed immutable range `1c3938bf2a6a4c3cbcdd54fca5806fc4de8ff9b9...1216818cd928c51ff3401504d3e48cd8005a7cad` (`Defer shell taskbar recovery to avoid synchronous callback reentry`). The review checkout was clean. This was a read-only review; no builds, tests, GUI actions, or native processes were launched.

**Findings: 0 documented-standard violations; 0 actionable smell findings; 0 demonstrated FFI defects.**

Standards considered: root `AGENTS.md`, `docs/agents/*`, `GLOSSARY.md`, relevant ADRs 0001/0002/0005/0006/0007, `Cargo.toml`, the code-review smell baseline, and Rust/unsafe-checker guidance. Tool-enforced style checks were excluded from findings.

`src/desktop.rs:2327–2340` now only updates `Cell<bool>` and records the notification before returning. It no longer reborrows `taskbar` from the synchronous native callback. The existing `TASKBAR_TIMER` is installed at 250 ms (`2049`) and still invokes `reconcile_taskbar` (`2452–2453`), which retains layout and tray recovery (`878–955`). The patch adds no production unsafe operation or handle ownership change.

`tests/desktop_exit.rs:79–94` uses the real private-shell window procedure and cross-thread `SendMessageW` to reenter production while the native reservation adjustment is active. The atomic one-shot prevents recursive reinjection. Its borrowed HWNDs remain owned by the fixture until after production shutdown and the final restoration assertions (`745–764`). The panic hook (`476–479`) is installed only after the existing child-process boundary (`302–325`); it prints without catching or unwinding through the callback. No hook change enters production.

The fifth fixture selector follows the explicitly documented existing fixture convention (`287–294`); no new abstraction or generalized framework is warranted by this change.

Limitation: static review supports the source contract and isolation; runtime results are supplied separately by the parent task.
