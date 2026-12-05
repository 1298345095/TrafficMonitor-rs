# 52: 托盘图标、主题适配与显示选择

**What to build:** 用户选择固定Lite基准的托盘图标、决定是否按系统深浅主题适配和是否显示托盘，并在隐藏/穿透等情况下保留可操作的恢复入口。

**Blocked by:** [01：普通权限桌面程序](01-desktop-basic-monitor.md)；[24：主悬浮窗及日常操作](24-floating-window.md)；[16：原版配置导入](16-import-host-settings.md)

**Status:** ready-for-agent
**Progress:** in-progress
**Implementation:** complete
**Acceptance:** partial
**Updated:** 2026-12-04

## 当前状态

六种托盘图标、自动深浅适配、显示/隐藏、恢复入口保护、保存和导入已有实现。真实 Shell 回执、六个选项的切换及重启恢复已有部分证据。

## 剩余工作

补齐最终构建的图标资源可视核对、主题切换、Explorer 重建、菜单状态、导入和故障矩阵。旧 chevron 截图没有证明六种图标的像素外观。

## 验收条件

- [ ] 在现有原生设置提供基准可选图标、自动深浅适配及显示/隐藏选择，显示实际选中状态；复用当前应用托盘，不新增常驻程序或插件接口。
- [ ] 显式更改立即更新图标/显示；自动模式按原版适用的白/黑对应图标适配系统主题，手动模式保持选择；隐藏时遵循基准恢复入口保护条件，不让用户失去可操作入口。
- [ ] 独立保存图标、自动适配和显示偏好，重开/重启恢复；Explorer重建后恢复同一有效选择，不重复创建托盘图标或把重建视为用户新选择。
- [ ] 从已确认保留导入映射notify_icon_selected/notify_icon_auto_adapt/show_notify_icon，明确无效旧index或受恢复保护的状态；新版原生选择优先，原件不变，不能把旧index随意套到不同图标顺序。
- [ ] 图标资源、Shell通知操作或保存失败有明确反馈/诊断，菜单/基础监控仍可操作；不把请求隐藏/换图标当已成功，不破坏既有通知点击与恢复入口。
- [ ] 用适当fixture及受控实际操作验证可选图标、自动/手动主题、显示/保护、重开、Explorer恢复和导入保护，经独立Spec/Standards双审；实际系统/版本范围如实记录，不扩大到全任务栏布局矩阵。

## 证据

[托盘实现与阶段验收](../evidence/52-tray-icon-preferences/acceptance.md)、[六选项/保存重启实测范围](../evidence/20261025-ticket52-v3-partial-v4-success.md)、[WinUI 功能窗口](../../modern-ui/feature-windows-evidence.md)。
