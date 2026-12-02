# 关闭透明背景后实际任务栏仍透明

Status: resolved
Type: task

用户确认关闭“透明背景”并应用后，重新打开仍为关闭，但深色背景没有显示为黑色。真实用户设置曾保存为 background=0 / transparent=0xff00ff / follow_system=false。

独立配置冷启动冻结的 `252dbef` 同样失败：监控矩形空白上下边缘的 596 个实际屏幕像素没有黑色（平均 RGB 约 241.53）。白色与深灰背景也未改变屏幕底色。子代理核对截图中的文字及位置，确认不是取错矩形或明显 DPI 偏移。

精确反馈命令：`pwsh -NoProfile -File E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-20261201/check-background.ps1 -Directory <运行目录> -Expected black`。原始真实现场与独立冷启动都退出 1。取样在实际 DWM 输出上，不能用通过的 GPU 纹理读回替代。

已验证：不透明 GPU 场景硬件/WARP 测试通过；独立冷启动失败，排除仅在开关更新后才发生；仅重绘父窗口无效；移除自有子窗口 WS_EX_TRANSPARENT 并应用 FRAMECHANGED 后重绘父窗口，仍无效。测试均使用独立数据与正常退出，不改日常设置。

证据及脚本在 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-20261201/`。继续核对实际绘制参数与原生合成边界。

## 定位与修复

临时 tracing 确认实际 `paint::draw` 收到 frame=true、background=0、transparent key=0xff00ff、transparent=false、client=302×60、dpi=144。冻结的同一诊断二进制进行单变量实验：原始 Clear 路径黑色命中 0/596；仅增加 Flush 仍 0/596；增加显式 FillRectangle 后 596/596。表明问题在这个实际 Shell 合成目标的背景呈现路径，不能据此归因于通用 Direct2D/驱动缺陷。

正式场景每帧先 Clear(None)，不透明背景再以实际客户区的 DIP 矩形和 Alpha=1 画刷提交 FillRectangle，然后画图表及文字；透明模式不提交背景矩形。沿用现有 `dip` 坐标换算，预览仍显示所选 RGB。保留 DirectComposition 后端、窗口样式与鼠标输入语义，不改用户设置格式、预设或主题覆盖规则。所有临时全局 tracing 注册、诊断事件和环境开关均已移除。

## 回归

新增只读屏幕回放测试 `tests/taskbar-background.ps1`。同一命令验证旧基线截图退出 1、显式填充截图退出 0；该边界测的是实际 DWM 输出，默认 GPU/私有桌面测试不能替代它。参数需使用关闭图表后的物理任务栏截图与对应窗口元数据，输出指定纯色在两条空白取样带的命中比例。

84 项相关测试通过：61 项任务栏原生生命周期/输入/布局，9 项外观，7 项原生预览，1 项设置窗口，6 项绘制（含新增黑/白/自定义不透明色、透明往返、96/144/192 DPI 和硬件/WARP）。库 Clippy 沿用既有抑制后通过；全目标编译通过，既有测试 helper 未使用警告保留。

移除诊断代码后的正式候选 `0.1.0-188c5dfa347f-1796187733532` 已完成实际屏幕复核：黑、白两个背景各 596/596 像素命中所选纯色；透明模式 596/596 命中当时任务栏浅灰底色。测试不增加外部样式修改、父重绘或 Flush，不依赖诊断环境开关。

用户确认同一进程中“开启透明→应用→关闭透明→应用”切换正常，关闭后恢复黑色且文字完整。`manual-after-toggle` 的实际屏幕复核再次得到黑色 596/596。最后验证程序通过正常菜单命令退出（0），自有任务栏窗口归零，宿主按钮区域右边缘恢复。日常用户目录 13 个文件与本轮用户正常退出后取得的基线哈希一致。

正式框架依赖 ZIP 的 52 个文件校验通过，源提交 `188c5df`。回执为 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-fixed-188c5df-20261201/receipt.json`。后续验收记录的文档提交不改变冻结二进制。

## 后续根因调查

用户要求追查规避背后的原因，见 [issue 10](10-clear-root-cause.md)。已证明旧 if/else 表达式将已失效的临时颜色地址传入 Clear，属于调用方未定义行为。`188c5df` 的矩形填充确实只是绕开了错误表达式；后续改为拥有颜色值的局部变量，恢复直接 Clear，并移除该额外绘制。黑/白/透明三组 Release 实屏取样均通过。前文 Clear 未呈现的观测保留为历史，不再解读为平台或宿主限制。
