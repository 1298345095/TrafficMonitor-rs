# Ticket 37 Spec review — PASS，0 项发现

只读比较 `6074886794ad67e37a662f45292469961afc7492...7c2d4a0e45992a592dd0abf77fdde02bfbc639df`；候选 clean，feature `2494209` 加集成合并，11文件。路径/行号均属于 `C:/Users/ctrls/.codex/worktrees/resume37-signatures/TrafficMonitor-rs` 的该固定候选。未执行build/test、trust API、样本、SCM查询、native/UI或CPU观察。

未发现可操作的缺失实现、错误行为或范围扩张：

- **有效类别及离线验证：** 37票:19/22要求有效微软、其他、无签名/无效与无法验证分开。`src/process_signatures.rs:15–63`保留这些状态；`native.rs:196–301`仅LONG精确0后从成功state获取实际signer及publisher，失败有operation/status。`303–345`处理内嵌签名index；`362–475`以实际CAT/member path、handle/hash/tag及匹配admin验证，两种hash尝试后才决定Unsigned。`198–200`固定无UI、cache-only及离线revocation策略，不声称在线吊销新鲜性。
- **后台/cache/生命周期：** 37票:20–23要求Pending、不阻塞、重复缓存、文件失效及PID安全。`process_signatures.rs:118–185`使用单worker、有界通道和try_send/poll，结果按完整identity/path回写；无birth不进入验证。`native.rs:118–171`按file ID/volume/size/write/change复查，验证后核对同handle及重新打开路径，缓存最长60秒，目标3秒具备重查资格。退出不join native worker。
- **组与UI：** 37票:23及11票:19要求正确关联/同名聚合。`process_details.rs:127–145`按既有Unicode分组规则收集成员；既有`344–356`把无birth观察单列，并未从显示组遗漏成员。`process_details_window.rs:543–634`逐成员查结果、混合/未全确认显示并去重记录错误；`288–291/487–493/1023–1046`接入真实列、DPI宽度和owner-data文本，不改累计/排序语义。桌面仅`1994–1996`接既有日志。
- **范围：** spec:12/53、ADR0003:3及0007:3要求Rust功能兼容、无旧ABI。新增Windows绑定features及本地worker符合范围；GLOSSARY:19–21的进程监控仍是信息展示，没有执行拦截、信任存储修改或服务管理扩张。

**验收边界：** README:44/57/71与37票:28只授权11人工未完时先编码。提交的私有窗口/受控离线样本材料不替代真实日常界面或OS DPI验收；11/37正式closure保持held。`evidence/37-process-signatures.md:44`仍声明最终gate待记录；本报告不把运行中的日志当成功，不关闭验收。
