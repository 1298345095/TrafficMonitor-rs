# 51 Standards P3 清理闭环

2026-10-25。清理源码 `ac5b8265501874c1dd18d69aef81c9bb4b4b8282`，父提交 `ce7fb13e7e876928e2ac81d0a74cf452ea321351`。此处仅记录实现者修正和最小验证；独立 Standards 闭环、Spec 源码复查和正式 AC 裁定仍由根代理协调。

独立 Spec 报告 `E:/RIIR/TrafficMonitor-rs-notes/ticket51-spec-review.md` 为 PASS / 0 finding。Standards 报告 `ticket51-standards-review.md` 为 documented-standards PASS，另有一项 P3 判断：移除只有默认断言使用的 `ShortcutSettings` 聚合。

源码差异严格限定两文件，`+2/-10`：

- `src/host_shortcuts.rs`：删除未使用的五行 `ShortcutSettings` 定义。
- `tests/host_shortcuts.rs`：删除该类型导入，直接断言实际使用的 `ShortcutChoice::default().action == Action::Connection`。

没有功能、分派、持久化、导入、原生窗口或进程启动行为变更。历史 `implementation.md`、两个既有 manifest、所有既有 raw log 和独立审查原报告保持原样。新增小型 `manifest-ac5b826.json` 绑定本次源码、三份新日志、原审查报告及本次测试产物的 SHA256；缓存产物路径仍是可变快照，未复制缓存或二进制。

在唯一已有 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`，以 `CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2` 执行：

```text
cargo test --test host_shortcuts
cargo clippy --lib --test host_shortcuts -- -D warnings
cargo fmt --all -- --check
```

结果：9 个 shortcut 测试全部通过，strict selected Clippy、fmt check 均通过。日志独立命名为外部 `ticket51-shortcut-actions-sourceac5b826-{tests,clippy,fmt}.log`（fmt 成功日志为空）。不重跑历史原生/导入/任务栏矩阵或 full target suite；没有当前桌面、Task Manager、公网 IP、SCM/UAC 操作。源码继续包含 canonical `21d587a0cbf780c366e72896387efaa0fc7b2b2c`；正式票状态和六项 AC 未修改。
