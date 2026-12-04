# 多屏排行弹窗输入验收

Status: ready-for-agent
Progress: implemented and verified on the recorded VM

在本轮三屏勾选实测后，额外脚本尝试将指针移至两个副屏上的监控/排行区域，再检查 WinUI 弹窗所属屏幕。两轮均没有观察到第一个弹窗。脚本没有核验设置游标和读取游标的返回值，也未保存实际 WindowFromPoint 输入目标，因此没有形成有效的产品失败复现。

先建立有效输入信号：检查交互桌面和游标 API，记录实际位置及输入窗口，确认初次弹窗实际出现。随后验证快速跨屏移动、各屏排行区点击、固定/取消固定和取消勾选锚点屏幕时的行为。特别核对同为 Taskbar 的不同 HWND 是否在未固定时正确更新弹窗锚点。

证据：`E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/selected-displays/hover-red/`、`hover-red2/`，脚本位于同目录。全部测试程序已正常退出，VM 原配置与数据已恢复。该票为输入验收缺口，不将其记为已确认产品缺陷。

## 2026-12-04 有效复现与修复

本轮证据根：`E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/cross-display-hover-01/`。通过交互计划任务记录 SetCursorPos、GetCursorPos 和实际输入 HWND 后，确认并修复四项问题：未固定弹窗在两个 Taskbar HWND 间移动时保留旧锚点；取消勾选固定来源屏幕后弹窗不消失；点击另一屏入口关闭旧弹窗而非切换并固定；原生 Win11 使用 WS_EX_TRANSPARENT 导致真实点击穿过自有窗口。

前三项增加真实 HWND 与 HoverCardBridge 回归。输入回归用实际 USER ChildWindowFromPointEx 选择自有监控和排行窗口，旧样式稳定失败（`native-input-red.log`）。原生 XAML 背景由合成层提供，移除其两个自有窗口的 WS_EX_TRANSPARENT；经典 GDI 路径保留该绘制顺序标记，防止 WS_CLIPCHILDREN 挡住父背景重绘。无条件移除时背景回归失败的日志保留在 `taskbar-display.log`。

`workspace-tests-final.log`：696 passed / 8 ignored，包含经典背景和新输入回归；`clippy-final.log`：全工作区、全目标 `-D warnings` 通过；fmt 通过。正式包交互验收与多屏异常恢复结果稍后追加。

输入脚本修正：PowerShell 的 `$null` 转为 C# string 会变为空串，FindWindow 须由 C# wrapper 传原生 null；Pin 控件重建期间允许重试，但最终仍要求三个连续有效样本；本 VM 关闭设置窗后游标 API 会失效，真实输入回放保持设置窗可见。以上不作为产品绕过代码。

## 正式包验收与恢复

修复提交 `01af5ff` 和包含后续 Explorer 恢复修复的正式包 `2bac3ab` 均完成真实鼠标回放。最终 `hover-latest/result.json` 成功、退出码 0：两个副屏未固定悬停跟随，固定后留在来源屏，取消固定后跟随当前屏，实际 SendInput 点击固定、跨屏点击切换并固定、同入口再次点击关闭；取消勾选固定来源屏后关闭，剩余屏幕可以重开。主屏 150% 弹窗宽 900px，副屏 100% 宽 600px。每项可见状态要求三个连续有效 UIA 样本，实际位置和输入 HWND 均有记录。

最终包 build id `0.1.0-2bac3ab0e316-1796418038395`，ZIP SHA-256 `D6A823897ECF311B8560F37C4A5198C1B5DA73F266F44181B3C57435D32EECE4`；VM 部署逐项核对 260 个文件的长度和哈希，没有替换包内文件。

`backdrop-control4/` 固定窗口与布局，只切换两个自有窗口的 WS_EX_TRANSPARENT 位，三屏各三次取样；`controlled-backdrop.json` 中九组各 596/398/398 个背景像素全部相同，平均最大通道差均为 0。早期跨进程启动前后的主屏颜色对比不成立：设置窗矩形为 `[190,190,1802,1341]`，覆盖到 1200px 屏幕的任务栏后方，系统背景会取到该窗口；最小化后恢复原背景。此差异不是输入样式修复引入的透明回归。隐藏窗口和 DWM cloak 的未成功控制记录保留，不作为通过证据。

最终工作区 697 passed / 8 ignored、全目标 Clippy 与 fmt 通过。`environment-restoration.json` 已确认恢复单屏 2560×1600/144 DPI 及三个原任务栏注册表值；`restoration.json` 核对原 8 个用户文件数量、长度和 SHA-256 一致，测试数据归档、备份保留；`task-cleanup.json` 确认无临时任务或产品进程。未操作主机 Explorer 或 StartAllBack。
