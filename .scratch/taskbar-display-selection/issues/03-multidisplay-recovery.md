# 多屏异常退出、Explorer 重启及屏幕排列验收

Status: ready-for-agent
Progress: recovery fix implemented; formal replay pending

## 已确认问题与修复

正式包 `01af5ff` 的三屏强制退出后，所有自有窗口消失，Start 几何和三份 XAML Margin/MaxWidth/local 状态恢复到原值（`cross-display-hover-01/recovery-formal2/`）。Explorer 重启时，主屏恢复原生预约，两个副屏却附着到 WorkerW 经典兼容容器，未恢复为根窗口下的原生监控/排行对子。

`recovery-diagnostic/result.json` 的窗口树记录表明：副屏在重启早期尚无 XAML 桥，兼容列表先出现，程序取得经典 lease；随后 XAML 桥出现并移到前台，程序仍保留经典 lease。新回归在私有桌面重放相同前后台变化；旧代码错误报告成功，新代码先释放经典预约，再尝试原生附着。fixture 没有真实 XAML 宿主，要求原生附着失败并保持原背景及经典原始按钮矩形，而不能回到已遮挡的经典路径。

`foreground-transition-red.log` 与 `foreground-transition-green.log` 保留红绿结果。`workspace-tests-recovery.log`：697 passed / 8 ignored；`clippy-recovery.log`：全工作区全目标 `-D warnings` 通过，fmt 通过。正式包多屏强制退出、Explorer 重启、负坐标排列和主屏角色切换结果待追加。

证据根：`E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/cross-display-hover-01/`。只操作 VM Explorer，未操作主机 Explorer 或 StartAllBack。
