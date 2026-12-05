# 简化错误类型与 WinUI 命令错误传递

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

依据：[规格](../spec.md)。

- [x] 替换重复的错误格式化与来源链实现，保持提示、源错误和 Windows 错误码。
- [x] WinUI 命令统一错误传递，保留部分保存/导入与失败反馈语义。
- [x] 核对依赖版本、许可证、锁文件及原生边界。
- [x] 工作区回归、Clippy、格式和差异检查通过。

## 实现

- thiserror 派生替代 SamplingError、SettingsError、HistoryFileError、ReadError、ImportFileError、UpdateFailure 的手写实现；来源链测试夹具的 FeatureError 同步使用派生。原结构、错误消息和错误码字段保留。
- WinUI 命令分派使用 anyhow::Result、Context 和 bail，原有逐调用错误字符串转换统一到回复边界，净减少 17 处转换。保留皮肤领域字符串错误的显式适配，以及原有带“部分保存”语义的反馈。
- thiserror 2.0.21 原已在锁文件中，现为 core/desktop 的直接依赖；仅新增 anyhow 1.0.104，供 desktop 应用编排使用。库与原生适配的 io::Result/windows-result 边界继续保留。
- 两库及宏实现的许可证均为 MIT OR Apache-2.0，分发选择 MIT，声明已写入 [ZIP 说明](../../../docs/testing/zip-maintenance.md#error-handling-dependency-notices)。缓存清单的最低 Rust 要求分别为 anyhow 1.68、thiserror 及其宏实现 1.77，低于当前 WinUI 工程的 1.95 要求。

## 验证

`cargo test --workspace --offline -- --test-threads=1`：79 个测试/文档测试目标，703 passed / 0 failed / 8 ignored；包括来源链、原始 Windows 错误码、INI/历史路径错误、配置失败与导入恢复。全工作区、全目标、全特性 Clippy（`-D warnings`）、fmt 与差异检查通过。

原始日志保存在 `E:/RIIR/TrafficMonitor-rs-notes/error-handling-20261205/`：`workspace-tests.log`、`clippy.log`。初次 Clippy 的缺分号提示保留在 `clippy-first.log`，仅补分号后静态检查通过。
