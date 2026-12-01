# 代码结构与职责边界

TrafficMonitor-rs 由普通权限桌面进程和可选采集服务组成。桌面进程拥有用户设置、历史记录和所有界面；服务拥有需要额外权限的采集能力。进程划分沿用 [ADR 0007](adr/0007-all-rust-two-processes.md)，WinUI 线程和关闭顺序沿用 [ADR 0008](adr/0008-reactor-settings-ui.md)。

## 桌面组合层

`src/desktop.rs` 是应用、原生集成测试和验收示例共用的入口。内部文件按负责的操作划分：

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

## 验证

项目要求 Rust 1.95 和 Windows。日常本地开发继续复用 E: 上的固定 target 目录并启用增量编译，同一个 target 的构建串行执行。CI 使用 runner 的临时目录作为单个作业的固定缓存位置。

```powershell
$env:CARGO_INCREMENTAL = '1'
$env:CARGO_TARGET_DIR = 'E:\cargo-targets\trafficmonitor'
cargo check --all-targets --locked
cargo test --locked --lib --test settings_draft --test host_settings_import --test legacy_skins --test taskbar_appearance_import --test theme_skins --test total_today_import --test floating_import --test taskbar_target_import --test service --test network_protocols --test process_connections_pipe -- --test-threads=1
```

`settings_draft` 直接加载生产协议和草稿代码，能够单独运行草稿行为测试。现有原生窗口、私有桌面、管道、导入、历史和恢复测试继续保留。Linux 上的 Windows 目标 `cargo check` 用于验证所有目标的 Rust 类型与条件编译；实际 Win32 行为由 Windows 测试执行验证。
