# 连接表共享、界面投影缓存与历史持久化边界

沿用 [ADR 0013](0013-immutable-snapshot-publication.md) 的不可变快照与单个工作线程拥有可变状态的边界。保留连接表在采样与 lease 间共享，以及 200ms UI 轮询中的投影缓存。后续行为审查恢复逐条历史保存和显式查询，收敛连接表发布槽；调整依据与独立 IPC 实验的边界见 [ADR 0015](0015-preserve-behavior-and-overlapped-pipes.md)。共享与缓存选择沿用主优化分支；本实验分支的管道差异见下文及 [Overlapped 管道实验说明](../experiments/overlapped-pipes.md)。

## 连接表发布与回复预算

`ConnectionMonitor` 用 `Mutex<Option<Arc<ConnectionSnapshot>>>` 发布完整连接表。`ProcessSnapshot.connections` 和 desktop 详情的 `ActivityState.connections` 均持有 `Option<Arc<ConnectionSnapshot>>`；读取、采样 clone 和预算足够的 lease 投影复用同一个版本。替换及退役后，已经持有旧 Arc 的读者继续使用其完整数据。

读取只在短锁内 clone Arc。发布在同一锁内检查 stopped 并替换指针，退役在锁内标记 stopped 并清空指针。原生连接查询、Arc 分配以及旧快照释放在锁外。退役独立于进行中的原生查询；查询返回后通过同一锁检查，拒绝迟到发布。最近进程目标集合继续由其原有 Mutex 保护。

服务按实际转义后的流量与诊断 JSON 长度计算剩余预算，保持单帧 1 MiB、连接表 512 KiB、普通 snapshot 与 interval batch 的原有 envelope 保留量。连接表超出当前回复预算时，才通过 `Arc::make_mut` 复制并调用既有裁剪逻辑；裁剪只影响该回复，保留 `truncated`、`rows_complete` 和错误信息的语义。PID/创建时间匹配、session 隔离及连接表 6.5 秒有效期继续由原投影处理。

Serde 保留 `rc` feature，core 移除直接 `arc-swap` 依赖。desktop 中已有的 `arc-swap` 发布继续沿用 ADR 0013。Serde 对 Arc 序列化其内部值，JSON 字段及对象结构保持一致；接收端仍按帧解码为自己的对象，Arc 共享发生在各进程内部。参见 [Serde feature 文档](https://serde.rs/feature-flags.html#-features-rc)。

区间邮箱的回复用私有借用视图 `IntervalBatchRef` 编码 `&ProcessSnapshot`，公共解码类型 `IntervalBatch` 保持原字段。本实验分支开始写入后记录已编码前缀中仍留在队列的条数，完整帧写出后确认消费。等待期间队列继续按 32 条、2 MiB 上限接纳；移出已由回复字节持有的旧前缀时减少待确认条数，其余驱逐继续累计丢失。当前回复携带开始发送前的丢失数，新增丢失数留给下一帧。优化分支仍在同步写出成功的同一次分派中消费前缀。

## UI 投影失效条件

| 投影 | 重新计算的条件 | 保持刷新的其他内容 |
| --- | --- | --- |
| 实时进程行 | details Arc 版本、排序方向、排序列、展开集合版本、确认退出版本 | 图标、签名、Geo 查询结果、操作回执、保存结果 |
| 进程历史行 | 历史视图 Arc 版本、查询范围、排序列及方向 | 历史独立于进程实时快照刷新；查询不匹配时清空行并保留重试 |
| 上传/下载 Top 5 | ranking Arc 版本 | 图标目标和排行渲染共用两份排序结果 |
| 主机历史查询 | 日数据变化、显式 Apply/All、日期范围、分组、排序、周起始日、日历模式 | 仅状态变化时更新状态文本；单位和比例尺仍按原入口保存 |
| 主机历史呈现 | 新查询结果、单位、比例尺、页码 | 虚拟行借用共享结果和页内索引，布局继续由渲染器处理 |

实时进程缓存使用上游 details Arc 作为来源身份，界面本地的已确认退出覆盖通过 `replace_activity` 合并。下一次采样到达时仍保留与 retained 成员对应的退出标记；累计流量保持采集所有者提供的数值。覆盖集合随生命周期淘汰旧键。

进程历史视图每次独立读取。历史 worker 的午夜、平均速率分母、导入与错误恢复均可以产生新 Arc，即使实时进程视图没有变化，界面仍会接收。已发布查询匹配时，worker 自己按时钟刷新；查询未匹配时每两秒重试，覆盖有界队列暂时拒绝查询的情况。

主机历史只保留一个数据源 Arc，重复读取同一版本直接返回；新发布更新数据源和状态，行数据实际变化时才自动查询。Apply/All 显式触发内存查询，空历史的 All 使用点击时的本地日期。后台任务持有共享输入，在后台复制 rows 并构造原有 BTreeMap 浏览模型；分页 VirtualSource 持有共享 BrowserResult，整表最大值每次后台查询计算一次。结果仍携带 generation，过期回复不会覆盖较新的查询；结果变短时页码按新长度收敛。

历史视图设置的保存错误独立保存；成功回执清除该错误，日期或查询错误仍由各自的后续操作处理。因此单位、比例尺保存恢复后可以立即更新错误提示，无需依赖额外查询。

## 历史持久化边界

进程历史由一个串行 owner 按 FIFO 处理。每条 Observe 按自己的本地日期、session watermark 入账后立即调用原保存路径，队列积压时也逐条保存。Query 和 Import 继续按命令顺序执行；导入收据在保存成功后发布。

保存继续使用原临时文件、写入、`sync_all` 与替换流程。保存失败保留 dirty 数据，后续 Observe（包括重复序号）、每秒超时及最终关闭重试；重复序号只重试保存。关闭 admission 后仍排空已接纳命令。投影按数据、范围、日期、平均速率分母和排序参数缓存，保持此前的错误去重和恢复路径。

## 验证入口

本批加入连接表版本共享、退役与慢查询竞争、单 lease 裁剪隔离、原 JSON 表示、邮箱前缀确认、UI 缓存命中与失效，以及真实历史 worker 逐条持久化的回归用例。执行以下命令时复用本机既有 E: target 目录，保持增量编译，串行运行 Windows 测试：

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test -p traffic-monitor-core --lib --locked -- --test-threads=1
cargo test -p traffic-monitor-core --test process_connections_pipe --test network_protocols --test service --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --lib --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::process --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::history --locked -- --test-threads=1
cargo test -p TrafficMonitor-rs --test process_connections --test process_actions --test process_details --test process_history --test process_import --test source_handoff_history --test history_browser --test host_history --test host_history_import --locked -- --test-threads=1
```

缓存命中测试直接验证投影闭包没有执行；持久化测试观察真实文件保存结果、水位和次数。运行结果应随本机验证记录，收益用实际采样和磁盘数据评估。
