# 保持行为的优化边界与服务端 Overlapped I/O

## 决策

保留减少重复复制和投影计算的优化，恢复逐条历史保存与显式查询，并把连接表最新版本收敛为一个短锁。服务端命名管道使用 Windows Overlapped I/O，客户端请求接口及桌面控制器的等待流程继续沿用原实现。

| 路径 | 当前选择 | 依据 |
| --- | --- | --- |
| 桌面快照和历史视图 | 保留 ArcSwap、不可变 Arc 和原写入门 | 已有多个界面读者，发布版本直接用于缓存失效 |
| 连接表最新版本 | Mutex<Option<Arc<ConnectionSnapshot>>> | 原生查询在锁外；实际直接读取者为采集线程，短锁内只 clone/replace Arc |
| 连接表在采样与 lease 间传递 | 保留 Arc、Serde rc 和按需 COW 裁剪 | 相同版本共享；只有回复预算不足时复制并裁剪 |
| 进程行、排行、历史分页 | 保留投影和共享结果 | 减少相同输入下的重复排序、行复制和最大值计算 |
| 主机历史查询 | 一个输入 Arc；后台构造原有 BTreeMap 模型 | Apply/All 继续显式重查；空历史 All 按点击时本地日期取范围 |
| 进程历史保存 | 每条 Observe 入账后保存 | 保留队列积压时的逐条持久化点及原错误重试路径 |
| 服务端 IPC | 单 owner、每实例一个顺序 Overlapped 操作 | 内核等待数据或写入空间，owner 继续处理其他实例 |

主机历史后台任务仍需复制 rows 并构造查询模型；这项工作移至后台。逐条历史保存保留原磁盘写入频率。连接表读取增加一次短 Mutex 获取，同时移除原有 ArcSwap 与独立发布锁的组合。以上选择优先保持既有行为和较小的状态空间。

## 管道操作与所有权

服务端保持 8 个实例、现有安全描述符、first-instance 检查和远程客户端拒绝策略。每个实例以 `FILE_FLAG_OVERLAPPED` 创建，保留 message/read-message 模式，使用默认等待模式。正常请求为 16 字节，fixture 请求上限为 4096 字节，因此服务端读缓冲取 4096 字节；超出该范围的消息按非法请求断开。回复继续遵守 1 MiB 帧上限。

每个实例串行处理 connect、read、write。地址稳定的 OVERLAPPED、字节计数和 manual-reset event 归实例所有；读写缓冲由该实例独占持有。同步完成直接使用本次调用结果；`ERROR_IO_PENDING` 表示已启动且尚待完成，后续通过 `GetOverlappedResult(..., false)` 查询。`ERROR_PIPE_CONNECTED` 覆盖客户端先于 ConnectNamedPipe 到达的正常时序。

服务端完成整个请求读取后执行原有 OS 身份校验和分派。回复待写期间，该连接只推进写入；写入完成后再读取下一条请求。这样身份校验始终对应刚完成的消息，同一连接的选择、刷新、release 和回复保持顺序。其余实例继续由现有 poll 循环推进。

断开和 Drop 先调用 `CancelIoEx`，再通过 `GetOverlappedResult(..., true)` 等到该操作结束，随后释放缓冲或重用 OVERLAPPED。取消与正常完成的竞争沿同一路径收尾。常规 poll 保持非阻塞；取消清理需要等待 Windows 完成操作，这是保留内核引用地址有效性的必要条件。

客户端继续使用现有同步 NOWAIT handle，`request_*()` 的成功仍表示完整请求已写出；原服务 PID 核验、SQOS、回复解析和两秒回复期限保持。现有 `windows` 绑定已提供所需 API，新增适配仅负责本协议的顺序请求、所有权和取消边界。线程数、运行时和依赖集合维持原结构。

## 区间回复的完成确认

序列化继续借用邮箱里的 ProcessSnapshot，编码出的 Vec 持有这次回复的完整内容。开始写入时，邮箱记录已编码前缀中仍留在队列的条数，并把本次已报告的 lost 计数与之后的损失分开。

写入等待期间，新采样继续按 32 条、2 MiB 上限进入邮箱。驱逐已编码的前缀时，只减少待确认条数，因为该采样已存在于在途回复；驱逐之后的未发送采样时，继续累加新的 lost。写入完成只删除原前缀尚留在队列的部分，新增采样和新增 lost 均保留。写入失败则依原断开路径释放整个 lease。

每连接最多额外持有一份编码回复，最大 1 MiB。8 个实例的请求缓冲合计上限为 32 KiB，另有 8 个 event 和小型操作状态。已有管道内核缓冲与邮箱上限保持。慢客户端的回复等待由该连接承担。

## 预期收益与验证范围

确定的结构变化是服务端预先提交读取，以及写入空间不足时保留在途回复并让其他连接继续处理。采集循环原有 20ms 等待保持；idle 唤醒次数、CPU 和端到端延迟的变化需要 Windows 实测。

回归分别覆盖三个边界：native 实管道的即时/pending 完成、消息边界、取消和实例复用；邮箱在写入等待期间的条数/字节驱逐与丢失计数；服务端慢客户端隔离及同一连接的 FIFO 回复。历史测试观察真实文件的逐条保存、水位、导入回执和失败重试。连接表与 UI 保留共享版本、COW 隔离、退役竞争和缓存失效用例。

在现有 E: target 目录启用增量编译并串行验证：

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p traffic-monitor-core --lib --locked -- --test-threads=1
cargo test -p traffic-monitor-core --test service --test process_connections_pipe --test network_protocols --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --lib --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::history --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --test process_history --test process_import --test source_handoff_history --test history_browser --test host_history --test host_history_import --locked -- --test-threads=1
```

## Win32 依据

- [同步与 Overlapped I/O](https://learn.microsoft.com/en-us/windows/win32/ipc/synchronous-and-overlapped-input-and-output)
- [单线程 Overlapped 管道服务端示例](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-server-using-overlapped-i-o)
- [ConnectNamedPipe：等待模式和连接竞态](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-connectnamedpipe)
- [CancelIoEx：取消后完成确认与缓冲寿命](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
