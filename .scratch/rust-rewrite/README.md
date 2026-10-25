# TrafficMonitor Rust 重写任务索引

2026-10-13，用户认可 48 张任务的粒度和阻塞关系。本索引仅导航；每张任务的交付行为、阻塞链接和验收条件分别保存在独立文件中。

**当前执行状态：已恢复实施，35 / 56 resolved（原48张主线31 /48，另有49–55号基准补漏及用户明确授权的56日志迁移）。** 2026-10-23 用户再次要求“go on”，从下述暂停点继续；集成分支为 `codex/rust-rewrite`。本轮依原六AC完成11 /13 /37、39 /46，2026-10-24再完成38 /40正式合流及14的run03闭票，2026-10-25第一批合流后完成50/51/53，再优先完成用户明确要求的56 tracing迁移；之前held及23 /26 /27 /28 /29 /30-of-48均为过程历史。当前证据与剩余前沿见下方最终记录；不把人工试用或缺失的实机验证标完成，新启动子代理仍使用GPT-6.1 Sol。

`Status` 保留分流标签；各票的 `Progress` 记录 `pending`、`in-progress` 或 `resolved`，完成证据写在票内 `Answer`。勾选全部验收并记录证据后才可置为 `resolved`，仅代码编写完成不能解除阻塞。

2026-10-15 用户指定后续子代理使用 GPT-6 Astra；新启动的实现、合并和审查子代理均使用该模型。指定时已经运行的任务 01 实现继续完成其当前工作。

2026-10-15 后续更新：额度中断后用户要求继续，现有子代理保持 GPT-6 Astra，下一轮新建子代理改用 GPT-6.1 Sol。已存在的代理通过原任务恢复，不改变模型。

2026-10-15 用户明确允许关闭原版，以进行当前 StartAllBack 的真实任务栏验证。使用正常退出入口并保留原版数据；这项授权不包含重启 Explorer 或中断网络。

随后用户确认原版由其手动退出，本次不属于观察到的崩溃。用户另行明确允许一次从 Cloudflare 公开端点下载 1 MiB 数据以验证真实网卡计数；自动审批在该授权后仍于执行前拒绝，只有“blocked by policy”而无进一步原因。未进行下载或改道重试，任务 04 的受控真实网卡传输验收仍未完成。

后续任务 04 已于 `eff79cd` 独立验收并 resolve：使用一次限定 LAN 默认网关的四个 echo，记录物理 WLAN 原始计数、间隔和速率，并明确背景流量无法分离；结合有效零值与恢复证据完成该票条件。见 [04 最终验收](issues/04-basic-network-cpu.md)。上述外部下载被拒是保留的历史，不再表示 04 当前仍受阻。

## 当前暂停点（2026-10-15）

- 最终代码及验收提交：`dd657d9504dda658194e78cb65113991e5264222`。本次收尾的全量集成检查为 86 项通过、1 项既有专用崩溃探针 ignored、0 失败；fmt、check 和严格 Clippy 通过。此后仅记录暂停状态。
- 48 张任务中 13 张 resolved：01、02、04、05、06、07、08、17、18、30、31、45、47；03 in-progress，其余 34 张 pending。收到暂停要求后没有开启新的依赖前沿。
- [03：任务栏恢复](issues/03-taskbar-recovery.md)：用户批准三次 Explorer 重启，实际只执行一次；14144 → 29000，首次观测到新任务栏至恢复显示为 311 ms，只有一个显示窗口，菜单恢复。退出检查失败后停止其余两次。根因是已恢复的托盘错误仍污染最终退出结果；修复及真实 Win32 私有桌面 red → green 已合入，真实重测、DPI 变化和通知区宽度变化仍待完成。
- [08：可选服务](issues/08-optional-collection-service.md)：冻结包完成真实 UAC 取消、安装、SCM/ACL 核对、普通权限请求/释放、退出后空闲、启停及卸载。误取消一次卸载后重新确认成功。服务已卸载，固定 EXE 已删除，机器诊断日志保留。刷新误释放请求的后续修复另有真实本地管道回归；不要把旧冻结包冒称为最新集成构建。
- 所有实机测试进程已退出；未实际导入用户的旧历史。原始管理员验收材料在 `evidence/08-admin/`；各任务的 Answer 指向实现及集成证据。额外精确 EXE/PDB、验证包和原始现场材料保存在 `E:/RIIR/TrafficMonitor-rs-notes`。
- 恢复时先查看 03 未完成的实机验证，再按任务图推进 09、16、21 等已解除依赖的票；本轮停止在实现与局部验收阶段，22 首版验收、23 七天试用和 48 最终验收均未完成。

## 恢复实施进度（2026-10-17）

- 用户要求继续，原版由用户自行退出。两次余下的授权 Explorer 重启分别在首次观测新任务栏后 248 ms / 419 ms 恢复，退出码均为 0；用户明确暂缓真实缩放，03 仍未完成。见 [03 本轮证据](evidence/03-resume-verification.md)。
- 09 / 21 完成真实受控 IPv4 TCP、普通权限 GUI、静态 ZIP、跨构建服务更新及卸载，均经独立复核 resolved。受控端点 4 MiB / 2 MiB 与 ETW 观察相等，速率独立重算通过；固定服务已卸载，无测试进程残留，四个原版数据文件哈希未变。见 [09 / 21 实际验收](evidence/09-21-real-verification.md)。
- 当前 23 / 48 resolved；12、16、24、25、26、28、29、44 均已合入源码并完成相关独立复核/验收，44 最终证据尾部已由专属合并者核对合入。27 的 CPU 频率导入/保存重开已验证，仍保留真实空闲比较。最新 XML/PNG 合流 `6332742` 复用精确 `ef2ef99b` 的 72 项针对性 / 214 项全目标通过（2 个既有专用探针 ignored）、格式 / strict Clippy / bins 结果；最终字面量修正另有 6 项 XML red/green 和 build，见 [26 合流复核](evidence/26-merger-review.md)。首版 22、七天试用 23 及最终 48 尚未完成。
- 正在推进 10 / 11 / 12 / 14 / 15 已解除 09 阻塞的首版任务；任何新的服务安装、注销或系统显示操作仍须先协调实机时段。当前不保留服务安装以等待后续开发。
- 10 / 11 / 14 / 15 在 `439af8a` 的两轴独立审查为规范 0、规格 2 个 P2；短命进程保留和最终 Automatic / reconnect 选择栅栏已分别在 `12cf8d3` / `5d04a21` 获独立窄复核 PASS。12 规格 0，规范 P3 fixture 清理在 `88899f8` 修复并复核 PASS；已与共同基础合流并 resolved。原始发现、首个栅栏部分修复报告与最终关闭依据均完整保留于 [合流复核](evidence/10-15-merger-review.md)。10 / 11 / 14 / 15 仍保留实际 ETW/TUN、用户延后的 DPI、真实故障和登录/注销验收，维持 in-progress；25 的后续 INI 合流另见下方。
- 28 已在 `84fe476` 合入并经独立复核 resolved：真实普通权限 GPU 采样/不可用状态/原生 UI 证据保留，ticket 16 导入与当前设备选择保护已贯通；合并后 123 项通过、2 个既有探针 ignored，格式与严格 Clippy 通过。见 [28 合并复核](evidence/28-merger-review.md)；物理热插拔、真实 OS 休眠及多块同时可采样 GPU 等未测范围仍明确保留。
- 24 已在 `b03963a8` 合入并 resolved：主悬浮窗、托盘恢复、共存与保留导入已贯通，失败激活的重启重试经私有真实控制器回归修复。03 的后续 smoke 脚本及实测证据在 `593b2154` 合入，仅补充稳定初始几何观察，03 仍 in-progress。未执行新的系统 DPI、Explorer、SCM 或用户数据操作。
- 29 已在 `ae34f3c7` 合入并 resolved：普通权限 PDH 磁盘采样、稳定硬件身份选择、七项目原生显示、保存重开及保留导入已贯通。实机受控活动、不可用设备、应用重启及独立审查/合并检查材料见 [29 合并复核](evidence/29-merger-review.md)。设备变化 fixture、真实查询 reset/采样间隙验证逻辑恢复；物理热插拔、实际 OS 休眠/恢复及系统重启仍未实测。
- 25 已在 `0849ad2` 合入并 resolved：原 INI/BMP、mask、四项共享指标、持久化 / 保留导入及失败恢复完成；实际单屏 144 DPI 渲染 / 切换 / 重启与两轴 0 发现报告见 [25 合流复核](evidence/25-merger-review.md)。26 已认领等待专属实现者；XML/PNG、真实系统 DPI 过渡、多屏与七天试用均未提前宣称通过。冻结的服务验证包仍为 `33f7997d`，不因本次皮肤合流改变。
- 44 已在 `f694e17` 合入源码，仍为 in-progress：原规格 P2 尺寸 / 规范 P3 字体所有权修正获各自窄复核 PASS；最终私有全目标 207 项通过、2 个既有 ignored，严格 Clippy / fmt 通过，合流无冲突。旧 `17a2dbe` 实机提示检查失败与未执行的固定 / 深色 / 右键步骤均保留，修正 fixture 未实际运行，见 [44 合流复核](evidence/44-merger-review.md)。本次不增加 resolved 数量。
- 26 已在 `6332742` 合入并 resolved：原 XML/PNG、不可用项保留、alpha/FILL/mask、选择 / 覆盖保存均有公共 / 私有原生回归；16 个 96/144-DPI 参考帧和一次当前 144-DPI 被动实际合成保留独立产物身份，见 [26 合流复核](evidence/26-merger-review.md)。真实 OS DPI 过渡、多屏及七天试用仍未宣称通过。26 合流时已认领前沿为 03 / 10 / 11 / 14 / 15 / 27 / 44；26 完成未单独解除新的未认领 pending 票。
- 44 后续第二次实测保留固定 / 取消、保存浅深色及右键通过，但 tooltip 下缘超出物理屏幕，完整提示共存仍未通过。两轴各 0 发现的 edge 源修正已在 `f5df723` 合流，全目标 224 项通过、2 个既有 ignored，严格 Clippy / fmt 通过；旧 raw 乐观判定已用单独 qualification 明确限定，未覆盖改写。见 [edge 修正合流](evidence/44-ranking/tip-edge-fix.md)。修正源码新的窄实际验收尚待协调，44 仍 in-progress，合计 22 / 48 不变。
- 44 最终当前144DPI的 v3 hover-only 窄实测已由用户另行批准并只执行一次；2.0678729秒输入，tooltip完整处于work/物理屏内，popup旁移且footer完整，协调器独立读报告/查看两张PNG接受。指针/线程上下文恢复、正常Exit0、PID消失通过；旧v2裁切raw原样保留。公共/私有96/144与小工作区布局、保留导入、v2有效交互和v3修正边缘结果逐项覆盖44，现 resolved，合计23/48；见 [最终验收映射](evidence/44-ranking/final-acceptance.md)。未改真实系统DPI/主题或测试真实进程采集，不将私有DPI消息冒称OS过渡；此后仅docs/evidence收尾。
- 44 docs/evidence 尾部已在 `8cad112` 合入并保留 03/11 工具 `4421e6d`，无源码变化或重建。48 票图核对：当前已认领前沿为 03 / 10 / 11 / 14 / 15 / 27，无新增未认领可执行 pending 票；其他实机缺口、首版 / 七天 / 最终验收仍按各票记录。
- 2026-10-17 用户明确授权一项实施开工例外：可基于已经实现并审查的 11，先继续 13 / 37 / 38 / 46 的编码，先开 13。此授权仅限这些后续票的实现开工，不修改任何 `Blocked by` 链接，不 resolve 11，不将父票、人工实测或交付验收视为完成；子票正式 closure 仍须满足相关未完成人工条件和其自身全部验收。其余票仍按原依赖规则，当前 resolved 保持 23 / 48。03/11 下一轮实际系统缩放由根在更新验证包准备好后另行协调；27 空闲比较仍等待用户通知。
- 2026-10-17 当前编码前沿为 13：仅认领 / 计划提交 `935bae2bb9b8fd0bb37a91128b2294314d7662e9` 已由专属合并者合入共享 tracker，13 为 in-progress；未合入该实现分支此后的功能提交。11 的 `Blocked by`、各票未完成验收及 23 / 48 保持不变。03 / 10 / 11 / 14 / 15 / 27 的原人工缺口仍按票内记录，不因先行编码关闭；本次仅文档合流，无 build / test / native / GUI 操作。
- 2026-10-17 当前 03/11 实际 DPI 缺口更新：用户已愿意配合系统缩放，两次授权尝试都因 observer pre-READY 条件失败而未进入真实缩放，故旧“用户延期”记录属于历史，不再表示当前原因。第二次 child1002 gate 已通过，随后任务栏内存不可用 / 主窗采样中而失败；原 raw 不改。完整 pre-READY 工具 `23609f7d` 已两轴 PASS 0 合入，等待根另协调更新包的实际执行；[合流限定](evidence/03-dpi-preready-merger.md)保留九例私有结果及旧冻结来源。03 / 11 / 27 不 resolve，23 / 48、13 编码例外和认领不变；27 空闲通知等待不扩展到 DPI 协调。本次无 build / native / 现桌面操作。

## 本轮收尾与暂停边界（2026-10-17）

- 用户要求本轮收尾后暂停。第三次 DPI 尝试已真实 READY，三次数值匹配 / 411 次 DPI144 观察通过；没有120DPI或PNG。用户报告进入 custom scaling 后普通百分比下拉灰显并要求注销，确认仍150%；根要求不注销。当前实际03/11过渡待用户解决该系统状态并新协调，不是新的 app 故障或用户延期。前两次 pre-READY 失败不改写，上一条“待修复后执行”状态已被本次 READY 结果更新。见[第三次脱敏摘要](evidence/03-11-dpi-third-attempt.md)及[22份原始记录核对](evidence/03-11-dpi-third-attempt-merger.md)。60秒计划门槛与实际 READY 后102.1230281秒 WM_CLOSE 分开记录，取消退出1不算过渡验收，清理0 owned / restore和原文件、Run比较保留。
- 本轮下一步仅为13当前实现的独立审查通过后的另一次合流；此处尚未合入功能提交，也不提前关闭13。该收尾后暂停，不开启新票。37 / 38 / 46仍pending，既有11后续编码例外不等于本轮继续开工指令；03 / 11 / 13 / 27状态、未完成框及23 / 48不变。
- 恢复时先读取本轮13最终审查 / 合流记录和各票现状。CPU空闲比较必须等用户通知，不得自主采样；真实DPI须用户自行解决custom scaling条件后新协调。保留冻结双EXE源4421与observer23609f7的混合包身份，不用当前文档HEAD冒称新构建。本次仅docs，没有测试、build、native或实机操作。

## 再次恢复实施过程（2026-10-23）

- 用户要求继续剩余任务；上述 2026-10-17 暂停及当时未合入 13 的记录保留为历史。专属合并者已从 clean `2d42ae9dfa1c5802f04570dd29d4aee2c7f28c1a` fast-forward 合入 13 最终提交 `3897b0b84e03537f95de5e848bb774138409ac53`。生产源码 / Cargo 与已测试 `c2f1c74` 完全相同，测试仅两条 SAFETY 注释变化；提交内原始日志合计 237 passed / 0 failed / 3 existing ignored，两轴审查及唯一 P3 closure 已核对，9 个归档 / EXE / PDB 的大小与 SHA256 全部匹配。合入后 fmt / diff check 通过，未重复 build / suite，见 [13 合流复核](evidence/13-merger-review.md)。
- 13 代码已合入，Progress 仍为 in-progress；11 / 13 的人工及实际交付验收未完成，所有 `Blocked by` 和 23 / 48 resolved 保持不变。37 已按既有用户明确例外认领编码：专属合并者仅合 `f0ae20dd223b5237a5981f824b890024caae9eee` 的37票状态 / 授权说明，确认其parent为 `49d10640` 且无其他文件变化，没有合作者后续功能代码；38 / 46仍pending。当前优先03 / 11修复后的新包实际复测，37在独立工作树推进；用户本轮要求继续，不再按旧收尾记录暂停。13合流及37认领均不关闭11，也未使39解除依赖。
- 2026-10-23 普通缩放下拉已恢复可选。根用新源码 `d066c5e5` / BuildID `0.1.0-d066c5e5aea9-1792810720730` 冻结双 EXE 后，在真实 READY 下由用户切到 125%：同一详情 HWND 到 120 DPI，任务栏随后在 `src/desktop.rs:880` 发生 `RefCell already borrowed`，91 ms 后记录 cannot-unwind，Windows Application Error 为 `0xC0000409`；observer 自身失败文本是持续超过 1 秒的 clipped / overlapped，未据此推定首因。没有双窗口 120 DPI 稳定基线、PNG 或完整 120→144 验收，03 / 11 / 13 保持未完成。用户已恢复 150%，事后实际 DPI144、0 owned、原 HWND 消失、按钮边界和数据 / Run 均恢复核对；见 [本次失败及恢复证据](evidence/03-11-dpi-d066c5e5-failure.md)。旧三次尝试和本次raw原样保留；用户可继续使用电脑，CPU不再测，没有自动重试 / 修系统 / 重启Explorer。
- 2026-10-23 用户明确允许性能观察后，根使用既有冻结测试 EXE 执行一次 quiet 窗口，无编译 / GUI / 主动加负载 / 重试。频率有效 2.431368474865095 GHz，5 个 CPU 对照样本为 6.997996513640093%–19.98634829578323%，未达到预声明全部 ≤10% 门槛，结论 `pending-not-idle-or-invalid`。正常 Exit0 / PID 消失；27 仍 in-progress，最后一项验收不勾，23 / 48 不变，后续空闲比较须再协调。原始 provider 时间 / kind 与外部 UTC 包络分别保留，见 [27 本次限定记录](evidence/27-frequency/quiet-20261023-once.md)。
- 独立离线报告已从匹配PDB的主线程保存栈确认 `WM_TIMER → SetWindowPos → nested TaskbarCreated → reconcile_taskbar` 的同一借用重入链。两dump均无ExceptionStream，CDB显示 `ExceptionAddress=0 / ExceptionCode=80000003` 不能当最终 `0xC0000409` 上下文；事件发送者 / Explorer是否重启仍不据此推断。报告与inventory的外部指针、哈希和证据边界已补入 [DPI失败记录](evidence/03-11-dpi-d066c5e5-failure.md)，未重复dump分析或执行新实机动作。
- 重入修复候选 `1216818cd928c51ff3401504d3e48cd8005a7cad` 的最终文档提交 `f00240b59b4832c82dfc86c3a9d68825846b08df` 已由专属合并者ff-only合入。生产仅将TaskbarCreated的立即reconcile交还既有250ms timer；真实私有跨线程回调red→green、65 suites合计238 passed / 0 failed / 3 existing ignored、两轴各0发现及10份原始材料size/hash已核，两个测试冻结blob与候选一致，合入后fmt / diff check通过。旧真实crash及第二次私有production-hook诊断停滞记录保留，不据此声称所有原因已解决。根已构建修复后源码121的新包 `manual-dpi-tools-1216818c-20261023` / BuildID `0.1.0-1216818cd928-1792812223511`，本条记录时尚未launch，正在独立核包并另协调用户；等待新包真实DPI复测及独立像素验收。见 [修复与合流证据](evidence/03-dpi-reentrancy.md)。03 / 11 / 13 / 37不resolve，23 / 48不变；本次合流未重复suite / build / native / 系统 / CPU操作。
- 随后同日121新包实际运行得到部分通过：详情同HWND659268完成120→144，返回144后的原生观察跨度34586ms，manual_end passed及最小尺寸 / 字体 / 排序滚动 / 保存重建通过；180秒observer smoke通过，但在返回144前已结束，只覆盖144→120。单次独立capture被拒是协调器默认JSON DateTime转argv丢出生时间小数，实际image / lifetime / hash未变；没有重试或成对120/144 capture帧，不能归为产品身份缺陷。observer自带taskbar.png保留，未独立视读，不能替补指定像素验收。三原handle均exit0，用户恢复150后实际144 / owned0 / Run及数据不变；宿主与buttons右边界同时2157→2193，当前二者相等且日志detach=Ok(Restored)，只证明当前宿主上的退出恢复，不声称绝对旧边界一致或猜原因。28 raw hashes已核，见 [121部分实测](evidence/03-11-dpi-1216818c-partial.md)。当前代码修复 / 原生部分通过，视觉及完整pair待补；协调器正做DateKind String参数红绿修正，未来220秒observer / 240秒details尚未launch，03 / 11 / 13及23 / 48不变。
- DPI进程全部结束、代理build/native暂停后，根经本次协调先settle10秒再做一次新的quiet窗口；Rust有效2.769492480394814GHz，5个CPU样本3.13059665843769%–21.766759798725367%，仍未全部≤10%，exit0，不追加重试，不算idle通过。见 [27 DPI后限定记录](evidence/27-frequency/quiet-after-dpi-20261023.md)；旧raw不改，27仍in-progress，最后框及23 / 48不变。用户已恢复150且告知可继续操作，本次记证不执行任何新桌面 / CPU动作。

## 本轮最终验收与前沿（截至2026-10-24）

- 独立[原六AC闭票审计](evidence/11-13-37-closure-audit.md)已落盘，专属merger依 **11 → 13 → 37** 完成该阶段26张；随后39 /46 /38 /40及[14 run03原六AC](evidence/14-run03-native-recovery.md#原六ac闭票与独立审查)复核完成，当前 **31 / 48 resolved**。Status仍canonical ready-for-agent，原Blocked by不改；03、23及48不自动完成，没有给票文新增current GUI真实ETW、七天或本轮重复全部可见End的门槛。
- [v2实际DPI及像素](evidence/03-11-dpi-1216818c-v2-final.md)：源码121 / 原详情PID4060 HWND264102和任务栏PID2820 HWND528842完成120→144，capture前双144稳定43.8354475秒；四actual argv保留7位birth，四PNG由根两次独立视读接受。39 raw哈希、923详情观察 / 返回144后134211ms、原handle均exit0 / owned0 / Run及数据未变已核。当前宿主parent/buttons.right2193相等，原绝对基线不全等仍保留，不能泛称exact旧几何恢复。11剩余DPI / 保存重建条件因此补齐；03通知区宽度等本票条件仍未齐。
- 37最终 `a82ca1e0a814bc79d1d9c6aa0eed3e05dd0ab687` 已ff-only合入，生产 / 测试 / Cargo / examples / build与受测审查 `7c2d4a0` 相同。8 EXE/PDB / 10 blobs / 18 raw / 2报告核对，默认全目标244/0/5、相同源码显式native2/0、两轴0发现，合流fmt / 工作树diff check通过，见[37合流复核](evidence/37-merger-review.md)。脱敏日志17份CRLF工作副本与Git LF的规范化差异已明确，不冒称原始SHA相同。37原AC依private UI / 受控离线native证据完成，不把121真实PNG冒称37新增列的当前桌面系统DPI / 像素；整体48仍待。
- 48票当前扫描：in-progress为 **03 / 10 / 15 / 19 / 20 / 27 / 41**；14依run03及独立原六AC审计正式闭票，31 /48。19 /20 /41依下述用户开工例外仅先编码，19 /41仍blocked10、20仍blocked19；其余未认领pending暂无依赖全部完成的正常编码前沿，22 /23 /48仍按原阻塞 /人工条件。所有Status /Blocked by不变，本次不认领新票、不扩大例外。10原六AC审计后仅真实TUN同传输provenance待补，其余五项勾选；不另加当前GUI /网卡切换 /七天门槛。14旧零fault、guard错误及余时不足仍按历史保留，不改成native heartbeat故障。
- 46已按原host及已确认规格完成统一语言选择、明确下次启动生效，保留immutable active locale。实际1032 English词条 / 中文fallback、custom labels和16 retained-language导入保护核准，不把原18文件 / 17tag当成全部支持。已吸收38 / 39的实际进程 / 操作 / 归属地文案，原六AC齐备后闭票，详见[46票](issues/46-interface-localization.md)。
- 38最终 `f1d47d91dc75cb17254b769e7df5317d5eba7c8d` 已ff-only合入，runtime / tests / Cargo / build / examples与受测审查 `794318a9816535313649d27d4f7763ad89ded376` 相同。15源码blobs、29 raw及Git LF身份、2静态EXE/PDB已核；72 suites **252/0/6**、strict Clippy / bins+manual编译及fmt通过，原Spec P2经desktop replace回归及两轴closure关闭。AC1/3/5完成，AC2/4/6等待具体可见Shell文件选择 / 属性 / 普通权限流程，38仍in-progress、不增加26 / 48。旧首轮DPI断言 / 中间Clippy失败及10份Cargo日志EOF空白提示原样保留；仅源码 / MD / JSON范围diff check通过，不称whole-patch无警告。静态manual包未launch，本次没有新suite / build / native / Shell / 进程 / 服务 / CPU动作，见[38合流复核](evidence/38-merger-review.md)及[具体MANUAL](evidence/38-process-actions/MANUAL.md)。
- 随后首次可见38 run已执行一次并失败于Properties：用户看到“桌面 / 此项目的属性未知”；Locate仅requested/dispatched、无独立Explorer选中确认。ShellExecuteExW BOOL / binding Ok(())产生Dispatched不等于属性已显示，没有观测native HRESULT / S_OK / 数值hInstApp，不猜内部根因。没有取消或结束阶段，0 terminate请求，helper/A/B原handle均Exit0、observer exit0；首次created-before-show visibility race与同实例随后可见分别保留。19组原件/副本hash及15冻结blob已核，见[失败清理摘要](evidence/38-visible-failed-run-01.md) / [脱敏清单](evidence/38-process-actions/visible-failed-run-01-inventory.json)。38仍in-progress，AC2/4/6未通过，26 / 48不变；下一步先离线诊断 / 不可见red seam再新协调。旧“静态未launch”为合流当时历史，本次记证无runtime / 测试 / GUI动作，也不合39代码。
- 39最终 `f45721c03ebbdf2bc37b77941542f83aac3b9196` 从clean38937bb已ff-only合入，runtime等于ed055 / src树54c810a，原六AC及父13完成后正式resolve，当前27 / 48。9a完整75 suites270/0/7，唯一P3后ed055仅私有xdb helper收敛、17+1窄验证 / 对应Clippy-build及两轴closure PASS；两轮8归档EXE/PDB / 独立BuildID已核，24必要raw身份已记录，双库前后identity原记录一致、没有重新查库。合流fmt / diff通过，无重复全gate / native / UI / 数据库 / 网络 / 服务操作，见[39合流复核](evidence/39-merger-review.md)。38真实失败及其他票未完成条件保留；40仅解除依赖、本次未启动其实现，46可按已合39 pane吸收字符串。
- 38对照准备原5072两轴PASS后，Spec新增路径字面P2；b44仅改历史backslash字面，两轴closure通过，旧包 / 原PASS / addendum均保留。新授权b44 run01仅一次baseline：perform 60ms后BOOL/dispatched，用户报告无可见窗口（后来澄清包括主窗口，b44本来隐藏console / 不建details主窗，事前预期未讲清），没有census / 截图；原Desktop确切错误未复现，Properties未过、variant未放行。约57.405秒显式finish，原handle Exit0，EXE / target hash不变。10材料原件 / 副本及两包静态身份已核，见[b44限定记录](evidence/38-properties-b44-baseline-run01.md)。不合debug/runtime，不据上下文差异猜根因或把缺主窗记为产品启动故障，38in-progress / 27-of-48不变。
- 10 /14固定source f457的[78项静态准备 / null边界及历史时点](evidence/10-14-reacceptance-preparation-f457.md)保留；[最终批次与原六AC核对](evidence/10-14-f457-final-batch.md)确认新增UDP4 / TCP6各一次strict12样本PASS / exit0 / stop Idle / disconnect0，结合旧33 TCP4 / UDP6构成四组合真实strict覆盖。仅安装 / 卸载两UAC、0fault；Interrupted空public projection被协调guard误判且observer余65.215秒不足90秒，正常停止，未证明native heartbeat故障。11PID gone / SCM1060 / 固定目录gone / legacy4 Run4不变，Rust仅采集偏好false和正常退出，不称全settings字节相同。10剩TUN provenance、14新SCM时序 / orphan仍未验；R2纯数据34case / 双closure0只备下一轮不给运行权。旧failed raw与准备时未授权历史不改。
- 46最终 `a2f086e2c015a1e964a0da724b409411ddd8f382` 已ff-only合入，受测runtime `1420c4a` 的187个源码 / tests / Cargo / build / help资源对象逐一相同，冻结receipt SHA577288BF…BB6E1E9及15原材料核准。77个outer harness **280/0/7**，两轴P2/P3窄closure0，Host Replace真实重开红绿及DPI fixture专属线程清理修正均保留原链；合流fmt / diff通过，未因docs重跑gate / native / UI / 服务。原六AC齐备、父11 / 24完成，正式resolve46 / 28-of-48，见[46合流复核](evidence/46-merger-review.md)。40可吸稳定helper，38 Properties失败与10 / 14及其他人工缺口保持，worktree暂留不清理。
- 38 final `0ab133489518dc17b76f07c95fb8bec0cad71d54` 已从clean9e658859 ff-only合入，runtime `fc49b23` 的226个非scratch对象逐一相同；不合407行debug GUI host。12交付raw / 两正式review PASS0 / 17组真实GUI原件对均核，6项非UI窄验证及最终strict Clippy / bins / fmt成功；合流fmt / diff通过，不重全gate / native / UI。真实同A36924 / worker38120的Locate正确→baseline确切Desktop错误→单PIDL control正确EXE属性有用户见证，151.911秒正常结束、A/B EOF0 / helper0、无deadlineIncomplete；旧native own-child End / Cancel / birth / history和private denial已覆盖其余原AC，不冒称本bcc GUI做过End。38正式resolved /29-of-48，见[合流闭票](evidence/38-properties-merger-review.md)。原失败 / 路径P2 / b44主窗澄清及单session固定顺序 / cache边界保留，不宣称通用OS根因或所有lpFile不合法；40后续仍由根另行合流。
- 40 final `4389925fb4979a1e29395381d02887919132f684` 已ff-only合正式root7a79786，190最终对象对c15唯一差异为继承已审fc49 native.rs；三项独立P2经两轴closure0、c15 **80目标297/0/7**、fmt / strict Clippy通过。原Direct两official各一次connect timeout / exit1 / 无文件保留；另显式现有无auth HTTP loopback代理、同两official各一次无mirror / retry，47.2065秒exit0，两族Updated / 可读，实际v4 11122642B SHA27ECBA8C…2FCACE1、v6 37277813B SHA939F6B46…7506ED已亲核。仅两official实际路径，不称其他七源可达 / Direct成功 / 上游永久最新；大DB仅外部，无新网络动作。原六AC / 父39核齐后resolve40 /30-of-48，见[40合流闭票及组合门禁](evidence/40-merger-review.md)。根在精确4389925的唯一38+40组合fmt / locked offline strict Clippy / all-target serial test已全部exit0，merger独立重汇80 outer harness /298 passed /0failed /7ignored、testlog SHA C87163BE…9EA73D一致。后续仅scratch docs，non-scratch全树保持受测对象，不重跑。工作树暂留，10 /14等未闭。
- 此前DPI正常清理已结束，当时没有系统实测 / 性能窗口并继续普通代码实施；后续10 / 14新授权批次见本节最新记录。38未来真实可见Shell验收须先准备具体fixture再由根协调；39已获根允许只读 `D:/TrafficMonitor/plugins` 的两份原xdb，不下载数据库。37已闭，不再因本次认领改其代码。原三次尝试、d066实际crash、私有diagnostic停滞、121partial / DateTime参数错误与两次CPU门槛未达全部保留；本次仅claim / docs，没有suite / build / native / 当前桌面 / CPU操作。

## 范围与阅读依据

2026-10-24开工例外扩展：用户明确答复“允许，按此规则先从19开始”。此后仅当父票代码已实现且通过独立Spec /Standards双审时，可先推进后续票编码；正式闭票仍须原Blocked by及本票验收全部满足，不替代实测、不减少条件。本次先认领19进程历史流量到独立工作树，10实际TUN仍未完，31/48保持。该授权扩展此前仅13 /37 /38 /46的开工例外；未据此改变任何Blocked by或将父票视为resolved。

19已经开始后台累计 /自然日 /私有原生UI的行为红绿实施；随后按同一许可认领独立41。41先核官方API及现实现：owned-first，外部会话仅可只读消费，能力不足明确不可用，保持14已验owned健康保证，不新增未验证速率展示模式。实际外部session共存验收仍须以后协调，当前仅编码。19 /41均保持in-progress，未关闭10或改变31/48；38已完成的修正工作树随19新工作树启用后归档。

19代码随后已完成双审 /退出修复closure及995精确源码81目标308/0/7全gate，代码合流cad6bf7、正式19仍未闭。依同一用户例外，12已闭且19父代码已审，现认领20插件设置 /历史导入到新独立工作树；基准v1–4支持及缺日期锚点的旧格式均先按源码取证，未执行用户数据导入。19 /20 /41代码进度不替代原依赖与实测，31/48不变。

19代码final `c1383dcfb83a40096ffd28577c5a0d46116de194` 已从clean7788c2e ff-only合入；1,066个tracked非Markdown对象与受测995逐项相同，src /tests /Cargo身份及manifest /6份原审查研究材料hash核准。原独立两轴PASS、退出活性P2及真实blocked-management RED→GREEN /两轴closure0链完整保留；root对995的唯一全门禁为fmt /strict all-target Clippy /81 outer harness、308 passed /0failed /7ignored，merger已重汇原log SHA3182D304…A81275。ff后仅fmt /Git diff检查，无新build /suite /native /UI /服务 /网络，见[19代码合流复核](evidence/19-merger-review.md)。本次仅代码合流，19仍in-progress /六AC未勾 /Blocked by10、11不改，10实际TUN及31/48不变；41候选仍独立审查、未合代码，20及其他票不认领。

41代码final `bcb4cd129bb52c4688471709dccb0e113152a763` 随后从clean05eb250 ff-only合入；1,067个tracked非Markdown对象等于双审cf7f3a3，两轴PASS0、冻结manifest /EXE /PDB /patch身份已核。root唯一全gate的fmt /strict Clippy /tests均0，merger发现stdout /stderr交错使旧summary漏计network_details5项，原summary不覆盖，另存correction；独立重汇为 **81 harness /321 passed /0failed /7ignored**，raw SHA1F31BC41…E795AB5不变。ff后仅fmt /Git核对，无新build /suite /native /UAC，见[41代码合流复核](evidence/41-merger-review.md)。41仍in-progress /六AC未勾 /Blocked by10不变，实际外部ETW共存未执行，31/48不增；20在独立树实施、功能未合，42未在本次认领。后续构建按用户偏好回E盘，旧C产物未删除搬移。

20代码final `839de1495346129596c039c075302f97027bd01c` 已从clean c189708 ff-only合入；1,075个tracked非Markdown对象与受审 /受测9fbbc94完全相同，Spec定时器 /本地化两P2及Standards后台I/O判断P2均有独立closure，必要验证补充PASS0。root在精确839的唯一完整fmt /strict all-target Clippy /tests均exit0，merger独立按FIFO重汇stdout /stderr交错原log为 **84 outer harness /336 passed /0failed /7ignored**，announced343一致、raw SHA6EB2CB0C…3F35556。原ERROR_BUSY清理失败 /条件probe未复现 /单次必要补齐及本次独立全gate分别保留，不宣称已查明或修复cleanup根因；9测试EXE仅当次mutable cache指纹，不冒称冻结交付。ff后只fmt /Git /hash核对，未重suite /build /native /UI /SCM /用户资料导入，见[20代码合流复核](evidence/20-merger-review.md)。20仍in-progress /六AC未勾 /Blocked by12、19不变；19 /10实际TUN及31/48不变，32 /42独立claim和TUN工具未在本次合流，不新增前沿。

33 docs-only readiness final `11212a133a59702e23f2ef30c83fc858467e979e` 已从clean d694750 ff-only合入，仅两MD45行、独立Spec /Standards均PASS0。四关键blob及1,075非MD摘要C2233D8C…F5E19D55与20受测9f相同，复用既有84 harness /336 passed /0failed /7ignored及taskbar15 /desktop_exit8，不为纯文档重build /suite /native。PASS只接受已有classic接缝的就绪性，**未验证任何Native Windows10 build或真实数据 /布局 /≤5s恢复**；33仍in-progress /六AC未勾 /Blocked by03、05不变，03未闭、31/49（原主线31/48）不增。source-map /audit /两报告及raw哈希核对、合流限定见[33就绪性合流](evidence/33-merger-review.md)。本次仅Git /hash /空白检查，无当前机器枚举或系统动作；32 /42 /10工具未合，34仍pending待根后续认领。

32代码final `de2607ebf6a8a22c9a2f27afd11d79c996a418ff` 已从clean59791b3 ff-only合入，1,083非MD摘要7F67898A…88AE7F4A4与受审 /受测2a0a918相同；原Spec三P2经真实pixel/import RED→GREEN及独立两轴closure PASS0关闭，原Standards0、73+1及颜色顺序研究更正/原件均保留。根唯一精确de完整fmt /strict Clippy /tests均0，merger独立FIFO重汇 **88 harness /356 passed /0failed /7ignored**，announced363、raw SHAACAE79C0…39E90EE4一致；合后仅fmt /Gitdiff /hash，无重复build /suite /native。33 classic资源逻辑/API边界保留，但32已改font/paint/measure，不再声称旧四blob相同或Actual Native10已验。32仍in-progress /六AC未勾 /Blocked by03、05，03通知宽度及新实际SAB /DPI /theme恢复视觉未验；49pending待根另claim，31/49（原主线31/48）不增。见[32代码合流限定](evidence/32-merger-review.md)；10工具 /42 /34 probe未合，无用户数据或缓存清理动作。

10 TUN源证据工具final `6391a8022973eed047bbf869a247716a68bbc594` 已从clean19f55bd ff-only合入，1,086非MD对象等组合234e、摘要872B380E…42A62E6E；七个10 blob逐项等双轴closure4d81，owner实际projection/selected ETW-ready再Arm及bounded4097两P2的原RED→GREEN/closure保留。根唯一精确6391完整fmt /strict Clippy /tests均0，merger独立FIFO重汇 **90 harness /367 passed /0failed /7ignored**，announced374、raw SHA77954A91…0197DEC6一致。234e静态六物 /六日志 /manifest hash及App-service唯一embedded BuildID已核，helper只按同源EXE/PDB身份；静态包不冒称rootgate受测EXE /CompileVersion或真实TUN通过，旧805 /17cf不覆盖。见[10工具代码准备合流](evidence/10-tun-source-evidence-merger.md)。10 AC3真实TUN完全未运行、仍未勾，其余五项不改，19 /20等依赖与31/49不闭；32组合功能已测不补33 /34真实OS或SAB视觉，42 /34 probe /49代码未合。ff后仅fmt /Gitdiff /hash，无新build /suite /machine /network /SCM /UAC或缓存清理。

2026-10-24后续14 run02已结束：用户新配合后仅实际安装 /卸载两次UAC，0 fault；活动JSONL的ReadLines共享模式错误使协调前置停止。GUI /observer正常exit0，SCM1060 /5记录PID gone /旧文件和Run不变；14仍未完、30/48不变。见[失败及清理](evidence/14-run02-live-read-failure.md)。原R2补充双审PASS作为历史保留，活动文件边界另记新P2；先修正外部snapshot adapter再独立双审，不回填产品失败或恢复通过。

该snapshot adapter随后已完成自有Windows writer红绿及独立Spec /Standards各0发现，见同记录末节。只修外部验证读取，未改产品 /R2健康标准；本轮清理后没有再安装或注入故障，下一批次仍需新的用户时段。

2026-10-24收尾：38 /40合并源码的唯一组合门禁为80目标、298 passed /0 failed /7 existing ignored，fmt及strict Clippy通过；完成数30 /48。39 /46 /40实现工作树及38诊断工作树已由应用归档，冻结材料保存在外部notes；当前38修正工作树暂留。14下一轮最小补充已获独立Spec /Standards各0发现，见[准备指针](evidence/10-14-f457-final-batch.md#下一轮14最小复验准备)，未执行或取得新的UAC时段。03 /10 /14 /15 /27及首版 /七天 /最终验收的缺口保持。

同日此后14 run03另获四次UAC配合并已完成：真实Suspend12520→34476 /Exit34476→31840，原生exit→birth为2025.8427 /10019.6473ms；Exit有311 direct orphan witnesses及精确dead owner /GUID的native STOP0完整链，Suspend absent4201不冒称reclaim。postexit NativeHealthy /Ready true、span92689ms；UI跨故障probe0失败，菜单命令仅恢复后回程。两observer无service_start，恢复未新增UAC；第三60秒仅配置。12PIDgone /SCM1060 /固定目录gone /全部原handle0，legacy4 /Run4及四设置JSON相同，host历史变化不回滚。新独立Spec /Standards PASS0、逐项原六AC与冻结93项inventory见[14闭票收据](evidence/14-run03-native-recovery.md)，正式31 /48；前述未执行 /零fault /30张均为当时历史，旧raw /P2 /原PASS保留。实机身份仍f457，当前14核心及本地化差异范围已审，不称全部当前源码实机；本次只docs /hash /Git检查，不重跑suite /build /native /UI /服务 /网络。

- [已确认重写规格](spec.md)是目标和验收依据；实现遵循[领域术语](../../GLOSSARY.md)及规格引用的现行 ADR，ADR 0004 已由 ADR 0007 替代。
- 全部 Rust、统一原生 Win32 界面加权限采集服务。普通权限 Lite 基础功能不依赖服务安装；完整进程监控才使用可选服务。
- 原版基准为 TrafficMonitor Lite 提交 `930f17533d6098989ebad62f210aa97d75ef174b`，进程监控参考提交 `45e192bad3ee275c5986f3a3194b2a8230a226a8`。
- 用户数据独立保存，导入不修改原文件；后续实现某项功能时应应用此前保留的相关导入设置。旧皮肤兼容保留，旧插件 ABI 和 C++ 组件复用不在范围内。
- 每张功能任务同时负责相关设置、可用/失败状态及关键诊断事件；不另开纯界面、纯采集或纯存储的水平分层任务。数据语义、恢复及导入等重要行为按票中条件验证，不要求为简单可逆改动机械增加测试。
- 01–22 为首个可试用版本，23 为人工 7 天试用，24–47 为后续功能，48 为最终验收。阶段是交付优先级，不额外增加未列出的依赖。
- 系统环境与人工试用以实际记录为准。缺少环境或观察时明确标记未验证，不把自动测试替代真实日常试用。

## 使用任务

先阅读任务正文及其阻塞任务。只有阻塞任务的验收已经完成，才进入可执行前沿；编号顺序保证阻塞项在前，但不要求顺序执行所有无关任务。

依赖图的起点为 [01：普通权限桌面程序](issues/01-desktop-basic-monitor.md)，各票执行进度以正文 `Progress` 和验证记录为准。48 张任务标为 `ready-for-agent`；[23：连续 7 天日常试用](issues/23-seven-day-daily-trial.md)标为 `ready-for-human`。

## 实施与测试边界

用户已认可规格中的任务栏显示、基础监控、进程监控、用户数据和桌面界面的对外接口，以及各票验收条件。TDD 沿这些已确认的边界观察用户可见行为；不把内部实现方法、调用次数或私有状态当作测试契约。每个实现工作树先从集成分支创建，按行为逐项 red → green，并在交付前合并最新集成分支。合并代理在集成分支上复核后合并。参考基线为初始提交 `6d2e1bd`，最终代码审查比较该基线到集成分支。

## 任务导航

| 任务 | Blocked by | Status |
| --- | --- | --- |
| [01：普通权限桌面程序](issues/01-desktop-basic-monitor.md) | 无 | ready-for-agent |
| [02：StartAllBack 任务栏嵌入](issues/02-startallback-embedding.md) | 01 | ready-for-agent |
| [03：任务栏持续显示与恢复](issues/03-taskbar-recovery.md) | 02 | ready-for-agent |
| [04：基础网速与 CPU 监控](issues/04-basic-network-cpu.md) | 01 | ready-for-agent |
| [05：基础显示设置与保存](issues/05-basic-display-settings.md) | 02、04 | ready-for-agent |
| [06：运行日志与调试入口](issues/06-runtime-diagnostics.md) | 01 | ready-for-agent |
| [07：崩溃材料与构建关联](issues/07-crash-artifacts.md) | 06 | ready-for-agent |
| [08：可选采集服务安装与启停](issues/08-optional-collection-service.md) | 01、06 | ready-for-agent |
| [09：进程 TCP 流量贯通](issues/09-process-tcp-monitoring.md) | 08 | ready-for-agent |
| [10：UDP、IPv6 与网络归属](issues/10-udp-ipv6-network-attribution.md) | 04、09 | ready-for-agent |
| [11：实时进程详情表](issues/11-realtime-process-details.md) | 09 | ready-for-agent |
| [12：任务栏进程显示与排行](issues/12-process-taskbar-ranking.md) | 02、09 | ready-for-agent |
| [13：进程连接详情](issues/13-process-connection-details.md) | 11 | ready-for-agent |
| [14：采集故障自动恢复](issues/14-collection-service-recovery.md) | 09 | ready-for-agent |
| [15：登录自启与采集生命周期](issues/15-login-and-session-lifecycle.md) | 09 | ready-for-agent |
| [16：原版配置导入](issues/16-import-host-settings.md) | 05 | ready-for-agent |
| [17：宿主历史流量记录](issues/17-host-traffic-history.md) | 04 | ready-for-agent |
| [18：宿主历史流量导入](issues/18-import-host-traffic-history.md) | 17 | ready-for-agent |
| [19：进程历史流量](issues/19-process-traffic-history.md) | 10、11 | ready-for-agent |
| [20：进程监控设置与历史导入](issues/20-import-process-monitor-data.md) | 12、19 | ready-for-agent |
| [21：ZIP 分发与服务维护](issues/21-zip-and-service-maintenance.md) | 08 | ready-for-agent |
| [22：首版集成验收](issues/22-first-preview-acceptance.md) | 03、05、07、10、12、13、14、15、16、18、20、21 | ready-for-agent |
| [23：连续 7 天日常试用](issues/23-seven-day-daily-trial.md) | 22 | ready-for-human |
| [24：主悬浮窗及日常操作](issues/24-floating-window.md) | 05 | ready-for-agent |
| [25：INI 皮肤兼容](issues/25-legacy-ini-skins.md) | 24 | ready-for-agent |
| [26：XML 与透明图片皮肤兼容](issues/26-legacy-xml-png-skins.md) | 25 | ready-for-agent |
| [27：CPU 频率监控项](issues/27-cpu-frequency-monitor.md) | 05 | ready-for-agent |
| [28：GPU 利用率监控项](issues/28-gpu-utilization-monitor.md) | 05 | ready-for-agent |
| [29：磁盘利用率监控项](issues/29-disk-utilization-monitor.md) | 05 | ready-for-agent |
| [30：网络详细信息](issues/30-network-details.md) | 04 | ready-for-agent |
| [31：历史流量完整浏览](issues/31-history-browsing.md) | 17 | ready-for-agent |
| [32：任务栏外观与图形显示](issues/32-taskbar-appearance-graphs.md) | 03、05 | ready-for-agent |
| [33：Windows 10 原生任务栏](issues/33-windows10-taskbar.md) | 03、05 | ready-for-agent |
| [34：Windows 11 原生任务栏](issues/34-windows11-taskbar.md) | 03、05 | ready-for-agent |
| [35：副屏选择与跨屏缩放](issues/35-secondary-taskbar-dpi.md) | 33、34 | ready-for-agent |
| [36：其他任务栏布局](issues/36-taskbar-layout-variants.md) | 35 | ready-for-agent |
| [37：进程签名分类](issues/37-process-signature-category.md) | 11 | ready-for-agent |
| [38：进程右键操作](issues/38-process-context-actions.md) | 11 | ready-for-agent |
| [39：连接归属地显示](issues/39-connection-geolocation.md) | 13 | ready-for-agent |
| [40：归属地数据库管理](issues/40-geolocation-database-management.md) | 39 | ready-for-agent |
| [41：ETW 会话占用处理](issues/41-etw-session-contention.md) | 10 | ready-for-agent |
| [42：TCP 传统采集回退](issues/42-tcp-capture-fallback.md) | 41 | ready-for-agent |
| [43：UDP 回退与采集方式切换](issues/43-udp-fallback-mode-switching.md) | 42 | ready-for-agent |
| [44：进程排行的完整交互](issues/44-process-ranking-interactions.md) | 12、24 | ready-for-agent |
| [45：流量与内存提醒](issues/45-traffic-memory-notifications.md) | 17 | ready-for-agent |
| [46：界面语言切换](issues/46-interface-localization.md) | 11、24 | ready-for-agent |
| [47：版本检查与帮助入口](issues/47-version-check-and-help.md) | 01 | ready-for-agent |
| [48：最终兼容验收](issues/48-final-compatibility-acceptance.md) | 23、26、27、28、29、30、31、32、36、37、38、40、43、44、45、46、47 | ready-for-agent |
| [49：补齐总网速与今日流量显示](issues/49-total-speed-today-traffic.md) | 05、17、26、32 | ready-for-agent |
| [50：浮窗不透明度与越界选择](issues/50-floating-opacity-bounds.md) | 24、26、16 | ready-for-agent |
| [51：宿主双击动作及任务管理器入口](issues/51-host-shortcut-actions.md) | 05、24、30、31、16 | ready-for-agent |
| [52：托盘图标、主题适配与显示选择](issues/52-tray-icon-preferences.md) | 01、24、16 | ready-for-agent |
| [53：浮窗深浅主题皮肤](issues/53-theme-dependent-skins.md) | 26、16 | ready-for-agent |
| [54：进程数据刷新选择](issues/54-process-refresh-selection.md) | 43、20、11、12 | ready-for-agent |
| [55：进程详情与排行统一主题](issues/55-process-shared-theme.md) | 11、44、20 | ready-for-agent |
| [56：迁移至tracing诊断管线](issues/56-tracing-diagnostics.md) | 06、07、08 | ready-for-agent |

## 交付检查点

50随后进入正常编码前沿：24、26、16均已resolved，认领独立工作树补浮窗不透明度/越界选择及保留导入。其余新补漏票仍pending，50六AC未勾，31/55不增；34/49/42正准备一次组合门禁，未新增实际系统操作授权。

2026-10-24按48原AC8继续核固定Lite及ProcessNetMonitor源码，确认50–55六组已有基准功能尚无完整端到端责任：浮窗不透明度/越界、宿主双击与任务管理器、托盘定制、深浅皮肤、进程数据刷新、详情与排行统一主题。现各建独立pending票，不重开原resolved票，也不修改48原Blocked by/八AC或既有验收结论。总数55、已完成仍31，原48张主线仍31/48；49与本六票均须补齐才可给完整基准通过结论。源码及PNM刷新真实调用链保存在[补漏来源](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)，无新增功能范围、实现或实机通过声明。当前34/49/42候选仍各自冻结审查，不能把这些源码候选算正式完成。

49随后按编码例外认领：32代码已双审并在942bc09合流，根唯一完整检查88 harness /356 passed /0 failed /7 ignored；05 /17 /26已闭。49在独立工作树补齐原Lite总网速 /今日流量实际显示与旧绑定，32正式实际缺口不被替代，原49依赖 /AC保留，完成数31/49不增。

同日34按编码例外认领到新独立工作树，33只读就绪性合流不等于Native10实机通过。34须处理Native11实际占用 /可见性差异，不能将固定原版无XAML预约的重叠行为或托盘回退作为成功；32的渲染 /字体 /图形与现classic宿主资源边界保持。当前不改用户StartAllBack /Explorer /主题 /DPI，原人工缺口和31/49不变。

同日33按先行编码例外认领到独立工作树，先核classic宿主代码及真实差异；05已闭、03代码已审，03正式未完条件保持。当前环境不是Windows10原生任务栏，不把StartAllBack或私有fixture当Win10实机通过，不新加系统版本门控或强行改已可复用代码。31/49不变，34仍pending。

2026-10-24核对固定Lite基准时发现总网速 /今日流量缺少实际显示绑定。依48原AC8单列49补漏：05原验收只覆盖当时已有指标，32继续原外观职责，保留两项颜色不能当作功能已经实现。49等待32已审代码，当前pending；原48张票的状态 /Blocked by /AC不改。总任务数增至49，已完成仍31；此前31/48为原主线及当时历史，最终48仍须核准此缺口补齐。

同日32按先行编码例外认领到独立工作树：05已闭，03父代码及恢复 /DPI修正已审但正式通知区宽度验收仍待，故仅先实现外观与图形。本票原六AC /Blocked by不改，31/48不变；20与42继续各自独立实现，当前不启动新的系统显示或桌面输入验收。

2026-10-24后续按同一编码例外认领42：父41代码已在35c8b68合流并经独立双审 /精确源码全门禁321/0/7，仅先推进传统TCP回退实现；41正式共存验收及10实际TUN未完成，42原Blocked by与全部AC保留，31/48不变。20插件数据导入在独立工作树继续；后续构建按用户清理E盘后的指示使用E盘，已有C盘冻结证据保留，不因路径变化重复检查。

- [22：首版集成验收](issues/22-first-preview-acceptance.md)检查实际交付包、当前 StartAllBack、两套数据导入、普通权限和故障恢复、日志与异常材料。
- [23：连续 7 天日常试用](issues/23-seven-day-daily-trial.md)由用户真实使用并留证，代理可协助汇总。
- [48：最终兼容验收](issues/48-final-compatibility-acceptance.md)逐项核对最终范围，区分已通过、差异和未完成；缺口另列明确任务。

2026-10-24，42/34/49组合固定 `e92b29a58891ebb8deb1d011bdeaa72db78d32a5` 已从clean78bc92b ff-only合入。组件15/7/19个非MD blob逐项保持，唯一English语义并集1196+10/5/5=1216经独立核对；1099对象摘要 `7A19328C…DF1A230`。组合独立Spec/Standards均PASS0；根复用精确同e92作者fmt/strict all-target Clippy0，只执行一次fullsuite，merger独立FIFO逐项重汇 **95 harness /415 passed /0 failed /7 ignored**、announced422，raw SHA `B7D01164…69FB81E`一致。原42 nonce资格更正/交汇修正、34计数P2、49两P3及全部原报告/RED/GREEN分别保留，见[组合代码合流复核](evidence/42-34-49-combined-merger-review.md)。42/34/49仍in-progress、六AC各未勾、原依赖不改；34只有default-off观察准备、Native11嵌入未实现，49仍待32/03正式实际条件，42实际EStats/ETW/41共存/10 TUN未测，31/55（原主线31/48）不增。合后仅fmt/Git/hash及MD收尾，没有重build/suite、用户数据或系统/网络动作，也没有新EXE/PDB包。

用户陈述Clash Verge Rev已安装但TUN未开、以后可另协调暂切Native Windows11，见[环境可用条件](E:/RIIR/TrafficMonitor-rs-notes/environment-availability-20261024.md)及[TUN工具补充](E:/RIIR/TrafficMonitor-rs-notes/tun-client-availability-20261024.md)；这不是当前程序观测或系统操作授权，10 AC3及原验收条件保持。

合流后仅docs认领[43](issues/43-udp-fallback-mode-switching.md)与[55](issues/55-process-shared-theme.md)先行编码：43依父42已审代码/本次组合全gate，正式42/41/10仍待；55依已闭11/44及已审、336-pass全gate的20代码，正式20仍依19/10不闭。两票Status仍ready-for-agent、Progress改in-progress，43七AC/55六AC及全部Blocked by保持。根随后创建独立managed worktree并分派作者；本merger不实施两票，50独立实现未混入组合，31/55不增。

2026-10-25用户取消“本轮50/43/55收尾后暂停”，要求继续实施；旧暂停表述保留为当时历史，以本条更新后续安排。50候选3c78ee0的再次根门禁退出101，desktop_exit九项通过，但localization_window在语义检查后恢复私有desktop时返回ERROR_BUSY；原失败和本轮新失败均保留，50未合入、未闭票，不由该单项通过推定完整门禁通过。43/55仍为先行编码，正式依赖与实机缺口保持。

本次专属merger仅docs认领正常前沿[51](issues/51-host-shortcut-actions.md)与[53](issues/53-theme-dependent-skins.md)：51父05/24/30/31/16、53父26/16均resolved；两票Progress为in-progress，原Status、Blocked by及六AC保持。52亦已解除正常依赖但本次不认领，54仍待其父票正式完成。当前仍31/55 resolved（原主线31/48）；没有合入50/43/55或51/53功能代码，也没有build、测试、服务、网络或当前桌面/系统显示操作。

2026-10-25后续依用户继续指示，仅docs认领正常前沿[52](issues/52-tray-icon-preferences.md)：父01/24/16均resolved，Progress改in-progress，原Status、Blocked by及六AC未勾保持。实施限普通权限既有托盘偏好，当前输入桌面及实际Shell/Explorer、系统主题/DPI操作仍须另协调。50+55已在独立staging `0c65836ecb6cd8f8f078dc80ea6df2960a8602ae` 完成源码组合审计，尚未合入canonical，根组合门禁待执行；不把原0b/3c失败或局部GREEN改为完整通过。当前仍31/55 resolved（原主线31/48），51/53继续独立实施，54正式依赖未解除；本次不合功能代码、不闭票、不执行build或测试。

2026-10-25后续依2026-10-24用户已授权的先行编码例外，仅docs认领[54](issues/54-process-refresh-selection.md)：11/12已resolved，43固定 `fbce4ca8ce85bb5ab215aae7fbc958bb2ca6435b` 两轴修正closure均PASS、20代码已双审并合流。正式43/20/10仍未闭票，54原Status、Blocked by及六AC未勾保持，Progress为in-progress。独立实现须把100/250/500/1000ms选择贯通实际发布与完整区间接纳/历史判重，而非只改重绘；当前批次组合门禁不等待54后端实施。当前仍31/55 resolved（原主线31/48）；本次只docs认领，不合43或54功能，不build/test，不新增服务、网络或当前桌面/系统操作授权。

2026-10-25用户新指示日志迁移到tracing，并要求通用基础设施优先评估合适成熟crate。项目AGENTS追加依赖选择规则，规格仅追加迁移补充，新增并认领已直接授权的[56](issues/56-tracing-diagnostics.md)：父06/07/08均resolved，Status为ready-for-agent、Progress为in-progress、六AC全未勾。总数现56、完成仍31（原主线31/48）；此前31/55均为当时历史，不回写原票完成证据。52/54继续各自独立实施；第一批组合仍冻结于staging `9fd21af8bf169028a26cad90151b29753e742d31`，已有失败门禁及d91的fmt0/Clippy101/tests未运行记录保留，不改称通过。本次仅canonical四份文档，不合冻结staging或新增runtime依赖、不构建/测试、不实施56，不修改仓库外全局指令；其他工作树后续须合入新的项目AGENTS规则。

2026-10-25第一批完成：专属merger从clean0bab05d ff-only合入受测 `bb45deafdac142f4415adca8da2c187e943c097d`，含50/51/53/55、43后端、10 helper及最新AGENTS/56文档，排除52/54/56实现。根唯一成功组合门禁fmt0、strict all-target Clippy0、serial tests0；merger独立FIFO/announced逐项重汇99目标、453 passed/0 failed/7 ignored、460 announced，raw SHA `0F37F8480413B1591C42114B60D599E1A473BD37CB2C7054CB717344B19CEC1D`。1118非MD对象摘要 `4390826925113AA09EE4A293E08E0C0898E87479F64C2B87F581BB213DA3741E`及完整双审/fixture/example接线closure核准；按[原六AC闭票审计](evidence/20261025-first-batch-merger-acceptance.md)仅resolve50/51/53，现34/56（原主线31/48）。原0b/3c失败、d91/9fd的Clippy101/tests未运行、probe15归因撤回及全部原报告/raw均保留。55仍待actual System变化及20/19/10正式依赖，43七AC/42/41/10、10 TUN AC3仍未闭；52/54/56独立推进，其他03/15/19/20/27/32/33/34/49及首版/七天/最终实测缺口按各票保持。新源码不冒称旧SAB/DPI/服务验证包实机身份；本次ff后只docs/身份/日志检查，无新build/test/native/系统操作，也未归档或清理未完成工作树，不新增认领。

2026-10-25优先tracing批次完成：专属merger从cleanab9f30b ff-only合入根受测 `6ec1a962f561b137ba47de4f815200ab0aa7afd9`，仅在已接受第一批上迁移56，不含52/54或Linux peer实现。根fmt0/strict all-target Clippy0/serial tests0；独立FIFO逐项重汇99目标、461 passed/0 failed/7 ignored、468 announced，raw SHA `80CD9F9BBCDCBC7FC0A1F64422D84B8034AD3B19F8FEA12D24BDAC8E406EB80B`，1156非MD摘要 `5F81A0F865540D6C773A98F16AAB6A32F66D5B5EFA3166AD9AF5101C14F67506`。实际tracing0.1.44/subscriber0.3.23/flexi_logger0.31.8、同步receipt/marker/字段及_rCURRENT兼容、最窄角色保留策略和Rust1.85/许可证证据经双审及[原六AC合流审计](evidence/56-tracing/merger-acceptance-6ec1a96.md)核准，仅新增resolve56，现35/56（主线31/48）。旧RunLog/06/07/08、第一批453门禁、失败记录及probe15更正原样保留；AGENTS成熟依赖选择规则/规格补充不变。52/54继续独立实施，55/43/10等正式缺口及其他未完事项保持，Linux peer仍是待审准备组件；没有新物理SAB/SCM/TUN/当前桌面或双系统验证声明。本次只FF及MD/身份/原日志复核，无新build/test/cleanup/认领；全部未完成分支和工作树保留，继续实施而不暂停。

2026-10-25后续代码批次：canonical从cleanf06d18a ff-only合入受测 `b97d2ba023121705fdefd4a70ce082fb7b5e8c32`，52托盘偏好、54数据刷新和10 Linux peer准备代码进入主线，均不闭票。根fmt0/strict locked-offline all-target Clippy0/serial tests0；merger独立FIFO/announced逐行重汇100目标、485 passed/0 failed/7 ignored、492 announced，raw SHA `EE964062600400D642B53FEBC4C8695874D771B0FF55AC01C26570FE55CA9C0F`，1175非MD摘要 `1EA49DA8EAB0AD98CDDFDD91062185016DD1408EB8DDB59ADA508E9B990FEF78`。两轴组合PASS、组件闭环、无新手工hunk及exact parent/catalog/tracing八组件核对见[代码合流收据](evidence/20261025-tray-refresh-peer-merger.md)。52实际Shell/Explorer/theme、54正式43/20与实际interval/B/s/load、10 TUN AC3仍open；55及其他原未完事项/依赖不变，计数保持35/56（主线31/48）。Linux receiver未实际运行，SSH仍只读，不新增上传/执行/listener/流量许可；无新物理SAB/SCM/桌面/安静CPU观察声明。此前453/461门禁、所有失败、probe15更正、原报告/raw均保留。本次只有FF与MD/身份/原日志检查，没有新build/test/系统/远程操作、归档清理或认领。

2026-10-25继续：用户要求清理E盘可重复构建产物，已移除218730个限定Cargo二进制/对象/增量文件，75,086个保留文件hash一致、24个元数据不一致产物保留，日志/脚本/冻结材料未删，实际可用空间约4.5→212.3GiB。清单/结果见外部`cleanup-rebuildable-20261025`；随后31ef2e4将日常incremental/固定缓存池规则写入AGENTS。用户再要求继续后，现有probe/真实main/独立root wrapper已在重用target49、incremental1构建并固定小型包。34切原生需注销，用户已恢复SAB开关且未注销，未运行capture；随后新授权的一次03占用实测在occupants前因observer中文日志前缀不匹配实际英文而失败，同次另记child创建失败/错误码0待私有复现，app正常退出/原数据Run未变。见[本次失败与边界](evidence/03-notify-width-run01-startup.md)。已派隔离03修复和15启动命令长度核实/修正，目标池49/20、incremental1；没有闭票、改依赖或扩大实机许可，仍35/56。


2026-10-25 code acceptance: canonical ff-only accepted root-tested `d8d25ffbbf7aa985e6269a59ef84bc1c7a1fcee4` for isolated ticket15 Run-command and ticket03 observer/example startup fixes. All six root phases exited 0; independent raw FIFO aggregation matches 100 harnesses / 490 passed / 0 failed / 7 ignored / 497 announced. See [code acceptance receipt](evidence/20261025-run-startup-two-fix-acceptance.md). No 03/15 closure or AC/dependency/count change: 35/56 (mainline 31/48). Failed SAB run01 and launcher initial-wait qualification remain preserved; a coordinated live retry is awaiting human authorization and has not run. Other open work remains open.

2026-10-25 narrow observer code acceptance: canonical ff-only accepted reviewed `d79f23a1e5c51d24e6bec89a57ed50ffe9f34b29`, allowing one optional ASCII space before percent in the view-memory parser. Both narrow reviews PASS; root two-capture replay passed30 pure checks and145 captured classifications plus mismatch rejection. Compiled inputs equal tested d8, so prior490-pass gate is inherited without rebuild/fulltest. See [short acceptance receipt](evidence/20261025-observer-percent-space-acceptance.md). Both actual runs01/02 remain failed before occupants; run02 attach/restoration/normal exit do not close03. All ACs/dependencies and35/56 remain unchanged; frozen packet and raw failures preserved.

2026-10-25 live session finished after narrow code acceptance: canonical ff-only accepted reviewed `9775bed40d62d8606468956d0d6587f741fc1466` (PowerShell/tests/docs only), using public Open40001 and truthful notification-width partial/unknown classification. Both narrow reviews and root width replay passed; compiled inputs equal tested d8, inheriting490-pass Rust gate without rerun. See [short receipt](evidence/20261025-postwatch-observer-acceptance.md). Run03 remains failed at postguard; visual twelve-button/twenty-swatch evidence does not exercise unchanged367px notification width or prove icon registration/overflow. All three actual failures remain immutable,03 ACs/dependencies and35/56 unchanged; no further automatic live action is authorized.

2026-10-25 Native11 observer correction: canonical ff-only accepted independently reviewed `9166abab433c1bbb2a16044c49efa7b5cbd659b0` from clean a6127c0, four probe Rust paths +214/-2. All16 package hashes and exact patch identity match; retained actual-UIA144DPI RED→GREEN shows matching owned-window bounds,10 tests pass, strict bin Clippy/fmt/normal build succeed. Root's one authorized frozen-package read-only capture exits0/observed with both coordinate verifications true and same-HWND physical root `(0,1528)-(2560,1600)`; old mismatched raw remains unchanged. See [narrow merger and observation receipt](evidence/20261025-native11-uia-dpi-acceptance.md). Native-style left taskbar follows user-disabled SAB enhancement/reboot, while SAB DLLs remain loaded; no uninjected/uninstalled claim. Native11 embedding is unimplemented,34's six ACs and original dependencies remain open,35/56 resolved (mainline31/48) unchanged. The earlier490-pass full gate is historical, not a current full gate for these changed Rust inputs; no build/suite rerun or new desktop/geometry/system action occurred during this merge. Separate experimental work is excluded.

2026-10-25 Native11 geometry experiment: following the user's “现在执行”, root ran the frozen v2 helper exactly once, exit0/restored-and-verified, hold4015ms/total4137ms. Same-generation Bridge left0→96/width2560→2464/right2560 remained at the recorded hold samples and restored to0..2560; tray geometry stayed2092..2560. Five saved PNGs show the left blank strip/button shift with complete tray/date/clock in this idle layout. See [actual experiment and limits](evidence/20261025-native11-bridge-experiment.md). Original Spec FAIL2P2 and Standards PASS, both v2 PASS0 closures, all10 packet hashes and seven actual inventory hashes remain preserved/verified. This positive necessary experiment supports separately delegated NativeLease implementation, which has not entered canonical; Native11 embedding and all six34 ACs remain incomplete, dependencies and35/56 (mainline31/48) unchanged. No full-row/menu/hit-test/widgets/center/recovery claim follows. Desktop session has ended, user may resume computer use, and no automatic retry is authorized; this commit only records evidence, with no production/build/test/system operation.

2026-10-25 Native11 core code accepted: canonical ff-only accepted root-tested `42c5eb01aa5d7b381230fac634ebeac343eec184` from clean407677e, five paths+1178/-65. NativeLease measured root-child view/ranking reservation and guarded recovery are implemented; original Spec P2/Standards heuristic and lint-only follow-up each have independent PASS0 closure. Root fmt/strict locked-offline all-target Clippy/serial all-target tests/normal main+three-example build all exit0; merger independently matched all100 FIFO rows,503 passed/0 failed/7 ignored/510 announced, rawSHA BDEC6F25A2F3CBA062D9F57138077A607FDB1C22CE04CEB2D922199D94AFD466. Four frozen EXE/PDB hashes and compiler-authoritative BuildID checked; see [core acceptance receipt](evidence/20261025-native11-core-code-acceptance.md). The prior8c lint failure and first packaging regex failure remain qualified historical records. Separate PowerShell observer is excluded; current-desktop production Native11 validation has not started, and the prior96px idle experiment does not replace it. Six34 ACs/dependencies and35/56 resolved (mainline31/48) stay unchanged. This merger performed no new build/test/native/UI/system/service/network/cleanup action.

2026-10-25 next code frontier: docs-only claim [35](issues/35-secondary-taskbar-dpi.md) under the existing user-authorized coding exception. Parent33's classic readiness has independent PASS0 reviews and verified historical source equivalence; parent34's implemented core now has independent closure PASS0 and exact42 full503-pass gate. Current classic changes are covered by their accepted reviews/current gate, not claimed byte-identical to the older33 source. Formal33/34 OS/actual acceptance remains open; all35 six ACs, Status and Blocked by remain unchanged, Progress is in-progress,35/56 resolved (mainline31/48) unchanged. Implement one saved target and target-loss primary fallback using the accepted lease boundary; read-only35/36 preparation is linked in35. A second real display is unconfirmed; no actual multi-monitor/DPI/unplug result or new desktop operation follows.36 is not claimed; this commit contains no implementation/build/test.

2026-10-25 Native11 observer accepted: canonical ff-only accepted `deab608ed99592ab0b6460518b7161f4d8e87343`, exactly three PS paths beyond1204b5c; original priority/refusal Spec findings and narrow Standards closure are PASS0. All12 manifest entries and both root-selected native-private/source-text-replay logs match; see [observer acceptance receipt](evidence/20261025-native11-observer-code-acceptance.md). Refusal RED was missing policy, not executed-app failure. All compiled inputs equal core42, inheriting503-pass Rust gate and the existing core42 frozen main/wrapper BuildID without Cargo rerun; observer/docs HEAD is not a new binary identity. Actual first Native11 production app smoke is still unlaunched; only the earlier96px bridge experiment was actual. Six34 ACs/dependencies,35 code-only claim and35/56 resolved (mainline31/48) unchanged;35 WIP/36 claim excluded. Root will separately coordinate any real smoke; merger performed no test/build/native/UI/system/service/network/cleanup action.

2026-10-25 first Native11 app run01 failed before embedding: root executed the separately user-authorized frozen42/deab coordinator once. Ordinary PID18184 reached diagnostic READY, then discover/exclusive refused same-shell direct visible `TrayDummySearchControl` with zero width and height. No owned taskbar view or Bridge write occurred; observer exit1, app normal_exit ok/PIDgone, postexit read-only9166 probe found unchanged original root/Bridge. Selected15path/2Run snapshots match and all13 raw inventory hashes verify; see [actual failure receipt](evidence/20261025-native11-first-app-run01-failure.md). Previous “unlaunched” records are historical;503 code gate stays valid for42 but is not actual Native11 success. No menu/occupied/pixels/full-row/recovery AC passed. Six34 ACs/dependencies,35 code-only claim and35/56 (mainline31/48) remain unchanged. A narrow same-class/zero-both-extents correction is isolated pending regression and dual review; not merged here. Actual session ended, user may resume computer use, no automatic retry; this commit is docs only.

2026-10-25 Native11 placeholder correction accepted: canonical ff-only accepted `f032c3fcb25c3982ef6672aae4094dbd713ee695`, two Rust paths+115/-2, identical to dual-PASS0 reviewed1914blobs. Same-host direct exact-class zero-by-zero exception has genuine private RED/positive+negative regressions; root fmt/strict all-target Clippy/complete taskbar_display33/normal main+wrapper build all exit0, frozen4EXE/PDB/compilerID verified. See [narrow code acceptance](evidence/20261025-native11-placeholder-code-acceptance.md). This is a scoped33-test gate, not a fresh fullCargo suite; prior503 remains historical at42 and is not summed/reclaimed forf032. Run01 raw failure remains unchanged; corrected actual retry is neither authorized nor executed. Six34 ACs/dependencies,35code-only claim and35/56 (mainline31/48) unchanged.35 must absorb the reviewed fix before freeze;35WIP/36 excluded. Observer logic stays unchanged; root will prepare a new binary binding and separately coordinate any retry. Merger performed no build/test/live/system/cleanup action.

2026-10-25 actual Native11 run02 partial/failure: after separate user timing approval, root ran f032/deab once. Main31296 attached a root-owned view0..372 and Bridge372..2560; initial double-order metadata was stable11ms, without ranking. Recursive32056 correctly diagnosed pre-reserved bridge/no owned view, but occupied same-rect comparison failed atleft; bothreports/overall smoke failed. Child AFTER rect is absent fromraw. Mainlog separately records LayoutChanged/view.right371 during the interval; this supports a startup measurement/order hypothesis, not proven child mutation or Sampling causation. See [partial/failure receipt](evidence/20261025-native11-app-run02-partial-failure.md). No numeric-ready/watch/swatches/menu/pixels/input stage was reached; actualWin32 metadata is positive partial evidence, not completed Native11 smoke/visual proof/AC closure. Bothnormal_exit/mainDetachRestored/PIDgone, postexit fulloriginal geometry and selected15paths/2Run snapshots verified;21raw hashes match. Sessionended/userresume/noautomaticretry; isolatedPS observer diagnosis, no newRustfix specified. AllACs/dependencies/35claim/count35/56(main31/48) unchanged;35WIP/36 excluded, this commit docs only.

2026-10-25 startup observer accepted: canonical ff-only accepted `cdbe441138c1ab783d827f35d5a1db988e92ba71`, fourPS+122/-18; independent Spec/Standards PASS0,24manifest entries and root2replays verified. Readiness now precedes baseline/occupied probing with existing3 numeric brackets at1100ms spacing plus whole-view Sampling/stable-geometry/reset checks under unchangeddeadline; strict foreign sameRect retains structured failure evidence. See [startup acceptance](evidence/20261025-native11-startup-observer-acceptance.md).12private startup cases and controlled real-command/assertion-catch replays pass; controlled371 is not run02's missingactualAfter or causalproof, futureownerlayout is not frozen. Rust inputs/frozenf032EXE unchanged, inherit33scoped verification without build/Cargo rerun;503fullgate remains historical beforeplaceholder. Actualrun03 is not yet authorized/executed.35regex/anchor WIP and36excluded; allACs/dependencies/35claim/count35/56(main31/48) unchanged. Merger performed no new test/native/UI/system/cleanup action.

2026-10-25 actual Native11 run03 passed in the recorded environment: separately authorized ordinary f032 app/cdbe observer, main30596/root-owned view8194342 at0..371 and Bridge371..2560; three numeric/stable samples preceded correct occupied17836 refusal. Main/child/coordinator pass/exit0, readable saved PNG, actual context menu/Open/Exit, fullroot restoration and preservation verified. Independent saved-evidence audit plus21 artifact hashes support **only34 AC1**, qualified to Win11x64 build26200.9457/primary horizontal left-aligned/DPI144 with SAB enhancement disabled but DLLs still loaded. See [AC1 receipt](evidence/20261025-native11-app-run03-ac1.md). AC2–6 stayopen/in-progress/dependencies unchanged;20s watch sampled geometry and single468 notification widthunknown do not prove layout pressure/widgets/center/reconstruction≤5s/physical clicks or dualscreen. Counts remain35/56(main31/48),35codeclaim unchanged;35/36 implementation excluded. Priorrun01/run02 stayfailed/rawpreserved. Sessionended/usercanresume; this commit docs only, no newlive/build/test/cleanup.

2026-10-25 ticket35 code accepted: canonical ff-only accepted finalunion `26fa6a02c2f5e1767047a9adbcb2cb0eea230786` from cleanb5f3ce3,19paths+1582/-105/zero manualhunks. Single saved device target/effective primary fallback/legacy binding/selected-root DPI and retryable old-release protection are implemented; originalSpec2P2+StandardsPASS and bothclosurePASS0 verified. All234buildinput blobs equal root493; independent raw FIFO recount102harness/522passed/0failed/7ignored/529announced,8combinedPS pass andfinal3MD-only delta verified,50final+13closure artifacts match. See [35 code acceptance](evidence/20261025-ticket35-code-acceptance.md). No duplicate Cargo/build/PS run or physical35 validation; all6ACs/Blockedby33,34/in-progress/count35/56(main31/48) unchanged. Actual34run03 retains f032/cdbe/AC1-only qualification, not35 physical proof. All oldfailures/raw preserved;36claim is separate, no system/live/cleanup action during merge.

2026-10-25 next code frontier: separate docs-only claim [36](issues/36-taskbar-layout-variants.md) under the standing20261024 reviewed-parent coding exception.35implemented+dualclosurePASS0+root522gate/combined8PS qualifies for coding, while35formalphysical ACs remain open.36Progress becomesin-progress; originalStatus/Blockedby35/sixuncheckedACs and35/56(main31/48) unchanged. Scope applicableclassic/native axes, sharedmeasured paint/hit geometry and same-generation parent-translation/hide-show lease preservation, retaining35target/release policies. Final36preparation hash and prior35-36source map are linked in36. Nativevertical featureavailability is unknown; do not infer OS impossibility from oldhorizontal code. No actualorientation/auto-hide/DPI/secondary operation or physicalcompatibility claim/permission follows; only docs changed, no implementation/build/test/livequery.

2026-10-25 ticket35 original-AC audit: independent Spec review of the original wording supports checkingAC1–4 using the already accepted controlled combo/persistence/target-switch/release/topology/DPI/paint-hit/recovery fixtures and522 gate. See [qualified AC audit](evidence/20261025-ticket35-original-ac-audit.md). Earlier “all six physical ACs/open” wording is stage history; no extra manual gate is added to the firstfour and no originalAC text is rewritten. AC5–6 remainopen for versionedNative10/11/SAB and physicaldual-device/mixed-DPI/unplug/rebuild evidence; fixtures and prior34f032 do not supply thatmatrix.35staysin-progress/Blockedby33,34,36claim unchanged/count35/56(main31/48) unchanged. Docs only; no source/build/test/livequery.

2026-10-25 ticket36 code accepted: canonical ff-only accepted `20a3f32616616b9eb5811f9e7857c08f14b3c397` from clean2c6194d; final dualclosurePASS0 closes original3Spec/sharedDPI and newClassic ranking-recovery findings.269final input hashes/5logs verified; independent FIFO counts keep 2a full102harness/533passed/0failed/7ignored separate from exact20a complete taskbar49/0/0 plusfmt/strict all-target Clippy/main+3examples build0. Final production delta vs2a is oneowned-show call+98testlines; no533exact-final fullsuite claim/countaddition. See [36 acceptance](evidence/20261025-ticket36-code-acceptance.md). Check only originalAC1 applicability matrix andAC2–3 controlledaxis/render/hit/hide/reveal behavior; actual≤5s recovery/version-layout matrix/vertical-DPI-secondary records keepAC4–6open.36in-progress/Blockedby35/status/count35/56(main31/48) unchanged. Originalpixel/setup failures stayunknown-cause despite later passes, oldf03234 isnot35/36physical proof. No newmergerbuild/test/livequery/cleanup; rootfreezesnew20apackage separately for futurecoordination.

2026-10-25 actual20a occupancy run01 is PARTIAL: onefreshauthorized session, runtime passed/coordinator0/preservationtrue,27artifact hashes verified. Main33916/child37900 exit0/PIDgone,12fixture HWNDgone/fullroot restore, publicOpen/menu/Exit and second-refusal pass; allfour metrics remain readable in five saved PNGs. Independent audit finds application/notification content intermingled aroundx2092 in reservedphase0/steady/final, with phase2transitional overlap. See [occupancy partial receipt](evidence/20261025-native34-36-occupancy-partial.md). No unreserved control exists: cause/durationunknown, noRust/OS attribution or clean crowded PASS. Notification468×4 remainsnot_exercised;03width/34AC2open with visualcrowding diagnosis pending,34AC1 retained. Samehost owned-view recovery twice is not Explorer≤5s proof;35/36actualmatrix andallcounts35/56(main31/48) unchanged. Sessionended/usercanresume/noautomaticretry; oldfailures/testscopes untouched, docs only/no newsource/build/test/livequery/cleanup.
