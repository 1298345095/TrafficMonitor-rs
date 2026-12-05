# TrafficMonitor Rust 重写：当前状态

Updated: 2026-12-04

主设置及 18 个功能/诊断窗口、基础监控、进程监控与回退、历史和旧数据导入、皮肤、外观与托盘设置均已有实现。当前剩余工作主要是原验收条件、实际环境矩阵和长期稳定性验证。

原 56 张主线票中，40 张已正式闭票，16 张尚未闭票；后者包括 13 张已有实现的功能票和 3 张集成/试用/最终验收票。这个闭票计数不能当成功能实现比例。各票的 `Implementation` 与 `Acceptance` 分别说明代码和验收状态；`Status` 保留分流标签，完成情况看 `Progress` 及证据范围。

## 已交付的当前实现

- 六页 Reactor/WinUI 设置和 18 个功能/诊断窗口已接入、打包并验证；旧 Win32 表单已退休，见 [功能窗口](../modern-ui/issues/03-feature-windows.md) 和 [ADR 0012](../../docs/adr/0012-retire-win32-forms.md)。
- 历史恢复、图表、皮肤个性化与内置皮肤、总网速/今日流量、自动单位、统计方式、预设、语言、进程刷新/主题及托盘设置已有实现与对应回归；功能已实现不代表最终跨系统验收完成。
- 原生 Win11 已通过独立 Rust XAML 布局 DLL 为监控预约真实空间，保留系统背景并压缩按钮。用户已授权此方案，旧的“未批准 Explorer DLL /原生满栏 deferred”不再适用，见 [ADR 0016](../../docs/adr/0016-native-taskbar-xaml-layout.md)。
- 任务栏支持持久设备多屏勾选、部分/全部断开恢复、混合 DPI、排行锚点及原生左右位置选择。具体已测矩阵见下一节。
- 任务栏 Top 5 支持选择鼠标悬停或点击打开，保存选择并保留固定/取消固定与跨屏锚点行为，见 [打开方式](../top-five-trigger/issues/01-select-trigger.md)。
- Reactor 0.101.0 当前能承接的运行期错误反馈与组件通知已迁移；菜单、托盘及原生宿主管理继续使用现有适配，等库能力补齐后再迁，见 [迁移记录](../windows-reactor-migration/research.md)。

## 任务栏验收范围

| 路径 | 已验证 | 仍缺少 |
|---|---|---|
| 原生 Win11 左侧模式 | VM build 26300.9974 的居中/靠左、压力、DPI 变化、三屏选择、负坐标、主屏切换、断开重连、跨屏排行及异常/Explorer 恢复 | 四屏以上、更多系统/设备及严格恢复时序矩阵 |
| 原生 Win11 通知区左侧 | 实机 build 26200.9457，单屏 2560×1600 /144 DPI、靠左对齐，左右切换、36 窗口压力、点击、保存重启、透明背景及布局释放 | 居中、多屏与真实通知区宽度变化 |
| StartAllBack | 3.9.28 实机单屏，透明/不透明、实际排行点击、隐藏恢复及退出恢复 | 多屏、其他样式、自动隐藏与竖向组合 |
| Windows 10 原生 | 经典路径已有代码和受控 HWND 回归 | 对应系统的实际运行与恢复记录 |

证据：[三屏选择与输入](../taskbar-display-selection/issues/01-select-displays.md)、[三屏恢复](../taskbar-display-selection/issues/03-multidisplay-recovery.md)、[StartAllBack 单屏](../taskbar-display-selection/issues/04-startallback-single-display-acceptance.md)、[原生左右位置](../taskbar-position/issues/01-native-position.md)。VM 中的显示拓扑测试不冒称物理设备热插拔证据；5420ms 的三屏重启值从请求重启起算，不作为严格五秒恢复保证。

## 尚未闭票

| 任务 | 实现 | 验收 |
|---|---|---|
| [22：首版集成验收](issues/22-first-preview-acceptance.md) | 验收任务 | 部分通过，待补验收 |
| [23：连续 7 天日常试用](issues/23-seven-day-daily-trial.md) | 验收任务 | 待开始 |
| [27：CPU 频率监控项](issues/27-cpu-frequency-monitor.md) | 已实现 | 部分通过，待补验收 |
| [32：任务栏外观与图形显示](issues/32-taskbar-appearance-graphs.md) | 已实现 | 部分通过，待补验收 |
| [33：Windows 10 原生任务栏](issues/33-windows10-taskbar.md) | 已实现 | 待开始 |
| [34：Windows 11 原生任务栏](issues/34-windows11-taskbar.md) | 已实现 | 部分通过，待补验收 |
| [35：副屏选择与跨屏缩放](issues/35-secondary-taskbar-dpi.md) | 已实现 | 部分通过，待补验收 |
| [36：其他任务栏布局](issues/36-taskbar-layout-variants.md) | 已实现 | 部分通过，待补验收 |
| [41：ETW 会话占用处理](issues/41-etw-session-contention.md) | 已实现 | 部分通过，待补验收 |
| [42：TCP 传统采集回退](issues/42-tcp-capture-fallback.md) | 已实现 | 部分通过，待补验收 |
| [43：UDP 回退与采集方式切换](issues/43-udp-fallback-mode-switching.md) | 已实现 | 部分通过，待补验收 |
| [48：最终兼容验收](issues/48-final-compatibility-acceptance.md) | 验收任务 | 部分通过，待补验收 |
| [49：补齐总网速与今日流量显示](issues/49-total-speed-today-traffic.md) | 已实现 | 部分通过，待补验收 |
| [52：托盘图标、主题适配与显示选择](issues/52-tray-icon-preferences.md) | 已实现 | 部分通过，待补验收 |
| [54：进程数据刷新选择](issues/54-process-refresh-selection.md) | 已实现 | 部分通过，待补验收 |
| [55：进程详情与排行统一主题](issues/55-process-shared-theme.md) | 已实现 | 部分通过，待补验收 |

- 采集收尾：当前服务构建下的外部 ETW 会话共存、EStats/UDP raw 回退、自动切换、四档刷新区间与负载，继续按 41–43、54 的实际能力与受控流量验证。
- CPU 频率：补齐既定空闲/负载对照；已有有效读数和界面交付不等于完整对照通过。
- 整体交付：收齐当前构建的导入、服务、故障/休眠/网络恢复和诊断证据后完成 22，再由用户完成固定构建的七天日常试用，最后汇总 48。
- 发布配置：版本检查已有实现，默认正式 Rust 发布清单地址仍未配置。

## 构建与证据身份

最近完成正式包实机验收的功能源码是 `93cccc82df8fca7e899cda0e5ca8bc439d76f7f2`，build id `0.1.0-93cccc82df8f-1796450975875`；自包含包 260 个文件逐项核对，证据和下载见 [位置验收](../taskbar-position/issues/01-native-position.md)。

该功能阶段全工作区 708 passed /8 ignored，Clippy/fmt 通过。后续源码 `4ac6ff9` 恢复并直接使用 `windows-result`，只改依赖和类型导入；全工作区、全目标、全 features 的 Clippy 与布局适配器测试通过。没有把旧包的实机结果冒称为后续源码重新打包实测。

本次只同步文档状态，未执行新产品、采集服务或系统配置操作。旧阶段的路线、失败与准备历史由 Git 及各原始证据保留。
