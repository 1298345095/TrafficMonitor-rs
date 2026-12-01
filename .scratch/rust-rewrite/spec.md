# TrafficMonitor Rust 重写规格

本文件汇总 grill-with-docs 访谈已经确认的产品与架构决策，并给出工程分解、交付顺序和验收条件。2026-10-13，用户确认完整规格及权限、日志与诊断补充，当时选择“暂不实现”。2026-10-15，用户要求开始并调用 implement-spec，现已授权按任务图实施；验收完成情况以各任务记录为准。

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
- 采用原生 Win32 路线：Rust 主窗口与任务栏使用微软 `windows` 绑定，设置先采用原生控件。
- 允许分阶段交付和试用；首版范围为任务栏上下行网速、CPU/内存、ProcessNetMonitor 的进程排行与详情、基础设置和保存，以及宿主和插件的设置与历史导入。
- 首版必须支持当前 Windows 11 build `26200.9457` + StartAllBack `3.9.27`：任务栏正常存在时持续嵌入显示，Explorer 重启造成任务栏消失的期间允许中断，在任务栏重建后 5 秒内自动恢复。仅回退托盘不算满足验收；不要求中断期间临时显示悬浮窗。
- 首版以 ZIP 分发；后台服务仍需首次安装/注册，ZIP 分发不等于完整功能免安装。
- 主悬浮窗、旧皮肤、GPU/磁盘等其余 Lite 功能在后续阶段补齐，最终兼容目标保留。
- 原版目录为 `E:/RIIR/TrafficMonitor`；Rust 版目录为 `E:/RIIR/TrafficMonitor-rs`。

## 两进程方案

| 进程 | 职责 | 数据与故障行为 |
| --- | --- | --- |
| Rust 桌面主程序 | 任务栏、托盘、设置、进程排行与详情，后续主悬浮窗和皮肤；基础网速、CPU/内存等普通权限采集 | 拥有当前用户的配置、导入和历史记录；服务断开时继续显示基础监控 |
| Rust 采集服务 | 进程流量与连接等需要权限的采集，维护本次采集状态，响应应用的启停请求 | 不直接创建桌面窗口，不自行使用服务账户的 AppData 充当用户目录；无应用采集请求时空闲 |

桌面与服务通过本机进程通信交换明确的采集请求、状态和数据快照。采用 Windows 命名管道作为工程起点，只定义本应用实际使用的消息，不模拟旧插件接口，也不建立通用插件框架。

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
| 桌面界面 | 用户操作与显示模型 | 任务栏菜单、设置、排行、详情和后续悬浮窗；不复制采集逻辑 |

优先将 Win32 调用及资源生命周期封装在拥有相关资源的 Module 内。只为实际存在的差异或跨进程通信设置 Interface；不为假想的其他平台、插件 ABI、采集供应方或数据库增加扩展接口。

## 兼容与迁移

- 保留的是约定的功能、用户数据导入和旧皮肤读取能力。C++ 虚函数 ABI、宿主窗口名称约定及原插件内部调用顺序不作为新架构契约。
- 首次导入包括原版 `config.ini`、`history_traffic.dat`，以及 ProcessNetMonitor 的 `settings.json`、`history.dat`。保留原文件，在新目录使用独立数据。
- 首版尚未实现的设置项保留其导入值和未生效状态，待相应功能完成后应用；不因为首版范围较小而丢弃旧配置。
- 导入是显式的一次性操作，不持续同步两版数据。重复导入要识别已有导入结果，避免重复累计；失败应指出文件和原因，不覆盖原版文件。
- 历史累计由用户侧数据 Module 管理，不能依赖详情窗口是否可见。服务的运行账户与桌面用户数据目录分别处理。
- 新格式、IPC 编码、crate 版本及具体文件名在实现时依据需求确定，并记录实际选择；这些选择不得重新引入旧 DLL 兼容层或扩大产品范围。

## 交付顺序

1. **验证关键系统集成。** 用 Rust 验证当前 StartAllBack 的持续嵌入与 5 秒恢复；打通服务注册、采集启停、命名管道和自动恢复。先解决最可能改变方案的系统约束。
2. **完成首个可试用版本。** 交付任务栏上下行、CPU/内存，进程排行与详情、基础设置、用户历史读写，以及两套旧数据的导入。日志、按需调试与崩溃材料组织同步纳入首版，为稳定性试用保留证据。ZIP 附带服务安装、更新和卸载入口。
3. **开展 7 天日常试用。** 保留本地故障与恢复记录，执行服务故障、休眠恢复、网络切换及 Explorer 重启检查。先处理影响日常使用与数据正确性的问题。
4. **补齐最终范围。** 完成主悬浮窗、旧皮肤、CPU 频率、GPU/磁盘、其余网络与历史界面，以及 ProcessNetMonitor 剩余功能。扩展原生 Windows 10/11 和所需任务栏布局的验证；具体支持版本以实际验证清单为准。

首版先满足当前 StartAllBack 环境，不把其他布局、版本或多显示器标为已经验证。最终 Windows 10/11 x64 目标保留。基础任务栏嵌入若无法满足首版要求，应先解决该系统约束，不用“托盘可运行”替代完成状态。

2026-10-25 执行顺序确认：用户接受[路线选项1](E:/RIIR/TrafficMonitor-rs-notes/native34-next-route-options-20261025.md)，先完成StartAllBack首个预览版，继续03/10/15/19/20/22等首版剩余缺口及其余任务，再处理原生Win11满栏适配。两Rust进程边界不变；原生34保持未完成，最终目标、原验收/依赖和旧失败证据不删改，不据此采用Explorer内DLL。用户返回后away方便时段豁免结束；SAB增强由用户自行启用主屏横向并保持150%，若出现注销/Explorer重启要求则停止另行协调。本条只确认交付优先级，不代表系统设置已变更、支持矩阵新增或任何票验收完成；实施继续沿用原任务图和独立Spec/Standards审查。

ZIP 为分发形式。Lite 基础功能解压后以普通权限运行；需要完整进程网络监控时，后台服务通过明确的安装入口注册到固定安装位置，更新和卸载同步处理服务注册。应用登录自启与服务系统启动分别配置；基础程序启动不强制弹出 UAC。服务首次安装可申请管理员权限，已安装后的日常启动和故障恢复不要求用户反复确认 UAC。

## 日志与诊断要求

目标是能从保留下来的材料还原一次运行及其失败阶段，而不只是看到最后一条异常。

- 默认记录关键运行事件，使用明确的级别和字段：时间、程序/构建版本、运行编号、进程/线程、模块、操作、结果及 Windows 错误码。主程序与服务事件能够按关联信息串起来。
- 常态记录启动阶段、环境版本、实际数据路径、配置/导入结果、任务栏附着/重建、网络选择变化、服务连接/断开/恢复和正常退出。关键失败及恢复事件不能依赖调试开关才落盘。
- 详细调试日志按需启用，用于采集和窗口状态细节；默认日志不逐包或逐采样刷屏。运行日志按大小轮转，保留有限历史，避免无限增长。
- panic/崩溃记录与转储须能找到对应构建和运行；记录转储路径及生成结果，使用独立文件名而非每次覆盖同一个 `crash.dmp`，保留相应构建的调试符号。保留数量在实现时设置明确上限。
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

这些是后续实现的验收条件，目前尚未执行。原版实际崩溃根因仍未知，不将采用 Rust 本身当成通过验收的证据。

## 已核实的仓库事实

- 原版调查时的 HEAD 为 `930f17533d6098989ebad62f210aa97d75ef174b`，工作区干净；用户已选定该提交的 Lite 功能为基准。
- Rust 仓库初始提交为 `6d2e1bd`，当前程序仅输出 `Hello, world!`，edition 为 2024，未配置依赖。
- 原版 README 说明：从 1.86 开始 Lite 提供 GPU/磁盘利用率，内置温度监控停止维护，温度功能迁移至插件。Lite 仍包含插件系统和皮肤功能。
- 原版任务栏集成分别处理经典任务栏与 Windows 11 任务栏。
- 原版插件通过 C++ 虚函数接口提供功能，接口涉及 Windows 绘图、窗口和输入事件。
- 原版具有配置、历史流量和皮肤文件；已确定保留旧皮肤兼容，配置与历史流量采用导入后独立保存的策略。

事实来源：[原版 README](../../../TrafficMonitor/README.md)、[插件接口](../../../TrafficMonitor/include/PluginInterface.h)、[历史流量文件](../../../TrafficMonitor/TrafficMonitor/HistoryTrafficFile.cpp)。原版为相邻仓库，以上链接依赖本地目录布局。

## 当前环境与数据来源

- 原版实际程序目录为 `D:/TrafficMonitor`。其 `global_cfg.ini` 中 `portable_mode = false`。
- 当前原版数据根目录为 `C:/Users/ctrls/AppData/Roaming/TrafficMonitor`，已确认存在 `config.ini`、`history_traffic.dat` 及 `plugins/ProcessNetMonitor/settings.json`、`plugins/ProcessNetMonitor/history.dat`。本次只读取模式并检查文件存在性，未导入或改动数据。
- 原版非便携模式使用 `%APPDATA%/TrafficMonitor`（Roaming），便携模式使用 EXE 目录；不是 `%LOCALAPPDATA%`。见 [Common.cpp](../../../TrafficMonitor/TrafficMonitor/Common.cpp) 和 [TrafficMonitor.cpp](../../../TrafficMonitor/TrafficMonitor/TrafficMonitor.cpp)。
- 当前系统为 Windows 11 企业版 25H2，build `26200.9457`，x64。StartAllBack 安装及 Explorer 内已加载的组件版本均为 `3.9.27`。
- 当前仅检测到一个主显示器，工作区底部预留任务栏空间。配置值与底部、非自动隐藏一致，但本次未查询实时 AppBar 状态；缩放百分比和任务栏内部窗口结构尚未核实。
- 上述环境为当前实测基线，不自动代表其他 Windows/StartAllBack 版本均已验证。

## 稳定性与必用插件的调查证据

- 原版已有未处理异常日志和 minidump 机制，但目前未分析用户实际崩溃记录，根因仍未知。实现见 [crashtool.cpp](../../../TrafficMonitor/TrafficMonitor/crashtool.cpp)。
- 原版 `WriteLog` 只追加时间与自由文本，缺少统一日志等级、运行编号和常态启动/退出轨迹；部分运行日志受默认关闭的调试开关控制。插件加载失败主要保存在内存状态，转储又写到临时目录。见 [Common.cpp](../../../TrafficMonitor/TrafficMonitor/Common.cpp)、[PluginManager.cpp](../../../TrafficMonitor/TrafficMonitor/PluginManager.cpp)。这些缺口影响运行过程还原，不等于已经确定崩溃原因。
- 实际副本的宿主 `error.log` 位于 Roaming 数据目录，约 200 KiB；ProcessNetMonitor 的诊断另在 `D:/TrafficMonitor/plugins/ProcessNetMonitor/debug`，其中已存在 `crash.log`、`crash.dmp` 和 WER 转储。本次仅检查文件元信息，未分析转储。常规采集日志在检查目录未发现；源码中的相关日志开关默认关闭。
- 原插件初始化直接替换进程的未处理异常过滤器，没有显式链到原宿主过滤器；这说明诊断入口之间缺少明确衔接，不能据此认定插件导致崩溃。见 [plugin_main.cpp](../../../ProcessNetMonitor/plugin/src/plugin_main.cpp)。
- 原版在主程序进程内加载插件 DLL，工作线程直接调用插件采样方法，UI 路径直接调用插件绘制方法。改用 Rust 宿主并不自动消除这些进程内调用带来的故障传播。实现见 [PluginManager.cpp](../../../TrafficMonitor/TrafficMonitor/PluginManager.cpp)、[TrafficMonitorDlg.cpp](../../../TrafficMonitor/TrafficMonitor/TrafficMonitorDlg.cpp)、[TaskBarDlg.cpp](../../../TrafficMonitor/TrafficMonitor/TaskBarDlg.cpp)。
- 原版收到 Explorer 的 `TaskbarCreated` 消息后重建任务栏窗口及托盘图标，这属于已有行为基线。
- ProcessNetMonitor 调查时 HEAD 为 `45e192bad3ee275c5986f3a3194b2a8230a226a8`，工作区干净。它是 C++ DLL 插件，接口返回版本 7；功能包括进程网速、悬浮排行、详情窗口、连接信息与历史记录。见 [插件 README](../../../ProcessNetMonitor/README.md)。
- 该插件通过 HDC 自绘、自建 Win32 窗口，还依赖宿主窗口类名和标题，直接读取宿主配置中的网络连接选择。它会安装进程级异常处理器。见 [plugin_main.cpp](../../../ProcessNetMonitor/plugin/src/plugin_main.cpp)、[capture.cpp](../../../ProcessNetMonitor/plugin/src/capture.cpp)。
- 原插件采集器已有共同的进程流量快照结构，但没有现成进程外通信协议。其数据语义可作为 Rust 重写参考，窗口和调用关系不直接移植为兼容契约。见 [capture.h](../../../ProcessNetMonitor/plugin/src/capture.h)、[detail_window.h](../../../ProcessNetMonitor/plugin/src/detail_window.h)。
- 该插件的 ETW 与传统采集路径存在管理员权限要求；普通权限下的完整功能尚未实测。已决定通过安装后台服务满足日常无需交互的目标，拒绝初始授权时保留基础监控。见 [etw_capture.cpp](../../../ProcessNetMonitor/plugin/src/etw_capture.cpp) 和插件 README。
- ProcessNetMonitor 另有自身的 `settings.json` 与 `history.dat`；用户已明确二者均需导入，之后独立保存。
- 原插件已有排行名字与速度数据，详情窗为独立顶层窗口；新版本重新实现其用户功能，并将界面统一纳入 Rust 主程序。
- 插件在 ETW 无数据时使用传统采集回退；原始套接字全部失败会导致采集启动失败，不能据此承诺普通权限下仍能完整提供 TCP 或连接详情。其历史记录随后台快照更新，即使详情窗隐藏也需继续更新，才能保持统计行为。

## 任务栏范围调查

- 原版允许选择主屏或一个副屏任务栏显示；不等同于所有屏幕同时显示。副屏消失时回退主屏，并处理任务栏数量变化和所在屏幕的 DPI 变化。见 [TaskBarDlg.cpp](../../../TrafficMonitor/TrafficMonitor/TaskBarDlg.cpp)、[TaskbarHelper.cpp](../../../TrafficMonitor/TrafficMonitor/TaskbarHelper.cpp)。
- 经典任务栏实现区分上下横向和左右纵向；Win11 实现按横向处理。自动隐藏的完整兼容性尚未经本次调查证实。见 [ClassicalTaskbarDlg.cpp](../../../TrafficMonitor/TrafficMonitor/ClassicalTaskbarDlg.cpp)、[Win11TaskbarDlg.cpp](../../../TrafficMonitor/TrafficMonitor/Win11TaskbarDlg.cpp)。
- 原版帮助明确记载 Win11 任务栏占满时可能重叠；新版本须在首版目标环境验证占用变化时的持续可见性，不把原版限制或托盘回退自动当作验收通过。见 [Help.md](../../../TrafficMonitor/Help.md)。

## 最终共识确认

2026-10-13，用户确认补充后的完整方案：Lite 基础功能以普通权限运行，不依赖服务安装；需要完整进程网络监控时才安装权限采集服务；日志与诊断能力纳入首版。用户明确选择“暂不实现”，本次访谈结束于已确认的设计文档，业务代码实现、服务安装和数据迁移均未开始。后续实现须依据用户新的实施指令开展。

## 技术方案依据

- 微软 `windows` 绑定提供 Win32 窗口、消息处理和 GDI API，系统也提供可直接创建的原生控件；由此可判断原生 UI 路线具备所需基础能力，但旧皮肤语义与 Explorer 任务栏嵌入仍需本项目实现。[windows 官方说明](https://github.com/microsoft/windows-rs/blob/master/crates/libs/windows/readme.md)、[窗口 API](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/WindowsAndMessaging/index.html)、[GDI API](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Graphics/Gdi/index.html)、[原生控件](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createwindowexw)。
- `ShellExecuteExW` 的 `runas` 支持按需启动提权辅助程序，取消提权可返回 `ERROR_CANCELLED`。辅助进程退出后，由普通权限主程序再次请求启动，不能承诺免 UAC。[runas](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew)、[启动错误](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecuteexw)、[UAC 工作方式](https://learn.microsoft.com/en-us/windows/security/application-security/application-control/user-account-control/how-it-works)。
- 不同完整性级别之间的窗口消息受 UIPI 限制；新方案使用命名管道而非旧 DLL 窗口消息契约。服务与桌面进程的通信权限、连接方身份及断连行为须在实现时验证。[SendMessage/UIPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessage)、[管道权限](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)、[完整性控制](https://learn.microsoft.com/en-us/windows/win32/secauthz/mandatory-integrity-control)。
- 当前用户目录由调用进程的用户上下文决定；因此用户配置与历史由桌面侧管理，服务不自行把自己的 AppData 当作用户数据目录。[SHGetKnownFolderPath](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath)。
- Windows 服务运行在 Session 0，不能直接承担交互用户的插件窗口；需要把 GUI 放在用户会话并通过 IPC 与服务通信。[交互式服务说明](https://learn.microsoft.com/en-us/windows/win32/services/interactive-services)。
- 服务安装需要管理员权限；配置完成后，SCM 可在系统启动时自动启动服务，并按失败动作重启异常退出的服务。SCM 的退出恢复不能直接等同于应用无响应检测。[服务权限](https://learn.microsoft.com/en-us/windows/win32/services/service-security-and-access-rights)、[自动启动](https://learn.microsoft.com/en-us/windows/win32/services/automatically-starting-services)、[失败动作](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_failure_actionsa)。
- 服务注册记录可执行文件的完整路径；无论数据位于 LocalAppData 还是程序旁，移动服务程序都需处理注册路径。服务账户的用户目录也不等于桌面用户目录；用户设置/历史与服务状态的归属须分别明确。[CreateServiceW](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-createservicew)、[LocalSystem](https://learn.microsoft.com/en-us/windows/win32/services/localsystem-account)。

## 设计树

1. 稳定性改善优先（已确认）
   - 用户报告原版经常崩溃退出（已记录；根因未知）
   - 崩溃具体情境未知（已记录）；任务栏为日常主要显示方式（已确认）
   - 7 天日常试用无意外退出，并检查休眠恢复、网络切换和 Explorer 重启恢复（已确认）
   - 分阶段试用，首版任务栏基本指标、进程排行与详情、基础设置及旧数据导入（已确认）
   - 首版包含关键运行日志、按需调试与崩溃材料组织（已确认）
2. 先覆盖 Lite（已确认）
   - Lite 功能基准：原版提交 `930f1753`（已确认）
   - Lite 基础功能不要求管理员，权限服务不作为基础启动前提（已明确）
   - ProcessNetMonitor 功能全部 Rust 重写，不复用 C++，不保留旧 DLL 兼容层（已确认）
   - 统一 Rust 界面 + Rust 采集服务，明确隔离采集服务故障（已确认）
   - 接受安装服务，日常启动与恢复无需交互；登录且应用运行时采集，主动退出或注销停止（已确认）
   - 插件设置和历史首版均导入（已确认）
   - 进程间通信为新应用的内部契约；工程分解已纳入确认的规格
   - 原版皮肤兼容（已确认）
   - 旧配置与历史流量导入后独立保存于 LocalAppData，ZIP 分发（已确认）；服务单独安装/注册
   - 设置界面可以重整，其余接近原版（已确认）；既有行为以固定源码基线逐项核对
3. 仅 Windows 10/11 x64（已确认）
   - 首版必须支持当前 StartAllBack 3.9.27 / Windows 11 build 26200.9457（已记录环境）
   - 任务栏正常存在时持续显示，任务栏重建后 5 秒内恢复，不要求临时悬浮窗（已确认）
4. 技术与交付方案
   - 全 Rust 两进程、原生 Win32 UI、当前用户数据独立保存（已确认）
   - 分阶段交付、7 天稳定性门槛、ZIP 分发加首次服务安装（已确认）；工程步骤与验收条件已整合
5. 完整规格及权限、诊断补充已确认；用户选择暂不实现（2026-10-13）

## 文档落点

已解决的领域术语写入根目录 `GLOSSARY.md`；有实际取舍且难以逆转的决策写入 `docs/adr/`。本规格保存已确认的需求、方案与验收条件；具体依赖版本和数据编码等工程选择留待实现时确定。

- [术语表](../../GLOSSARY.md)
- [ADR 0001：固定 Windows Lite 重写边界](../../docs/adr/0001-windows-lite-baseline.md)
- [ADR 0002：导入后独立保存用户数据](../../docs/adr/0002-independent-user-data.md)
- [ADR 0003：以 ProcessNetMonitor 功能兼容为接入目标](../../docs/adr/0003-processnetmonitor-functional-compatibility.md)
- [ADR 0004：以独立进程复用 C++ 插件组件（已被 0007 替代）](../../docs/adr/0004-isolate-cpp-plugin-process.md)
- [ADR 0008：使用 Reactor 迁移普通设置界面](../../docs/adr/0008-reactor-settings-ui.md)
- [ADR 0006：通过后台服务实现无人值守采集](../../docs/adr/0006-background-service.md)
- [ADR 0007：全部 Rust 重写并采用两个进程](../../docs/adr/0007-all-rust-two-processes.md)

## 2026-10-25诊断实现迁移补充

2026-10-25，用户直接要求将日志迁移到tracing，并要求其他通用基础设施先评估维护中的成熟crate/现有依赖，采用符合实际需求的组件。此指示授权[56：迁移至tracing诊断管线](issues/56-tracing-diagnostics.md)实施；它是新的实现迁移，不改写06/07/08已完成的历史实现、原始证据或验收结论。

迁移须保留本规格既有字段、详细调试控制、关键错误/操作语义、用户与机器级角色目录、默认1MiB与每角色跨运行8份保留、当前运行定位，以及正常/异常退出、构建和崩溃材料关联。格式化、过滤、writer及按大小轮转后端须评估成熟组件，域兼容与Win32应用策略通过薄适配层保留；确有组件能力缺口时记录具体差异与必要的自有代码。依赖选择遵循[项目规则](../../AGENTS.md#dependency-selection)，不以采用crate为目的替换领域逻辑。

56负责Rust1.85/Windows10/11x64、许可证及锁文件核对，真实隔离文件/失败/debug/轮转/跨运行/并发/角色/退出回归、相关私有fixture、独立双审及根组合门禁；写入/flush与关键事件丢失策略必须如实说明。必要的最小崩溃紧急I/O可按实际上下文限制保留。此补充不授权新的实际SCM、服务安装或当前输入桌面操作，也不宣称当前迁移已实施或门禁已通过。
