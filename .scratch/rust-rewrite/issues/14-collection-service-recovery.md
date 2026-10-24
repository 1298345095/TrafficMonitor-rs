# 14: 采集故障自动恢复

**What to build:** 采集服务异常退出或卡住时，任务栏基础指标继续更新，进程数据标明不可用；随后自动恢复采集，无需再次响应 UAC。

**Blocked by:** [09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-24 run03真实停滞 /退出恢复及既有真实私有pipe断连证据已按原六AC获独立Spec /Standards PASS0，正式resolved。Status分流标签与Blocked by原链接保留；旧失败、P2及原PASS历史不改写，第三60秒仍只配置，不扩展为当前全部源码实机验收。

## 验收条件

- [x] 分别处理服务进程退出、通信断开和采集进度停滞；不能只检查服务仍在运行就判定采集健康。
- [x] 退出恢复与卡住恢复具有可验证路径，日常恢复不申请交互式提权。
- [x] 故障期间主程序、菜单与基础监控继续响应，相关进程指标显示不可用，旧速率不持续冒充实时数据。
- [x] 恢复后重新建立会话及计数基线，不重放旧数据、不产生负速率或重复累计。
- [x] 恢复尝试不会阻塞 UI 或形成持续快速重启；记录故障类别、尝试及最终结果。
- [x] 通过可控服务退出、采集停滞和断连分别验证，并保留关联桌面/服务记录与恢复耗时。

## Comments

以下未完成 /等待描述为各批次当时的历史；本票当前结论见末尾Answer及run03闭票收据。

2026-10-24 run02：新获用户配合时段，实际仅安装 / 卸载两次UAC、故障0次。普通GUI与observer双请求成立，但协调器直接ReadLines活动JSONL被Windows共享模式拒绝（0x80070020），尚未进入正式Ready / 故障调用；按约停止。GUI /observer正常exit0，最终0请求Idle，SCM1060 /固定目录gone /5记录PID gone，legacy4及Run4不变；新版四项设置JSON字节相同，host-traffic.json变化不回滚。原双审PASS的live-file seam漏测另记P2，不改成native heartbeat失败或fault pass。见[本轮失败及清理](../evidence/14-run02-live-read-failure.md)。Progress /原六AC不变，30/48；后续先完成外部snapshot adapter修正双审，再另行协调运行。

同日后续：外部共享读取snapshot adapter已完成真实自有writer红绿，独立Spec /Standards各PASS0；新P2仅在准备 /夹具范围关闭，产品、R2与旧原件未改。见[修正及审查指针](../evidence/14-run02-live-read-failure.md#外部协调修正与独立双审完成)。原六AC仍未完，没有新故障运行或安装重试授权。

以下实施、静态准备及等待安排段落是本批次前历史，保留来源；本文末“最新实际批次”部分取代其尚未执行状态，但不宣称整个恢复契约通过。

2026-10-17：实现本机异步 controller 的断连/超时/重复快照检测及普通权限重连/已安装服务启动；真实 ETW 消费回调心跳、10 秒停滞检测、采集重试退避、独立 30 秒服务循环 watchdog、SCM 2/10/60 秒恢复动作、进程创建时间及精确会话 GUID 所有权记录。私有真实命名管道、native callback fixture、重试预算与 owner lifetime 测试已执行。生产进程未加入 crash/hang 测试命令。

尚未执行实际 SCM/ETW 故障批次，不把 synthetic callback 或 EventWrite 成功当作目标机器实际心跳投递证明。本票继续 in-progress；实际消费者线程暂停、watchdog/SCM 重启、孤儿会话回收、基础 UI 连续性与耗时记录等待根代理协调。工具、原理及有界实测步骤见 [collection-recovery.md](../../../docs/collection-recovery.md)。

2026-10-17：冻结 `33f7997d` 的产品 / 独立工具包与六次分别 UAC 的运行计划已通过独立静态复核；产品 / helper 的实际 manifest、EXE/PDB 身份、旧版本基线及新鲜解压记录见 [静态准备证据](../evidence/process-validation-static.md)。故障脚本仅完成解析 / 声明编译，未调用故障方法；真实升级策略迁移、心跳、停滞 / 退出 / 断连恢复仍待协调器组织新实测。没有在本次准备中执行服务、GUI、网络或故障操作，也没有记录新的用户许可；Progress 保持 in-progress。

### 最新实际批次（2026-10-17）

协调器使用冻结 `33f7997d` 完成新批次，限定和绝对原始记录见 [runtime evidence](../evidence/process-runtime-33f7997d.md)。旧策略 2/2/2、拒绝 Update 保持原身份 / 策略、批准 Update 迁移至 2/10/60 已实测；初次心跳观察只有 19.218 秒，独立延长观察 30.966 秒才满足该项。Scoped SuspendConsumer / watchdog 恢复通过，包含不可用清除与响应基础界面的记录。

ExitProcess 的新 PID 在辅助器 elapsed 335 ms 已 Running，未满足预期 10 秒延迟；桌面日志还记录普通自动启动尝试。辅助器 completed 不证明该恢复延迟或原因。logger 观察仅建立前后 owner / GUID 对应，直接 dead-owner orphan 与回收操作证据仍缺失。本票此契约保持 failed / pending，Progress 与验收框不变；后续源码修复尚属独立跟进，未在此合流或验证，不能回填冻结包通过。

实际正常退出、短期历史停写、维护重开短暂自动恢复、Release 后 Idle 和最终卸载 / 零受控进程均已保留；四个原始配置 / 历史与 Run 未变，原生日历史保留已有贡献而活动日正常增长，不声称活动历史字节完全不变。当前服务已移除；本次记录者仅整理文档，没有执行新的运行时动作。

2026-10-17 后续源码合流：`6c8a360` 已无冲突合入为 `6fea8748c97538d8f6d3dd9dc158b9d261e48863`，源码与独立窄复核 PASS 的 `f574f226` 完全一致。失败停止保留 SCM 原生错误并由普通客户端等待恢复策略；runtime 致命 Err 在尝试刷新诊断后 abort，不再报告会绕过当前启动周期 crash actions 的错误 STOPPED。原始规格 0 发现 / 规范 P2 与最终源码关闭依据均保留于 [runtime failure closure](../evidence/14-runtime-failure-closure.md)。已有 25 个 library 测试、3 个 finish 回归、严格全目标 Clippy / fmt 已核对；专属合并者的 source equality、diff whitespace 与 fmt 通过，未因无源码差异的尾部重复全套。本段取代先前“源码修复尚待合流”的状态，冻结 `33f7997d` 的真实延迟失败不变；新的实际 SCM 时间 / orphan 验收尚未执行，Progress 与复选框不变。

2026-10-17 重验准备合流：`ad7e687` 已无冲突合入为 `f7f7f399abe3457947c73e537da8cef765bdc7af`，保留最新 `222f13d7` 归属诊断。14 的生产 / harness / 计划与两轴各 0 发现审查的 `432a4bfd` 一致；原五项 ownership、29 项 library、严格 Clippy / fmt、纯数据 PowerShell 与合流后全目标编译 / 五项 ownership / fmt 已核对。合并者 identity / whitespace / fmt 通过，无额外全套、打包或实际运行。既有 RunLog 的短暂借用仅补齐罕见 ownership proof / attempt / native result；helper 增加带身份括号的只读 QUERY 观察，不以新 PID 自动判定延迟 / orphan 通过。见 [重验准备与合流记录](../evidence/14-reacceptance-preparation.md)。它不建立新的实机验收或许可，Progress / 复选框不变，冻结 `33f7997d` 的失败与缺口保持原样。

### f457批次最终范围（2026-10-24）

用户fresh四UAC时段同意后，本批次实际只有安装 / 卸载两次UAC、**fault=0**。普通GUI启用 / 释放、UDP4及TCP6各一次strict12样本PASS / exit0 / stop Idle / disconnect0，不构成新的SCM故障时序、orphan回收或整套恢复契约证明。旧33延迟失败 / orphan缺口继续保留。

协调guard曾错误要求所有view都有snapshot；唯一非capture_state的空投影是归属Interrupted区间的tcp_sample，随后恢复Available。有效相邻payload间隔3028ms、保存maxage3207ms不能证明native心跳失败，亦未直接读取空投影帧自己的typed heartbeat。300秒observer只余65.215秒，小于90秒观察余期，故停止故障执行并正常清理；不能将协调错误 / 余时不足改记成产品采集不健康。

清理摘要确认11个记录PID均gone、SCM1060、固定EXE / 目录不存在、legacy4及Run4不变。Rust仅证明采集启用偏好false、Release0及desktop / service正常退出，不声称完整Rust settings字节相同。见[最终批次与原始指针](../evidence/10-14-f457-final-batch.md)。readiness R2纯数据34 case及独立两轴closure0仅为后续准备、RuntimeAuthorized恒false，不提供新运行权。Status / Blocked by、Progress in-progress及本票验收框不变。

## Answer

2026-10-24依原六AC正式resolved；[run03闭票收据](../evidence/14-run03-native-recovery.md#原六ac闭票与独立审查)保存逐项映射、两份独立PASS0报告SHA及93项外部原件inventory身份。

1. 真实Suspend /Exit分别验证进度停滞与服务退出；真实Windows私有pipe生产worker回归验证断连 /清空投影 /有界重连，不以SCM Running推定健康。
2. 两次pinned exit→replacement birth为2025.8427ms /10019.6473ms；恢复无普通客户端service_start或新增UAC，符合已查询2 /10秒动作。
3. 同GUI故障窗WM_NULL probe0失败、基础内存持续变化与Unavailable /null投影覆盖非阻塞与旧率清除；菜单命令仅在恢复后回程，未冒称故障期物理点击，独立Spec按原AC判定充分。
4. 新session /sequence与新健康窗、无重放 /负值聚合及一次消费回归齐备；Exit的311 direct witnesses与精确dead owner /GUID /原生STOP0链证明回收，Suspend absent4201不算reclaim。
5. 实际两个预期replacement /完整诊断，结合原退避 /稳定预算 /failed-stop客户端回归覆盖有界恢复和尝试结果。
6. 两实机fault的相关桌面 /服务记录与原生耗时，结合已审计划明确采用的真实私有pipe断连回归，满足三类验证；第三60秒仍只配置。

实际产品为f457 /BuildID `0.1.0-f45721c03ebb-1792819016788`；当前14核心相同及本地化差异范围已经两轴核对，不声称当前全部源码实机。12记录PID gone、SCM1060 /固定目录gone、原handle全部exit0、legacy4 /Run4及四设置JSON相同；host历史变化不回滚。旧33失败、run01 /run02零fault及P2 /原PASS链完整保留。此次仅docs /hash /Git检查，无新运行时操作；31 /48，active03 /10 /15 /27，无新正常pending前沿，19 /41仍blocked10且未认领。Status /Blocked by与其他票不变。

