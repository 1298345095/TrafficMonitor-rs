# 收敛采集错误元数据构造

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

ETW、连接查询、TCP/UDP 回退和服务重复从 io::Error 构造操作名、Windows 错误码与显示消息。复用 CaptureError::from_io 合并相同装配；保留各原生适配器已有的 HRESULT 解码、无符号状态码范围处理与自定义状态消息。

- [x] 合并重复装配，保留三个字段及序列化形式。
- [x] 保留原错误码语义、失败状态、回退与资源生命周期。
- [x] 采集、管道协议、服务和桌面相关回归及静态检查通过。

13 个调用位置复用同一构造方法，覆盖 ETW 启动/心跳/TDH 错误、连接查询与后台线程启动、TCP/UDP 原生适配和服务拓扑查询。保留 error.raw_os_error() 的 Some/None 语义及原始消息；DTO 不新增来源链或改变 IPC 形式。

核心/服务回归 130 项、桌面错误说明/协议/连接查询/排行回归 20 项，合计 150 passed / 0 failed / 0 ignored。全工作区/全目标/全特性 Clippy（-D warnings）、fmt 和差异检查通过。

日志：`E:/RIIR/TrafficMonitor-rs-notes/capture-errors-20261205/` 的 `core-service-tests.log`、`desktop-tests.log`、`clippy.log`。
