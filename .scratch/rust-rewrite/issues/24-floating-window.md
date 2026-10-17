# 24: 主悬浮窗及日常操作

**What to build:** 用户可在主悬浮窗查看基础监控，使用拖动、置顶、锁定、鼠标穿透和全屏隐藏，并通过托盘恢复可操作入口。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 主悬浮窗展示现有基础监控项，使用共享有效快照和单位设置，不另起采集链路。
- [x] 支持显示/隐藏、拖动、置顶、锁定位置、鼠标穿透及全屏隐藏，行为对照固定 Lite 基准。
- [x] 启用穿透或隐藏窗口后仍能通过托盘返回设置和恢复窗口，不把用户锁在无法操作的状态。
- [x] 位置和相关设置重启后恢复，处理可用工作区及 DPI 变化，避免窗口丢失到不可访问区域。
- [x] 主悬浮窗与任务栏可按设置共存，关闭其中一个不错误结束应用采集。
- [x] 记录基础交互、恢复入口、全屏切换和缩放验证；旧皮肤加载由 25、26 完成。

## Comments

2026-10-17：实现与验证见 [24-verification.md](../evidence/24-verification.md)。核心独立审查无阻塞项；16 导入整合已补齐，等待该增量的独立审查和 integration 合入，Progress 暂保留 in-progress。

## Answer

2026-10-17：冻结候选 `292188ecc17c59fd5f565a5917b44b8dbd2db3b8` 经独立增量复核后，通过 `b03963a8cfa78ce182541c44f3bd508f88a423c1` 合入。保留导入的一次性激活、当前窗口即时应用、较新原生选择保护均已验证；复核发现的失败激活被默认退出保存阻断重试问题，已用真实私有控制器的四进程 red → green 回归修复。主悬浮窗与任务栏共存、托盘恢复、位置/样式持久化及当前 150% 实机显示证据见 [24 实施验证](../evidence/24-verification.md)。多显示器与其他真实缩放环境未冒称实测。

最终 integration `593b215442f114cb48f9c9d39021be5276b61aa0`（另含仅 smoke 脚本/证据的 03 更新）通过格式检查、全目标 **132 passed / 0 failed / 2 ignored** 和 strict Clippy。两个 ignored 仍为既有专用崩溃探针及人工 CPU 负载观察。审查结论、原始日志和验证边界见 [24 合并复核](../evidence/24-merger-review.md)。验收完成，Progress 为 resolved。

