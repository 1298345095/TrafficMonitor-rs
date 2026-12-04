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


## 2026-12-04 Windows 11 VM 与动态 DPI 验收

通过用户提供的 `ssh VM` 在 Win11 Pro 26H2、build 26300.9974、2560×1600 单屏中验证；Explorer 位于已登录的 session 1，未运行 StartAllBack/MacType。通过临时交互式计划任务运行独立探针，没有启动正式应用、打开其用户配置或采集器。宿主机 Explorer 未改动。

### 发现与修复

原客户端在释放后每 20ms 睡眠等待 mailbox 关闭，未处理 Explorer 发回的同步消息。最小真实双窗口线程回归在原实现失败，加入 `PeekMessageW(PM_NOREMOVE | PM_QS_SENDMESSAGE)` 后通过，同时验证已投递的控制器命令仍保留在队列。等待仍有原来的四秒上限，不派发 posted 命令。

仅修改客户端后，动态 DPI 的退订超时消失，但 VM 重连后恢复原 Margin 偶发失败。定向诊断确认：元素和属性仍可读取，保存/当前属性索引均为 611，失败位于写回原值，HRESULT 为 `0x80070490`；没有将其当成节点消失而忽略。旧 TAP 与 Session 在退订后仍持有 diagnostics-site 引用；上游 [XamlDiagnostics 析构](https://github.com/microsoft/microsoft-ui-xaml/blob/2e9f33bed06abc771e07d4d4a0f0d1cfe2df9867/dxaml/xcp/components/xamlDiagnostics/XamlDiagnostics.cpp#L70) 会清理共享 RuntimeObjectCache，这与延迟析构影响后续连接的表现一致。

现在 Session 在 Unadvise 成功后先释放自身持有的 diagnostics 引用，再销毁 mailbox 发布完成；TAP 的 GetSite 从活跃 Session 查询，不重复持有 site。保留原始 boxed 值恢复和失败语义。相同客户端、相同 VM 中更换该 DLL 后，连续回放不再出现写回失败。隔离宿主的原 DLL 也能通过重连，故不将它宣称为此 VM 故障的失败回归；VM 对照日志是该边界的复现证据。所有临时路径、阶段错误注入和诊断源码都已移除。

### 最终结果

- 最终正式客户端探针 `dynamic-dpi-final`：同一 PID 6772 完成 150% → 125% → 150%，监控宽度 282 → 236 → 282px，排行总宽 432 → 361 → 432px；每阶段三次连续有效 UIA 样本，观察约 0.44–0.58 秒/次。正常退出码 0，stderr 为空，Start 精确恢复。
- 同一 Explorer 中的诊断回放 `dynamic-dpi-lifetime1`、`dynamic-dpi-lifetime3` 同样完成往返和正常退出。`dynamic-dpi-lifetime2` 未通过观察超时：15 秒内仅取到两次有效的 125% 样本；两次矩形均正确、stderr 为空，finally 恢复缩放且进程退出。后续记录观察耗时，仍要求连续三次有效样本，不把这轮超时计为通过。
- `lifetime-isolation`：134/302/450px 的 MaxWidth/Margin、背景与通知区、local/default 恢复、带预约 detach、三次连续重连全部通过。
- 最终工作区 686 项通过、8 项忽略；fmt 与全目标 Clippy（`-D warnings`）通过。

全部冻结二进制、VM 脚本、原始失败与修复后记录位于 `E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/`。最终静态矩阵与环境恢复记录也保存在该目录。此前仅 build 26200/左对齐的验收限制由本节补充；真实满栏压力、多显示器和其他 Windows build 仍待独立验收。


### 生产控制器的同步重入

扩展现有私有桌面生命周期回归，在系统按钮的同步 SetWindowPos 回调中向生产控制器发送 TaskbarCreated 和 WM_SETTINGCHANGE。原实现以 `RefCell already borrowed` / `panic in a function that cannot unwind` 中止。现改用私有、仅含标量的环境刷新消息排队；当前任务栏操作结束后重新读取系统状态，不保存同步广播的临时 LPARAM，也不直接 PostMessage 指针型系统消息。回归同时验证环境刷新实际执行、单一可见监控不重叠，以及退出恢复时再次同步通知后不遗留窗口；最终通过。证据为 `controller-reentry-red.log` 与 `controller-reentry-green-final.log`，最终主程序测试与 Clippy 日志为 `controller-tests.log`、`controller-clippy.log`。

### 最终静态矩阵

`matrix-final/result.json` 六场景全部通过：150% 下居中/左对齐 × 最小/四项/排行。监控宽 119/282/282px，带排行总宽 432px；左对齐 Start 为 119/282/432px，居中 Start 为 906/987/1063px（场景基线 847px）。系统背景桥与通知区矩形始终不变；所有背景样本匹配，平均最大通道差均为 0；每场景正常退出后 Start 精确恢复。TaskbarAl 原值不存在，finally 已恢复为不存在。


收尾确认：VM 为 144 DPI（150%）、TaskbarAl 值仍不存在，没有监控/排行残留窗口或测试程序；三个临时计划任务已注销。证据：`final-environment.json`、`task-cleanup.json`。控制器改动后另跑主程序测试：44 项通过、1 项忽略；全目标 Clippy 与 fmt 通过。


## 2026-12-04 正式应用、满栏与 Explorer 重启验收

本节补充前述“真实满栏压力尚未验收”的范围。通过 `ssh VM`，直接运行干净提交 `69306b2ce75937260320b1da1513acba881eed8d` 的自包含发行包，build id 为 `0.1.0-69306b2ce759-1796400320346`。没有修改产品源码或替换包内文件；本轮仅更新验收记录。VM 仍为 Win11 26300.9974、2560×1600 单屏。

验收前，将 VM 原有 `%LOCALAPPDATA%/TrafficMonitor-rs` 完整保存并逐文件核对 SHA-256，随后使用专用测试配置。基础监控、透明背景、四项监控和 100 DIP 排行区域开启；进程采集、地理数据库和登录启动关闭。验收后归档测试数据并恢复原 8 个文件，文件数量、长度和哈希全部匹配，备份副本仍保留在 VM 的 `TrafficMonitor-verification-20261204/formal/original-user-data`。

### 正式应用操作

`formal/smoke2/result.json` 通过：打开真正的 WinUI 设置页，通过 UIA 取消下载项并“应用并保存”，核对配置文件和实际任务栏宽度变化；再次勾选、保存并核对还原。关闭设置页后监控继续运行；使用应用正常退出命令结束，退出码 0，非满栏 Start 坐标精确恢复。此前脚本对重绘后的控件引用、禁用保存按钮和跨脚本进程退出码的处理失败均保留在原始记录中，未将这些脚本失败计为产品通过。

### 36 个独立窗口的真实满栏

临时宿主通过每窗口 AppUserModelID 创建 36 个独立任务栏按钮；Win11 的 UIA 名称均使用宿主应用名 PowerShell 7，截图和独立按钮数量证实没有合并成一组。`formal/pressure-run4/result.json` 中以下两场景均通过实际空间收缩、无重叠、背景和通知区保留、原始布局属性恢复及退出码检查：

| 对齐 | 预约前可见按钮 | 预约后可见按钮 | 按钮总宽变化 | 监控加排行区域 | 背景取样 |
| --- | ---: | ---: | --- | ---: | --- |
| 居中 | 39 | 29 | 1876 → 1395px | 486px | 664/664 匹配，平均通道差 0 |
| 左对齐 | 38 | 28 | 1826 → 1346px | 486px | 664/664 匹配，平均通道差 0 |

系统背景桥始终占满任务栏，通知区矩形不变；所有可见任务按钮均位于排行区域右侧。两次正常退出码均为 0。SDK 只读复核确认原 Margin `0,0,0,0` 及 local 状态恢复、MaxWidth 仍为非 local 的无限值，ItemsRepeater ActualWidth 恢复 1706.67 DIP（144 DPI 下约 2560px，诊断字符串有舍入），没有遗留监控或排行窗口。

### 满栏 Start 坐标的系统对照

初始满栏检查因居中 Start 从 16px 变为 56px、可见按钮从 39 变为 38 而失败；等待 12 秒仍如此，故未用等待直接判为通过。SDK 查询显示 Margin 已为 0、容器可用宽度已完整恢复。

`formal/native-dpi-control/result.json` 进一步在完全不运行 TrafficMonitor-rs 时，仅对原生任务栏执行 150% → 125% → 150%：Start 从 64px 变为 10px，可见按钮从 38 变为 39。这证明溢出时 Start 坐标不是布局恢复不变量。满栏释放验收改为核对原始 XAML 属性、可用宽度和窗口生命周期，并保留坐标变化；非满栏的精确坐标恢复检查继续保留。没有为对齐坐标修改系统溢出策略。

### 满栏动态 DPI 与 Explorer 恢复

- `formal/pressure-run4/result.json` 的 DPI 阶段通过：同一正式应用 PID 720，150% → 125% → 150%；总槽位 486 → 407 → 486px，排行宽 150 → 125 → 150px，每阶段连续三次满足几何与无重叠检查。
- 该组合脚本在完成 Explorer 恢复与应用退出后，因读取正在写入的 JSONL 尾行而失败，整体 `success` 保留为 false。修正验证脚本为共享读取完整行后，用独立回放补验，没有修改产品。
- 最终 `formal/explorer-replay2/result.json` 通过：正式应用及控制器始终为 PID 10596；Explorer 从 PID 8012 重启为 10500 后重新嵌入，36 窗口压力下仍无重叠、背景桥完整。正常退出码 0；原始 Margin/local 状态、完整宽度与监控窗口清理再次通过只读检查。

### 收尾与证据

证据根目录为 `E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/formal/`。`acceptance.json` 汇总各已完成阶段、补验关系、原始记录的 SHA-256，以及未执行的多屏场景；完整应用日志位于 `test-logs/`。

`audit/result.json` 确认 150% 缩放、TaskbarAl 原值仍不存在，没有测试按钮、监控窗口或产品进程残留。`restoration.json` 确认原 8 个文件全部恢复且哈希一致；`task-cleanup.json` 确认四个临时计划任务已注销。

VM 当前仅连接 DISPLAY1；多显示器切换未执行，主机正式应用回归仍待后续验收。本轮的满栏、DPI、Explorer 结论只覆盖上述 VM build 和场景。


## 2026-12-04 混合 DPI 双屏识别与热插拔

按用户确认的 VMwareResolutionSet 参数建立双屏：主屏 1920×1200、144 DPI，右侧副屏 1600×1200、96 DPI。原正式包 `69306b2` 在设置中选择副屏后日志报告嵌入，但监控实际被遮挡：副屏的 WorkerW/MSTaskListWClass 带可见标记，原生内容桥在其前方，旧识别规则错误地预约了后面的兼容容器。单独调用现有原生布局预约器时，副屏 Start 能随 300 DIP 预约移动并恢复，故修复只涉及桌面宿主识别，没有修改 XAML DLL。

现在按直接子窗口的前后顺序选择呈现容器：经典容器在前时保留经典路径，原生桥在前时不再被被覆盖的兼容列表抢占。新增实际 HWND/Z-order 回归在旧代码失败、修复后通过；不包含真正 XAML 的假宿主必须拒绝原生连接，不能悄悄预约经典列表。

冻结候选程序（不是发行包）SHA-256 为 `968fb5f92cd71a9417200a1922d5bc897efe27945bda33da00224a41e4be813d`。`multimonitor/candidate-run/result.json` 通过：PID 2700 从已保存副屏启动，经真正设置页完成两轮主副屏往返，随后断开副屏自动回主屏、重连同一设备自动回副屏，Device 偏好保留；正常退出码 0。每阶段连续三个样本核对唯一监控/排行、主屏 150px 与副屏 100px 排行、无按钮重叠及完整背景桥。截图已核对可见监控文字。副屏启动背景取样 398/398 匹配，平均最大通道差 0。热插拔重连截图的底部三行在监控和系统区域均为黑色，因此该截图的像素比较失败，不计为重连背景取样通过，正式包另行复核。

回归 `taskbar_display` 50 项通过；全工作区 687 项通过、8 项忽略；全目标 Clippy（`-D warnings`）通过。证据、原失败、候选源码 patch 和冻结程序保存在 `E:/RIIR/TrafficMonitor-rs-notes/win11-vm-20261204/multimonitor/`。


### 同一修复的正式包复核与恢复

干净提交 `0a92ad1a93e746bf2297dc1465f177b7ae461803` 的自包含发行包 build id 为 `0.1.0-0a92ad1a93e7-1796410894282`，ZIP SHA-256 为 `C2FBD388291E3C644AE62BFE6AD4AC4DD94A51A190F7B56C02EEAD712D3A885C`。VM 解压后逐一核对 manifest 中 259 个文件的长度与 SHA-256，没有替换包内文件。布局 DLL 与之前已验证并加载的正式版本哈希相同，本轮未修改 DLL 或重启 Explorer。

`multimonitor/formal-run/result.json` 通过：同一正式应用 PID 3604 完成已保存副屏启动、两轮主副屏设置切换、断开回主屏、同设备重连回副屏，退出码 0。全过程 Explorer PID 为 10500；副屏任务栏 HWND 重建后仍正确附着，Device 偏好始终保留。每阶段连续三个样本核对唯一监控及排行、混合 DPI 尺寸、无开始/任务按钮重叠、背景桥不移动；正常退出后两屏均无自有窗口。

为复核候选截图的全宽黑带，正式回放在显示拓扑就绪后等三秒，并在重连后另存稳定截图。沿用原有上下背景带、最大通道差 15 和最多 5% 不符的阈值，没有放宽判据：副屏启动及稳定重连截图分别 398/398 匹配，平均最大通道差均为 0。两张截图均能看到监控文字。候选失败保留，未把那次取样改记为通过。

`environment-restoration.json` 确认已恢复原单屏 2560×1600、144 DPI，TaskbarAl/MMTaskbarEnabled/MMTaskbarMode 均恢复为原来的不存在；`restoration.json` 确认原 8 个用户文件数量、长度、SHA-256 全部匹配，测试数据已归档、备份保留。`task-cleanup.json` 确认本轮临时计划任务已注销且无产品进程。`multimonitor/acceptance.json` 汇总包身份、阶段和原始证据哈希。其他显示排列与 Windows build 未在本轮测试。
