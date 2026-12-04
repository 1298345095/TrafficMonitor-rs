# 原生 Win11 任务按钮空间预约方案

## 目标与调查结论

用户明确要求保留真实空间预约：任务按钮应让出监控所需区域，保留原任务栏背景，不能持续覆盖任务按钮、开始按钮或通知区，也不能只在空闲时显示。

当前 NativeLease 缩移整个 `Windows.UI.Composition.DesktopWindowContentBridge`，会连同原任务栏背景一起移走。原版 TrafficMonitor 的 Win11 分支只移动监控窗口，因此也不能满足满栏时的空间预约。相关实机证据见 [调查记录](issues/01-preserve-native-backdrop.md)。

已检查的外部窗口/自动化入口：

- 当前任务栏 UIA 树中的 27 个元素都没有提供 Transform Resize 能力。
- 调整旧式 TaskList/Switcher/ReBar 的窗口大小，没有观察到所要求的 302px 原生任务按钮预约；不能把兼容 HWND 的矩形变化当成真实 XAML 布局结果。
- 将 `TrayNotifyWnd` 向左扩大 302px，实际任务按钮右边界仍为 2003，修改前、修改中、恢复后相同。
- 保持整个内容桥尺寸不变能修复透明背景，但直接保留现有左侧位置会遮挡开始按钮。

这些是当前版本和当前电脑上的调查结果，不构成所有外部接口都不可能实现预约的证明。

## 候选实现边界

下一条可调查的路线是直接调整 Explorer 内部的任务按钮 XAML 容器，而不是继续缩移系统内容桥。

1. 桌面主程序继续拥有监控 HWND、绘制、输入、设置、历史和采集连接。
2. 新增纯 Rust 的窄布局适配 DLL，只在原生 Win11 路径使用；经典任务栏仍用现有窗口预约。
3. 通过 XAML Diagnostics 或经过验证的等价入口，在任务栏 UI 线程取得现有布局元素；定位任务按钮容器和通知区各自的边界。
4. 保持整个内容桥、背景元素、通知区的外部物理范围不变，仅约束任务按钮容器的可用宽度，使系统负责缩短标签、重新排列或进入其既有溢出行为。
5. 桌面进程只提交所选监控区域所需的物理宽度、DPI 和宿主身份，接收布局完成后的实际槽位；监控与排行进入该槽位。
6. 退出时恢复本适配器修改过的布局属性；Explorer 重建时旧对象退休，重新发现宿主并建立预约。不能继续采用当前整桥缩移作为失败回退。

用户已于 2026-12-04 接受此方案，并要求先完成隔离验证，再在当前 Explorer 验证。现已实现 `crates/taskbar-layout`，隔离场景和当前系统任务按钮左边距预约均已通过；实际证据和剩余版本矩阵见该 crate 的 README 与本问题调查记录。

## 已确认的范围变化

当前实现只从桌面进程外部操作 HWND。此候选会把本项目的代码加载到 `explorer.exe`，需要单独评估 Explorer 生命周期、版本差异和其他 XAML 定制程序的兼容性；一次错误可能影响任务栏和资源管理器，恢复可能需要重启 Explorer。

微软文档明确说明 `InitializeXamlDiagnosticsEx` 的 `wszTAPDllName` 是注入目标进程的 DLL，`tapClsid` 是在该 DLL 内创建的 `IObjectWithSite`。因此不能把它描述成普通的跨进程只读查询。

现有 [ADR 0007](../../docs/adr/0007-all-rust-two-processes.md) 把应用界面集中在桌面主程序。本方案仍让全部应用界面留在该进程，但会新增一段在系统 Explorer 中执行的布局适配代码；这是比现有宿主适配更大的运行边界，应由用户明确接受后再推进。这里不将该 ADR 解读为永久禁止所有新 DLL，也不把用户要求真正预约自动视为已同意将代码加载到 Explorer。

## 依赖与已有实现的初步评估

- 保留 `windows` / `windows-core` 0.101.0，SDK diagnostics 和 native hosting 接口由同版本 `windows-bindgen` 从微软元数据生成；它们未包含在该版本 `windows` 的预生成源码里。布局 DLL 不依赖 Reactor/App Runtime，应用界面仍留在桌面进程。
- [Windows 11 Taskbar Styler](https://github.com/ramensoftware/windows-11-taskbar-styling-guide) 提供了实际任务栏 XAML 属性调整的参考；它是 Explorer 内扩展，不是可直接替换当前外部 HWND 代码的 Rust crate。XAML Diagnostics 与其他定制工具还存在连接竞争，需要验证。
- [Deskband11Lib](https://github.com/airtaxi/Deskband11Lib) 的 MIT 许可和 Rust/Tauri 接入值得评估，但其公开说明中的空闲区域布局能力不能自动视为满足本轮“满栏时挤压任务按钮”的要求。未添加依赖、下载执行程序或安装任何插件。

## 后续验收

- 独立 XAML 宿主：预约 134px、302px 和排行额外宽度后，背景仍覆盖完整任务栏，系统按钮和监控槽位不相交；释放后恢复原布局。
- 当前原生任务栏：沿用实屏取样命令，透明区域应匹配未嵌入时的原背景；同时读取 UIA，确认按钮确实重新布局，通知区和开始按钮仍可用。
- 改变按钮占用、监控项数量、DPI、显示器及任务栏对齐后继续满足上述条件。
- 正常退出和 Explorer 重建后确认资源释放/重连；最后补充经典 StartAllBack 路径的回归，避免改变其现有行为。

## 主要来源

- [InitializeXamlDiagnosticsEx](https://learn.microsoft.com/en-us/windows/win32/api/xamlom/nf-xamlom-initializexamldiagnosticsex)：目标进程、TAP DLL 和站点接口语义。
- [微软 LiveVisualTree 实现](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xamlDiagnostics/LiveVisualTree.cpp#L172)：单订阅者与同一 callback 身份的实际边界。
- 当前任务栏 HWND/UIA 原始数据与截图位于 `E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/`。
