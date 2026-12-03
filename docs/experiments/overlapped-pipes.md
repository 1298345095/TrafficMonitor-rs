# 服务端 Overlapped 管道实验

## 状态与比较基线

实验分支：`codex/overlapped-pipe-experiment`。比较基线：`codex/performance-snapshots-first-batch`。实验分支承载服务端 Overlapped 传输、相关邮箱状态及回归测试；基线分支保留同步 NOWAIT 传输。

| 对照 | 固定代码提交 |
| --- | --- |
| A：优化主分支基线 | [efc4e436822078c6e48d39c066f4d7c5daed60c2](https://github.com/1298345095/TrafficMonitor-rs/commit/efc4e436822078c6e48d39c066f4d7c5daed60c2) |
| B：Overlapped 实验实现 | [480cd3700a818cc2a19dedc6cfc557f7a5102a73](https://github.com/1298345095/TrafficMonitor-rs/commit/480cd3700a818cc2a19dedc6cfc557f7a5102a73) |

每次验证记录实际构建的完整 commit、构建参数与运行结果；上述提交用于冻结本轮 A/B 的代码差异。

当前已完成代码和生命周期静态审阅，新增 Windows 回归尚未执行，性能收益尚未实测。实验是否合入由后续 Windows 功能验证和 A/B 数据决定。

## 实际改变的行为

基线服务端使用 `PIPE_NOWAIT`，已经通过非阻塞轮询处理各个连接。消息管道输出空间不足时，写操作可能立即返回零写入，常规回复随后按原路径断开该连接。实验将这个拥塞分支改为保留连接及完整编码回复，待客户端读取、写入完成后继续处理该连接的下一条请求；客户端沿原回复期限和重连策略处理超时。其他连接沿既有服务循环继续推进。

当前桌面控制器通过单个 `PendingRequest` 保持每连接一个在途请求。服务循环末尾的 20 ms 等待，以及桌面控制器已请求采集且已连接时 40 ms、其他状态下 200 ms 的等待均保持。实验仍由这些循环查询完成状态，线程数量、运行时、客户端请求接口与回复格式保持原结构。因此，正常工况下的 CPU、唤醒次数和端到端延迟需要分别测量。

源代码定位：`crates/collector/src/runtime.rs`、`crates/desktop/src/process_monitor/controller/worker.rs`、`crates/core/src/service/native/server.rs`。

## 所有权、顺序与退出边界

- 每个服务端实例串行执行 connect、read、write。地址稳定的堆存储持有 `OVERLAPPED` 和返回计数，实例持有一个 manual-reset event 及当前收发缓冲。即时完成使用本次调用返回计数；`ERROR_IO_PENDING` 后通过 `GetOverlappedResult(..., false)` 查询，`ERROR_IO_INCOMPLETE` 表示继续等待。
- 完整读取请求后执行原有操作系统身份检查，再分派命令。回复 pending 期间暂停该连接的下一次读取，保持回复、选择、刷新及 release 的 FIFO 顺序。完整写入确认后才删除 interval 回复对应的邮箱前缀。
- 编码出的 `Vec<u8>` 拥有回复内容。邮箱记录该前缀仍留在队列中的条数；新采样驱逐已编码项时减少该条数，驱逐未发送项时增加新的丢失计数。发送开始前的丢失数已经进入当前帧，之后的丢失数保留给下一帧。完成确认只删除尚留在队列中的原前缀。
- 断开和 Drop 先请求取消，再等待操作结束，随后释放缓冲或重用操作存储。取消清理包含等待 Windows 完成操作的步骤；常规完成轮询使用不等待模式。
- 8 个实例、原安全描述符、first-instance 检查、拒绝远程客户端、客户端服务 PID 校验和 Identification 级别继续保留。

## 资源与维护代价

| 项目 | 实验代价或边界 |
| --- | --- |
| 操作状态 | 每实例增加 event、稳定操作存储及 connect/read/write 状态 |
| 请求缓冲 | 每个正在读的实例持有 4096 字节；8 个实例合计至多 32 KiB |
| 待写回复 | 每实例可以持续持有一份编码回复，单帧至多 1 MiB；8 个实例的编码回复预算合计至多 8 MiB |
| 邮箱与管道 | 邮箱继续采用 32 条、2 MiB 编码尺寸预算；生产管道配额保持；同实例的读写操作互斥 |
| 关闭 | 需要取消和完成确认，缓冲寿命延长到内核结束使用之后 |
| 维护 | 增加即时/pending 完成、取消、FIFO、在途前缀驱逐及丢失计数的联合状态 |

目前可以从代码确认拥塞时的连接和回复保留机制。正常客户端实际进入该分支的频率、减少重连的幅度，以及 CPU、唤醒、延迟和退出耗时的变化，均待测量。

## Windows 回归入口

新增回归分为 6 项 native 实管道测试、4 项 mailbox 在途测试和 2 项服务端集成测试。native 覆盖即时/pending 完成、消息边界、取消、复用及长度限制；mailbox 覆盖空帧、部分/全部前缀驱逐和字节预算；服务端集成覆盖慢读者下其他 lease 的进度、FIFO 和断开释放。下面的 mailbox 命令也会执行该模块原有的两项测试。

沿用本机已配置的 E: target，保持现有 `CARGO_TARGET_DIR`，构建和测试串行执行：

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p traffic-monitor-core --lib service::native::server::tests --locked -- --test-threads=1
cargo test -p traffic-monitor-core --lib service::intervals::tests --locked -- --test-threads=1
cargo test -p traffic-monitor-core --lib service::server::overlapped_tests --locked -- --test-threads=1
cargo test -p traffic-monitor-core --test service --locked -- --test-threads=1
```

Windows 执行结果应按实验 commit 单独记录，包括失败用例、运行环境及修复后的复测结果。

## A/B 测量

两侧使用同一 Rust 工具链、Cargo.lock、Release profile、features 和 E: target；共享 target 的构建串行完成。记录构建产物对应的 commit，运行已经构建好的程序。保持相同采样周期、数据量、网络负载、界面状态和测量时长，使用重复运行观察波动。

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo build --release --locked -p TrafficMonitor-rs -p traffic-monitor-collector
```

| 工况 | 重点记录 |
| --- | --- |
| 正常使用 | 单个及两个真实桌面客户端；保持单在途请求，分别观察空闲、小帧和较大合法帧 |
| 拥塞 | 由测试夹具排队大回复并暂停读取；记录基线的零写入/断开，以及实验的 pending、完成、取消和重连情况 |
| 持续发布 | 慢读者存在时其他 lease 的回复进度；interval 顺序与显式丢失计数 |
| 正常退出 | 空闲读、正在传输及慢读者工况下，桌面退出、lease 释放和服务停止的耗时与结果 |

统一统计完整回复数、写调用数、即时完成数、pending 次数/持续时间、断开与重连次数。基线的 NOWAIT 零写入与实验的 pending 分别记录，便于解释拥塞处理差异。当前实现没有这些指标的统一持久化计数；测量时使用同口径临时计数或跟踪记录，并保持两侧采集开销一致。

性能指标包括服务端及桌面进程的 CPU 时间、线程唤醒/循环次数、工作集，以及从请求写出到完整回复解析的延迟分布。记录正常退出耗时，区分正常运行与人为拥塞结果。20/40/200 ms 循环保持的影响应体现在测量解释中。

先完成正常路径和拥塞路径的功能验证，再依据真实客户端的 pending 比例、重连变化及性能数据决定是否合入。拥塞夹具提供的覆盖与真实使用中的收益分别记录。

## Win32 依据

- [Named Pipe Type, Read, and Wait Modes](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-type-read-and-wait-modes)
- [Named Pipe Server Using Overlapped I/O](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-server-using-overlapped-i-o)
- [CancelIoEx](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
