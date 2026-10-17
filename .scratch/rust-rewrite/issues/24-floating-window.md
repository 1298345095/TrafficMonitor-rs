# 24: 主悬浮窗及日常操作

**What to build:** 用户可在主悬浮窗查看基础监控，使用拖动、置顶、锁定、鼠标穿透和全屏隐藏，并通过托盘恢复可操作入口。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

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

