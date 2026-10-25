# 51 全部 desktop example 根的模块接线

2026-10-25。源码 `c89379aa4c4e3897baba6f1be5c02b94028e47e0`，父提交 `3ed8055352c1c7bfc6c569cab1317a7a3ad3ef10`。

根整合 `9fd21af` 再次在 `disk_desktop_probe` example 暴露 E0432 `crate::shortcut_window`；该次门禁 fmt=0、Clippy=101、tests 未运行。之前对 `tests/desktop_exit.rs` 的接线保持原样，本次补齐 examples 的其余三个独立 crate 根。

源码差异严格为三文件、六行声明：

- `examples/skin_desktop_probe.rs`
- `examples/ranking_acceptance.rs`
- `examples/disk_desktop_probe.rs`

各自仅在现有 settings/skin 模块旁新增 `#[path = "../src/shortcut_window.rs"]` 与 `mod shortcut_window;`。没有运行时代码、通用 fixture 框架、日志迁移或其他功能变更。

对仓库 Rust 源码的静态审计找到五个直接 desktop 根：`src/main.rs`、`tests/desktop_exit.rs` 和上述三个 examples；现在五者均声明 shortcut_window。全仓 `**/*.rs` 的 `include!\s*\(` 搜索无匹配。没有发现另一个通过 `include!` 包含 desktop 的 crate 根。直接 desktop 根的 `git grep` 输出保存在独立 `sourcec89379a-desktop-roots-audit.log`。

唯一已有 target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`，仅执行：

```text
cargo clippy --locked --offline --examples -- -D warnings
cargo fmt --all -- --check
```

两项均通过（examples Clippy 11.43 秒）。未运行 examples、原生测试、其他测试或 full target suite；没有产品、桌面或服务操作。没有合入其他组件分支，也未修改 staging/canonical。

`manifest-c89379a.json` 绑定三份源码、三份新审计/编译/格式日志与保留的根失败日志 SHA256。原根 `first-batch-root-9fd21af-clippy.log` 身份为 `0B18CCEA9537136ED86B291A3132E6716A8522496FACC6DB81E8F254484A1D0D`；原失败记录、既有 3ed 源码/证据/审查报告保持不变。独立窄双审、整合和新根门禁由根代理负责，本文不把单独 examples 编译通过记为根门禁通过。
