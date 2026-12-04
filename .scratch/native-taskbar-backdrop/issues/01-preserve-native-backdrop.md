# 原生 Windows 11 任务栏的透明背景与布局

Status: ready-for-agent
Resolution: implemented and verified on the current desktop

## 现象与复现

用户在关闭 StartAllBack 任务栏增强后反馈任务栏显示跑到最左侧，且透明背景透出桌面壁纸，没有保留任务栏本身的背景。

2026-12-04 在当前电脑复现，基线源提交为 `d80ed17`。使用独立配置、关闭进程采集与地理位置库、隐藏主悬浮窗；没有修改日常用户数据、系统主题或 Windows 透明效果。启动包装仅临时指定独立数据根，已从工作区移除。

- 实际主任务栏为 `(0,1528)-(2560,1600)`，DPI 144；内容桥类为 `Windows.UI.Composition.DesktopWindowContentBridge`。
- 四项监控的自有窗口为 `(0,1528)-(302,1600)`，系统内容桥变为 `(302,1528)-(2560,1600)`。
- 将输入缩小为仅显示内存后仍复现：监控宽 134 像素，系统内容桥左缘也变为 134；没有额外排行区域和图表。
- 冻结截图的上下空白带对照未嵌入时的同坐标任务栏背景，四项为 596/596 像素不符，最小内存项为 260/260 不符。截图可见深色壁纸透出。

## 因果验证

保持其他生产路径与输入不变，仅临时让 `NativeLease::apply` 不再缩移系统内容桥。系统桥保持完整 `(0,1528)-(2560,1600)`，260/260 取样像素恢复为原任务栏背景，平均最大通道差为 0。

这个实验仍把监控放在最左侧并覆盖开始按钮，不能作为修复交付。已通过正常退出命令结束两种实验进程，并移除临时环境开关和诊断源码。

因此问题位于原生任务栏的空间预约策略：当前 NativeLease 把整个 WinUI 内容桥作为可缩移的任务按钮区域，该窗口同时承载任务栏背景；经典 GDI 路径的父 DC 重绘测试不能覆盖这一边界。现有 `native_bridge_reserves_measured_content_and_ranking_at_root_left_edge` 测试明确把这种左侧预约写入了契约。

## 已确认行为

2026-12-04，用户明确选择：**必须像 StartAllBack 一样挤压任务按钮，为监控预留空间。** 保留系统完整背景和真正的空间预约都是本轮要求；不能用仅覆盖空闲区域、空间不足时停止嵌入替代。

不能把取消预约且持续遮挡系统按钮作为修复，也不能用近似背景色填充冒充真实背景透明。原生 Win11 满栏适配在 `.scratch/rust-rewrite/issues/34-windows11-taskbar.md` 中仍有未完成的验收项；本次按用户明确要求继续调查可单独调整任务按钮内容的边界。

## 可重复证据

证据目录：`E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/`。目录沿用启动时的日期，后续复现发生在 2026-12-04。

```powershell
pwsh -File E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/check-backdrop.ps1 -ActualDirectory E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/baseline-live
pwsh -File E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/check-backdrop.ps1 -ActualDirectory E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/minimal-live
pwsh -File E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/check-backdrop.ps1 -ActualDirectory E:/RIIR/TrafficMonitor-rs-notes/native-taskbar-transparency-20261203/keep-bridge-live
```

退出码分别为 1、1、0。这是实际 DWM 输出的有限场景回放，不作为已修复或完整原生任务栏兼容性通过的声明。`before-capture`、`baseline-live`、`minimal-live`、`keep-bridge-live` 保存实际截图和 HWND/物理坐标元数据；冻结的基线、实验程序与独立配置也保存在证据目录。

上轮常规 GDI 边界检查命令通过：

```sh
CARGO_INCREMENTAL=1 CARGO_TARGET_DIR=E:/RIIR/TrafficMonitor-rs/target cargo test -p TrafficMonitor-rs --locked --test taskbar_display transparent_composition_children_allow_the_shell_backdrop_to_repaint_without_losing_input -- --exact --nocapture --test-threads=1
```

该检查只证明经典 GDI 父背景可重绘，与当前原生 WinUI 背景故障的结论一致。

## 2026-12-04 实现与验收

新增 Rust `taskbar-layout` DLL，桌面进程通过诊断入口连接选定任务栏的 UI 线程。DLL 核对 XAML hosting HWND，只给独立的 TaskbarFrameRepeater 增加左边距；系统内容桥、背景和通知区保持完整。原 `NativeLease` 不再调用 SetWindowPos 缩移内容桥。

- 隔离真实 WinUI3 宿主：134/302/450px 的 MaxWidth 与 Margin 实验、11 按钮重排、背景和通知区保留、local/default 值恢复、带预约 detach 均通过。可重复命令：`pwsh -File tools/verify-taskbar-layout.ps1 -OutputDirectory <new-external-directory>`。
- 当前 Explorer，build 26200、DPI 144、左对齐：134/302/450px 预约后 Start 分别位于 134/302/450px，任务按钮右缘 2014px，通知区左缘 2101px；通知区矩形不变。恢复后 Start 回到 0。
- 正式 TaskbarDisplay 路径：最小监控 119px、四项 282px、四项加排行 432px，Start 与预约右缘一致；内容桥始终 `(0,1528)-(2560,1600)`。最小显示上下背景带 230/230、四项及带排行各 556/556 像素匹配基线，平均通道差 0。
- 客户端正常释放和不执行释放就退出，两者均恢复任务按钮位置。正常释放等待所有 UI 线程恢复和 Unadvise 完成，之后才允许下一次连接。
- 旧的假 native HWND 正向测试要求内容桥移动，已移除该错误契约；经典绘制、输入与恢复检查保留，假原生宿主改为验证失败时不移动背景、不遗留自有窗口。真实 XAML 验证由上述独立宿主脚本覆盖。

实机与冻结证据沿用本目录外的 `native-taskbar-transparency-20261203/`，包含 `final-isolation`、`explorer-xaml-02/03` 和 `xaml-display-*`。其他 Windows build、居中对齐、多屏和动态 DPI 变化尚无本轮实机验收；不支持的树不会回退到整桥缩移。运行边界见 ADR 0016。

### 绘制检查的基线对照

完整工作区运行中，悬浮窗 `changed_reading_clears_previous_gpu_ink_and_recreated_device_matches_fresh_frame` 和皮肤 `png_glyph_coverage_includes_antialiasing_decorations_and_clips_without_filling_text_boxes` 失败；在独立检出 `d80ed17` 上同样失败。任务栏 `changing_and_constant_gpu_updates_keep_labels_geometry_and_clear_old_digits` 首轮失败，基线与当前提交分别单独复测均通过；它仍包含在后续工作区运行中，没有排除。排除的仅是上述两项已复现基线失败，完整日志保存在外部证据目录的 `workspace-tests.log`、`baseline-lib-tests.log`、`workspace-filtered-tests.log`。

### 最终构建验证

- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过，`taskbar_display` 最终 49 项回归通过，工作区其余运行共 683 项通过。
- 用户确认此前有锁屏，随后在 Default 桌面、活动会话下全新复测：两项 GPU 图像检查仍失败；完整 WinUI 生命周期在 edit/apply/save/readback 之后以 `0x80000003` 退出，同一现象在 `d80ed17` 独立检出中复现。这些失败没有因锁屏而被忽略，也未修改相关绘制或退出代码。
- `final-isolation-release` 是最终 DLL 的完整隔离回放；`explorer-xaml-final` 保存同一构建的客户端正常释放、立即重连、不执行释放就退出，以及正式显示路径的最小/四项/带排行验收，全部恢复原任务栏。
- 最终实屏取样见 `xaml-final-display-minimal/four/ranking`：分别 230/556/556 样本，均通过背景匹配阈值；平均最大通道差分别 0、0、1.57。DLL 导入表只有系统/CRT 模块，导出仅 DllGetClassObject、DllCanUnloadNow，没有 Reactor/App Runtime 导入。
