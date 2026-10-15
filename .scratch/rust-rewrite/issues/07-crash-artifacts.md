# 07: 崩溃材料与构建关联

**What to build:** 异常退出后用户能够找到对应运行的错误材料、转储和构建信息，用于后续排查，而不是反复覆盖同一份文件。

**Blocked by:** [06：运行日志与调试入口](06-runtime-diagnostics.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-15 已实现并完成受控验收；Status 保留规范分流标签，Progress 记录实现状态。验收证据见下文。

## Comments

- 2026-10-15：任务 06 已合入并通过集成验证；认领到独立分支 `codex/ticket-07-crashes`，由 GPT-6 Astra 实现。

## 验收条件

- [x] 记录 Rust panic 与支持捕获的未处理异常；明确各类异常的记录和转储生成路径，不把所有退出都称为可捕获崩溃。
- [x] 每次事件使用独立标识或文件名，并记录运行编号、构建标识、材料位置和转储生成结果。
- [x] 缺失或失败的转储有明确状态，不仅记录目标路径就声称生成成功。
- [x] 设置或诊断入口能定位当前运行及异常材料，保留数量有明确上限。
- [x] 产物与对应构建的调试符号可匹配；后续服务构建沿用同一关联约定。
- [x] 在可控验证运行中分别检查 panic、原生异常及转储生成失败，确认材料未被下一次运行覆盖；不修改用户原版程序进行故障注入。

## 实现与验收

- 生产模块 `src/crashes.rs` 使用已准备的单槽、原子所有权与专用转储线程；原生回调复制固定上下文并清除未复制的 XSTATE 扩展位，不持有普通日志借用，不恢复执行故障指令。
- 事件/转储唯一命名、明确结果、健康启动缺失/未完成检查、默认最多 16 次事件；桌面诊断入口显示本次关联信息。
- release 保留 PDB；`tools/archive-symbols.ps1` 验证并保存精确 EXE/PDB GUID/age 和哈希，服务沿用 role 约定。
- 修复 build.rs 对 linked worktree 实际分支 ref 与嵌入文档/example 的漏追踪；真实增量构建回归验证 HEAD 文件未变而提交变更仍更新构建标识，不靠 clean。
- [完整验证记录](../evidence/07-verification.md)包含普通权限真实 panic/native/失败探针、TDD red/green、保留数量及不覆盖、符号匹配/拒绝错配和 UI smoke；fmt/check/严格 clippy/全部测试通过。原始 dump 和符号保存在仓库外，路径与哈希已记录。
- 支持边界见 [崩溃材料文档](../../../docs/crash-artifacts.md)：直接 abort、fail-fast、严重损坏和强制结束不保证材料；未完成退出不冒充已确认崩溃。没有 WinDbg 符号化栈检查的额外声明。

## Answer

2026-10-15 独立 merger 复核全部验收后，以 `0487d4260857c17efe98f7ed519a935cf302eb85` no-ff 合入 `codex/rust-rewrite`；Progress 保持 resolved。审查覆盖 CONTEXT/XSTATE 所有权、单槽超时与 worker 同步、panic/native 分类、明确转储结果和 EXE/PDB 精确配对。集成分支重新通过 fmt、check、严格 Clippy、32 项测试（另 1 个由父测试启动的 ignored probe），并通过本次 release 故障探针和无需 clean 的 BUILD_ID 回归（包括 packed ref 转 loose ref）。证据及本次精确归档见 [独立集成验收](../evidence/07-integration-verification.md)。

