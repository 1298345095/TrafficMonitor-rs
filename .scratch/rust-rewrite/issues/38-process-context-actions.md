# 38: 进程右键操作

**What to build:** 用户从进程详情定位文件、查看文件属性或结束选中的进程，操作结果和权限不足清楚可见。

**Blocked by:** [11：实时进程详情表](11-realtime-process-details.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 794原GUI Properties的“桌面 / 此项目的属性未知”失败保留。5072对照准备原PASS后新增路径P2，b44只修字面且两轴closure通过；已授权b44 run01只有一次baseline，用户报告“什么窗口都没有”，未收窗口census / 截图，Properties仍未过、原确切症状未复现，未放行variant。约57.405秒显式finish、原handle Exit0，EXE / target hash不变。没有debug / runtime合流或修复结论；AC / Progress保持in-progress、27 / 48不变，下一步由根另行安排。

**认领：** 2026-10-23，11 / 13 / 37 已 resolved，基于集成 `e15f105049d49771caea6ebe666b9877c41ab464`，在独立 managed worktree / `codex/ticket38-actions` 实施。先沿用户已确认的公开操作边界逐项 red → green：精确成员目标在菜单 / 确认前冻结；文件定位 / 属性 / 明确确认后的单实例结束与结果；普通权限同句柄 birth 复核；保留末区间与累计。沿用 13 的 path 和 37 的 set_log，不新增服务特权接口或重复缓存。受控 inert 子进程和私有桌面 fixture 可执行；真实可见 Explorer / 属性须准备具体 fixture 后另由根协调，不自动操作用户桌面。本条仅认领与计划，不表示任何验收已完成。

## 验收条件

- [x] 右键操作针对明确的单个进程实例或文件；聚合行能够明确选择目标，不含糊地结束整个同名组。
- [ ] 可定位已有可访问的程序文件并打开系统属性；路径缺失或文件已消失时给出实际反馈。
- [x] 结束进程由用户明确操作触发，操作前核对目标仍对应所选实例，避免 PID 重用导致作用于另一进程。
- [ ] 普通权限可完成允许的操作；权限不足时报告失败，不把采集服务扩展为任意特权操作接口。
- [x] 成功结束后界面与历史状态正确更新；取消、进程提前退出和访问被拒绝都有可理解结果。
- [ ] 通过受控测试进程验证三类操作和失败路径，不以终止无关用户进程作为验证手段。

## 当前实施与证据（2026-10-23）

源码 / 测试冻结 `794318a9816535313649d27d4f7763ad89ded376`，普通 desktop 后台完成精确成员菜单、PID+birth 同句柄结束、文件定位 / 属性边界和明确反馈；没有新增服务特权接口、重复路径缓存或组结束。原 Spec P2（下一 controller publication 覆盖结束标记）已用真实 desktop replace red→green 修正；两轴最终均 PASS / 0 remaining。最终 fmt / strict Clippy / bins+manual example build 通过，全目标72 suites /252 passed /0 failed /6 ignored（含1项由行为测试显式启动的 child-only fixture）。

详见 [38实施、验收映射与原始材料](../evidence/38-process-actions.md)。受控真实 native 仅结束自己创建的 inert 子进程；取消 / birth mismatch / unknown birth 不动，另一同名子进程继续运行；提前正常退出和最后区间不重计有回归。窗口拒绝5来自受控 OS adapter，实际可见 Explorer 文件选择和系统属性尚未启动，不能以 mock Dispatched 代替。因此文件 Shell 的普通权限可见流程及三类受控可见步骤仍待根新协调，Progress 保持 in-progress，不 resolve38或增加26 /48数量。

静态 EXE/PDB 与精确操作/清理说明已放在 `E:/RIIR/TrafficMonitor-rs-notes/manual-actions-794318a-20261023`，BuildID为`0.1.0-794318a98165-1792816231746`；用户仍可正常使用电脑，本次不自动打开可见 Shell。

专属合并者已从clean `be4491b` ff-only合入精确final `f1d47d91dc75cb17254b769e7df5317d5eba7c8d`；15 blobs / 29 raw及LF规范化 / 2静态产物身份均核，合流后fmt与排除原始日志的源码 / MD / JSON diff check通过。10份Cargo日志EOF提示保留，不把全patch宣称无警告。仅代码交付、不闭票，未重跑suite/build/native，见 [38合流复核](../evidence/38-merger-review.md)。

## Answer

**仍未完成。** 2026-10-23 根在用户新授权后启动一次冻结helper；用户实际Properties报告为“桌面 / 此项目的属性未知”，验收失败。Locate requested/dispatched不能替代独立Explorer选择确认；ShellExecuteExW为BOOL、binding Ok(()) / Dispatched不是已观测的native HRESULT / S_OK，数值hInstApp及Shell内部实际目标未记录，不猜根因。

没有取消 / 确认结束阶段，完整日志0 terminate请求；helper6928 / A27744 / B34600均由原handle确认正常Exit0，observer exit0。首次created-before-show visibility竞态原样保留，同一实例随后只读确认可见，不是第二次launch或产品crash。19组raw原件 / 副本及15冻结blob核对通过，见 [失败及清理摘要](../evidence/38-visible-failed-run-01.md)与[脱敏清单](../evidence/38-process-actions/visible-failed-run-01-inventory.json)。此前AC1/3/5自动证据不改，2/4/6继续未勾；不新增runtime修正、测试或实机重试，不合39代码，不改变26 / 48。

### 后续b44对照baseline（仍未完成）

原5072准备两轴PASS、随后Spec路径字面P2及b44两轴窄closure均保留；5072未launch，b44 actual run01为根新授权的一次baseline。production perform约60ms后Dispatched，随后约57.405秒由根显式finish，原handle Exit0；用户报告“什么窗口都没有”，本轮没有census或截图，既未通过Properties，也未复现原Desktop确切错误，根未授权PIDL variant。EXE / 目标hash不变，10组原件 / 副本及两包receipt已核，详见 [b44准备 / 实际结果与哈希](../evidence/38-properties-b44-baseline-run01.md)。这不是修复或根因证明，不合debug branch / runtime，AC仍1/3/5已勾、2/4/6未勾，38in-progress及27 / 48不变。

用户后续澄清报告包括主窗口；b44本来隐藏console且不建details主窗，根事前未讲清该预期。不将原报告缩窄为只缺属性页，也不记为产品GUI启动失败；此澄清已随最新外部SUMMARY及哈希收录。

### 后续真实GUI对照及生产修正送审

根新协调的bcc GUI run01已恢复真实主窗/成员选择及两个live inert children：用户确认A定位正确，实际production Properties复现原Desktop错误；同worker/同目标/同参数仅改显式owned PIDL后，用户确认正确显示目标EXE属性并正常关闭。原handle及两child EOF均Exit0。一次同session固定顺序对照的order/cache边界与17组raw/source/receipt hashes保留，不能推广为所有Windows lpFile不合法。

基于含46的9e658859，生产文件操作现在共用既有绝对PIDL并向Properties明确传lpIDList / lpFile=null，其余mask/STAguard/权限/日志/本地化不改；真实构造边界只读capture回归RED→GREEN，加既有5项非UI动作共6/0；fmt、all-target strict Clippy、bins编译通过。详见[真实对照及PIDL修正](../evidence/38-properties-pidl-fix.md)。本条仅送审，不合旧debug host、不预勾原六AC或改变Progress/resolved数量；原manual Cancel/End未执行部分仍按原证据审核。

