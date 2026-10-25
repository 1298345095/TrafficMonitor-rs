# 51 desktop_exit fixture 模块接线修正

2026-10-25。源码 `06ed80a5f7ea1f4a40d47db1e3545b930a4bfbe4`，父提交 `db79d3f341ff77106965e5cab0d50d51859b2b55`。

根整合 `d91e0b3` 的全 target 门禁首次暴露 `tests/desktop_exit.rs` 直接包含 `desktop.rs`，却未包含新增的 `shortcut_window` 模块；首个错误为 E0432 `crate::shortcut_window`，后续常量/分支警告为级联。原根门禁 fmt=0、Clippy=101、tests 未运行，不将该门禁改记为通过。

唯一源码差异为 `tests/desktop_exit.rs` 的两行模块声明，置于既有 settings/skin 模块声明旁：

```rust
#[path = "../src/shortcut_window.rs"]
mod shortcut_window;
```

没有运行时模块、功能或通用 fixture 框架变更，没有合入其他组件分支或修改 staging/canonical。历史 db79、所有既有源码证据/审查报告和原根失败门禁保持原样。

在已有唯一 target `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`，仅执行：

```text
cargo clippy --locked --offline --test desktop_exit -- -D warnings
cargo fmt --all -- --check
```

两项均通过；新日志为外部 `ticket51-shortcut-actions-source06ed80a-desktop-exit-clippy.log` 和 `ticket51-shortcut-actions-source06ed80a-fmt.log`。未执行 desktop_exit、其他测试、原生矩阵或 full target suite；没有产品/桌面/服务操作。

同目录 `manifest-06ed80a.json` 绑定本次源码文件、两份新日志及保留的根失败日志哈希。根日志 `E:/RIIR/TrafficMonitor-rs-notes/first-batch-root-d91e0b3-clippy.log` 的 SHA256 为 `8DEAD708D19471E4B142FDC9C66432658DCFC1837DF3BEC36BF6970321D017DB`。独立窄审、整合和新的根门禁由根代理负责；正式票状态和六 AC 未变更。
