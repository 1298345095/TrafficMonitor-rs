# 14：run03 停滞与退出恢复的实际记录

2026-10-24 用户另行确认“现在继续，配合四次 UAC”，四次实际操作为安装、SuspendConsumer、ExitProcess、卸载；两项故障均只针对冻结的本应用服务。当前实际系统build26200.9457。产品仍为 `f45721c03ebbdf2bc37b77941542f83aac3b9196` / BuildID `0.1.0-f45721c03ebb-1792819016788`，不是当前全部源码的新实机发行测试。

本轮标签run03；唯一实际目录为 `E:/RIIR/TrafficMonitor-rs-notes/process-reacceptance-runtime-f45721c-20261024-run02-141130/`，其run02前缀沿用模板，`new-batch-authorization.json`、独立baseline及实际时间明确区分本轮，不能与此前135223目录的零fault失败混淆。原失败 /补充 /审查均保留，目录不改名。

## 实际动作与恢复

安装与卸载exit0，初始 /最终SCM1060。GUI32740普通token、初始采集偏好false，经正常界面启用；源f457启动网络选择Automatic。原observer18068与GUI共同跨停滞故障，正常300秒结束后才在两fault之间替换为observer26344；期间GUI持续持有请求，服务不更换。新observer使用新的启动前Stopwatch /300秒期限，未延长原期限。四次prefault snapshot检查均Ready=true，服务日志精确确认对应GUI+observer两个PID；原injector再native pin旧PID /birth /固定EXE hash，Suspend另核具名消费者TID。

| 故障 | 旧→新服务PID | 原生exit→replacement birth | 观察结果 |
| --- | --- | --- | --- |
| SuspendConsumer（60秒辅助器） | 12520→34476 | 2025.8427 ms | helper0、injected=true、旧进程exit /SCM replacement；新服务查询旧logger为absent4201，不将此例称为孤儿回收成功 |
| ExitProcess（45秒辅助器） | 34476→31840 | 10019.6473 ms | helper0、injected=true、旧进程exit /SCM replacement；direct orphan witnesses311，最大实际poll gap81ms |

两时差来自pinned旧进程exit FILETIME与实际新进程birth FILETIME，不以首次看见Running替代。新31840日志保存旧34476 /birth134373251801330371 /session1792851586492360500、old_alive=false、expected=queried GUID `6417AC99-168E-4709-AF41-93C481F05A95`、query_status0的present→reclaim attempt→stopped /stop_status0完整原生链。首例absent与第二例present分别记录，第三60秒恢复仍只核配置、未注入。

## 健康与界面记录

首故障前native观察span53403ms；换observer后的第二故障前span46271ms，均以保留的实际单调时钟上界计算Now /At、固定deadline300000，并使用同一次只读snapshot生成metadata及原R2判断。退出恢复后与新PID/birth相符，NativeHealthy /Ready均true、实际native span92689ms，最大payload gap3039ms /max age3075ms，保留五帧有界空投影，不把它们伪作consumer故障或真实零。

独立UI watcher在停滞 /退出两窗各176 /147个probe、probe_failed0，基础内存label各74 /71个不同读数；主窗口及服务面板的WM_NULL探测均持续响应。原 `menu-during-stall.json` / `menu-during-exit.json` 的实际timestamp与status表明，两次菜单入口WM_COMMAND roundtrip2 /3ms均在恢复后，**不把文件名当作故障Unavailable期间的物理菜单点击证据**。没有新增鼠标操作或截图验收。

## 正常退出与数据边界

GUI、两个observer、两个fault helper、两个watcher、install /uninstall的原handle均exit0。最终服务日志请求0 /Idle后才卸载；12个已记录PID均不存在，固定EXE及安装目录gone，SCM1060，机器诊断保留。四份旧配置 /历史SHA及四Run视图内容前后相同；新版display /floating /login /process-details四设置JSON字节相同、采集偏好false。host-traffic.json哈希变化，不回滚，也不声称全部新版JSON相同或仅凭哈希证明只增长。

## 冻结原件指针

所有raw、全局flows /其他进程 /端点、注册视图、九份机器日志及一份GUI日志均仅留上述外部目录。Git只收受控聚合与身份指针。

| 原件 | SHA256 |
| --- | --- |
| inventory.json（93项） | 2CC0663B6219FF5C68A130B662A2B37AF87EDE9197A4A544898DDE64ACF78411 |
| after-summary.json | DA58000FBC49101A83FA93AB39DC2DEA0282DB5C2993D4C173BA026CEC3A97DB |
| fault-stall.json | 9ECD6568D733BDA1C1F7B41CAF9701CF793C8920F00FEF810C86ED34505EDA1B |
| fault-exit.json | 364056A188382922FD412D3BC10CE836309C77AAB61508CDA88BAB6219814BAF |

共享读取adapter及两薄协调脚本均另有独立Spec /Standards静态PASS，原R2与产品未改。旧33延迟失败、run01 /run02零fault、原PASS /live-file seam P2及其独立closure链均保留，不回填旧批次通过。

## 原六AC闭票与独立审查

2026-10-24 独立Spec按原六AC逐条审计为PASS /0阻断发现，独立Standards为PASS /0发现；本收据据此正式关闭14，不新增鼠标、第三故障或其他原票没有的gate。

| 原AC | 闭票依据与边界 |
| --- | --- |
| 1：退出、断连、停滞分别处理 | run03真实Suspend /Exit与native heartbeat /watchdog证据；真实Windows私有pipe销毁 /重绑回归覆盖生产worker断连、清空投影与重连，不把SCM Running当采集健康。 |
| 2：可验证恢复且日常不再UAC | 两次pinned exit→birth为2025.8427 /10019.6473ms，符合实际2 /10秒配置；两observer无service_start，desktop仅初始启动一次。四次UAC为安装 /两次injector /卸载，恢复由SCM执行。 |
| 3：UI /菜单 /基础监控响应且旧速率不可用 | 同一普通GUI线程故障期WM_NULL持续响应、基础内存值持续变化，Unavailable /null投影与生产publisher清除路径已核；菜单命令记录只证明恢复后2 /3ms回程，不声称故障期物理点击。独立审计认定原AC证据充分。 |
| 4：新会话 /新基线、不重放或负累计 | 两lane新session /sequence推进；独立聚合无旧session返回、回退 /重复或负byte行；ranking /details /私有pipe回归守住一次消费边界。退出恢复后的fresh健康窗与精确旧owner的原生STOP0链齐备；停滞例absent4201不算reclaim。 |
| 5：有界恢复、UI不阻塞且诊断完整 | 实际两次replacement /SCM时序及UI连续性，配合原退避 /稳定60秒才重置预算、failed-stop两客户端等待SCM回归；桌面 /服务 /observer /helper保留类别、尝试、原生错误和结果。 |
| 6：三种故障分别验证并关联记录 /耗时 | 退出与停滞为本轮真实服务故障；断连按已审复验计划采用真实私有OS pipe/component回归，非installed-service handle-break。两实机lane有关联日志、原生时间差及实际poll分辨率；第三60秒仅配置。 |

独立报告原件只在 `E:/RIIR/TrafficMonitor-rs-notes/`：

| 报告 | SHA256 |
| --- | --- |
| ticket14-run03-spec-closure-audit.md | 49231D39913DEA55DC98B56365555B313AB0C19D661D2E63124D5A26D8F8E348 |
| ticket14-run03-standards-closure-review.md | 3E89FC0470B692BCDD63076B94A111C77FE545314B6DA60E870B0A69C4614F18 |

Spec已独立核93项bytes /hash；Standards窄核协调 /摘要 /收据、machine logs与五份snapshot长度 /hash /LF。专属merger再核上述两报告、inventory、after及两fault报告共六项SHA和93项数量一致，并核对受控after-summary。原件raw不复制入Git。

审计与本次文档合流基点为 `e5fc149ae783d6a29e66b27f280d313cd7ef2cac`。独立两轴已核实当前14 service /transport /ETW /ownership /heartbeat /recovery /runtime及injector /observer核心与实际f457相同；controller /details /ranking差异仅46本地化文本 /格式调用，未改控制流、时序或数据算法。实际运行身份仍仅为上列f457，不声称当前全部源码完成实机发行验收。

14六框勾选、Progress resolved后计31 /48；Status /Blocked by及其他票不改。原48票依赖图扫描：active为03 /10 /15 /27，无新的未认领正常编码前沿；19 /41仍被10阻塞，不认领、不实施、不扩大已有例外。03、首版22、七天23及最终48未随本票关闭。本次merger只做docs /hash /Git差异检查，未重跑suite、编译、额外fault、native、UI、服务、系统缩放、Explorer或网络操作。
