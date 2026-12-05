# 选择任务栏 Top 5 打开方式

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-04

依据：[规格](../spec.md)。

- [x] Top 5 设置中可选择鼠标悬停或点击，应用后保存；重开与旧配置兼容。
- [x] 仅点击模式下悬停不自动显示，点击卡片可保持，再次点击关闭；多屏不因悬停换锚点。
- [x] 取消固定、离开延迟、总开关和主悬浮窗独立开关保持有效。
- [x] 定向回归、真实私有 WinUI 控件及静态检查通过。

## 实现与验证

复用原任务栏悬停布尔设置，WinUI 下拉框提供两种打开方式；纯交互模型区分禁用、悬停及仅点击。仅点击模式不会把点击打开的卡片当作禁用状态收起，也不会随另一任务栏的悬停换锚点；切换打开方式后释放旧卡片状态。

117 项定向回归通过，包含排行状态、真实私有 HWND 锚点、任务栏显示、旧配置导入和本地化。中英文私有 WinUI 夹具分别通过选择、草稿、保存读回、重开与退出；720 DIP 宽度截图已查看。全工作区/全目标/全特性 Clippy（`-D warnings`）、fmt 及差异检查通过。

证据目录：`E:/RIIR/TrafficMonitor-rs-notes/top-five-trigger-20261204/`。`targeted-tests.log` 为 113 项集成回归，`anchor-tests.log` 为 4 项控制器锚点测试，`ui-zh-CN.log`、`ui-en-US.log` 为通过记录，`clippy.log` 为静态检查。

早期任务栏页面可视性预检查超时保存在 `ui-precheck-timeout.log`；指定 `TM_WINUI_FEATURE=ranking-options` 时，夹具跳过无关的主设置对齐检查。英文首次在设置重开时过早读取 UIA 控件，失败保存在 `ui-reopen-race.log`，修正为等待同一控件出现且状态正确后补验通过。旧失败不记为通过；本票不宣称完成新的实机 Explorer 鼠标输入验收。
