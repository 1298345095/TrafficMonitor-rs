# 34：Native11 宿主观察准备，嵌入尚未实现

当前只交付独立的一次性只读观察工具，**没有实现 Windows 11 原生任务栏嵌入**，没有 Native11 实机结果。原六 AC 全部未勾，Blocked by 03/05、03 的通知区宽度缺口、33 的 Native10 实机缺口和 31/49 均保持。当前 StartAllBack 与私有同类名窗口不能替代 Native11；此工具的 `observed` 仅表示这一次有界元数据采集满足自检，不能解释为布局兼容、完整像素覆盖、可预约区域或恢复耗时通过。

## 来源与决定

- clean/base `59791b35c59afa4b9c9279402943f8e5359fcfdf`，独立分支 `codex/ticket34-native-windows11`。不写 canonical 或已冻结的 20/33 树；无 `.codegraph`，未索引。
- 主权来源 `E:/RIIR/TrafficMonitor-rs-notes/ticket33-34-native-taskbar-source-map.md`，SHA256 `11EAD15EE10F5D2E2CEEAD5E99F74B6E0A7329326E5B227E97CEC7C1D81794A4`。固定原版 `930f17533d6098989ebad62f210aa97d75ef174b` 的 Win11 路径发现 ContentBridge、以 Shell_TrayWnd 为 parent、按 tray/Start/alignment/widgets 定位；Reset 为空，没有 XAML 按钮区预约，已知满栏重叠，不能直接复制为本票实现。
- 当前 Rust classic 路径没有 Native10/Native11 backend gate。没有真实证据支持因一个 Bridge 就拒绝 classic/SAB，故本次不改生产 `taskbar.rs`、desktop/controller、预约/恢复、菜单或采集逻辑。早期人工构造“Bridge + classic”探索未证明真实宿主缺陷，对应测试已撤回，原失败日志保留并明确不作为生产回归 red。
- 可恢复的 Explorer 几何 lease 不是一律禁止。未来若证据支持窄预约，应继续使用同 PID/generation、写后核验、只恢复仍属己方修改的矩形边界；本次没有通过探针推导或执行这种变更。
- `scripts/smoke-taskbar.ps1` 会启动/操作应用并读取文本、截图，`examples/observe_recovery.rs` 读取进程采集结果，均不适合当前最小无应用身份观察范围。不新增通用 UIA/provider/backend 框架。

## 独立工具的实际边界

`native11-taskbar-probe` 只有显式 `--collect --output <外部绝对路径.json>` 才进入 native capture。空参数/`--help` 不观察宿主；缺少许可、相对路径、源码工作区内路径或已存在输出在 capture 前拒绝。输出仅 `create_new`，不覆盖文件，不默认选目录，不初始化 AppData、设置、服务或应用 controller。主程序的 `cargo run` 默认仍为 `TrafficMonitor-rs`；probe 单独附同一兼容性 manifest。`tools/package.ps1` 的桌面/服务显式打包清单未改，不新增常驻或 UI 进程。

先在主线程临时进入自有 PMv2 DPI context，取得 Win32 snapshot；再新建 windowless MTA 执行 UIA，所有 COM 接口留在线程内，主线程只收 owned 标量。最后复核 root 的 HWND/PID/进程创建 FILETIME，写 JSON 并 `sync_all`。仅写入成功才返回 observed/partial 的退出结果：observed 为 0，partial 或错误为 2。

Win32 只寻找 `Shell_TrayWnd`，内部以只读 process query 核 `WindowsDirectory/explorer.exe` 和进程创建时间；图像路径不序列化。已核相关 class 集合为 Shell_TrayWnd、Windows.UI.Composition.DesktopWindowContentBridge、ReBarWindow32、WorkerW、MSTaskSwWClass、MSTaskListWClass、Start、TrayNotifyWnd。对这些项输出 class enum、HWND/parent/PID、屏幕 rect、映射到屏幕的 client rect、DPI/awareness/visible；未知 class 只计数，非 Explorer PID 只计数。最多访问 128 项，达到预算标 truncated。未知集合若不足以解释新的实际宿主，须先说明具体缺口再调整，不临时抓取任意类名或标题。

UIA 从上述 root 的 ElementFromHandle 开始，raw walker 不请求 root 的 sibling。仅输出数字 ControlType、整数树路径、NativeWindowHandle、PID、BoundingRectangle、IsOffscreen；先核 PID，外部 PID 不读其他属性且不下钻。**从不请求 Name、窗口标题、AutomationId、AppID、Value、HelpText 或应用 payload。** 节点上限 256、深度 16、节点 JSON 总预算 512 KiB、错误上限 64；整体 JSON 上限 1 MiB，超限保留质量状态并缩减列表。部分失败保留已收到元数据，原始 HRESULT 与阶段可查，不序列化 provider 的错误消息。

`uia.visited` 和 `uia.external_nodes` 仅在收到 worker 的终止汇总后才输出数值；deadline、接收预算或断连抢先结束时为 JSON `null`（unknown），不把未确认的总数写成零。已收到的 `nodes`/`failures` 列表独立保留；收到预算终止汇总时仍可报告已确认的访问/排除数量，但不因此声称整个树已遍历。原 c4 审查发现的零值问题及原日志保留，修复以阻塞 provider 的真实失败→通过和汇总/断连/预算 fixture 验证；未新增进度框架。

三秒期限从 UIA worker 创建阶段开始，主线程 `recv_timeout` 后标 partial、设置 cancellation 并丢弃接收端，不 join 超时 worker。ConnectionTimeout/TransactionTimeout 分别设 200ms，但不把 provider 遵守它们当全局保证。**三秒不覆盖前置 Win32 API、线程创建系统调用及最终输出 I/O**，该范围也在 JSON 内记录。Rust 进程退出会终止其线程；不承诺超时 worker 在进程结束后继续完成。此工具没有常驻 observer、watchdog、重试或退出 join 框架。

版本输出同时保留 manifest-aware GetVersionExW 读数、ntdll RtlGetVersion 的 NTSTATUS/读数和 IsWow64Process2 的 native machine 数字。仅自身内嵌 manifest 声明、native 读数有效且两次版本一致时 `version_trusted=true`；不一致时保留 native 读数并标 partial，不能把兼容模式的 6.2/9200 当真实 build。manifest 校验读取自身只读 PE 资源，使用 XML 结构判定；没有读取用户文件、注册表或当前 Explorer 设置。

## API 事实与仍未知的布局契约

Context7 先查 Win32/UIA 文档，未找到公开的 Explorer XAML 按钮区预约接口；随后使用 Microsoft primary 与本地 locked `windows=0.62.2` SDK ABI。UIA 的 [线程说明](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading)要求独立 windowless MTA；[树概述](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-treeoverview)说明 raw/control/content 树会动态变化。[BoundingRectangle](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-get_currentboundingrectangle) 是观察属性，未提供 Explorer 所有像素占用或可修改布局的契约；[connection](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_connectiontimeout)/[transaction](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_transactiontimeout) timeout 属于 UIA 调用行为。

[GetVersionExW](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getversionexw) 受 manifest/兼容模式影响；[RtlGetVersion](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/wdm/nf-wdm-rtlgetversion) 的结构和状态与 locked Microsoft SDK 的 ntdll export ABI 对齐，不把 driver 文档当作 XAML 宿主契约。[GetProcessTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) 提供进程创建时间；[QueryFullProcessImageNameW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew) 仅用于内部身份核验。

仍需真实 Native11 目标 build、原生主屏横向的上述结构/占用变化证据，才能决定最窄预约方法。即使未来 metadata 完整，仍需独立验证居中/靠左、widgets/通知区/按钮变化的可见像素、菜单、普通权限清理和逐次重建 ≤5s；不能由 metadata 推导这些 AC 已完成。

## 本次验证与未执行范围

离线测试覆盖 CLI 不观察/不覆盖、受控阻塞 provider 的 deadline 与 owned 部分结果、PID generation 与版本不可信状态、节点/深度/字节/错误预算、禁止 root sibling、manifest XML。首次新 API/type 缺失的 red、对应 green、编译适配错误及后续修正均保留在 E 外部 `ticket34-probe-*` 原始日志；不是通过删除断言求绿。最终精确源码、结果与 hash 由外部审查交付清单固定。

本次未运行 `--collect`、未枚举真实当前任务栏或启动 UIA 捕获，未读真实用户设置/历史，未操作 GUI、Explorer、DPI/theme、鼠标、UAC、服务、VM 或产品网络。只做离线测试、构建、fmt 和 strict all-target Clippy，不提前重复根的 broad gate。工具源码冻结并经独立 Spec/Standards 审查后，仍需根协调环境和实际采证授权；现在不填写 OS build 或 Native11 成功数据。
