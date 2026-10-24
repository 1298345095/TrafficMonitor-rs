# 11: 实时进程详情表

**What to build:** 用户在统一 Rust 界面浏览可排序的实时进程表，按名称查看合并进程并展开子进程，窗口和排序设置在下次打开时恢复。

**Blocked by:** [09：进程 TCP 流量贯通](09-process-tcp-monitoring.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-23 v2实际同原PID/HWND的120→144、四张成对像素、最小窗口 / 字体 / 排序滚动 / 保存重建及正常退出已补齐，结合既有生命周期 / controller / 私有IPC证据覆盖原六AC。独立闭票审计及专属merger核对后resolved；旧失败及partial材料保留。Status分流标签和Blocked by不变，不把本票完成扩展到03或48。

## 验收条件

- [x] 表格显示已有进程身份和上下行速率，支持排序、滚动及同名多进程聚合，并可展开查看子进程。
- [x] 保存排序和窗口大小，恢复后列与内容仍可操作；对窗口最小尺寸和 DPI 变化作实际验证。
- [x] 使用足以区分进程生命周期的身份，PID 重用不把旧进程流量归给新进程；短命进程的已获得名字不会退化为另一进程身份。
- [x] 有过流量的进程保留可回看的条目，退出或空闲时速率状态正确；聚合不重复加总。
- [x] 采样更新与长列表滚动不阻塞界面，详情窗口关闭不决定后台采集是否继续。
- [x] 验证多进程同名、短命进程、退出、PID 重用、排序恢复和窗口缩放；连接内容由 13 补齐。

## Comments

- 2026-10-23 最终：v2补齐真实成对DPI / 独立像素，原六AC审计无缺项；按下方Answer置resolved，解除13 / 37的11依赖。旧阶段held为历史；03未完成条件和23 / 48不随本票完成。

- 2026-10-23 修复后部分实测：921次原生观察（144 DPI 300次 / 120 DPI 621次）均在原详情HWND659268；120首个elapsed44250ms，返回144首个205440ms、最后240026ms，跨度34586ms；manual_end passed / actual_120_to_144_observed=true，字体 / 最小尺寸 / 排序滚动 / store-recreate原生检查通过。observer仅180秒且结束时详情仍120，未形成完整pair；单次独立capture因协调器DateTime argv丢小数拒绝，未重试，未完成像素验收。三原handle exit0，用户已150 / 实际144及owned0 / 数据Run不变，见 [121实测限定](../evidence/03-11-dpi-1216818c-partial.md)。原生部分通过不替代视觉 / 完整pair，本票框、13正式条件、37及23 / 48不变。

- 2026-10-23 修复合流：最终 `f00240b` 已ff-only合入，生产 / 测试与 `1216818c` 冻结候选一致；真实私有同步回调重入red→green、238/0/3、两轴各0发现和raw hashes已核。根已构建121源码 / BuildID `0.1.0-1216818cd928-1792812223511` 的新包，尚待独立核包与另行协调实际系统DPI及像素，见 [修复证据](../evidence/03-dpi-reentrancy.md)。没有新的真实过渡通过，本票DPI框、13正式条件、37状态及23 / 48不变；旧crash及私有诊断停滞保留。合并者未重跑suite / build / native / CPU。

- 2026-10-23：新包 `d066c5e5` / BuildID `0.1.0-d066c5e5aea9-1792810720730` 真实 READY 后由用户切125%，详情同 HWND199400 / PID6556出现120。任务栏原 HWND199532 / PID2904 尚144时，在 `src/desktop.rs:880` 发生借用 panic 并以 `0xC0000409` 退出；observer 单独记录 >1s 裁切 / 重叠，详情由协调器关闭后触发 visibility guard 单独 exit1，不混作首因。没有 PNG 或完整120→144通过，不能据详情短暂120关闭本票。用户恢复150后实际144 / 0 owned / 0 HWND / 几何与数据恢复已核，25 raw 与关键新包哈希匹配。见 [本次失败及恢复记录](../evidence/03-11-dpi-d066c5e5-failure.md)；旧材料保留，待独立修复后再协调，11 / 13正式验收及23 / 48不变。

- 2026-10-17：第三次实际 READY / 三次数值匹配已通过，但没有实际125%→150%过渡或PNG，合成详情411次观察均144；用户报告自定义缩放灰显 / 注销要求，未执行注销，仍150%。取消后的详情 exit1 / manual_end false 与 observer exit1 不能算实际 DPI 失败或通过；桌面 exit0 / restore、0 owned 和保存比较均限定在[脱敏摘要](../evidence/03-11-dpi-third-attempt.md)，[合流核对](../evidence/03-11-dpi-third-attempt-merger.md)已核22 raw hashes及60秒计划 / 实际102.123秒关闭差别。Progress / 框不变；本轮仅收尾记证，后续真实过渡需新协调。

- 2026-10-17 当前 DPI 状态更新：完整 pre-READY 工具修复 `23609f7d` 已两轴 PASS 0 并合入 `a95abec988f1b6f15f183a712657e6f438d59da0`；九例 actual-function 私有结果不替代真实系统过渡。第二次实际尝试通过诊断 child1002 gate 后，因任务栏内存不可用 / 主窗采样中而失败，未 READY / scale / pixels；原 raw 及中断详情 exit1 保留。用户已愿配合，历史“用户延期”说明不再表示当前原因。见[完整 pre-READY 合流](../evidence/03-dpi-preready-merger.md)。生产 / 旧冻结双 EXE 未变，未构建或实测，Progress / 未完成框 / 23 of 48 不变。

- 2026-10-17：03/11 观察器启动窄修复 `a9c5bd4d` 已经两轴 PASS 0 并合入 `67d06c1f7e297bfd53119081ab901845c522203d`；仅 PS / 私有回归 / 文档，无生产详情或冻结 EXE 改动。私有 actual-function green 不替代实际系统 DPI 过渡；原失败 attempt 的详情 exit 1 / manual-unverified、无 READY / scale / pixels、清理状态及 live child 身份未证限制均保留。见 [启动合流记录](../evidence/03-dpi-startup-merger.md)。未新增 build / suite / native / UI / scaling，Progress 和未完成框不变；下一轮实际缩放由根另协调。

- 2026-10-17 手动 DPI 工具已由专属合并者将冻结 `7d0da952` 合入为 `2b9bac657fdaf6a3e5956b85adbbb0b63497d65d`；两轴及 P2 修正最终窄复核通过，工具只记录同一真实 HWND 的稳定 120→144 序列和 native/store 验证，像素需在观察线程外单独协调。原私有 green 的 actual_120_to_144_observed 仍为 false，不能冒称真实系统过渡。见 [03/11 工具合流](../evidence/03-11-dpi-tooling-merger.md)。未在合并中构建 / 执行示例、改变缩放或完成实际验收，Progress / 未完成框不变。

- 2026-10-17：独立规格审查在 `439af8a` 确认 P2：桌面同步导入阻塞消息循环时，latest-only 快照会丢失已收取的短命进程区间。`12cf8d3` 将 retained activity 累计移至后台 controller，桌面只读取不可变累计投影；未新增原始快照队列或进程历史持久化。真实私有管道 red/green 验证暂停 UI 消费后 A → 空区间仍保留 4,096 字节一次，另覆盖 PID 重用、未知身份边界、无效速率、刷新与 retired-session 防重放。5 个 controller 与 3 个 model 回归、全目标严格 Clippy、fmt 通过；见 [review correction](../evidence/11-process-details.md)。实际 DPI 验收仍按用户要求延后。

- 2026-10-17：实现与独立私有桌面 / 真实可见合成数据窗口验证见 [11 verification](../evidence/11-process-details.md)。桌面持有共享采集 controller；服务面板、详情和排行使用 handle，关闭详情不释放采集。已确认身份以 PID + 创建时间区分生命周期，无法确认身份的观测仅保留当前区间并明确标注，避免错误累计和无界条目增长。实际最小窗口 640×360 与排序 / 分组 / 双向滚动像素已核对；实际系统 DPI 切换按用户要求延后，相关验收项保持未勾选，Progress 保持 in-progress。未执行 UAC、服务安装或真实 ETW 采集。

- 2026-10-17 专属合流：最终 `4b0619c` 已无冲突合入为 `38d19cf1648af82e9898af228fa0d22a505c2b8d`，生产详情窗与新增 DPI 原生回归等于两轴 0 发现审查的 `da489c8`，保留最新 `2c826448`。已核对 37 项 focused/shared + 11 controller、strict Clippy / fmt 及最终两个 native details + 三个 runtime 通过；合并者 identity / source whitespace / fmt 通过，无重复全套或实际 UI/scaling。unaware owner → 生产 PMv2 的私有 red/green 不是实际 OS/monitor 过渡证据；原始材料与精确源身份保留在 [11 verification](../evidence/11-process-details.md)，Progress / 未完成验收框不变。

- 2026-10-17：打包 DPI 预检确认实际生产详情窗口此前继承 unaware 控制线程：私有非输入桌面上 details 及四个子控件均 awareness0 / DPI96。`da489c8f` 在生产 create/children 与公开调用/布局中加入可恢复的 PMv2 作用域，并以详情自身 DPI 恢复保存的 DIP 尺寸一次；全局 manifest、排序/存储格式与采集语义不变。公开原生 red/green 在实际报告144DPI的私有 HWND 上验证精确 PMv2、调用者恢复、640×360DIP 最小尺寸、21px 字体、列表/状态/按钮边界和保存重建，既有5000行排序/滚动回归不改即通过；11项聚焦与11项controller、fmt及严格全目标Clippy通过。详见验证记录的“DPI preflight correction”。这不是用户实际系统缩放过渡证据，相关验收仍待协调，Progress 保持 in-progress。

- 2026-10-17：DPI 修正 `da489c8f` 的独立 Spec / Standards 审查均 PASS、零发现。无冲突合入当前根 `222f13d7` 后代码 `d0792640` 的生产详情模块与新增原生回归仍与审查版本逐字相同；37项聚焦/共享协议测试、11项controller、fmt及严格全目标Clippy通过，精确源代码与私有测试EXE/PDB已外存。验收工具仍由独立打包分支维护，本分支未改；用户实际 OS / 显示器 DPI 过渡仍待协调，Progress 和相关验收项维持未完成。

- 2026-10-17：最终再次无冲突合入恢复票根 `2c826448`，代码 `a57e0432` 的已审查详情生产/新增测试仍逐字未变；2项原生详情与3项 service runtime 单元检查通过，未重复宽泛全套或实际 GUI / 系统缩放。最终组合门禁由根协调器在验收工具一并汇合后执行；实际 DPI 过渡与本票待验收项仍保留。

## Answer

2026-10-23完成。原六AC按[独立闭票审计](../evidence/11-13-37-closure-audit.md)核对，无剩余缺项：

1. [11实施记录](../evidence/11-process-details.md)的共享controller / retained model、同名展开、排序滚动及普通权限可见合成窗口覆盖身份/速率表。
2. 同记录的PMv2最小尺寸 / save-recreate及[v2实际DPI和像素](../evidence/03-11-dpi-1216818c-v2-final.md)覆盖保存重开、字体、最小窗口和真实120→144；原HWND264102、923次观察、四张PNG由根独立视读接受。
3. PID+creation FILETIME / 未知身份边界及短命名字保留回归覆盖PID复用；原P2修复与窄复核保留。
4. 真实私有pipe A→空区间后保留A / 4096字节恰好一次，退出/空闲速率及聚合不重复。
5. 5000行原生排序 / 展开 / 滚动与immutable controller / pipe回归覆盖响应，关闭消费者不释放桌面lease。
6. 上述同名 / 短命 / 退出 / PID复用、排序重建与实际DPI合并覆盖综合验证。v2三个原handle均exit0，当前宿主恢复 / owned0 / 数据Run核对完成，绝对旧几何差异保留。

37随后只在审查的私有/native源码范围验收，不把121实际PNG冒称其新列的真实系统像素。03通知区专项、23七天及48整体仍待；原失败、partial与参数错误不覆盖改写。

