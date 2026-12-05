# 33: Windows 10 原生任务栏

**What to build:** Windows 10 用户可在原生任务栏内使用已有监控和菜单，布局变化及 Explorer 重建后自动恢复显示。

**Blocked by:** [03：任务栏持续显示与恢复](03-taskbar-recovery.md)；[05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** pending
**Updated:** 2026-12-04

## 当前状态

经典任务栏的发现、空间预约、重建、DPI 和释放代码已具备；StartAllBack 实机已验证该经典路径。

## 剩余工作

仍缺 Windows 10 原生任务栏的系统版本、布局、真实运行与重建耗时证据，不能用 StartAllBack 或私有 HWND 夹具代替。

## 验收条件

- [ ] 在明确记录版本的 Windows 10 x64 原生主屏横向任务栏上完成真实数据嵌入。
- [ ] 已有设置和菜单可操作，布局随通知区、任务栏按钮和 DPI 变化调整。
- [ ] 任务栏正常存在时持续显示，重建后 5 秒内恢复；不能仅回退托盘作为通过。
- [ ] 维持普通权限基础功能，不引入 C++ 适配程序或额外常驻 UI 进程。
- [ ] 复用已有任务栏状态与诊断约定，新增适配不破坏已验证的 StartAllBack 路径。
- [ ] 保存实际系统版本、布局、重建耗时与结果；没有对应实机证据的版本保持未验证。

## 证据

[Win10 代码就绪性](../evidence/33-native-windows10-readiness.md)、[StartAllBack 单屏实测](../../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)。
