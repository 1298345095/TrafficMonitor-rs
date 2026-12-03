# 保持行为的优化边界与 I/O 实验分离

## 决策

优化分支 `codex/performance-snapshots-first-batch` 保留减少重复复制和投影计算的改动，恢复逐条历史保存与显式查询，并把连接表最新版本收敛为一个短锁。该分支的服务端与客户端继续使用同步 NOWAIT 命名管道，区间邮箱在完整帧同步写出成功后立即确认消费。

Overlapped I/O 在独立分支 [`codex/overlapped-pipe-experiment`](https://github.com/1298345095/TrafficMonitor-rs/tree/codex/overlapped-pipe-experiment) 维护。该分支从整理后的主优化分支建立，集中评估写入拥塞时保留连接和回复的行为及代价；实现、实验用例和测量记录见该分支的 [Overlapped 管道实验说明](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/overlapped-pipe-experiment/docs/experiments/overlapped-pipes.md)。

| 路径 | 上述优化分支的保留选择 | 依据 |
| --- | --- | --- |
| 桌面快照和历史视图 | 保留 ArcSwap、不可变 Arc 和原写入门 | 已有多个界面读者，发布版本直接用于缓存失效 |
| 连接表最新版本 | `Mutex<Option<Arc<ConnectionSnapshot>>>` | 原生查询在锁外；实际直接读取者为采集线程，短锁内只 clone/replace Arc |
| 连接表在采样与 lease 间传递 | 保留 Arc、Serde rc 和按需 COW 裁剪 | 相同版本共享；只有回复预算不足时复制并裁剪 |
| 进程行、排行、历史分页 | 保留投影和共享结果 | 减少相同输入下的重复排序、行复制和最大值计算 |
| 主机历史查询 | 一个输入 Arc；后台构造原有 BTreeMap 模型 | Apply/All 继续显式重查；空历史 All 按点击时本地日期取范围 |
| 进程历史保存 | 每条 Observe 入账后保存 | 保留队列积压时的逐条持久化点及原错误重试路径 |
| 服务端 IPC | 同步 NOWAIT；写出成功后立即确认邮箱前缀 | 保留现有轮询、连接失败处理和消费时点 |

主机历史后台任务仍需复制 rows 并构造查询模型；这项工作移至后台。逐条历史保存保留原磁盘写入频率。连接表读取增加一次短 Mutex 获取，同时移除原有 ArcSwap 与独立发布锁的组合。以上选择优先保持既有行为和较小的状态空间，具体共享与缓存失效条件见 [ADR 0014](0014-shared-tables-and-bounded-history-batches.md)。

## 优化分支的 IPC 边界

服务端保持 8 个管道实例、现有安全描述符、first-instance 检查和远程客户端拒绝策略。服务端与客户端均使用 message/read-message 模式及 `PIPE_NOWAIT`，通过同步 Win32 调用尝试读取或写入。服务端读到完整请求后执行原有 OS 身份校验并分派；常规回复遇到管道空间不足或写入失败时，按原路径断开当前连接，继续处理其他实例。原 NOWAIT 路径已提供慢连接的非阻塞隔离。

区间回复继续借用邮箱中的 `ProcessSnapshot` 序列化，单帧上限保持 1 MiB。服务端在同一次分派中编码、写出和确认：完整帧写入成功后删除已编码前缀并清零本次报告的 lost；失败则释放该连接的 lease。邮箱保持 32 条、2 MiB 上限，驱逐的采样继续累计为丢失数。

服务循环保留每轮末尾的 20ms 等待。桌面 IPC worker 在已请求采集且已连接时使用 40ms 通道等待，否则为 200ms；命令到达可提前唤醒。正常桌面控制器使用一个 `PendingRequest` 表示在途请求，处理完当前回复后再发起后续请求，两秒回复期限保持。服务 PID 核验、SQOS、回复解析、选择 epoch 和重新连接流程均沿用原实现。

## 独立实验的评估目标

Overlapped 实验的新增能力是：写入空间暂时不足时保留该连接及尚未完成的回复，后续继续推进，并保持同一连接的请求和回复顺序。这个选择会增加在途 I/O、回复寿命和完成确认的状态，随实验分支单独验证和维护。

上述优化分支与独立实验的比较基线都保留服务端 20ms 和客户端 40ms/200ms 的轮询节奏，正常桌面请求也继续单个在途。收益尚未实测；需要分别记录正常交互与慢读者场景下的 CPU、唤醒次数、端到端延迟、重连次数和内存占用，再判断保留在途回复是否值得其实现复杂度。详细操作状态、取消清理和相关测试由[实验说明](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/overlapped-pipe-experiment/docs/experiments/overlapped-pipes.md)记录。

## 优化分支验证范围

历史测试观察真实文件的逐条保存、水位、导入回执和失败重试。连接表与 UI 保留共享版本、COW 隔离、退役竞争和缓存失效用例；同步管道沿用现有协议、lease、回复预算、断开恢复和邮箱前缀消费测试。

在现有 E: target 目录启用增量编译并串行验证：

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p traffic-monitor-core --lib --locked -- --test-threads=1
cargo test -p traffic-monitor-core --test service --test process_connections_pipe --test network_protocols --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --lib --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::process --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::history --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --test process_history --test process_import --test source_handoff_history --test history_browser --test host_history --test host_history_import --locked -- --test-threads=1
```

## 实现依据

- [优化分支的管道 I/O 与帧写入](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/performance-snapshots-first-batch/crates/core/src/service/native.rs)
- [服务循环](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/performance-snapshots-first-batch/crates/collector/src/runtime.rs)、[桌面 IPC worker](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/performance-snapshots-first-batch/crates/desktop/src/process_monitor/controller/worker.rs)和[单请求在途状态](https://github.com/1298345095/TrafficMonitor-rs/blob/codex/performance-snapshots-first-batch/crates/desktop/src/process_monitor/controller/pending.rs)
- [Win32 管道类型、读取和等待模式](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-type-read-and-wait-modes)
- [Win32 同步与 Overlapped I/O](https://learn.microsoft.com/en-us/windows/win32/ipc/synchronous-and-overlapped-input-and-output)
