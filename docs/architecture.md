# 代码结构与职责边界

TrafficMonitor-rs 由普通权限桌面进程和可选采集服务组成。桌面进程拥有用户设置、历史记录和所有界面；服务拥有需要额外权限的采集能力。进程划分沿用 [ADR 0007](adr/0007-all-rust-two-processes.md)，WinUI 线程和关闭顺序沿用 [ADR 0008](adr/0008-reactor-settings-ui.md)。

## Cargo workspace

工作区含三个 package，依赖方向为 desktop → core ← collector，详见 [ADR 0011](adr/0011-three-package-workspace.md)。desktop（包名 TrafficMonitor-rs）拥有桌面 lib、主程序和原生任务栏观察工具；core（traffic-monitor-core）拥有共享采集模型、采集引擎、网卡查询、管道协议和诊断；collector（traffic-monitor-collector）拥有 SCM 生命周期、服务 watchdog 和 traffic-monitor-service EXE。

共享能力在 core 中只有一份实现。桌面通过重导出保留现有公共模块路径；CaptureDescription 扩展 trait 在桌面上为共享状态生成本地化描述。日志使用标准 AsRef<Path> 输入，不依赖桌面 UserData。原生句柄仍由原有 RAII owner 持有，跨包接口不暴露其内部指针。

根 Cargo.toml 统一版本、lint 和依赖版本，保留原有 release profile；Cargo.lock 和 target 缓存共用。`windows` features 由各 package 按自己的原生调用声明，根依赖只统一版本；桌面测试专用的私有 desktop、窗口像素采样和诊断绑定放在 dev-dependencies。core、collector 和 desktop 分别编译检查，避免 workspace 的 feature 合并掩盖缺项。根目录的默认成员是 desktop，正式构建显式选择两个产品 package，不依赖 desktop feature 开关。

core 的构建脚本经 build_support/provenance.rs 生成全局 Build ID，并跟踪三个 package 的源文件及 Git ref。两个 EXE 从 core 引用同一常量；打包指定一个共同 ID，并从两个产品构建的 Cargo 消息验证 core 身份来源，再检查两个 EXE。

## Windows API 依赖边界

微软的 focused crates 覆盖已有行为时，桌面优先使用它们。`windows-registry` 负责当前用户注册表键和值的所有权，薄适配保留原有最小访问权限、启动项的严格 REG_SZ/UTF-16 校验及主题的严格 REG_DWORD 规则。`windows-version` 提供桌面环境日志中的实际系统版本。`windows-core::StaApartment` 平衡渲染、图标 worker 和文件操作的 STA 生命周期；渲染适配继续允许调用线程已有 MTA，并且不释放调用方的初始化引用。

三个 workspace package 直接从 `windows-result` 使用错误和状态类型，从 `windows-strings` 使用 UTF-16/COM 字符串及字面量宏。COM 接口、GUID、所有权和 authoring 宏直接使用 `windows-core`；额外的 Windows API 继续使用 `windows` 生成绑定。所有 focused crates 保持同一 0.101 版本，这些类型与生成绑定转导出的类型相同。WIC、原生提示的辅助功能服务和 UIA 的进程内 COM 激活使用 `windows-core::create_instance`，保留现有 apartment guard、接口释放顺序和原始失败结果。

`windows-time::DateTime` 负责进程创建 FILETIME 的 UTC 显示，以及 ETW、UDP 和采集证据的系统时钟到 100ns tick 转换。UTC 显示保留原生 FILETIME 范围、秒精度和不可用提示；采集侧保留各自的 Unix epoch 钳制/拒绝策略及失败哨兵。UDP 的对外字段继续使用 u64。历史流量的本地日期、午夜和夏令时换算继续调用 Windows 时区 API；ETW 的生成绑定仍需要 `Win32_System_Time` feature。

`windows-pickers` 负责配置和历史导入的文件选择，以及进程旧数据、皮肤和深浅色主题皮肤的目录选择。桌面仅启用其 `reactor` feature，关闭默认 feature，不引入 `windows-window`。Reactor 窗口通过 `request` 在更新发布后打开选择器；原生窗口使用现有 HWND，并在同步调用期间保留 STA guard。`file_pickers.rs` 共用筛选条件，原生薄适配仅回填路径控件，错误显示在已有状态区域。选择结果仅填写路径，不自动预览、导入或保存，取消保留原路径和预览；导入继续经过冻结预览和确认，皮肤继续经过加载与应用保存。

共享 DirectComposition Surface 对渲染器提供 `windows-canvas::DrawingSession`。Surface 保留 HWND 的上下层关系、设备选择、一次设备丢失重试、资源 generation 和提交顺序；Canvas 借用已开始绘制的 Direct2D context，接管 DPI、atlas 偏移、局部变换、画刷、图形和作用域裁剪，不额外 BeginDraw/EndDraw。标签画布、原生提示、任务栏图表、普通悬浮窗和排行文字通过同一会话绘制。

皮肤 GPU 路径直接接收 DrawingSession，用 Canvas Bitmap 缓存已解码的预乘 BGRA 背景，并通过 Canvas 完成纹理上传、缩放、中心裁剪和画刷绘制。缓存仍同时验证 Surface generation 与设备的 canonical COM identity，DPI、布局和字体变化不重复上传背景。该路径只为设备身份查询和已有 fallible DirectWrite layout 绘制保留原生接口；离屏兼容路径继续使用原生 WIC render target。原 GPU 绘制方式作为回归对照，验证硬件/WARP 在多种 DPI 下的采样和透明度。

排行图标也缓存为 Canvas Bitmap。`windows-canvas` 0.101 没有 HICON 构造入口，薄适配继续用 WIC 解码为 32bppPBGRA，通过一次 CopyPixels 临时缓冲完成 Canvas 上传。成功缓存后，数字、文字和 DPI 更新不重新转换或上传；HICON 句柄或 Surface generation 变化时缓存失效，离开的进程行释放纹理。原始 HICON 始终借用，解码失败仍只省略图标，保留进程名与速率。

进程身份与归属查询、同步消息管道、服务安装、桌面进程操作及磁盘查询中的句柄使用 `windows-core::Owned` 释放。创建和访问仍经过各领域的薄适配，保留原有最小权限、PID/创建时间校验、管道对端验证和安装目录在操作完成前禁止删除共享的规则。借用的句柄与伪句柄不交给 Owned；需要跨线程传递的图标和崩溃处理器的事件仍保留专用所有权边界。

窗口/托盘的独占图标、原生控件字体、主题画刷、弹出菜单和命中区域也由 Owned 释放。系统字体创建直接返回 `Owned<HFONT>`，旧字体和旧窗口图标仍在所有控件切换之后释放；窗口/子类状态继续存活到原有销毁回调结束。系统共享画刷与共享图标保持借用。子菜单附加和 SetWindowRgn 成功时才用 `Owned::into_raw` 将所有权交给 Windows，失败时由当前 owner 清理。

下列行为仍使用窄范围的原生互操作：

- 当前 `windows-text` 的格式创建、布局和测量在原生失败时 panic，没有对应的 fallible 构造入口。已有渲染器继续通过 Result 返回字体与布局错误，并保留 LOGFONT 的 cell/em 换算、原生 STATIC 的 whole-word 换行和既有 UTF-16 装饰范围；Canvas 通过共享适配绘制这些 DirectWrite layout。
- WIC 的 HICON 解码、旧版 BMP 的忽略 alpha 规则、PNG 覆盖与中心裁剪，以及已有离屏兼容渲染继续由皮肤/图标 owner 维护。借用的 Canvas 会话没有从当前 factory 创建 stroke style 的入口，任务栏虚线框保留该 factory 的原始参数。
- `ShellExecuteExW` 的结构体引用 HKEY，预生成绑定仍要求 `Win32_System_Registry` feature；这不代表业务注册表读写仍调用 Win32 Registry API。
- 原生任务栏探针需要同时保留 manifest 报告值、原生查询的 NTSTATUS 和验证状态；`windows-version` 不暴露这些证据字段，因此探针保留原始查询。
- `windows-services` 0.101 的状态更新不返回 SetServiceStatus 错误，也不提供检查点和等待提示的配置入口。采集服务保留现有 SCM 适配，确保启动失败、停止清理和崩溃恢复策略仍由当前生命周期控制。
- `windows-canvas::GpuDevice` 0.101 固定请求 D3D feature level 11.0，没有接收既有设备的构造入口。共享 Surface 保留原生设备创建，按 D3D11 的默认列表 11.0、10.1、10.0、9.3、9.2、9.1 尝试硬件；硬件创建失败时回退 WARP。这保留了现有对较低 feature level 硬件的支持。

## 桌面组合层

`crates/desktop/src/desktop.rs` 是应用、原生集成测试和验收示例共用的入口。内部文件按负责的操作划分：

| 路径 | 负责内容 |
| --- | --- |
| `desktop/state.rs` | 监控、偏好、原生窗口、WinUI 会话、地理信息、悬浮窗、任务栏、托盘等所有权分组 |
| `desktop/startup.rs` | 恢复保留设置、加载用户配置、构造监控与资源所有者 |
| `desktop/lifecycle.rs` | 启动、运行、结束以及资源释放顺序 |
| `desktop/views.rs` | 初始化原生回退窗口及现代设置入口 |
| `desktop/message_loop.rs` | 消息循环、窗口导航和后台结果观察 |
| `desktop/dispatch.rs` | Win32 消息到桌面操作的分派 |
| `desktop/commands.rs` | 原生命令 ID 与类型化界面意图的转换 |
| `desktop/bridge.rs` | 将桌面所有者投影为界面快照，应用界面 action |
| `desktop/modern_commands.rs` | 已确认功能命令、导入任务及延迟退出 |
| `desktop/{display,refresh,history,imports,process}.rs` | 显示与监控投影、设置提交、历史与导入协调 |
| `desktop/{floating,skin,taskbar,tray,menus}.rs` | 各显示入口及菜单的协调 |
| `desktop/{native,options,shortcuts,diagnostics}.rs` | 原生适配、回退选项页、快捷操作与诊断 |

`WindowState` 的分组保存各自的资源与状态。每个原生窗口仍有独立的 `RefCell`；调用可能泵送消息的 Win32 API 前应释放借用，避免同步重入时发生借用冲突。

启动对象先持有稳定地址的 `Box<WindowState>` 与菜单，随后创建 `DesktopWindow`。退出时先关闭并等待 WinUI，再销毁 HWND，最后释放状态与菜单；菜单所有权守卫保持到最后一个借用句柄结束。已经接纳的进程历史在桌面生命周期结束时完成保存。

## 现代界面

`desktop/ui_protocol.rs` 定义跨线程传递的 Rust 值：快照、功能命令、回复和界面 action。它不依赖 Reactor 组件、HWND 或数字菜单 ID。

`modern_ui.rs` 组合以下适配器：

- `modern_ui/runtime.rs` 拥有 STA 线程、通道及 join。
- `modern_ui/shell.rs` 拥有命名窗口和退出释放回执。
- `modern_ui/settings.rs` 协调组件事件、保存与刷新。
- `modern_ui/settings/draft.rs` 拥有候选配置、校验和保存基线。
- `modern_ui/settings/view.rs` 与 `settings/pages/` 声明导航及六个设置页面。
- `modern_dialogs/` 拥有各功能窗口的局部模型与界面。

页面发送 `DesktopCommand` 和 `FloatingPreference`。命令到 Win32 ID 的映射归桌面适配层。草稿通过 `save_request` 冻结一次保存请求，通过 `acknowledge_saved` 更新基线；保存期间继续输入的值仍留在草稿中。外部刷新只替换没有本地修改的草稿。

## 旧配置与皮肤

`legacy_ini.rs` 只处理旧版 INI 的字节解码、首节和重复键规则、原始条目与有效值查询。第一节、空格键优先、大小写、BOM、ACP 和源字节快照语义保持一致。

`host_settings.rs` 保持配置导入公共入口，内部职责为：

| 模块 | 职责 |
| --- | --- |
| `snapshot` | 读取冻结快照并赋予导入状态 |
| `candidates` | 将旧配置映射为显示、外观和皮肤等候选值 |
| `policy` | 重复导入和用户后续修改的保护规则 |
| `receipt` | 导入记录和兼容基线的读写 |
| `commit` | 用户确认后的顺序提交与结果 |
| `report` | 预览、条目报告和完成摘要 |
| `retained` | 按功能应用之前已经授权保留的值 |

`skins` 直接读取 `legacy_ini::Document`，字体、颜色等值转换位于 `skins/ini.rs`。皮肤与任务栏外观的旧配置映射属于导入层，因此 `skins`、`taskbar_appearance` 无需依赖 `host_settings`。

## 服务与进程监控

`service.rs` 保留 `PipeClient`、`PipeServer`、状态及服务管理的公共入口。

| 模块 | 职责 |
| --- | --- |
| `service/protocol.rs` | 请求和状态帧的唯一编解码定义；保留 TMR1/TMS1 布局 |
| `service/native.rs` | 管道、句柄、身份校验及非阻塞原生 I/O |
| `service/client.rs` | 客户端操作与类型化请求发送 |
| `service/server.rs` | 连接轮询、请求分派与 fixture 会话 |
| `service/lease.rs` | 每连接采集请求、刷新周期、网卡选择和区间隔离 |
| `service/intervals.rs` | 有界区间邮箱与成功投递后的消费 |
| `service/snapshot.rs` | 快照限额和连接表预算 |

`process_monitor/controller.rs` 是桌面的采集句柄与线程生命周期入口。`controller/worker.rs` 协调服务恢复、选择 epoch、会话进度与新鲜度；`pending.rs` 用单个请求状态及 deadline 表示正在等待的回复；`projection.rs` 拥有历史接纳、详情与排行累计和快照发布；`view.rs` 定义公开投影。

一次 IPC batch 的历史接纳 token 在读取分支内持有，管理服务的回调在该作用域之外执行。改变网卡选择时保留 crossing interval fence；重新连接不会重放已经消费的区间。

## 采样与历史记录

`history::MeasuredTraffic` 表示已测量的一个流量区间，只包含序号与上传、下载字节数。`HistoryRecorder` 接收这个窄输入，按序号去重，并按区间结束时的本地日期累计。历史领域不读取 `BaseSnapshot`；已有 `observe(&snapshot, date)` 调用通过监控层的转换继续工作。

`history/owner.rs` 中的 `HistoryOwner` 持有 recorder，负责加载、保存重试、导入、错误去重及结果发布。`HistoryReader` 只提供缓存快照、诊断事件和导入结果。两者之间的缓存读取使用 `try_lock`，界面读取不触发磁盘操作。

`monitor/worker.rs` 保留原有单线程执行顺序：完成历史区间处理后发布监控快照，等待下一条命令或采样周期。导入依次提交文件、更新历史缓存、发送 import 事件、发布完成结果，因此完成通知出现时界面能够读取已提交的数据。保存失败后的待写区间保留原日期，缺失新采样时仍可重试。

## 显示配置与投影

| 路径 | 负责内容 |
| --- | --- |
| `display_settings/model.rs` | 显示项、单位、刷新间隔和设备选择的验证与默认值 |
| `display_settings/store.rs` | `display-settings.json` 的版本解析和原子保存 |
| `taskbar_appearance/model.rs`、`format.rs` | 外观、调色板、布局、字体和单位格式规则 |
| `taskbar_appearance/store.rs`、`theme.rs` | 外观文件读写和当前用户 Windows 主题读取 |
| `display_content/metrics.rs` | 基础快照与进程排行到显示值的纯投影 |
| `display_content/appearance.rs` | 应用外观标签、格式与测量提示 |
| `display_content/graphs.rs` | 从同一快照生成图表数值，按 observation 更新历史 |

`DisplayContent` 是任务栏、悬浮窗和皮肤共用的只读显示结果。所有行由单一工厂创建；行编辑器同时借用同行的值、宽度提示和进程列，并统一重建组合文字。外部模块无法改变其中某个列表的长度或单独修改文字，避免指标身份、数值和测量结果错位。

图表对同一个 observation 的重绘更新当前桶，量程变化清空旧桶，缺失读数保留空隙。`DisplaySettings::content`、`Appearance::content` 和旧类型导入路径继续可用，其实现分别归投影模块和兼容导出门面。

## 进程详情原生窗口

`process_details_window.rs` 保留窗口的公开操作及生命周期入口。`state.rs` 按表格、连接与地理信息、签名、操作反馈、显示状态和原生资源分组；`table.rs` 负责历史与实时选择策略及单元格投影；`connection_projection.rs` 负责连接文字与端点选择；`controls.rs` 共用列定义进行创建与 DPI 更新；`refresh.rs` 将一次投影提交给 owner-data 控件。

创建、消息分派、布局、主题、连接、签名和动作分别有自己的模块。列表通知读取已准备的单元格，绘制过程使用冻结的显示结果。不同资源继续使用独立 `RefCell`，在调用会泵送消息的原生 API 前释放借用。窗口销毁完成后再释放其字体、画刷、状态和后台所有者。

`geometry.rs` 统一最小客户区预算与控件摆放。连接面板展开时，按状态文字的实际换行高度，为两张列表各保留至少 60 DIP，并将标题栏、边框计入最小外窗尺寸。较小的关闭视图打开连接后会补足高度；同步 `WM_SIZE` 用重入标记限制为一次调整。关闭视图继续使用既有的 640 × 360 DIP 最小尺寸。

顶部状态由 `native_status::StatusLabel` 拥有标准 STATIC 子 HWND 及稳定子类状态。
STATIC 保留文本、借用字体与可访问名称；DirectWrite 负责实际换行高度和 GPU 字形。
HFONT/LOGFONT 只桥接字体元数据，正 cell height 用 DirectWrite 字体度量换算，
负 height 保持 em 高度。状态标签和原生 tooltip 共用 `rendering/logfont.rs` 的 fallible
字体转换；各自保留格式缓存、换行、装饰和裁剪规则，tooltip 的零高度字体仍使用
1 像素 em 高度。字体、字重、装饰、DPI 和窗口主题同步给同一个 renderer。
该标签跳过 GDI 缓冲子类；只读 EDIT、列表和按钮继续使用系统绘制。隐藏标签仅测量，
显示父窗口前提交首帧，WM_NCDESTROY 解除表面绑定并移除 property/子类；父窗口
先销毁子 HWND 时 owner 随后释放不再二次销毁。主动测量与呈现匹配 HWND 的 DPI
context，并在返回时恢复调用线程。GPU 字形用纹理读回验证，原生编辑框/按钮的
父窗口重绘保留测试继续读取其已有 GDI 像素。

原生主监控窗口的内存、网络、CPU、采样间隔、运行说明和构建信息标签由同一个
`native_status::StatusCanvas` 持有。标签仍为直接隶属主窗口的标准 STATIC，并继续
使用 `native_ui_dpi` 保存 DIP 布局基准。每个标签通过 Weak 引用关联画布；画布持有
标签 owner，在原生调用前升级/冻结这些引用并释放容器借用。字体、实际矩形、DPI、
系统颜色和文本构成只读 Scene，复用状态文字 renderer 后统一提交父窗口的
below-children Surface。每个标签有独立裁剪，画布其他区域保持透明。

相同场景且设备有效时复用旧帧；隐藏标签不参与场景，全部隐藏时解除绑定。
父窗口隐藏期间被动绘制不冷启动 GPU，显式 prepare 可在显示前提交首帧。父窗口保留重定向与
WS_CLIPCHILDREN，连接 COMBOBOX、接口说明 EDIT、设置页和按钮仍由系统绘制。
画布 owner 与父窗口分别可先结束：移除父窗口子类/解绑后再释放标签，父窗口已销毁时
只释放 Rust owner。显示回退窗口前可准备首帧，原生 WM_PAINT 也负责更新画布。

其他原生对话框在 `native_metric_label::install_children` 中统一接入标签画布。
普通无边框 SS_LEFT STATIC 可以原 HWND 接管，保留 ID、父子关系、字体消息和
可访问名称；其他 STATIC 类型、特殊样式或不支持的背景刷保留原生绘制。只读和
可编辑 EDIT、列表、按钮等不接管。已有 GDI 缓冲子类在接管后移除。

标签 owner 区分创建与接管两种生命周期：创建的子窗口随 owner 销毁；接管的
子窗口仍由其原父窗口拥有，提前释放画布时恢复原样式与原生缓冲绘制。父窗口
property 标识同一个画布，避免重复目标；自动创建的画布将一个 Rc 转交原生
生命周期，在 WM_NCDESTROY 解绑并移除 property/子类，原生回调结束后释放该引用。

批量接管时共用 above-children Surface。场景冻结标签的颜色、原生 Z 序和上层
同级控件的矩形；减去遮挡区域，同组标签从低到高合成。标准分组框只绘制边框/标题，
不作为整块遮挡矩形。只有标签可见片段具有像素，其他区域透明，保留原生输入控件
以及 GPU 预览的显示。字体测量和字形绘制均使用 DirectWrite；临时控制 DC 仅为
WM_CTLCOLORSTATIC 获取原生文字色和实心/空心背景刷，保存/恢复后立即释放。
原始 WM_GETTEXT 不变，渲染副本处理 &/&&、隐藏快捷键下划线，以及 SS_LEFT 的
整词换行/超宽词裁剪；SS_NOPREFIX 保持字面文本。

## 原生预览与排行窗口

任务栏原生外观编辑器的预览由 `taskbar/preview.rs` 中的 `AppearancePreview`
拥有：独立的非交互子 HWND、冻结快照、图表历史、按字体设置复用的 DirectWrite
格式和共享 composition Surface。它复用真实任务栏的布局/绘制，预览中保持 RGB
背景展示。隐藏的回退页面不初始化 GPU，显示前准备首帧；父窗口仅协调草稿、保存
和 DPI 布局，原生控件继续由系统绘制。旧 HDC 预览入口已经删除，其原位图回归
移入 `taskbar/preview/tests.rs`，使用 GPU 纹理读回验证同一组行为。

`process_ranking_window.rs` 保留回退窗口、悬停与固定、原生按钮、主题和 DPI 适配。
它先冻结 `native_ranking::Scene`，随后由 `native_ranking::Renderer` 使用共享
DirectComposition Surface 绘制背景、两组 Top 5、WIC 图标与 DirectWrite 文字。
图标纹理按进程身份、源句柄和 Surface generation 复用，仅保留当前榜单条目。

原生回退悬停文字提示由 `native_tooltip::NativeTip` 拥有，使用独立、无重定向且
不激活的 popup HWND。DirectWrite 同时负责换行测量与字形；系统提示字体、颜色、
anchor DPI 和工作区尺寸冻结后，经相同 Surface 绘制背景、边框及文字。稳定观察
复用已提交画面；文字、主题、DPI、工作区或设备改变时重新提交。标准 HWND 的
辅助功能对象通过系统 `IAccPropServices` 注解为 tooltip，名称保存在窗口原文中。
稳定 Box 状态始终活过 HWND 回调，WM_NCDESTROY 在释放该状态前解绑合成并清除
注解；owner 先销毁和 tip 先销毁均受覆盖。排行避让同时识别自有 GPU 提示与其他
系统控件创建的标准 tooltip。

共享 Surface 显式区分子窗口上下两种合成层。排行使用下层，并保留宿主的系统
重定向表面供原生 GDI 子控件绘制；浮窗和任务栏的后端与窗口样式不变。排行显示前
先提交首帧，在 WM_NCDESTROY 中解绑合成资源。模型、图标缓存和偏好借用不跨越
图形初始化；窗口可见性仍不拥有采集请求。

原生进程详情父窗口的背景由 `native_background::Renderer` 通过 below-children
Surface 填充，和标准子控件以及上层标签画布各自合成。`State` 持有背景 renderer，
在实际显示前准备首帧，并协调主题、尺寸、DPI 与设备失效；稳定采样不重复提交。
隐藏创建不初始化该 GPU 目标，WM_NCDESTROY 在结束 HWND 前解绑它。原生子控件
继续使用原有主题刷、字体与系统重定向；正常背景绘制不再调用 FillRect。

## ETW 原生边界

`crates/core/src/process_monitor/etw.rs` 保留采集器与解码器公开入口。`collector.rs` 协调会话、consumer 和采样；`session.rs` 区分 Owned 控制权限与 Attached 只读身份；`consumer.rs` 同时拥有 OpenTrace handle、回调上下文、logger name、logfile 和线程。

`callbacks.rs` 和 `decode.rs` 处理原生指针及 TDH 事件解码，`identity.rs` 处理身份查询和有界缓存。解码后的值交给禁止 unsafe 的 `state.rs`，由同一处处理 epoch fence、PID 生命周期、fixture evidence 和累计。evidence 仍在同一个 sampler 锁内先于计数记录。

正常退出和启动失败都保持 Owned STOP、CloseTrace、join、释放回调存储的顺序。Attached 会话没有 controller handle；durable owner proof 只在 STOP 成功或会话已不存在时清理。

## 验证

项目要求 Rust 1.95 和 Windows。日常本地开发继续复用 E: 上的固定 target 目录，使用 Cargo 默认增量行为，同一个 target 的构建串行执行。CI 使用 runner 的临时目录作为单个作业的固定缓存位置。

```powershell
$env:CARGO_TARGET_DIR = 'E:\cargo-targets\trafficmonitor'
cargo check --workspace --all-targets --locked
cargo check -p traffic-monitor-collector --locked
cargo test -p traffic-monitor-core -p traffic-monitor-collector --lib --tests --locked -- --test-threads=1
cargo test --locked --lib --test settings_draft --test host_settings_import --test legacy_skins --test taskbar_appearance_import --test theme_skins --test total_today_import --test floating_import --test taskbar_target_import --test build_identity --test capture_description --test source_handoff_history --test network_ranking_protocol -- --test-threads=1
cargo test --locked --test display_settings --test display_projection --test taskbar_appearance --test total_today_display --test process_ranking --test process_details_projection --test host_history --test host_history_import --test history_recovery -- --test-threads=1
cargo test --locked --test process_details_window --test process_details_refresh --test process_details_dpi --test process_details_status --test process_connections_window --test process_actions_window -- --test-threads=1
```

`settings_draft` 直接加载生产协议和草稿代码，能够单独运行草稿行为测试。现有原生窗口、私有桌面、管道、导入、历史和恢复测试继续保留。Linux 上的 Windows 目标 `cargo check` 用于验证所有目标的 Rust 类型与条件编译；实际 Win32 行为由 Windows 测试执行验证。

第二轮新增边界回归覆盖跨午夜区间去重、失败保存后无新区间的重试、历史导入发布顺序、显示层组合后的指标与列对齐、过期图表重绘及量程变化，以及解码后 ETW 事件的 epoch、身份缓存和 evidence 顺序。`process_details_projection` 直接加载原生窗口使用的生产投影，验证历史查询匹配、显示文字相同时的精确身份更新、分组、退出、排序、连接端点与地理信息；原生集成测试使用独立的非输入桌面。工作流定义通过 actionlint 校验。
