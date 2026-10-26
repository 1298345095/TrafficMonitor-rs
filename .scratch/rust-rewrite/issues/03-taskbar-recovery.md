# 03: 任务栏持续显示与恢复

**What to build:** 任务栏占用或缩放变化后继续显示监控内容；Explorer 重建任务栏后自动恢复嵌入，不需要用户重启程序。

**Blocked by:** [02：StartAllBack 任务栏嵌入](02-startallback-embedding.md)

**Status:** ready-for-agent

**阶段：** 首个可试用版本

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-25 原六AC累计验收完成。实际SAB通知区367↔403px、既有Explorer311 /248 /419ms及121实际120→144证据保留各自源码身份；68c287b实际屏幕OLD /FIXED对照和用户“已看不到之前的闪烁”补齐文字闪烁问题，经独立最终审计及专属合并者复核正式resolved。原失败 /partial /INCONCLUSIVE及DPI绝对旧边界不全等限定原样保留；见[最终验收收据](../evidence/03-final-screen-and-closure.md)。

## Comments

- 2026-10-25 正式闭票：OLD9a5实际743帧中四次静态CPU字形变白，FIXED68c727帧全91 dark pixels /0缺失；独立视读及用户对第二段“已看不到之前的闪烁”确认，有限采样范围保留。两阶段normal exit0 /menu /child removal /space restore、十五路径 /两个Run保留通过，1507项原件size /hash复核匹配；结合既有占用 /通知宽度 /DPI /Explorer三次及恢复修正，独立审计原AC1–6累计Yes。父02已resolved，现仅关闭03 /勾原六框，总数36/56（主线32/48）；原Status /Blocked by /AC文字不改，22 /23 /34及其他票不自动完成。见[最终实际证据与逐项映射](../evidence/03-final-screen-and-closure.md)。

- 2026-10-25 文字闪烁代码合流：`68c287b6cd9dfd500aaeef4148375b72df77218b` 已从clean f5dcbde ff-only合入，仅WM_PAINT buffered presentation及两条constant /changing实际栅格回归。私有同边界字形→白→返回的changing三次RED与update-only RED，经单变量buffer修正GREEN；原56项相关通过、test-only lint清理后精确两目标strict Clippy /fmt及最终2项temporal通过，两轴产品审查PASS0、48项冻结size/hash已核。根精确源码main＋wrapper build exit0另留JSON证据；没有重复全suite或当前屏幕验收。实际屏幕 /DWM与用户所见闪烁是否消除仍待协调，03仍in-progress /六框未勾、原依赖及35/56（主线31/48）不变；见[代码接受收据](../evidence/03-taskbar-flicker-code-acceptance.md)。

- 2026-10-25 实际SAB宽度与新闪烁报告：用户自行重新登录后确认 classic SAB3.9.27 / 主屏横向150%；一次新授权180秒 session 的同root / Explorer birth / DPI144下通知区宽367/367/403/367/403/367/367，稳定403px独立像素接受，observer / runtime passed、正常exit0 / child removed / fixture joined、preservation true。随后用户报告持续刷新闪烁并澄清主要为文字；静态帧不能排除该实际时间维度缺陷，旧累计六AC审计的闭票建议已被独立addendum限定为不足以正式闭票，原PASS/raw/hash不改。03仍in-progress、以下六框全不勾、原AC/依赖与35/56（主线31/48）不变；先隔离修复，不猜原因或增加新物理门槛。见[证据收据及未解决文字闪烁](../evidence/03-sab-width-and-open-flicker.md)。

- 2026-10-25 run03有效 partial / observer窄修复：20秒占用与12 owned按钮可见性已有根独立capture/geometry证据，但3次notify宽均367px，实际通知区宽度未变；整体仍failed于过时双击=>主界面断言。产品默认Connection正常，observer改用40001公共Open并如实记录；新增actual root/notify宽度证据和notify-only fingerprint，缺证时occupancy smoke仅partial。捕获回放/受控宽变及unknown/root/DPI、9私有case、旧locale regressions与parse/diff通过；无Cargo/build/currentdesktop retry，不关闭03AC或改变35/56，见[证据及边界](../evidence/03-postwatch-observer.md)。

- 2026-10-25 run02 observer 窄修复：真实附着成功但 pre-READY 因 `Memory 38 %` 被无空格 regex 拒绝，未创建 occupants；与 desktop 38% 无数值冲突。仅允许 formatter 已支持的单 ASCII 空格，actual-function 捕获回放 RED→GREEN（145 brackets：142 matching / 1 sampling / 2 race；修改数值仍拒绝），30 bilingual checks / 9 私有 cases / parse / diff通过。无 Rust/build/fullgate/currentdesktop retry；run01、run02 failed和正常退出清理限定均保留，03 AC与35/56不变，见[证据](../evidence/03-observer-percent-space.md)。

- 2026-10-25 startup 窄修复：`4d6ee551` 修正 actual observer 的中英日志路径/内存解析，并为普通 Cargo example 嵌入现有 app manifest。实际 example 在不可见私有 desktop 两次复现与 live 相同的 layered-child 错误，manifest-only 后通过；27 parsing checks、9 私有 observer cases、19 taskbar tests、strict all-target Clippy/fmt 通过。未重试 current desktop/SAB 或创建 occupants，不改变本票进度/AC；独立两轴审查与合流仍由根执行，见[源码、hash、边界](../evidence/03-acceptance-startup-fix.md)。

- 2026-10-23 v2最终：39 raw大小/hash已核，同原details PID4060/HWND264102、taskbar PID2820/HWND528842完成120→144，capture前双144稳定43.8354475秒；四实际PNG由根两次独立视读接受，三原handle exit0、03:49:27实际144 / owned0 / 数据Run未变。当前parent/buttons.right同为2193，绝对旧基线不全等不改写。详见 [v2最终证据](../evidence/03-11-dpi-1216818c-v2-final.md)。该DPI部分补齐11缺口，但03通知区宽度等AC未齐，保持in-progress；03不随11 / 13 / 37闭票，23 / 48仍未完成。

- 2026-10-23 修复后部分实测：121包details原HWND659268完成120→144并在返回144后观察34586ms；180秒observer正常通过但结束时仍120，故不是完整pair。capture唯一拒绝为协调器出生时间DateTime隐式argv丢小数，实际EXE / birth / hash未变；没有重试或成对capture像素，observer自带PNG未独立视读。三个原handle exit0，实际144 / owned0 / Run与原版native数据不变；同root / parent / buttons，parent和buttons.right均2157→2193，detach=Ok(Restored)，不猜原因或声称绝对旧边界恢复。28 raw size/hash已核，见 [121实测限定](../evidence/03-11-dpi-1216818c-partial.md)。当前仅原生部分通过，视觉 / 完整pair / 通知区条件继续保留，03 / 11 / 13和23 / 48不变。

- 2026-10-23 修复合流：`f00240b59b4832c82dfc86c3a9d68825846b08df` 已ff-only合入，生产 / 测试等于审查及测试候选 `1216818c`；TaskbarCreated仍记录并清托盘标志，恢复交给既有250ms timer。私有真实SetWindowPos→同步通知red→green同时验证托盘恢复、唯一visible / 无重叠、normal exit及空间恢复；65 suites 238/0/3、两轴各0、10 raw hashes已核，合入后fmt / diff check通过，未重跑suite或实机。第二次production-hook私有红例在诊断转储阶段停滞的原记录保留。新121源码包已由根构建，尚待核包 / 协调实际复测；不把私有等待上限当真实5秒或DPI通过，见 [修复证据](../evidence/03-dpi-reentrancy.md)。03 / 11 / 13 / 37及23 / 48不变。

- 2026-10-23：新包源码 `d066c5e5`、BuildID `0.1.0-d066c5e5aea9-1792810720730`；真实 READY 后用户切 125%，详情 HWND199400 / PID6556 已120，协调器同时看到任务栏 HWND199532 / PID2904 仍144。任务栏 UI tid25468 在 `03:02:51.522Z` 记录借用 panic，+91ms cannot-unwind，Application Error `0xC0000409`；observer 自身为 >1s clipped / overlapped，因果不凭失败文本猜定。用户恢复150后实际144、0 owned / 0 HWND、按钮基线和数据 / Run 一致，未重试 / 修系统 / 重启 Explorer。25 raw 哈希及新包关键产物已独立核对；dump / event 仅外部指针与哈希，不提交 dump 或用户路径。详见 [本次失败记录](../evidence/03-11-dpi-d066c5e5-failure.md)。当前先由独立 `fix03-dpi-reentrancy` 修复并离线复核，再新协调；不关闭03 / 11 / 13，不改变23 / 48。

- 2026-10-17 第三次 DPI 尝试：真实 READY / 三次数值匹配通过，411 次详情观察均 DPI144；无 DPI120 / PNG。当前阻碍为用户报告的 custom scaling 状态，未注销或再次缩放。原计划 60 秒响应门槛与实际 READY 后 102.1230281 秒 WM_CLOSE 分开记录；中断详情 / observer exit1、桌面 exit0 / restore、0 owned、原版 / native / Run 未变的限定见[脱敏摘要](../evidence/03-11-dpi-third-attempt.md)和[22 文件核对](../evidence/03-11-dpi-third-attempt-merger.md)。本次只记证，不测试 / 实机 / resolve；用户要求本轮收尾后暂停。

- 2026-10-15：任务 02 已合入并通过当前 StartAllBack 实机检查；认领到独立分支 `codex/ticket-03-recovery`，由 GPT-6.1 Sol 实现。
- 2026-10-15：已实现公开 reconcile、250 ms 重试、布局/DPI 测量和 generation 清理检查；独立不可见 native fixture 已通过布局与重建测试。真实 Explorer 重启、占用/缩放变化及逐次恢复耗时仍待协调验收，保持 in-progress。详见[验证说明](../evidence/03-verification.md)。
- 2026-10-15：实现已通过只读规范/需求审查，并在 `5338444300b6` 合入任务 07 最终状态之后的集成分支。fmt、all-target check、38 个测试（含 11 个 taskbar native fixture）、strict Clippy 与构建通过，精确 EXE/PDB 和当前 revision 构建身份已保存；协调独占时段后的真实任务栏基线、菜单/打开入口与正常退出恢复通过。本次没有执行 Explorer/DPI 变更，观察无 root 重建事件，不计作恢复验收。真实恢复、DPI 与通知区宽度验收仍待协调，Progress 保持 in-progress，见[集成验证](../evidence/03-verification.md#与任务-07-集成后的检查)。
- 2026-10-15：已执行一次授权真实 Explorer 重启，新 root 首次观察后 311 ms 恢复唯一 child 和菜单，但最后退出失败，因此整体 failed，按约定停止后两次。私有不可见 desktop 的真实 Win32 runner 确定性复现：恢复前 tooltip 失败被永久保留为最终退出错误。最小修复保留失败日志并解除其对正常退出的污染；退出标记真实写失败仍返回错误。两个回归及当前集成下 63 个测试、fmt/check/strict Clippy/build 通过。修复后未再执行真实重启，重复恢复、DPI/通知区及修复后实机退出仍 pending，保持 in-progress；本轮后暂停，详见[本次证据](../evidence/03-verification.md#首次真实-explorer-恢复与退出回归修复)。
- 2026-10-15：退出修复候选 `96b5de7` 经 Standards / Spec 两轴独立复核均为 0 项发现，已无冲突合入含 05 / 08 / 18 / 30 / 45 的集成基线。补齐私有 runner 测试依赖，集成格式、全部目标编译、81 项测试（另 1 个既有 probe ignored）、严格 Clippy 通过。未新增真实 UI / Explorer 验收，Progress 保持 in-progress。

- 2026-10-17：恢复实施后使用当前归档构建完成余下两次授权 Explorer 重启，分别在首次观测新 root 后 248 ms / 419 ms 恢复唯一 child，菜单、退出码 0 和预留空间清理通过。用户明确暂缓真实缩放验证；通知区宽度专项仍缺证据。准备检查的脚本与初始几何失败材料均保留，未全部 resolve，见[恢复后验证](../evidence/03-resume-verification.md)。

- 2026-10-17 DPI 工具合流：最终冻结 `7d0da952` 已无冲突合入为 `2b9bac657fdaf6a3e5956b85adbbb0b63497d65d`，仅五个 tooling / 文档文件，无生产 / manifest 改动。原 Spec 0、Standards P2 同步 PrintWindow 与其删除后的 closure PASS / final Spec 0 均保留；原 224 pass / 3 intentional ignored、strict Clippy / fmt 和最终静态解析 / 声明编译已核对，没有重复全套或执行观察脚本 / 构建冻结产物 / UI / scaling。见 [03/11 工具合流](../evidence/03-11-dpi-tooling-merger.md)。它只准备后续真实 120→144 及独立像素验收，不关闭缩放或通知区宽度缺口；Progress / 验收框不变。

- 2026-10-17 observer 启动窄合流：候选 `a9c5bd4d` 已无冲突合入为 `67d06c1f7e297bfd53119081ab901845c522203d`，四个 tooling / 私有回归 / 文档文件与两轴 PASS 0 的审查源相同；保留先前 27 合流与冻结双 EXE / service 来源，未重建。私有 actual-function 延迟 737 ms、错误归属 30 ms、有效 hung 433 ms / error 1460 覆盖启动边界；原 GBK 实机失败未保留 child HWND，不能证明 live child 为零，原中断详情 exit 1 / 未真实 DPI 过渡及清理限制均保留。见 [启动合流记录](../evidence/03-dpi-startup-merger.md)。合并者未执行 build / suite / native / UI / scaling / SCM；Progress、未完成框及 23/48 不变，后续实际缩放由根另行协调。

## 验收条件

当前限定：`23609f7d` 完整 pre-READY 修复已两轴 PASS 0 并无冲突合入 `a95abec988f1b6f15f183a712657e6f438d59da0`。两例各三次匹配且间隔 >=1100 ms、七例失败的私有摘要/source identity 已核对，未改变产品或旧冻结双 EXE；第二次 live 是 child1002 gate 通过后 taskbar 内存不可用 / desktop1001 采样中，不能再称 both sampling。历史延期/失败记录保留，当前原因由上方执行状态及[完整 pre-READY 合流记录](../evidence/03-dpi-preready-merger.md)说明。未新增 live / scaling 验收，Progress 和以下框不变。

- [x] 在首版目标环境调整任务栏按钮占用、通知区域及显示缩放后，监控内容保持可见可操作，不把持续重叠、裁切或仅托盘运行视为通过。
- [x] Explorer 重启期间允许任务栏消失；从任务栏窗口重新建立起计时，5 秒内恢复嵌入显示。
- [x] 重建后恢复同一监控内容和菜单入口，不产生重复窗口；不要求消失期间显示临时悬浮窗。
- [x] 捕获并记录附着、环境变化、重建、恢复结果和失败原因，时间证据足以计算恢复耗时。
- [x] 反复执行重建和布局变化仍可正常退出；保留实际版本、步骤与逐次恢复耗时的记录。
- [x] 若目标环境无法满足持续嵌入或恢复时限，保留未通过状态并说明约束，不降格为托盘验收。

2026-10-25：用户新授权的一次当前SAB占用检查在创建occupants前停止。独立根诊断为英文，旧observer仅匹配中文日志前缀；同次另有layered child创建失败/错误码0，尚不归因。app正常退出/PID8060消失，原数据/Run快照相同，无自动实测重试；[失败与准备边界](../evidence/03-notify-width-run01-startup.md)保留13份原始材料及实际函数离线RED。03/32/49及原AC/依赖/35-of-56均不变，现转入隔离修复和双审。


2026-10-25 code-only progress: bilingual observer parsing and ordinary example manifest/private startup fixes are accepted at root-tested `d8d25ff`; all six gate phases exited 0. See [code acceptance receipt](../evidence/20261025-run-startup-two-fix-acceptance.md), including the eight-second initial-wait qualification. Failed SAB run01 remains failed; no actual retry has run, and coordinated live authorization is pending. Original ACs/dependencies and in-progress state remain unchanged.

## Answer

2026-10-25，依据[最终实际屏幕及原六AC映射](../evidence/03-final-screen-and-closure.md)正式完成03。占用、实际通知区宽度、实际DPI过渡、三次Explorer恢复、公共操作及正常退出证据累计覆盖原票；最新文字闪烁由私有production-path RED→GREEN、实际OLD复现 /FIXED有限采样和用户直接确认支持关闭。源码 /采样 /交互阶段限定、旧失败及raw分类保留，不称全部最新源码物理矩阵或全环境保证；22首版、23七天、34原生Win11满栏及48仍未完成。上方各次in-progress /pending记录为其当时历史。
