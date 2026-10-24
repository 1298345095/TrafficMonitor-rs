# Ticket 38 P2 closure — PASS，0 remaining findings

窄复核 `29fe8a4667437c35314453808bd238df5a1fa32e → 794318a9816535313649d27d4f7763ad89ded376`，clean候选。原始 [P2报告](E:/RIIR/TrafficMonitor-rs-notes/ticket38-spec-review.md) 保留。本次未运行测试/native/SCM/Shell/GUI/进程操作。

原P2针对38票:25“成功结束后界面与历史状态正确更新”，现已关闭：

- `src/process_details.rs:121–151` 把退出集合移出collector-owned `Arc<ActivityState>`，精确按PID+birth建立本地presentation overlay。`replace_activity:129–132`替换真实累计投影时保留仍被authoritative retained成员引用的退出键，并剪裁孤立键。
- 生产 `src/desktop.rs:408–415` 已从整model覆盖改为实际调用该公共seam。controller源码/累计没有改动；新birth不继承标记，旧birth仍Ended；默认空投影清除overlay。
- `tests/process_actions.rs:215–269` 覆盖真实替换模式、collector未被本地结果改写、最后区间只累计一次、Ended显示、连接隐藏、PID复用及空投影剪裁。现有 `ticket38-desktop-replace-red.log:7–17` 在退出标记断言实际失败；green:5–8通过。

新增窄diff无剩余规格问题：`process_details_window.rs:661–670,695–696`只在action结果变更时重写EDIT，自动刷新保留选区；selection-green:5–8及window测试:276–283覆盖读取/复制。`tests/process_details_dpi.rs:105,228,253–275`纳入2807的PMv2/字体，改用相对不重叠关系，仍保留最小表格宽高与边距语义，未削弱为仅“存在控件”。native测试变化仅把inert子fixture设为显式child-only入口，不改变production effect。

`ticket38-post-review-targeted.log:5–53`记录针对性通过。最终full gate仍在运行，不据此宣称通过；真实可见Explorer/属性验收仍待协调。本结论关闭该源码P2，不等于关闭整张38票。
