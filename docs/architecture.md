# 代码结构与职责边界

TrafficMonitor-rs 由普通权限桌面进程和可选采集服务组成。桌面进程拥有用户设置、历史记录和所有界面；服务拥有需要额外权限的采集能力。进程划分沿用 [ADR 0007](adr/0007-all-rust-two-processes.md)，WinUI 线程和关闭顺序沿用 [ADR 0008](adr/0008-reactor-settings-ui.md)，表单与原生宿主的保留边界见 [ADR 0012](adr/0012-retire-win32-forms.md)。

## Cargo workspace

工作区含三个 package，依赖方向为 desktop → core ← service，详见 [ADR 0011](adr/0011-three-package-workspace.md)。desktop（包名 TrafficMonitor-rs）拥有桌面 lib、主程序和原生任务栏观察工具；core（traffic-monitor-core）拥有共享采集模型、采集引擎、网卡查询、管道协议和诊断；service（traffic-monitor-service）拥有 SCM 生命周期、服务 watchdog 和同名 EXE。`collector` 用于 core 中的采集器实现。

共享能力在 core 中只有一份实现。桌面通过重导出保留现有公共模块路径；CaptureDescription 扩展 trait 在桌面上为共享状态生成本地化描述。日志使用标准 AsRef<Path> 输入，不依赖桌面 UserData。原生句柄仍由原有 RAII owner 持有，跨包接口不暴露其内部指针。

普通日志通过 `log` 的键值宏进入进程路由，按线程的 `LogContext` 写入各自 RunLog 的同步 flexi_logger writer。嵌套作用域和 WinUI 线程传递保留；需要检查写入结果的关键事件直接调用 `RunLog::record`。具体字段、动态过滤、轮转与退出确认见 [运行诊断管线](diagnostics.md)。

桌面的更新检查、公网 IP 查询与地理数据库下载共用 `http_client::tls_config`，显式选择 ureq 的 NativeTls 和 Windows 证书库。ureq 关闭默认 features，仅启用 native-tls-no-default、gzip 和 socks-proxy；Windows 目标不携带 Rustls/ring 或 Mozilla 根证书集合。请求超时、响应大小、重定向、代理选择与认证仍由各入口持有；地理数据库的有界 SOCKS 握手之后连接 NativeTlsConnector。TLS 实现与系统根信任随 Windows 版本、补丁和策略变化，企业根证书也进入其信任范围。测试与手动公网验证见 [HTTP/TLS 回归](testing/http-tls.md)。

根 Cargo.toml 统一版本、lint 和依赖版本，保留原有 release profile；Cargo.lock 和 target 缓存共用。`windows` features 由各 package 按自己的原生调用声明，根依赖只统一版本；桌面测试专用的私有 desktop、窗口像素采样和诊断绑定放在 dev-dependencies。core、service 和 desktop 分别编译检查，避免 workspace 的 feature 合并掩盖缺项。根目录的默认成员是 desktop，正式构建显式选择两个产品 package，不依赖 desktop feature 开关。

core 的构建脚本经 build_support/provenance.rs 生成全局 Build ID，并跟踪三个 package 的源文件及 Git ref。两个 EXE 从 core 引用同一常量；打包指定一个共同 ID，并从两个产品构建的 Cargo 消息验证 core 身份来源，再检查两个 EXE。

## Windows API 依赖边界

微软的 focused crates 覆盖已有行为时，桌面优先使用它们。`windows-registry` 负责当前用户注册表键和值的所有权，薄适配保留原有最小访问权限、启动项的严格 REG_SZ/UTF-16 校验及主题的严格 REG_DWORD 规则。`windows-version` 提供桌面环境日志中的实际系统版本。`windows-core::StaApartment` 平衡渲染、图标 worker 和文件操作的 STA 生命周期；渲染适配继续允许调用线程已有 MTA，并且不释放调用方的初始化引用。

三个 workspace package 直接从 `windows-result` 使用错误和状态类型，从 `windows-strings` 使用 UTF-16/COM 字符串及字面量宏。COM 接口、GUID、所有权和 authoring 宏直接使用 `windows-core`；额外的 Windows API 继续使用 `windows` 生成绑定。所有 focused crates 保持同一 0.101 版本，这些类型与生成绑定转导出的类型相同。WIC 和测试 UIA 的进程内 COM 激活使用 `windows-core::create_instance`，保留现有 apartment guard、接口释放顺序和原始失败结果。

`windows-time::DateTime` 负责进程创建 FILETIME 的 UTC 显示，以及 ETW、UDP 和采集证据的系统时钟到 100ns tick 转换。UTC 显示保留原生 FILETIME 范围、秒精度和不可用提示；采集侧保留各自的 Unix epoch 钳制/拒绝策略及失败哨兵。UDP 的对外字段继续使用 u64。历史流量的本地日期、午夜和夏令时换算继续调用 Windows 时区 API；ETW 的生成绑定仍需要 `Win32_System_Time` feature。

`windows-pickers` 负责配置和历史导入的文件选择，以及进程旧数据、皮肤和深浅色主题皮肤的目录选择。桌面仅启用其 `reactor` feature，关闭默认 feature，不引入 `windows-window`。Reactor 窗口通过 `request` 在更新发布后打开选择器；`file_pickers.rs` 共用筛选条件，错误显示在 WinUI 状态区域。选择结果仅填写路径，不自动预览、导入或保存，取消保留原路径和预览；导入继续经过冻结预览和确认，皮肤继续经过加载与应用保存。

共享 DirectComposition Surface 对渲染器提供 `windows-canvas::DrawingSession`。Surface 保留 HWND 的上下层关系、设备选择、一次设备丢失重试、资源 generation 和提交顺序；Canvas 借用已开始绘制的 Direct2D context，接管 DPI、atlas 偏移、局部变换、画刷、图形和作用域裁剪，不额外 BeginDraw/EndDraw。任务栏图表和普通悬浮窗通过同一会话绘制；文字布局由保留的共享 DirectWrite 适配提供。

保留的普通悬浮窗、BMP/PNG 皮肤、任务栏监控和排行入口均使用 D3D11 → DXGI → Direct2D device → `IDCompositionSurface` → DirectComposition 呈现。应用实时路径没有 GDI 字形/图像绘制、HDC 位图提交、`UpdateLayeredWindow` 或 GPU 读回。功能表单与排行卡片由 WinUI 渲染；旧原生表单已经删除。仍归在 `Win32_Graphics_Gdi` 下的窗口区域、显示器/坐标查询、失效区域和 `BeginPaint`/`EndPaint` 用于输入与窗口管理，不绘制实时像素，因此保留该 feature。

皮肤 GPU 路径直接接收 DrawingSession，用 Canvas Bitmap 缓存已解码的预乘 BGRA 背景，并通过 Canvas 完成纹理上传、缩放、中心裁剪和画刷绘制。缓存仍同时验证 Surface generation 与设备的 canonical COM identity，DPI、布局和字体变化不重复上传背景。该路径只为设备身份查询和已有 fallible DirectWrite layout 绘制保留原生接口；离屏兼容路径继续使用原生 WIC render target。原 GPU 绘制方式作为回归对照，验证硬件/WARP 在多种 DPI 下的采样和透明度。

WIC 解码工厂在背景复制为冻结 BGRA 后释放。离屏预览的 WIC/Direct2D 工厂只在首次渲染或重建预览帧时创建；实时皮肤不再创建独立的预览 Direct2D 工厂。离屏预览保留不依赖 GPU 的软件目标，不参与窗口呈现。

进程身份与归属查询、同步消息管道、服务安装、桌面进程操作及磁盘查询中的句柄使用 `windows-core::Owned` 释放。创建和访问仍经过各领域的薄适配，保留原有最小权限、PID/创建时间校验、管道对端验证和安装目录在操作完成前禁止删除共享的规则。借用的句柄与伪句柄不交给 Owned；需要跨线程传递的图标和崩溃处理器的事件仍保留专用所有权边界。

窗口/托盘的独占图标、弹出菜单和命中区域由 Owned 释放；窗口/子类状态继续存活到原有销毁回调结束。系统共享画刷与共享图标保持借用。子菜单附加和 SetWindowRgn 成功时才用 `Owned::into_raw` 将所有权交给 Windows，失败时由当前 owner 清理。

下列行为仍使用窄范围的原生互操作：

- 当前 `windows-text` 的格式创建、布局和测量在原生失败时 panic，没有对应的 fallible 构造入口。保留的任务栏与皮肤渲染器继续通过 Result 返回字体与布局错误；Canvas 通过共享适配绘制这些 DirectWrite layout。
- WIC 的 HICON 解码、旧版 BMP 的忽略 alpha 规则、PNG 覆盖与中心裁剪，以及已有离屏兼容渲染继续由皮肤/图标 owner 维护。借用的 Canvas 会话没有从当前 factory 创建 stroke style 的入口，任务栏虚线框保留该 factory 的原始参数。
- `ShellExecuteExW` 的结构体引用 HKEY，预生成绑定仍要求 `Win32_System_Registry` feature；这不代表业务注册表读写仍调用 Win32 Registry API。
- 原生任务栏探针需要同时保留 manifest 报告值、原生查询的 NTSTATUS 和验证状态；`windows-version` 不暴露这些证据字段，因此探针保留原始查询。
- `windows-services` 0.101 的状态更新不返回 SetServiceStatus 错误，也不提供检查点和等待提示的配置入口。采集服务保留现有 SCM 适配，确保启动失败、停止清理和崩溃恢复策略仍由当前生命周期控制。
- `windows-canvas::GpuDevice` 0.101 固定请求 D3D feature level 11.0，没有接收既有设备的构造入口。共享 Surface 保留原生设备创建，按 D3D11 的默认列表 11.0、10.1、10.0、9.3、9.2、9.1 尝试硬件；硬件创建失败时回退 WARP。这保留了现有对较低 feature level 硬件的支持。

## 应用组合层

`crates/desktop/src/app.rs` 是应用组合根，与 `app/` 子模块共同拥有启动、生命周期、消息分发及 UI 组装。`crates/desktop` 保留为桌面客户端的 crate 目录。源文件按 Rust 默认模块规则排列，子模块使用普通 `mod` 声明。内部文件按负责的操作划分：

| 路径 | 负责内容 |
| --- | --- |
| `app/state.rs` | 监控、偏好、通知引擎、更新检查、WinUI 会话、地理信息、悬浮窗、任务栏、托盘等所有权分组 |
| `app/startup.rs` | 恢复保留设置、加载用户配置、构造监控与资源所有者 |
| `app/lifecycle.rs` | 启动、运行、结束以及资源释放顺序 |
| `app/views.rs` | 初始化悬浮窗、任务栏和唯一的 WinUI 表单入口 |
| `app/message_loop.rs` | 隐藏宿主消息循环和后台结果观察 |
| `app/dispatch.rs` | Win32 消息到桌面操作的分派 |
| `app/commands.rs` | 原生命令 ID 与类型化界面意图的转换 |
| `app/bridge.rs` | 将桌面所有者投影为界面快照，应用界面 action |
| `app/modern_backend.rs` | 已确认功能命令、导入任务及延迟退出 |
| `app/lifecycle_tests.rs` | 私有桌面上的宿主退出、会话结束、任务栏重入和悬浮窗回归 |
| `app/{display,refresh,history,imports,process}.rs` | 显示与监控投影、设置提交、历史与导入协调 |
| `app/{floating,skin,taskbar,tray,menus}.rs` | 各显示入口及菜单的协调 |
| `app/{native,shortcuts,diagnostics}.rs` | 隐藏宿主原生适配、快捷操作与诊断 |

`WindowState` 的分组保存各自的资源与状态。有独立生命周期的资源继续各自拥有 `RefCell`；调用可能泵送消息的 Win32 API 前应释放借用，避免同步重入时发生借用冲突。

桌面采样定时器处理后台事件、推进进程导入并刷新原生显示。外观和排行设置变更直接用最近接纳的快照重绘。切换 GPU 或磁盘时，桌面先从采样线程读取所选设备的最新读数，再重绘。

启动对象先持有稳定地址的 `Box<WindowState>` 与菜单，随后创建 `DesktopWindow`。退出时先关闭并等待 WinUI，再销毁 HWND，最后释放状态与菜单；菜单所有权守卫保持到最后一个借用句柄结束。已经接纳的进程历史在桌面生命周期结束时完成保存。

## 现代界面

`app/ui_protocol.rs` 定义跨线程传递的 Rust 值：快照、功能命令、回复和界面 action。它不依赖 Reactor 组件、HWND 或数字菜单 ID。

共享快照使用 `ArcSwap` 发布，各组件持有 `Arc<Snapshot>`。桌面先比较有效采样、发布身份、配置和本地日期等输入，变化时再构造快照；不变的基础数据及设备选择列表继续共享。快照、写入门、最新请求槽和按需工作线程的具体边界见 [ADR 0013](adr/0013-immutable-snapshot-publication.md)。进程列表与排行按来源版本和本地显示选择缓存投影；历史浏览器共享查询输入和分页结果，单位、比例尺与翻页只更新呈现版本，具体失效条件见 [ADR 0014](adr/0014-shared-tables-and-bounded-history-batches.md)。

`app/modern_ui.rs` 组合以下适配器；文件目录与 `app::modern_ui` 模块层级一致：

- `app/modern_ui/runtime.rs` 拥有 STA 线程、通道及 join。
- `app/modern_ui/shell.rs` 拥有命名窗口和退出释放回执。
- `app/modern_ui/settings.rs` 协调组件事件、保存与刷新。
- `app/modern_ui/settings/draft.rs` 拥有候选配置、校验和保存基线。
- `app/modern_ui/settings/view.rs` 与 `app/modern_ui/settings/pages/` 声明导航及六个设置页面。
- `app/modern_ui/dialogs/` 拥有各功能窗口的局部模型与界面。
- `app/modern_ui/hover.rs` 与 `app/modern_ui/hover/native.rs` 拥有悬停卡片及其原生适配。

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

`core` 的 `capture_retry.rs` 提供采集器与桌面服务恢复共用的单调时钟退避策略；私有 `windows_error.rs` 提供采集与服务共用的 Windows 到 I/O 错误转换。两者均不依赖服务或采集模块。仓库内调用直接使用共享模块，`service::CaptureRetry` 保留为原公开路径的兼容重导出。

`service.rs` 保留 `PipeClient`、`PipeServer`、状态及服务管理的公共入口。

| 模块 | 职责 |
| --- | --- |
| `service/protocol.rs` | 请求和状态帧的唯一编解码定义；保留 TMR1/TMS1 布局 |
| `service/native.rs` | 服务端与客户端的同步 NOWAIT I/O、句柄和身份校验 |
| `service/client.rs` | 客户端操作与类型化请求发送 |
| `service/server.rs` | 连接轮询、请求分派与 fixture 会话 |
| `service/lease.rs` | 每连接采集请求、刷新周期、网卡选择和区间隔离 |
| `service/intervals.rs` | 有界区间邮箱与成功投递后的消费 |
| `service/snapshot.rs` | 快照限额和连接表预算 |

服务进程的 `runtime/connections.rs` 按采集会话持有连接表采集器、目标数量告警和上次记录的表状态。切换会话时一起重建，因此新会话会记录自己的首次表状态。

`process_monitor/controller.rs` 是桌面的采集句柄与线程生命周期入口。`controller/worker.rs` 协调服务恢复、选择 epoch、会话进度与新鲜度；`pending.rs` 用单个请求状态及 deadline 表示正在等待的回复；`projection.rs` 拥有历史接纳、详情与排行累计和快照发布；`view.rs` 定义公开投影。

`view.rs` 的读者直接加载不可变 `Arc`，UI 保存失败与后台发布通过同一个短写入门串行读改写。连接表 worker 使用 `Mutex<Option<Arc<ConnectionSnapshot>>>` 发布共享连接表，读取只在短锁内 clone Arc，查询和旧 Arc 释放留在锁外，退役与发布共用该锁。采样、lease 和 desktop 详情共享该版本；只有某个回复的剩余预算不足时才复制并裁剪连接表。区间回复直接借用邮箱内的采样序列化，完整帧成功写出后才消费已编码前缀。

进程历史 worker 按数据、范围、日期、平均速率分母和排序参数缓存投影，实际变化时发布新版本。入账、保存和退出排空由该 worker 串行执行；每条 Observe 入账后立即保存，队列积压时也保留逐条保存点。查询和导入按 FIFO 执行，失败保存保留 dirty 数据并沿原路径重试。具体边界见 [ADR 0014](adr/0014-shared-tables-and-bounded-history-batches.md)。

服务端与客户端继续使用同步 `PIPE_NOWAIT` 消息管道。服务端逐实例接受连接、读取完整请求并写出回复；完整帧同步写出成功后，在同一次分派中确认区间消费。常规回复遇到管道空间不足或写入失败时断开当前连接，其他实例继续轮询。现有 NOWAIT 路径已经提供这种非阻塞隔离。

服务循环保留每轮末尾的 20ms 等待。桌面 IPC worker 在已请求采集且已连接时使用 40ms 通道等待，否则使用 200ms；命令到达可提前唤醒。正常桌面控制器保持单请求在途和两秒回复期限。Overlapped I/O 放入独立分支 `codex/overlapped-pipe-experiment`，评估写入拥塞时保留连接及回复的收益，具体决策见 [ADR 0015](adr/0015-preserve-behavior-and-overlapped-pipes.md)，实现与验证由该分支的[实验说明](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/overlapped-pipe-experiment/docs/experiments/overlapped-pipes.md)维护。

一次 IPC batch 的历史接纳 token 在读取分支内持有，管理服务的回调在该作用域之外执行。改变网卡选择时保留 crossing interval fence；重新连接不会重放已经消费的区间。

## 采样与历史记录

基础监控分别维护所选网卡的流量计数和整机 CPU 时间基线。切换网卡会重新建立所选流量的基线，CPU 使用率继续从相邻两次系统计数计算。收到挂起或恢复后的重置指令时，两类基线一起清除。

`history::MeasuredTraffic` 表示已测量的一个流量区间，只包含序号与上传、下载字节数。`HistoryRecorder` 接收这个窄输入，按序号去重，并按区间结束时的本地日期累计。历史领域不读取 `BaseSnapshot`；已有 `observe(&snapshot, date)` 调用通过监控层的转换继续工作。

`history/owner.rs` 中的 `HistoryOwner` 持有 recorder，负责加载、保存重试、导入、错误去重及结果发布。`HistoryReader` 从 `ArcSwapOption` 加载共享缓存快照，通过独立 `mpsc` 通道取得诊断事件和导入完成结果。界面读取使用已有发布内容。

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

## WinUI 表单与原生显示

设置及各功能表单统一位于 WinUI STA，旧 Win32 表单、控件和完整回退界面已删除。桌面控制器保留一个始终隐藏、没有子控件的 HWND，用于托盘回调、计时器、系统消息和跨线程唤醒；它不承担设置展示。WinUI 启动或运行失败时写入诊断，显示最小错误提示，并沿正常退出路径结束程序；已确认的导入仍先完成收尾。

`app/ranking_hover.rs` 只观察悬浮窗、任务栏、指针与菜单状态，使用 `RankingInteraction` 决定悬停、固定和关闭，通过 `HoverCardBridge` 将呈现状态交给 WinUI。它不创建排行 HWND，也不拥有采集请求。任务栏显示器选项是普通数据投影，保留不可用设备的选择，并按 Windows 规则忽略设备名大小写。

任务栏嵌入、普通与皮肤悬浮窗、托盘、原生菜单和必要的系统互操作继续使用 Win32。通知引擎、更新检查、进程监控和历史接纳由桌面所有者持有，不依赖功能表单是否打开。服务与地理数据库的文字投影归 `status_text.rs`。

原生任务栏/悬浮窗继续复用 DirectComposition 与 DirectWrite。仅服务旧表单的状态标签、背景、原生排行、提示和预览渲染模块及其专用测试同时删除。

## ETW 原生边界

`crates/core/src/process_monitor/etw.rs` 保留采集器与解码器公开入口。`collector.rs` 协调会话、consumer 和采样；`session.rs` 区分 Owned 控制权限与 Attached 只读身份；`consumer.rs` 同时拥有 OpenTrace handle、回调上下文、logger name、logfile 和线程。

`callbacks.rs` 和 `decode.rs` 处理原生指针及 TDH 事件解码，`identity.rs` 处理身份查询和有界缓存。解码后的值交给禁止 unsafe 的 `state.rs`，由同一处处理 epoch fence、PID 生命周期、fixture evidence 和累计。evidence 仍在同一个 sampler 锁内先于计数记录。

正常退出和启动失败都保持 Owned STOP、CloseTrace、join、释放回调存储的顺序。Attached 会话没有 controller handle；durable owner proof 只在 STOP 成功或会话已不存在时清理。

## 验证

项目要求 Rust 1.95 和 Windows。日常本地开发继续复用 E: 上的固定 target 目录，使用 Cargo 默认增量行为，同一个 target 的构建串行执行。CI 使用 runner 的临时目录作为单个作业的固定缓存位置。

```powershell
$env:CARGO_TARGET_DIR = 'E:\cargo-targets\trafficmonitor'
cargo check --workspace --all-targets --locked
cargo check -p traffic-monitor-service --locked
cargo test -p traffic-monitor-core -p traffic-monitor-service --lib --tests --locked -- --test-threads=1
cargo test --locked --lib --test settings_draft --test host_settings_import --test legacy_skins --test taskbar_appearance_import --test theme_skins --test total_today_import --test floating_import --test taskbar_target_import --test build_identity --test capture_description --test source_handoff_history --test network_ranking_protocol -- --test-threads=1
cargo test --locked --test display_settings --test display_projection --test taskbar_appearance --test total_today_display --test process_ranking --test process_details --test host_history --test host_history_import --test history_recovery -- --test-threads=1
cargo test --locked --bin TrafficMonitor-rs --test taskbar_display --test ranking_interactions --test process_connections --test process_actions --test process_import --test notifications --test updates -- --test-threads=1
```

`settings_draft` 直接加载生产协议和草稿代码。`app::lifecycle_tests` 随应用二进制的单元测试运行，在私有桌面验证隐藏、无子控件的宿主，以及退出、会话结束、任务栏重入和悬浮窗行为。领域层继续覆盖导入、历史、通知、更新、进程详情与连接；`taskbar_display` 覆盖保留的原生显示和数据选择。已删除的表单专用测试不再列入 CI。

WinUI 的完整窗口关闭、重开、功能表单、选择器与悬停卡片由显式 opt-in 夹具覆盖，需要已安装项目要求的 Windows App Runtime：

```powershell
cargo test --locked -p TrafficMonitor-rs --bin TrafficMonitor-rs app::modern_ui::native_tests::close_to_tray_reopen_and_shutdown -- --ignored --exact --nocapture --test-threads=1
```

夹具使用不可见私有桌面；实际显示器缩放和 Explorer/StartAllBack 可用性仍需实机验证，见 [DPI 验证](testing/manual-dpi.md)。Linux 上的 Windows 目标检查只能验证类型与条件编译，实际窗口行为由 Windows 测试验证。
