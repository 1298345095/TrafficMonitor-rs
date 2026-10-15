# 02: StartAllBack 任务栏嵌入

**What to build:** 在当前 StartAllBack 任务栏内显示真实监控数据，用户可以从该区域打开菜单并进入桌面程序。

**Blocked by:** [01：普通权限桌面程序](01-desktop-basic-monitor.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-15 用户已授权按 implement-spec 开始实施；本票等待其阻塞任务完成后进入执行前沿。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## Comments

- 2026-10-15：任务 01 已合并并通过集成验证；认领到独立分支 `codex/ticket-02-taskbar`，由 GPT-6 Astra 实现。

## 验收条件

- [ ] 以规格锁定的 Windows 11 build 26200.9457、StartAllBack 3.9.27、x64 环境为首版目标；验证记录注明实际系统、组件版本和缩放。
- [ ] 任务栏内可见区域显示桌面程序已有的实时内存监控项，不以静态占位内容代替集成验证。
- [ ] 任务栏区域的鼠标操作可以打开菜单、进入已有界面并正常退出，交互接近原版。
- [ ] 嵌入和显示保持普通权限，不要求采集服务，不改变用户的 StartAllBack 配置。
- [ ] 退出后释放本程序的窗口与占用，不留下遮挡；附着失败记录原因，不能以托盘仍在运行作为本票通过。
- [ ] 通过实际界面记录证明显示位于任务栏内；连续显示、占用变化和重建恢复由 03 完成。

