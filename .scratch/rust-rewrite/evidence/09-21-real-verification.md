# 09 / 21：真实服务更新与 TCP 验证

2026-10-17，用户确认现在配合服务实测，并按提示实际完成安装 Yes、取消更新 No、正式更新 Yes、卸载 Yes。显示缩放仍按用户选择暂缓。

## 精确包与环境

- 安装来源：21 candidate5，源 `19e4af44ca3e8338a502273ca2a5f94b5fbb20ea`，构建 `0.1.0-19e4af44ca3e-1792233645411`。ZIP SHA-256 `AAEF48D0519D4220CB3A08347B410428A8BEAA1A5F772A2917D25EAD34804F8C`。原干净解压位置及第二复制位置均以普通权限启动、服务 Missing、内存读数变化及退出码 0 通过。
- 更新来源：09 candidate1，源 `8ce25a1087a12ad327d33955c1d6d075da342791`，构建 `0.1.0-8ce25a1087a1-1792234269946`，含 21 修复及 27。ZIP SHA-256 `7FA4EB86B403A67A3A8BAD0F683E259B25B5A334289D4F7507F8CA1F529F6B84`。两包均已独立核对所有 12 个文件、实际 EXE/PDB 身份、构建与 OS-only 导入，不依赖开发运行库；详细清单见 21 / 09 各自 package 与 merger 证据。
- 两包、归档符号及验证工具保留于 `E:/RIIR/TrafficMonitor-rs-notes/package21-candidate5`、`package21-second-location` 与 `package09-candidate1`。GUI 为 Windows 11 `26200.9457` / StartAllBack `3.9.27` / x64 / 150%。本轮不声称其他 OS、任务栏布局、实际 IPv6 或 UDP 已验收。

## 实际更新与普通权限行为

[逐步记录](09-21-real/resume-service-session.jsonl)包含普通权限标志、实际状态、路径、内存及退出结果。旧包桌面 PID 37004 从第二复制位置安装固定服务；SCM 为 LocalSystem / Auto / `"C:\Program Files\TrafficMonitor-rs\traffic-monitor-service.exe" --service`，不是 ZIP 路径。安装后的 EXE SHA-256 为 `ED89ABBAAAC47C670E6D4948A42704B356C06398B3C763D214F694400E07CB4C`，见 [安装二进制与 ACL](09-21-real/resume-service-installed-binary.json)及[SCM](09-21-real/resume-service-installed-scm.json)。普通权限启动服务 PID 49424。

旧桌面正常退出 0；新包桌面 PID 23644 从另一解压目录启动。取消更新后 GUI 明确显示取消，旧服务 PID、Running 和哈希不变，见 [取消核对](09-21-real/resume-service-update-cancel.json)。正式更新后实际停止旧进程并启动 PID 38400，固定路径不变，EXE 哈希为 `A336C0247916152AE258CC4A8F8CCFEC6DEB3304AAA555F8EE5CF087D306027E`，与已审查新包一致，见[更新结果](09-21-real/resume-service-updated.json)。基本内存读数继续变化；没有把仅启动提权 helper 当成更新成功。

本次实际更新覆盖 Running → 替换 → Running；Stopped 保持及失败回滚由 21 的真实文件事务/SCM 边界测试验证，本次未再次要求管理员操作来重复这些状态，不冒称完成过实机故障注入。机器级 maintenance 与 service 原始日志分开保存，最后运行标记各自独立。

## TCP 受控验证

冻结的普通权限验证工具 SHA-256 为 `59F0F454F2E017945A62412A89104F6FEAAAB62D889662D28EFFA0D5930C53E3`，来自相同 `8ce25a1` 源。它本次实际执行一次：客户端 PID 50272、独立对端 PID 44448，服务 PID 38400，通过本机 IPv4 TCP 分块收发。

- 客户端上传 / 下载载荷为 4,194,304 / 2,097,152 字节；对端方向相反。
- 观察到的 ETW size 总数分别精确等于上述数值，两个端点的方向与归属匹配。本次相等是实际观察，不把它扩展为所有 Windows 路径都必然等于应用载荷的契约。
- 工具退出码 0，`passed=true`；原始快照与区间速率保存在[完整报告](09-21-real/resume09-real-tcp.json)，摘要见[日志](09-21-real/resume09-real-tcp.log)。计数仅 TcpIp Send/Recv，不叠加 Retransmit/Copy，不把两个回环端点相加冒称物理网卡流量。
- 显式停止及断连后请求数均为 0，服务空闲。随后普通权限 GUI 显式启用采集，控件 2100 展示真实进程身份、采样时刻、约 1 秒实际区间及非零速率；基础内存同时更新，见[界面读数](09-21-real/resume09-real-ui.json)。这次 GUI 观察为背景真实流量，与前面的受控字节验证分开记录。释放 GUI 请求后回到空闲，见[停止后界面](09-21-real/resume09-real-ui-stopped.json)。

## 卸载与数据

用户确认卸载后 SCM query 返回 1060，固定 EXE 及空安装目录不存在，机器日志保留。桌面 PID 23644 退出码 0；重新启动 PID 51716 仍为普通权限、服务 Missing、基础内存可读，再次退出码 0。最后查询无本次产品、服务及 TCP helper 残留。

[清理记录](09-21-real/resume-service-cleanup.json)核对四个原版配置/历史文件与[之前哈希](09-21-real/resume-service-legacy-before.json)完全相同。未实际导入旧用户数据。新版基础监控在运行中会正常累计自身流量，因此不声称新版历史逐字节不变；维护过程没有删除用户目录。原始机器与桌面日志均在同一证据目录，按 PID / build / run ID 关联。

09 / 21 是否完成由独立验收复核此材料后确定；当前文件不代替首版 22、后续自动恢复 14、登录生命周期 15 或七天试用 23。
