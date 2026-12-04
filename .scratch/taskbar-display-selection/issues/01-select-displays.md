# 多选任务栏显示器

Status: ready-for-agent
Progress: implemented and verified on the recorded VM

依据：[规格](../spec.md)。实现 WinUI 勾选列表、旧设置兼容、多份独立任务栏窗口、共享 XAML 连接及按任务栏释放。

## 验收

- [x] 单屏旧配置兼容，多选保存与重新启动保持。
- [x] 同时显示各勾选任务栏，混合 DPI 正确，没有重复窗口或按钮重叠。
- [x] 取消一块屏幕不释放其余屏幕；三屏部分断开不额外回退。
- [x] 全部勾选屏幕断开时回主屏，重连恢复原选择。
- [x] 全局隐藏/正常退出恢复全部布局，异常退出保留已有恢复机制（本轮未重复多 claim 强制终止验收）。
- [x] 工作区、Clippy、隔离 XAML 与 VM 实测记录完整。

## 候选实测

工作区 692 项通过、8 项忽略；全目标 Clippy（`-D warnings`）与 fmt 通过。旧单屏/导入兼容、多选验证与三屏去重/部分丢失/全丢失/重连均有回归。经典双任务栏真实 HWND 测试验证独立释放和点击来源；XAML 释放的同步 sent callback 回归继续通过。

隔离 XAML 的 134/302/450px MaxWidth/Margin、背景和通知区、local/default 恢复、带预约 detach 和三次重连通过。VM build 26300.9974 中，主屏 1920×1200/144 DPI、副屏 1600×1200/96 DPI、第三屏 1280×1024/96 DPI 的候选程序通过九阶段：旧单副屏启动、三屏同时显示、取消第三屏、只选两个副屏、部分断开、全部断开回主屏、三屏重连恢复、副屏选择保存后重启、再次勾选全部。取消第三屏后其余两屏 HWND 保持不变；其他阶段连续三个有效样本验证数量、DPI、无按钮重叠和完整背景桥。两次退出码 0。首次与最终三屏截图的背景取样分别 596/398/398，全部匹配，平均最大通道差均为 0。

证据与冻结候选位于 `E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/selected-displays/`；`scene/result.json` 保留阶段和窗口身份，`candidate-backdrop.json` 保留取样结果。工作区首轮发现主屏 device 标签重写持久 ID 大小写，现已修正；首轮失败日志保留，最终全工作区通过。正式包复核与环境恢复仍待下节补充。

## 正式包与环境恢复

干净提交 `89dbd76f0c5ee2606731d3004721511cdc8a3631` 自包含包 build id `0.1.0-89dbd76f0c5e-1796412984049`，ZIP SHA-256 `D613F100C14A71E030FD0B0D844B0F45EAF78D7829EDEF4F3A24BF2AAC8220CC`。VM 解压后逐项核对 259 个文件的长度与 SHA-256，未替换包内文件。`formal-run/result.json` 确认 PID 9076 在三屏同时显示、全局隐藏、全局恢复、取消主屏后只显示两个副屏，正常退出码 0。每阶段三个连续样本，系统桥不移动、没有按钮重叠、各屏 DPI 与排行尺寸正确。正式包首次及恢复后三屏背景取样各 596/398/398，全部匹配，平均最大通道差均为 0。

`environment-restoration.json` 确认已恢复原单屏 2560×1600/144 DPI；TaskbarAl/MMTaskbarEnabled/MMTaskbarMode 恢复为原先不存在。`restoration.json` 确认原 8 个用户文件的数量、长度及 SHA-256 一致，测试数据已归档，备份保留。`task-cleanup.json` 确认临时计划任务已注销，没有产品进程。主机 Explorer 没有操作。

额外悬停脚本两次未观察到首屏弹窗，且未核验 SetCursorPos/GetCursorPos 成功与实际输入目标，不能据此证明产品悬停故障或通过；详见后续验收票。四屏及以上、其他屏幕排列、StartAllBack 同时多屏和本轮多 claim 强制终止未实测。证据汇总与原始文件哈希见外部 `selected-displays/acceptance.json`。

后续票 [02](02-cross-display-hover-acceptance.md) 与 [03](03-multidisplay-recovery.md) 已补完真实三屏悬停/点击、多 claim 强制终止、Explorer 重启、负坐标排列和主屏切换，并修复发现的问题。最终正式包源码为 `2bac3ab`；四屏以上及 StartAllBack 实机多屏仍未实测。
