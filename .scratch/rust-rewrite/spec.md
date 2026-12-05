# TrafficMonitor Rust 重写规格

Updated: 2026-12-04

本文件记录已确认的产品目标和验收要求；当前实现和待验收范围见 [状态索引](README.md)。普通权限 Rust 桌面程序与可选采集服务继续是两个产品进程，当前界面使用 Reactor/WinUI。

## 已确认的目标与边界

- 首要目标是改善稳定性。用户报告原版经常崩溃退出；用户无法提供具体频率、触发场景或错误窗口情况，根因未知。正式替代前完成连续 7 天日常试用，无意外退出，并检查休眠恢复、网络切换和 Explorer 重启后的恢复。
- 先覆盖 TrafficMonitor Lite 版，以本地原版提交 `930f17533d6098989ebad62f210aa97d75ef174b` 为功能基准。
- 完整版以后有空可能追加，不作为当前承诺的交付范围。
- 仅支持 Windows 10/11，CPU 架构为 x64。
- Lite 基础功能保持普通权限运行：启动、基础网速与系统资源监控、界面、设置保存和用户数据导入不依赖服务安装或管理员授权。服务仅用于需要权限的完整进程网络监控；服务未安装或不可用时，不阻止基础功能启动。
- 以 `E:/RIIR/ProcessNetMonitor` 为进程监控的功能参考，相关界面与采集逻辑全部重写为 Rust；不复用 C++ 插件组件，不保留旧 DLL ABI 或通用插件兼容层。
- 采用两个 Rust 进程：普通权限桌面主程序统一承载所有界面，后台采集服务负责需要权限的采集。原版两个源码仓库作为参考，成果集中在 `E:/RIIR/TrafficMonitor-rs`。
- 故障隔离明确针对采集服务：它崩溃或卡住时，主程序及其余基础监控继续工作，相关数据明确显示为不可用，并自动恢复。进程详情界面与其他界面同处一个 Rust 进程，不承诺对其自身程序缺陷作进程级隔离。
- 用户接受安装后台服务，以实现开机运行和故障自动恢复，不采用每次启动都交互式申请 UAC 的方案。首次安装/配置服务需要管理员授权；拒绝时保留普通权限可用的基础监控并明确显示缺失项目。
- 用户登录后应用自动启动；仅在登录且应用运行期间采集。主动退出应用或注销后停止采集，服务可以保持空闲；不要求未登录期间持续记录历史。
- 兼容原版皮肤。
- 首版同时导入原版配置与历史流量、ProcessNetMonitor 自身设置与历史，保留原文件；新数据独立保存于当前用户的 `%LOCALAPPDATA%/TrafficMonitor-rs`。
- 日常使用以任务栏显示为主，优先打通任务栏流程；主悬浮窗仍在最终 Lite 范围内。
- 可以重新整理设置界面，其余布局与交互接近原版。
- 普通设置与功能表单使用 Reactor/WinUI；隐藏控制器、任务栏、悬浮窗、托盘和菜单保留必要的 Win32 适配，按 [ADR 0012](../../docs/adr/0012-retire-win32-forms.md) 执行。
- 允许分阶段交付和试用；首版范围为任务栏上下行网速、CPU/内存、ProcessNetMonitor 的进程排行与详情、基础设置和保存，以及宿主和插件的设置与历史导入。
- 任务栏正常存在时持续嵌入显示；Explorer 重启造成任务栏消失的期间允许中断，要求在任务栏重建后 5 秒内自动恢复。仅回退托盘不算满足验收；不要求中断期间临时显示悬浮窗。已测 Windows/StartAllBack 版本和恢复时序的证据范围见 [状态索引](README.md#任务栏验收范围)。
- 首版以 ZIP 分发；后台服务仍需首次安装/注册，ZIP 分发不等于完整功能免安装。
- 主悬浮窗、旧皮肤、CPU 频率、GPU/磁盘等 Lite 功能已有实现；最终兼容目标及逐项验收要求保留。
- 原版目录为 `E:/RIIR/TrafficMonitor`；Rust 版目录为 `E:/RIIR/TrafficMonitor-rs`。

## 两进程方案

| 进程 | 职责 | 数据与故障行为 |
| --- | --- | --- |
| Rust 桌面主程序 | 任务栏、托盘、设置、进程排行与详情、主悬浮窗和皮肤；基础网速、CPU/内存等普通权限采集 | 拥有当前用户的配置、导入和历史记录；服务断开时继续显示基础监控 |
| Rust 采集服务 | 进程流量与连接等需要权限的采集，维护本次采集状态，响应应用的启停请求 | 不直接创建桌面窗口，不自行使用服务账户的 AppData 充当用户目录；无应用采集请求时空闲 |

桌面与服务通过本机进程通信交换明确的采集请求、状态和数据快照。使用 Windows 命名管道，只定义本应用实际使用的消息，不模拟旧插件接口，也不建立通用插件框架。

UI 消息循环不等待采集或服务响应。有效采样、采样中断和不可用要区分显示；中断不能伪装成真实的零流量。服务重启后重新建立采集会话，处理计数器重置，避免将重连当成负流量或重复累计。

服务异常退出由配置好的恢复机制自动重启；采集卡住需要明确的进度检测与恢复逻辑，不能仅依赖 SCM 的退出恢复。应用主动退出、注销或连接断开时释放采集请求，服务停止相应采集。主程序的正常退出与服务故障在状态上区别处理。

## Module 与 Interface 的工程分解

以下是代码组织方案，不要求为每项都创建独立 crate 或 trait。

| Module | 对外 Interface | 封装的 Implementation |
| --- | --- | --- |
| 任务栏显示 | 更新显示内容、接收显示环境变化、获取附着状态 | StartAllBack/原生任务栏识别、窗口布局、DPI、Explorer 重建后的重新附着 |
| 基础监控 | 提供统一的基础指标快照及状态 | 网卡选择、计数器差值、CPU/内存等 Windows 采集细节 |
| 进程监控 | 启停采集、提供进程与连接快照、报告可用状态 | 服务通信、采集会话、断连与重连、采集端故障恢复 |
| 用户数据 | 读取/更新设置、导入旧数据、累计/查询历史 | 当前用户目录、导入格式解析、版本处理、保存与重复导入规则 |
| 桌面界面 | 用户操作与显示模型 | 任务栏菜单、设置、排行、详情和悬浮窗；不复制采集逻辑 |

优先将 Win32 调用及资源生命周期封装在拥有相关资源的 Module 内。只为实际存在的差异或跨进程通信设置 Interface；不为假想的其他平台、插件 ABI、采集供应方或数据库增加扩展接口。

## 兼容与迁移

- 保留的是约定的功能、用户数据导入和旧皮肤读取能力。C++ 虚函数 ABI、宿主窗口名称约定及原插件内部调用顺序不作为新架构契约。
- 首次导入包括原版 `config.ini`、`history_traffic.dat`，以及 ProcessNetMonitor 的 `settings.json`、`history.dat`。保留原文件，在新目录使用独立数据。
- 导入设置通过现有功能绑定应用；无法生效的值保留并明确显示状态，不丢弃旧配置。
- 导入是显式的一次性操作，不持续同步两版数据。重复导入要识别已有导入结果，避免重复累计；失败应指出文件和原因，不覆盖原版文件。
- 历史累计由用户侧数据 Module 管理，不能依赖详情窗口是否可见。服务的运行账户与桌面用户数据目录分别处理。
- 数据格式、IPC 编码、crate 版本及文件名以当前实现、Cargo.lock 和对应文档为准；后续调整须保留导入与存储兼容，不重新引入旧 DLL 兼容层。

## 当前交付与剩余验收

任务栏基础监控、进程排行与详情、设置、数据导入、历史、主悬浮窗和皮肤等已交付，当前重点是补齐原验收条件和真实环境记录：

1. 完成 [22：当前构建集成验收](issues/22-first-preview-acceptance.md)，补齐服务、采集回退、导入及故障/休眠/网络恢复证据。
2. 固定受测构建，开展 [23：连续七天日常试用](issues/23-seven-day-daily-trial.md)，记录正常运行与专项恢复，处理影响日常使用和数据正确性的问题。
3. 汇总 [48：最终兼容验收](issues/48-final-compatibility-acceptance.md)，补齐 Windows 10/11、StartAllBack 及多显示器等尚未覆盖的矩阵，按实际结果声明支持范围。

StartAllBack 与原生 Win11 布局适配已有分项实测。用户于 2026-12-04 接受先隔离、再目标环境验证的 Rust Explorer/XAML 布局 DLL，按 [ADR 0016](../../docs/adr/0016-native-taskbar-xaml-layout.md) 执行；该 DLL 不是新增产品进程。原生任务栏多屏勾选及左右位置选项已交付，已测和未测范围见 [状态索引](README.md#任务栏验收范围)。

ZIP 为分发形式。Lite 基础功能解压后以普通权限运行；需要完整进程网络监控时，后台服务通过明确的安装入口注册到固定安装位置，更新和卸载同步处理服务注册。应用登录自启与服务系统启动分别配置；基础程序启动不强制弹出 UAC。服务首次安装可申请管理员权限，已安装后的日常启动和故障恢复不要求用户反复确认 UAC。

## 日志与诊断要求

目标是能从保留下来的材料还原一次运行及其失败阶段，而不只是看到最后一条异常。

- 默认记录关键运行事件，使用明确的级别和字段：时间、程序/构建版本、运行编号、进程/线程、模块、操作、结果及 Windows 错误码。主程序与服务事件能够按关联信息串起来。
- 常态记录启动阶段、环境版本、实际数据路径、配置/导入结果、任务栏附着/重建、网络选择变化、服务连接/断开/恢复和正常退出。关键失败及恢复事件不能依赖调试开关才落盘。
- 详细调试日志按需启用，用于采集和窗口状态细节；默认日志不逐包或逐采样刷屏。运行日志按大小轮转，保留有限历史，避免无限增长。
- panic/崩溃记录与转储须能找到对应构建和运行；记录转储路径及生成结果，使用独立文件名而非每次覆盖同一个 `crash.dmp`，保留相应构建的调试符号。保留数量使用明确上限，当前策略见 [诊断文档](../../docs/diagnostics.md)。
- 主程序日志保存在 `%LOCALAPPDATA%/TrafficMonitor-rs/logs`。服务在主程序尚未连接时也需独立记录启动和恢复失败；服务自己的机器级诊断目录在安装时明确，并由界面统一展示日志位置，不能把它误当作用户设置/历史目录。
- 在设置中提供明确的日志位置和调试开关，能定位本次运行的日志与崩溃材料。无需通过猜测临时目录、程序目录和 AppData 来拼凑证据。
- 补充验收：从一次普通权限启动、一次主动退出、一次采集服务故障与恢复的日志中，能识别运行、阶段、错误和恢复结果；基础日志无需管理员权限。若缺少正常退出记录，只报告“上次未记录正常退出”，不直接认定其原因是崩溃。

## 验收条件

| 项目 | 通过条件 |
| --- | --- |
| 普通权限基础功能 | 未安装采集服务时，Lite 基础功能、设置保存与数据导入可正常使用，不强制提权 |
| 当前任务栏环境 | 在已核实的 Windows/StartAllBack 版本和当前布局持续可见；仅托盘显示不通过 |
| Explorer 重启 | 从任务栏窗口重建起计时，5 秒内恢复嵌入；中断期间不要求临时悬浮窗 |
| 服务异常退出或采集卡住 | 主界面及基础监控保持工作，相关数据标记不可用，随后自动恢复；日常恢复不弹 UAC |
| 登录与退出 | 登录后自动运行；主动退出或注销后停止采集，无人登录时不持续记录用户历史 |
| 数据导入 | 宿主和进程监控的设置、历史均可导入；原文件不变；重复导入不重复累计；重启后仍可读取 |
| 休眠与网络切换 | 唤醒、网卡变化或计数器重置后重新采样，不出现伪造速率或错误累计 |
| 稳定性 | 连续 7 天日常试用无意外退出，另行记录专项恢复检查；注入故障测试与正常试用分别记录 |
| 日志与诊断 | 首版默认记录关键事件与错误，可还原启动、退出及服务故障恢复；详细调试按需开启，日志有轮转，崩溃材料可定位并关联构建 |
| 最终兼容范围 | 对照固定 Lite 提交和 ProcessNetMonitor 功能逐项核对，旧皮肤及后续功能有明确验证结果 |

这些条件已有分项实现和验证，完整验收仍由 [22：集成](issues/22-first-preview-acceptance.md)、[23：七天试用](issues/23-seven-day-daily-trial.md) 和 [48：最终兼容](issues/48-final-compatibility-acceptance.md) 收尾。原版实际崩溃根因仍未知，采用 Rust 本身不构成稳定性验收证据。

## 功能基准与数据来源

- Lite 功能基准固定为原版提交 `930f17533d6098989ebad62f210aa97d75ef174b`；进程监控参考 ProcessNetMonitor 调查基线 `45e192bad3ee275c5986f3a3194b2a8230a226a8`。
- 原版 Lite 提供 GPU/磁盘利用率、皮肤和插件功能；本项目保留已约定的功能与数据兼容，不保留 C++ 插件 ABI。
- 原版非便携模式使用 `%APPDATA%/TrafficMonitor`（Roaming），便携模式使用 EXE 目录；导入来源包括 `config.ini`、`history_traffic.dat` 与 `plugins/ProcessNetMonitor/` 下的 `settings.json`、`history.dat`。Rust 版导入后独立保存在 `%LOCALAPPDATA%/TrafficMonitor-rs`。
- 当前 workspace 有四个 Cargo package、两个产品进程及一个 Explorer 布局 DLL，见 [组成说明](../workspace-split/map.md)。
- Windows、StartAllBack、DPI 与显示拓扑的当前验收范围见 [状态索引](README.md#任务栏验收范围)，不使用早期环境快照代表后续验证结果。

参考：[原版 README](../../../TrafficMonitor/README.md)、[ProcessNetMonitor README](../../../ProcessNetMonitor/README.md)、[原版目录策略](../../../TrafficMonitor/TrafficMonitor/Common.cpp)。相邻仓库链接依赖本地目录布局。

## 技术方案依据

- 微软 `windows` 绑定提供 Win32 窗口、消息处理和 GDI API，系统也提供可直接创建的原生控件；由此可判断原生 UI 路线具备所需基础能力，但旧皮肤语义与 Explorer 任务栏嵌入仍需本项目实现。[windows 官方说明](https://github.com/microsoft/windows-rs/blob/master/crates/libs/windows/readme.md)、[窗口 API](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/WindowsAndMessaging/index.html)、[GDI API](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Graphics/Gdi/index.html)、[原生控件](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createwindowexw)。
- `ShellExecuteExW` 的 `runas` 支持按需启动提权辅助程序，取消提权可返回 `ERROR_CANCELLED`。辅助进程退出后，由普通权限主程序再次请求启动，不能承诺免 UAC。[runas](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew)、[启动错误](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw)、[UAC 工作方式](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works)。
- 不同完整性级别之间的窗口消息受 UIPI 限制；新方案使用命名管道而非旧 DLL 窗口消息契约。服务与桌面进程的通信权限、连接方身份及断连行为须在实现时验证。[SendMessage/UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessage)、[管道权限](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)、[完整性控制](https://learn.microsoft.com/en-us/windows/win32/secauthz/mandatory-integrity-control)。
- 当前用户目录由调用进程的用户上下文决定；因此用户配置与历史由桌面侧管理，服务不自行把自己的 AppData 当作用户数据目录。[SHGetKnownFolderPath](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath)。
- Windows 服务运行在 Session 0，不能直接承担交互用户的插件窗口；需要把 GUI 放在用户会话并通过 IPC 与服务通信。[交互式服务说明](https://learn.microsoft.com/en-us/windows/win32/services/interactive-services)。
- 服务安装需要管理员权限；配置完成后，SCM 可在系统启动时自动启动服务，并按失败动作重启异常退出的服务。SCM 的退出恢复不能直接等同于应用无响应检测。[服务权限](https://learn.microsoft.com/en-us/windows/win32/services/service-security-and-access-rights)、[自动启动](https://learn.microsoft.com/en-us/windows/win32/services/automatically-starting-services)、[失败动作](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsa)。
- 服务注册记录可执行文件的完整路径；无论数据位于 LocalAppData 还是程序旁，移动服务程序都需处理注册路径。服务账户的用户目录也不等于桌面用户目录；用户设置/历史与服务状态的归属须分别明确。[CreateServiceW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-createservicew)、[LocalSystem](https://learn.microsoft.com/en-us/windows/win32/services/localsystem-account)。

## 文档落点

已解决的领域术语写入根目录 `GLOSSARY.md`；有实际取舍且难以逆转的决策写入 `docs/adr/`。本规格保存已确认的需求、方案与验收条件；当前依赖、数据编码与验证结果以 Cargo.lock、实现文档及对应票据证据为准。

- [术语表](../../GLOSSARY.md)
- [ADR 0001：固定 Windows Lite 重写边界](../../docs/adr/0001-windows-lite-baseline.md)
- [ADR 0002：导入后独立保存用户数据](../../docs/adr/0002-independent-user-data.md)
- [ADR 0003：以 ProcessNetMonitor 功能兼容为接入目标](../../docs/adr/0003-processnetmonitor-functional-compatibility.md)
- [ADR 0004：以独立进程复用 C++ 插件组件（已被 0007 替代）](../../docs/adr/0004-isolate-cpp-plugin-process.md)
- [ADR 0008：使用 Reactor 迁移普通设置界面](../../docs/adr/0008-reactor-settings-ui.md)
- [ADR 0006：通过后台服务实现无人值守采集](../../docs/adr/0006-background-service.md)
- [ADR 0007：全部 Rust 重写并采用两个进程](../../docs/adr/0007-all-rust-two-processes.md)

## 2026-10-25诊断实现迁移补充

[56：tracing 诊断管线](issues/56-tracing-diagnostics.md) 已完成并闭票，采用 tracing/subscriber 与 flexi_logger，保留既有字段、详细调试、关键事件、角色目录、正常/异常退出及构建/崩溃关联。默认单文件 1MiB、每角色跨运行最多 8 份日志；实际轮转、写入/flush 与失败语义见 [诊断文档](../../docs/diagnostics.md)。

迁移的组件能力缺口、Rust/Windows 兼容性、许可证及定向/组合验证见该票和 [闭票收据](evidence/56-tracing/merger-acceptance-6ec1a96.md)。后续通用基础设施继续遵循 [依赖选择规则](../../AGENTS.md#dependency-selection)，领域兼容与 Win32 策略通过薄适配保留。
