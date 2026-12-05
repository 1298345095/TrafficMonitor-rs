# windows-reactor 本地能力与 Win32 迁移边界

Updated: 2026-12-04
Progress: resolved

已完成用户授权且 Reactor 0.101.0 能承接的迁移：运行期调试设置错误经 WinUI InfoBar 反馈，设置事件改由 ComponentCompletion 唤醒，移除持续 200ms 轮询。验证记录见文末。

托盘、共享菜单、图标、关闭到托盘/不激活策略及原生宿主继续保留现有适配，等待库补齐能力；这些功能已经存在，不列为待实现功能，也不为清零 Win32 强行迁移。本记录的能力调查基线为 2026-12-03。

## 结论与版本基线

`windows-reactor` 是声明式 **WinUI 3 UI 库**，不是通用异步 I/O reactor。本地版本是 **0.101.0、edition 2024、Rust 1.95、MIT OR Apache-2.0**；README 明确处于 preview，公共 API 可能变化。[manifest](E:/RIIR/windows-rs/crates/libs/reactor/Cargo.toml:1)、[README](E:/RIIR/windows-rs/crates/libs/reactor/readme.md:3)。

本地 windows-rs HEAD 为 `ac9f713f12ba61f08ad93636c7b5d602988b8320`，reactor 路径无工作树修改。TrafficMonitor-rs 使用 crates.io `windows-reactor = "0.101.0"`，锁文件记录 registry source 和 checksum，而非 path 依赖。[desktop manifest](E:/RIIR/TrafficMonitor-rs/crates/desktop/Cargo.toml:19)、[lockfile](E:/RIIR/TrafficMonitor-rs/Cargo.lock:1351)。

已执行 `diff -qr crates/libs/reactor/src G:/cargo/registry/src/index.crates.io-1949cf8c6b5b557f/windows-reactor-0.101.0/src`，无差异；本地 Cargo.toml 与缓存 Cargo.toml.orig 也无差异。因此下述 reactor 能力也存在于当前锁定版本的本地 registry 源码，**不是仅本地未接入的新 API**。这项比较只覆盖 reactor；相关 pickers/canvas 的本地源码不能据此自动推定也与 registry 完全相同。

TrafficMonitor 已完成已有 WinUI 窗口内的调试错误反馈和组件消息唤醒迁移。菜单、托盘和图标有对应 API，但现有产品行为超过 0.101.0 的公开能力，适合作为补齐 crate 后的迁移候选。关闭到托盘、隐藏并保留同一窗口、悬浮窗首次不激活显示、原生资源 HICON、任意屏幕坐标弹出菜单及 Shell 成功/失败观测仍有明确缺口；不能因 API 名字相似就替换现有兼容行为。

## TrafficMonitor 剩余代码对照

主仓库调查基线：`30c72ea`，调查开始时工作树干净。普通设置窗口和其余 17 个功能窗口已迁入同一 Reactor STA；现存 HWND 控制器、托盘、菜单、任务栏嵌入和皮肤悬浮窗是 ADR 明确保留的原生边界，并非遗漏的旧表单。[ADR 0008](E:/RIIR/TrafficMonitor-rs/docs/adr/0008-reactor-settings-ui.md:1)、[ADR 0012](E:/RIIR/TrafficMonitor-rs/docs/adr/0012-retire-win32-forms.md:1)、[功能窗口列表](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/ui_protocol.rs:135)。

| 候选 | 现有 Win32 代码 | Reactor 对应能力 | 本仓库的判断 |
|---|---|---|---|
| 已运行 UI 内的错误提示 | `set_debug` 保存失败的 `MessageBoxW`，以及部分经 `show_error` 显示的运行期错误 | `ContentDialog`，或现有 `InfoBar`/错误状态 | 已完成调试设置保存反馈的收敛，错误经拥有者回复回到组件；启动失败、WinUI 初始化失败及无可用 XamlRoot 的路径继续原生显示。 |
| 组件消息与部分轮询 | 迁移前设置组件每 200ms 排空 `Event`，桌面/WinUI 分属线程 | `ComponentCompletion::clone().complete(...)`、`complete_with(...)` | 已用 ComponentCompletion 唤醒存活组件，移除持续事件轮询。`Controller::send` 当前方向是 UI → Win32 控制器，它仍需唤醒 Win32 队列；不能把这个方向的 `PostMessageW` 直接替换成组件 completion。 |
| 托盘、悬浮窗、任务栏共享菜单 | `CreatePopupMenu/AppendMenuW/CheckMenuItem/EnableMenuItem/TrackPopupMenu` 与数字命令 ID | `Menu/MenuItem`、`MenuExt`、托盘 `.menu(...)` | 是很明确的后续迁移对象，但应先补菜单 checked/radio 和独立屏幕坐标弹出入口。现有菜单大量依赖勾选，且从原生任务栏/悬浮 HWND 按坐标打开；当前公开 API 无法完整承接。 |
| 托盘注册、图标/tooltip 更新、回调 | 手写 `NOTIFYICONDATAW`、NIM_ADD/MODIFY/DELETE/SETVERSION、TaskbarCreated 与 v4/legacy 解码 | `ApplicationView::notify_icon`、`NotifyIcon`，内部自带 Shell restart 恢复 | 能覆盖基础设施，但不能整块直接迁。还缺内嵌图标输入、实际注册成败观测、现有失败恢复/降级语义、balloon 及点击行为。要保留六图标/自动主题/恢复入口保护策略。 |
| 窗口图标安装 | `WM_SETICON`、大/小 HICON、`WM_DPICHANGED` 重载与销毁 | `WindowVisuals::icon(path)` | 只在接受外部 ICO 路径及其交付方式时可替换一部分。当前 EXE 内嵌资源、按 DPI 选择大/小图标的行为没有公开等价入口；暂保留薄适配。 |
| 控制器定时器 | 250ms 采样、250ms Shell/悬浮窗协调、100ms 排行锚点观察的 `SetTimer/WM_TIMER/KillTimer` | 组件单次 `set_timeout`，可在 update 重新设置 | 机制可以表达周期任务，但当前任务和原生 HWND 所有权都在控制器线程。只替换 timer 会引入线程桥和生命周期变化；应在应用所有权真正迁入 Reactor 后再做，收益低于菜单/托盘。 |

主仓库依据：

- 运行期错误：[diagnostics.rs](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/diagnostics.rs:196)、[show_error](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/native.rs:72)、[托盘命令错误路径](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/tray.rs:110)。
- 消息桥：[Controller::send](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/runtime.rs:26)、[设置事件轮询](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/settings.rs:231)、[Win32 唤醒](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/native.rs:49)。
- 菜单：[构建](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/menus.rs:26)、[弹出](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/native.rs:55)、[浮窗勾选](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/floating.rs:157)、[托盘勾选/禁用](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/tray.rs:26)。
- 托盘：[注册协调](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/tray.rs:171)、[tooltip 更新](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/refresh.rs:113)、[v4/legacy 分发](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/dispatch.rs:253)、[六个内嵌 ICO](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/tray/native.rs:10)、[实际状态模型](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/tray.rs:79)、[恢复入口保护](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/tray.rs:58)。
- 通知：[气泡提交](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/notifications.rs:125)、[提交结果日志](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/tray.rs:287)。
- 图标：[DPI 图标加载](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/application_icon.rs:27)、[安装与释放](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/application_icon.rs:87)、[WinUI 调用入口](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/native.rs:91)。
- 定时器：[创建](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/views.rs:52)、[执行](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/dispatch.rs:128)、[释放](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/dispatch.rs:310)。

### 目前应保留的原生边界

1. **关闭到托盘与被动悬停卡片。** `modern_ui/native.rs` 截获 WM_CLOSE 并保留设置草稿；`hover/native.rs` 用 WH_CBT 阻止首次激活，设置无边框/工具窗/不激活策略，并按锚点、工作区与目标 DPI 定位。Reactor 的 close 会销毁组件，open 又会 Activate；置顶和 client size 已部分声明式使用，但不能据此删除这些原生策略。[关闭策略](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/native.rs:62)、[激活拦截](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/hover/native.rs:64)、[hover 配置](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/hover/native.rs:99)、[定位](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/hover/native.rs:162)、[已有声明式设置](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/hover.rs:96)。
2. **隐藏控制器 HWND 和消息循环。** 它还拥有原生任务栏、浮窗、跨线程回执、会话结束/电源/显示环境通知和退出收尾。迁走托盘不等于可以删除控制器，也不能直接移除其 GetMessage/DispatchMessage。[创建和收尾](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/lifecycle.rs:85)、[消息循环](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/message_loop.rs:7)、[系统消息](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/dispatch.rs:191)。
3. **皮肤悬浮窗与任务栏显示。** 浮窗依赖 DirectComposition、透明/鼠标穿透、非激活和皮肤命中区域；任务栏显示创建 Explorer 层级内的 WS_CHILD，承担按钮区域预留、原生布局观察和恢复。Reactor 的普通顶层 WinUI 窗口不提供等价宿主。`windows-canvas` 的 reactor 适配只适用于新建 WinUI 绘图内容，不自动取代这些原生宿主。[浮窗创建](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/floating/native.rs:100)、[透明输入策略](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/floating/native.rs:356)、[皮肤命中区域](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/floating/native.rs:507)、[任务栏子窗口](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/taskbar.rs:929)、[布局观察](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/taskbar/layout_watch.rs:45)。
4. **采集和系统服务。** ETW、IP Helper/连接表、SCM、命名管道、进程操作、崩溃转储及硬件计数属于系统/领域适配，Reactor 的公开面没有对应替代。文件选择器已经使用 `windows-pickers` 的 reactor feature，无需重新迁移。[picker 现状](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/file_pickers.rs:1)。

### 等待库能力补齐后的候选次序

- TrafficMonitor 内当前授权的错误反馈和 completion 通知已完成，原生核心层继续保留。
- 若允许为 windows-reactor 补公共能力：先补菜单勾选与原生屏幕坐标弹出，再迁共享菜单；随后补托盘内嵌图标、结构化操作结果、通知和兼容行为，再迁托盘适配。持久化、主题选择和恢复入口保护仍属于 TrafficMonitor。
- 窗口隐藏/可取消关闭/被动显示和首次不激活可作为下一组独立能力；补齐并验证后，再收敛 close/hover 的 HWND policy。隐藏控制器、任务栏宿主和皮肤渲染应分别判断，不能把“清零 Win32”作为同一迁移的完成条件。

上述调查阶段只完成源码审查和研究笔记，没有修改实现、依赖或 ADR。涉及迁移的既有回归证据可从 [生命周期测试](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/lifecycle_tests.rs:102)、[关闭到托盘/重开/退出测试](E:/RIIR/TrafficMonitor-rs/crates/desktop/src/app/modern_ui/native_tests.rs:238)、[浮窗原生行为测试](E:/RIIR/TrafficMonitor-rs/crates/desktop/tests/floating_window.rs:70) 继续使用。

## 公开模块与 API 地图

crate 内部模块均为私有；根命名空间重导出 application、component、declaration、reference、window 的公开项，以及 `App`、`ScreenPoint`、`WindowTitleBarHeight`、`DateTime`、`TimeSpan`。没有公开 `native` 模块。[lib.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/lib.rs:3)、[重导出](E:/RIIR/windows-rs/crates/libs/reactor/src/lib.rs:30)。

| 领域 | 公开入口与能力 | 源码依据 |
|---|---|---|
| 应用根 | `Application::{create,update,view}`、`ApplicationContext::{sender,callback,message,forward,show_window,exit}`、`ApplicationView::{new,window,notify_icon}`、`NotifyIcon` | [application.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:7)、[应用资源](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:96) |
| 组件 | `Component::{create,input_changed,update,view}`、`component::<C>`、`View::component::<C>`、`ComponentNode`、`ComponentContext`、`ViewContext` | [component/mod.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/mod.rs:29) |
| 消息/任务 | `LocalSender`、`ComponentSender`、`ComponentCompletion`、`ComponentTask`、`ComponentTimer`、`CancellationToken` | [messaging.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:94)、[tasks.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/tasks.rs:81) |
| effects/context | `Context<T>`、`EffectKey`、`use_context`、`use_effect`、`use_effect_guard` | [provider.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/provider.rs:9)、[context.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:200) |
| 窗口声明 | `WindowPolicy`、`WindowVisuals`、`WindowConstraints`、`WindowPlacement`、`WindowSize`、`WindowTheme`、`ColorScheme`、`SystemBackdrop`、`WindowHandle` | [window.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:19)、[WindowHandle](E:/RIIR/windows-rs/crates/libs/reactor/src/component/window.rs:3) |
| UI/布局 | `View`、`Key`、`keyed`、`Grid`、`StackPanel`、`Canvas`、`Border`、`TextBlock`、`TextBox`、`Button`、`TitleBar`、列表/树/导航/选项卡/日期/颜色/对话框等 generated builders；完整声明在 generated_declarations.rs | [基础控件](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:2025)、[布局](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:2737)、[菜单/日期控件](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:6070) |
| 附加声明 | `Menu`、`MenuItem`、`MenuExt`、`Tooltip`、`Flyout`、`CommandBarCommand`、`CommandBarFlyout`、`ImageSource`、`Icon`、`EncodedImage` | [declaration.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:1)、[菜单](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:749) |
| 控件 interop | `ElementRef<T>`、`ElementObservation`、`IntegrationError`：focus、UI Automation、WebView2、SwapChainPanel、Image native source、ScrollView、Grid composition host | [reference.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:26)、[interop](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:251) |

`NativeWindow` 和内部 `NativeMenu` 即使定义处出现 `pub`，也没有从 crate 根公开导出，不能作为应用可用 API。真正公开的托盘类型叫 `NotifyIcon`，不是 `NotificationIcon`；菜单叫 `Menu`，不是 `NativeMenu`。[根重导出](E:/RIIR/windows-rs/crates/libs/reactor/src/lib.rs:38)、[内部 NativeMenu](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/attachments.rs:3)。

## 窗口生命周期、关闭与 HWND policy

`App::run_component` 运行一个根窗口，最后一个窗口关闭则退出；`App::run_application` 运行独立于窗口和托盘的应用状态，窗口声明只是可重开的槽，不会自动打开。`show_window(key)` 打开、恢复或激活已有实例，不创建重复窗口。关闭窗口会销毁其组件状态，下次 show 创建新组件；托盘仍存在时应用可继续运行。[单窗口入口](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:613)、[应用入口](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/application.rs:45)、[show 规则](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:47)、[关闭重建语义](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:108)。

`ComponentContext` 有 `open_window`、`open_window_with_policy`、`activate_window`、`close_window`；后两者返回入队是否接受的 bool。`run_window` 将拿到 owning window HWND 的工作排入 UI 服务队列，返回一个组件消息；`WindowHandle<'a>::as_raw` 是公开 escape hatch，带借用生命周期且包含 `Rc` marker。[context.rs](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:47)、[WindowHandle](E:/RIIR/windows-rs/crates/libs/reactor/src/component/window.rs:3)。迁移推论：Win32 policy 可收敛到一个薄适配器，但不会因取得裸 HWND 自动获得现有窗口关闭/激活策略。

| 当前行为需求 | reactor 0.101.0 能否直接表达 | 依据/边界 |
|---|---|---|
| 标题、主题、初始 client size、最小 client size | 可以，`WindowPolicy` | [WindowPolicy 完整字段和 builder](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:207) |
| 置顶 | 可以，`WindowVisuals::always_on_top(bool)`；内部用 `IOverlappedPresenter::SetIsAlwaysOnTop` | [公开 builder](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:139)、[应用 presenter](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:294) |
| 禁最小化/最大化、client size 和 constraints | 可以，`minimizable/maximizable/client_size/constraints` | [WindowVisuals](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:145) |
| 初始位置、恢复 placement、观测 placement | 可以；位置/outer bounds 为物理像素，client size 为 DIP；initial 值仅首次生效 | [initial_position/placement](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:166)、[observer](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:247) |
| 标准窗口图标路径 | 可以，`WindowVisuals::icon(path)` | [builder](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:188)、[AppWindow.SetIcon](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:286) |
| 系统材质 | `SystemBackdrop::{None,Mica,MicaAlt,Acrylic}`，不是任意 `WindowEffect` | [enum](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:19) |
| WM_CLOSE 取消、关闭到托盘且保留状态 | 无公开窗口 close_requested/on_closing hook，也无 hide/visible builder；内部只注册事后 Closed，再丢弃组件 | [WindowPublication 字段](E:/RIIR/windows-rs/crates/libs/reactor/src/component/window.rs:21)、[公开上下文](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:47)、[内部 Closed](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:417) |
| 无边框/禁止激活/首次不激活显示 | 没有公开 decorations、activate(false)、visible 或 ex_style policy；打开路径无条件 activate | [WindowVisuals 字段](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:116)、[WindowPolicy 字段](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:208)、[打开最后一步](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:873)、[Activate 实现](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:364) |

特别注意 `TabView::on_close_requested` 是关闭 tab 的事件，不是窗口关闭拦截。[TabView](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:5837)、[事件](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:5911)。迁移推论：主窗口 `SetWindowSubclass + WM_CLOSE + ShowWindow` 和 hover 无激活/无边框适配不能整体删除；置顶和图标路径可分别替换，需保留“初次打开也不抢焦点”行为。

## 托盘：已有覆盖与重要缺口

公开声明方式是 `ApplicationView::notify_icon(key, NotifyIcon::new(path).tooltip(...).on_activate(...).menu(...))`，省略 key 即移除。激活 payload 为 `ScreenPoint`，右键/键盘菜单调用由 Shell 发起。[公开声明](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:118)、[NotifyIcon](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:136)。

| 能力 | 已确认行为 | 源码 |
|---|---|---|
| Explorer/Shell restart | 注册 `TaskbarCreated`，收到后排入 Recover，应用执行 delete/add 并重设 v4；恢复失败最终 unwrap | [消息注册/解码](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:287)、[recover](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:113)、[应用恢复](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/application.rs:311) |
| icon/tooltip 动态更新 | 改变应用声明后 NIM_MODIFY；Shell 拒绝时保留旧值、stderr 日志、下次应用 render 重试；失败不自行触发 render | [公开契约](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:145)、[应用更新](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/application.rs:197)、[原生修改](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:143) |
| tooltip | 标准 tooltip，最多 127 UTF-16 code units，NUL 或超长无效 | [验证](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:372) |
| 文件/资源/HICON | 公开 API 只接受 `.ico` 文件路径；内部 LoadImageW 使用 LR_LOADFROMFILE，尺寸为系统 SM_CXSMICON/Y。借用 HICON 的 OwnedIcon::borrowed 仅 cfg(test)，不是公开入口 | [加载](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:33)、[测试专用借用](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:56) |
| v4 和 legacy callback | 强制 NIM_SETVERSION v4，失败撤销；只译出 NIN_SELECT、NIN_KEYSELECT、WM_CONTEXTMENU，不公开原始 legacy mouse messages、双击或自定义 callback 消息 | [注册](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:95)、[事件 decoder](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:333) |
| balloon/toast/真实成功观测 | 无公开 balloon/toast、NIF_INFO、实际 add/modify/recover 状态 callback；初始化/加载错误按契约 panic，部分 Shell modify 拒绝仅日志 | [公开 NotifyIcon 完整字段/方法](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:136)、[native flags](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:179)、[build unwrap](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/application.rs:242) |

迁移推论：需要保留通知气泡、资源/借用 HICON、legacy callbacks、成功失败反馈或专门重试策略时，当前托盘层不能直接整体替换。内部 tray 隐藏窗口只处理 TaskbarCreated 和 callback message，没有 WM_DPICHANGED 分支；不能把 WinUI 窗口的 DPI 自动处理当成托盘图标 DPI 重载保证。[callback_window](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:287)。

## 菜单：可以复用 WinUI View，不能替代所有 HMENU

`MenuItem` 支持 item(label, enabled)、separator、递归 submenu；`Menu::new(items,on_click)` 投递 Key。没有 checked/radio/default-item/bitmap/owner-draw/HMENU interop 字段。[MenuItem 完整 enum](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:749)、[Menu](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:800)。

菜单不只供托盘：`MenuExt::menu` 可挂 Button、DropDownButton、MenuBarItem，挂其他任意 View 则成为原生右键/触摸/键盘 context menu。因此 WinUI hover 内容可以挂相同 Menu。公开 API 没有 `run_menu/show_menu(ScreenPoint)`；屏幕坐标弹出存在于私有 TransientMenuHost，仅应用托盘实现调用。托盘菜单本身是 DesktopWindowXamlSource + MenuFlyout，不是传统 HMENU。[MenuExt](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:2347)、[私有菜单宿主](E:/RIIR/windows-rs/crates/libs/reactor/src/native/transient_menu.rs:6)、[XAML 宿主](E:/RIIR/windows-rs/crates/libs/reactor/src/native/transient_menu.rs:64)、[托盘坐标 show](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/application.rs:280)、[ShowAt](E:/RIIR/windows-rs/crates/libs/reactor/src/native/transient_menu.rs:384)。

迁移推论：普通 WinUI View context menu 是直接复用点；任务栏/独立 HWND 任意屏幕点弹出、菜单勾选语义不能由当前公开菜单 API 完整承接。

## 外部消息、定时器与后台任务

组件 `create/update`、`view` 在 UI 线程执行，阻塞工作应使用 `spawn_background`。[README](E:/RIIR/windows-rs/crates/libs/reactor/readme.md:69)。`ComponentContext::sender` 给 `LocalSender`，其内部含 Rc，仅适合 UI 线程；`LocalSender::shared` 虽能构造线程安全 ComponentSender，但为 pub(super)，不是公开转换。[sender 结构及私有 shared](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:94)。

公开跨线程投递入口是 `ComponentContext::completion()` / `ViewContext::completion()`。`ComponentCompletion` 可 Clone；`complete(self,M: Send)` 消耗当前句柄，`complete_with(self,Send factory)` 在 UI 线程构造消息，支持最终消息非 Send。它不是带原子“一次完成”状态的 one-shot：Clone 复制底层 sender，可多次 `completion.clone().complete(message)`。入队会唤醒 dispatcher，而非等待轮询。[上下文](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:24)、[ViewContext](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:177)、[completion 完整实现](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:282)、[入队唤醒](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:255)、[UI dispatcher](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:74)。

投递返回 true 只是接受入队；host 已关闭返回 false，组件移除前已接受的消息仍可丢弃。队列无固定容量，生产快于消费会增长。completion 本身不会停止外部生产者，订阅注销由应用管理。[投递契约](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:125)、[complete_with 契约](E:/RIIR/windows-rs/crates/libs/reactor/src/component/messaging.rs:297)。

迁移推论：窗口/组件存活期间的 runtime 更新可以通过 completion clone 投递，替代部分 mpsc + 200ms poll/PostMessageW。**应用根不同**：`ApplicationContext` 仅公开 LocalSender，没有 completion 或公开共享 sender；没有公开通用 dispatch/watch/subscribe API，内部 UiCallback 为 pub(crate)。因此所有窗口关闭仍存活的应用级 runtime 桥不能直接照搬这一做法。[ApplicationContext 完整方法](E:/RIIR/windows-rs/crates/libs/reactor/src/application.rs:27)、[内部 dispatcher](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:36)。`ElementRef::observe_*` 是控件/绘图表面观察，不是通用服务订阅。[reference observers](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:297)。

`set_timeout`、`set_local_timeout` 是单次定时消息，返回 ComponentTimer；丢弃 timer 会取消投递。内部 DispatcherQueueTimer 明确 SetIsRepeating(false)，没有公开 interval builder。`spawn_background` 使用 windows-threading::submit，返回 ComponentTask；CancellationToken 供任务主动检查，取消不强行中断正在执行的闭包。组件移除时取消注册任务。[timeout/background](E:/RIIR/windows-rs/crates/libs/reactor/src/component/context.rs:83)、[timer drop](E:/RIIR/windows-rs/crates/libs/reactor/src/component/tasks.rs:103)、[单次 native timer](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:143)、[scope cancel](E:/RIIR/windows-rs/crates/libs/reactor/src/component/scope.rs:101)。

## DPI、绘制与输入

窗口初始化尝试 per-monitor-v2 DPI awareness，并要求 STA COM 线程。WindowVisuals client size、constraints 使用 DIP，内部用 GetDpiForWindow 转物理像素；初始 placement 会先定位隐藏窗口，以先解析目标 DPI。WindowSize observer 从当前 client pixels 和 DPI 算 DIP；placement observer 是 outer bounds 物理像素，持久化由应用负责。[初始化](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:1119)、[初始化定位](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:144)、[size observer](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:190)、[client sizing](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/window/mod.rs:349)、[placement 契约](E:/RIIR/windows-rs/crates/libs/reactor/src/window.rs:51)。这说明有 DPI 感知基础设施，不证明项目自定义 taskbar/hover/托盘 DPI 策略等价。

`windows_reactor::Canvas` 是布局容器；基础 shapes 为 Rectangle/Ellipse/Line，另有 Image、图标等。复杂绘制可通过 ElementRef<SwapChainPanel> 设置 swap chain、观测 size/scale/rendering、请求 frame；Image 可设 native source，Grid 可挂 composition visual。没有直接把应用 WM_PAINT/HDC/GDI 回调接入 reactor 的公开入口。[Canvas](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:2909)、[shapes](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:5020)、[SwapChain interop](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:266)、[native Image](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:336)、[composition](E:/RIIR/windows-rs/crates/libs/reactor/src/reference.rs:418)。

相关成熟适配：`windows-canvas` 的 `reactor` feature 提供 Direct2D `Canvas::animated/invalidated`，可转成 View，带 DrawContext DIP、scale、device_changed、on_error/on_submitted 和 Invalidator。应优先评估此适配，而非自行写新的绘制宿主；它也不自动接管非 WinUI 的任务栏 HWND。[feature](E:/RIIR/windows-rs/crates/libs/canvas/Cargo.toml:12)、[绘制 API](E:/RIIR/windows-rs/crates/libs/canvas/src/reactor.rs:92)、[上下文](E:/RIIR/windows-rs/crates/libs/canvas/src/reactor.rs:10)。

输入可在 Border 上声明 pointer pressed/moved/entered/exited/released/capture lost/canceled、双击、preview key down、key up、character、focus、drag/drop；键盘 payload 含 VirtualKey、scan code/repeat/modifiers。它覆盖 WinUI 内容事件，没有公开系统全局 hook/热键注册/任意原始 WndProc 订阅。[Border events](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:2608)、[key/focus/drag payload](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:1272)。

## 文件系统、pickers、服务与系统集成

reactor 本身不提供通用文件系统、Windows Service/SCM、注册表、进程/网络监控或任务栏嵌入抽象；公开面是 UI、消息、窗口/托盘和控件 interop，应保留业务/系统薄适配器。[crate 公共重导出边界](E:/RIIR/windows-rs/crates/libs/reactor/src/lib.rs:30)、[public-api.txt](E:/RIIR/windows-rs/crates/libs/reactor/public-api.txt:1)。

文件/文件夹选择器在独立 `windows-pickers` crate 的 `reactor` feature：OpenFilePicker::request/request_multiple、FolderPicker::request/request_multiple、SaveFilePicker::request 通过 context.run_window 使用拥有者 HWND，再把 Result<Option<PathBuf>> 或 Result<Vec<PathBuf>> 映射成组件消息。request 返回 true 仍只是请求 staged，组件退休/窗口关闭可使请求丢弃；取消返回 None/空 Vec。TrafficMonitor-rs 已启用该 feature。[picker manifest](E:/RIIR/windows-rs/crates/libs/pickers/Cargo.toml:12)、[request 实现/契约](E:/RIIR/windows-rs/crates/libs/pickers/src/reactor.rs:3)、[已有依赖](E:/RIIR/TrafficMonitor-rs/crates/desktop/Cargo.toml:20)。

## 运行中错误对话框

有公开 `ContentDialog`，支持 `is_open`、title/content、主/次/关闭按钮、default_button、enabled 和 `on_closed(ContentDialogResult)`；通过任意 View 的 `ContentDialogExt::content_dialog` 附加。未发现公开 `MessageDialog`。[完整 builder](E:/RIIR/windows-rs/crates/libs/reactor/src/generated_declarations.rs:6613)、[挂载方法](E:/RIIR/windows-rs/crates/libs/reactor/src/declaration.rs:2381)。内部等拥有者元素 Loaded 后获取 XamlRoot，再调度 ShowAsync，因此依赖正在运行且已有可挂载 View 的 WinUI 窗口。[原生 ShowAsync](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/content_dialog.rs:324)、[Loaded/XamlRoot](E:/RIIR/windows-rs/crates/libs/reactor/src/native/winui/content_dialog.rs:400)。

迁移推论：已有 UI 内的 diagnostics/set_debug 反馈可以转成组件状态驱动 ContentDialog；从托盘命令触发时需先有活跃的拥有者窗口/错误视图，不能直接把任意线程 show_error 当作同签名函数替换。启动错误、WinUI 初始化失败及无可用 XamlRoot 时必须保留现有 native 错误显示路径。

## 平台与部署边界

本地库 manifest 要求 Rust 1.95，docs.rs 默认 Windows x64 MSVC；实现使用 std::os::windows、Win32 和 WinUI，本研究没有证据支持跨平台运行。[manifest](E:/RIIR/windows-rs/crates/libs/reactor/Cargo.toml:5)、[Windows-specific code](E:/RIIR/windows-rs/crates/libs/reactor/src/native/notifyicon/mod.rs:5)。bootstrap 包架构分支列出 x64/x86/arm64/arm，但不构成每个平台都已测试/受支持的保证。[architecture](E:/RIIR/windows-rs/crates/libs/reactor/src/native/bootstrap.rs:97)。

默认 framework-dependent，要求匹配的 Windows App Runtime，当前 minimum pin 是 **2.6.4**。packaged 进程跳过普通 bootstrap；unpackaged 进程有 self-contained manifest 时检查 exe 旁 Runtime DLL，否则建立 runtime package dependency。[README](E:/RIIR/windows-rs/crates/libs/reactor/readme.md:18)、[版本常量](E:/RIIR/windows-rs/crates/libs/reactor/src/native/bootstrap.rs:5)、[部署分支](E:/RIIR/windows-rs/crates/libs/reactor/src/native/app/mod.rs:1143)。

`windows-reactor-setup` 是独立 build dependency，stages runtime 并嵌入 manifest；首构建需要网络、Windows curl.exe/tar.exe，要求支持的 Windows target 和 MSVC 或支持的 LLVM GNU linker。分发要保留运行时目录布局；WebView2 projection DLL 不等于 WebView2 browser runtime。[setup README](E:/RIIR/windows-rs/crates/libs/reactor-setup/readme.md:18)。

未从本次 reactor manifest/readme/bootstrap 得到明确 Windows 最低 OS build 或完整受测 target 矩阵，不能把 Rust MSRV、bootstrap 架构分支或“WinUI 3”推断为该兼容性结论；这项部署事实需以目标 runtime 官方要求和实际项目验收另行确认。

## 调研方法与复核

已先读取仓库 AGENTS.md、docs/agents/issue-tracker.md，并检查目标目录及 windows-rs/reactor 路径的额外 AGENTS（未发现）。先调用 CodeGraph，结果混入同名符号且未返回 lib.rs/WindowPolicy 等必要内容，再针对未覆盖源码使用 rg 和逐行读取。没有创建/更新索引。

调查阶段没有运行 GUI、故障注入或 DPI/Shell restart 体验验收。可复核命令为 `git rev-parse HEAD`、`git status --short -- crates/libs/reactor`、上述 registry/source diff，以及逐文件 `nl -ba`。调查源码引用对应前述基线；后续实施改变了部分主仓库文件的行号。

## 本轮实施与验证

用户授权只迁移 Reactor 0.101.0 已能承接的部分，其余等待后续版本。本轮没有修改依赖或扩展 Reactor：

- 调试日志设置由桌面所有者执行持久化，向 WinUI 返回成功/失败结果；设置窗口用现有 InfoBar 展示反馈，并从已发布快照显示实际开关状态。该路径移除了 MessageBoxW，启动或 WinUI 失败时的原生错误路径继续保留。
- 控制事件继续由 mpsc 缓存，保证组件注册前发送的命令不会丢失；注册后通过 ComponentCompletion 唤醒设置组件。快照发布、显示/隐藏、导航、设置保存和退出都不再等待周期轮询。
- 设置窗口移除了持续 200ms 定时器，仅在等待既有悬停设置回执时临时轮询。UI 到 Win32 控制器的唤醒方式继续沿用原实现。
- 扩展私有桌面 WinUI 回归场景，验证启动前导航命令、调试设置保存失败后的反馈和状态恢复、重试成功，以及全部功能窗口的生命周期。

使用 `CARGO_INCREMENTAL=1`，串行复用 `E:/RIIR/TrafficMonitor-rs/target`，以下检查全部通过：

```sh
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p TrafficMonitor-rs --locked --bin TrafficMonitor-rs --test diagnostics --test settings_draft -- --test-threads=1
cargo test -p TrafficMonitor-rs --locked --bin TrafficMonitor-rs app::modern_ui::native_tests::close_to_tray_reopen_and_shutdown -- --exact --ignored --nocapture --test-threads=1
```

常规回归 67 项通过；显式运行的 WinUI 生命周期场景 1 项通过（213.24 秒），总计 68 项。验证日志保存在 `E:/RIIR/TrafficMonitor-rs-notes/windows-reactor-migration/`，位于可清理的 target 输出之外。
