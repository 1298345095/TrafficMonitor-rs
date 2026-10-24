# Ticket 38 Spec review — 1 P2

固定比较 `be4491b097763d148be40d25af469d79d8fd8ce5...29fe8a4667437c35314453808bd238df5a1fa32e`；单提交、clean候选。下列源码路径相对 `C:/Users/ctrls/.codex/worktrees/ticket38-actions/TrafficMonitor-rs`。只读；未运行build/test/native/Shell/结束进程/SCM/CPU。

## [P2] 成功结束的展示标记会被下一次controller发布覆盖

**规格：** `.scratch/rust-rewrite/issues/38-process-context-actions.md:25`：“成功结束后界面与历史状态正确更新”。

**位置：** 新增 `src/process_details.rs:125–132` 与 `src/process_details_window.rs:678–686`。成功结果仅对UI持有的model调用 `mark_exited`；`Arc::make_mut` 将退出集合写入该副本。实际生产 `src/desktop.rs:408–413` 在下一次revision变化时执行 `process_details_model.replace(view.retained_activity())`。`src/process_monitor/controller.rs:51–52,199–202` 返回/发布worker自己的activity副本，未收到该退出标记。

**触发/影响：** 用户成功结束A，随后发生正常采样、刷新或采集状态发布。新model覆盖本地标记，`is_exited(A)`重新为false；“已退出”状态消失，尚在快照中的旧连接可能重新出现，最终流量区间又可显示非零速率/活跃。累计仍被保留，但所要求的结束后展示不稳定。应让PID+birth退出展示状态跨真实publisher→UI替换保留，并继续接受最后区间一次。

现有 `tests/process_actions.rs:169–212` 始终对同一个已标记model调用 `update`，没有经过生产的整对象替换，因而不能锁住此问题。回归应覆盖已标记UI副本被下一份实际retained-activity投影更新的接缝。

## 其余范围与证据边界

未发现其他具体规格偏离/范围扩张：`ActionTarget::from_row`拒绝聚合目标并冻结成员；菜单/确认不持RefCell借用，结果保留原目标；native结束使用同一普通权限handle核birth/存活及有界后台等待；文件定位以PIDL精确选择、properties verb及STA后台执行，无服务提权/进程树结束接口。

真实controlled-child与私有路由/mock已有针对性材料；**实际Explorer选中文件和系统属性窗口尚未观察**，mock的Dispatched不代替可见Shell证据。该未测范围保留，但不单独当作源码P2。最终all-targets/Clippy/bins/example gate仍在进行，本报告不将其记为通过。
