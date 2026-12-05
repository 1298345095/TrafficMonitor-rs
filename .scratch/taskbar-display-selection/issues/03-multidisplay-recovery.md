# 多屏异常退出、Explorer 重启及屏幕排列验收

Status: ready-for-agent
Progress: implemented and verified on the recorded VM

## 已确认问题与修复

正式包 `01af5ff` 的三屏强制退出后，所有自有窗口消失，Start 几何和三份 XAML Margin/MaxWidth/local 状态恢复到原值（`cross-display-hover-01/recovery-formal2/`）。Explorer 重启时，主屏恢复原生预约，两个副屏却附着到 WorkerW 经典兼容容器，未恢复为根窗口下的原生监控/排行对子。

`recovery-diagnostic/result.json` 的窗口树记录表明：副屏在重启早期尚无 XAML 桥，兼容列表先出现，程序取得经典 lease；随后 XAML 桥出现并移到前台，程序仍保留经典 lease。新回归在私有桌面重放相同前后台变化；旧代码错误报告成功，新代码先释放经典预约，再尝试原生附着。fixture 没有真实 XAML 宿主，要求原生附着失败并保持原背景及经典原始按钮矩形，而不能回到已遮挡的经典路径。

`foreground-transition-red.log` 与 `foreground-transition-green.log` 保留红绿结果。`workspace-tests-recovery.log`：697 passed / 8 ignored；`clippy-recovery.log`：全工作区全目标 `-D warnings` 通过，fmt 通过。正式包多屏强制退出、Explorer 重启、负坐标排列和主屏角色切换结果待追加。

证据根：`E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/cross-display-hover-01/`。只操作 VM Explorer，未操作主机 Explorer 或 StartAllBack。

## 正式包结果

最终包来自干净提交 `2bac3ab0e31621c9c9f454e3b59e2724fa94679c`，build id `0.1.0-2bac3ab0e316-1796418038395`，VM 校验 260 个文件的长度和 SHA-256 全部一致。

- `recovery-formal3/result.json` 成功。三屏同时显示时强制终止已核对路径的测试 PID 8388，所有监控/排行窗口消失，三块屏幕的 Start 几何和 Margin/MaxWidth/local 值恢复到基线。之后 PID 12480 跨 Explorer 12252 → 11252 保持存活，三组原生根子窗口恢复；连续三个 UIA 样本确认完整背景桥、DPI 尺寸和任务按钮无重叠。正常退出码 0，三份原始 XAML 属性再次完全恢复。
- 原生窗口就绪为 5420ms，计时起点为发起 Explorer 重启请求，包含重启 helper 的 582ms；判定为新 Explorer 下三组直属监控/排行 HWND 已出现且监控由原程序 PID 持有。后续 UIA 稳定验收另行执行，不将该值表述为完整 UIA 验收耗时或严格 5 秒保证。
- `arrangement-formal2/result.json` 的 `left-and-above` 阶段通过三个稳定样本：主屏 `(0,0)`、副屏 `(-1600,0)`、第三屏 `(0,-1024)`，各屏预约与背景完整。该脚本后续的 VMware 主屏切换没有完成，整体结果保留为失败；该项改用下面的系统设置验收。
- `primary-ui-formal/result.json` 成功、退出码 0。通过系统“设为主显示器”复选框切到第二屏，主屏角色和已选第二设备去重，只显示新主屏及第三屏；保存的设备选择不变。切回第一屏后恢复三屏，同时恢复原坐标和主屏角色。
- 最终 `hover-latest/` 复核真实点击和混合 DPI；`controlled-backdrop.json` 九组背景取样无差异。工作区 697 项通过、8 项忽略，Clippy/fmt 通过。

VM 已还原单屏 2560×1600/144 DPI、原任务栏注册表设置、原 8 个用户文件（数量、长度和哈希一致），临时任务已注销，测试产品已退出，备份保留。四屏以上及 StartAllBack 实机多屏尚未实测。

StartAllBack 3.9.28 的实机单屏回归随后通过，详见 [04：StartAllBack 实机单屏兼容验收](04-startallback-single-display-acceptance.md)。用户选择本次只做单屏，实机多屏与四屏 VM 仍待验收。
