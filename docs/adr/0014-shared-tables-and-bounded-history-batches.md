# 连接表共享、界面投影缓存与有界历史批次

沿用 [ADR 0013](0013-immutable-snapshot-publication.md) 的不可变快照与单个工作线程拥有可变状态的边界。第二批优化减少三个具体来源的重复工作：同一连接表在采样与 lease 间的深复制、200ms UI 轮询中的重复排序与行复制，以及队列积压时每个历史 interval 分别序列化和同步写盘。

## 连接表发布与回复预算

`ConnectionMonitor` 用 `ArcSwapOption<ConnectionSnapshot>` 发布完整连接表。`ProcessSnapshot.connections` 和 desktop 详情的 `ActivityState.connections` 均持有 `Option<Arc<ConnectionSnapshot>>`；读取、采样 clone 和预算足够的 lease 投影复用同一个版本。替换及退役后，已经持有旧 Arc 的读者继续使用其完整数据。

发布与退役共用 `Mutex<()>`：发布在门内检查 stopped 并替换指针，退役在同一门内标记 stopped 并清空指针。原生连接查询、Arc 分配以及旧快照释放在门外。退役不会等待进行中的原生查询；查询返回后通过同一门检查，拒绝迟到发布。最近进程目标集合继续由其原有 Mutex 保护。

服务按实际转义后的流量与诊断 JSON 长度计算剩余预算，保持单帧 1 MiB、连接表 512 KiB、普通 snapshot 与 interval batch 的原有 envelope 保留量。连接表超出当前回复预算时，才通过 `Arc::make_mut` 复制并调用既有裁剪逻辑；裁剪只影响该回复，保留 `truncated`、`rows_complete` 和错误信息的语义。PID/创建时间匹配、session 隔离及连接表 6.5 秒有效期继续由原投影处理。

core 直接依赖工作区已有的 `arc-swap 1.9.5`，Serde 开启 `rc` feature。依赖版本和许可证选择沿用 ADR 0013。Serde 对 Arc 序列化其内部值，JSON 字段及对象结构保持一致；接收端仍按帧解码为自己的对象，Arc 共享发生在各进程内部。参见 [Serde feature 文档](https://serde.rs/feature-flags.html#-features-rc)。

区间邮箱的回复用私有借用视图 `IntervalBatchRef` 编码 `&ProcessSnapshot`，公共解码类型 `IntervalBatch` 保持原字段。回复准备只读取队列；完整帧写出成功后，`delivered(count)` 才删除已编码前缀。邮箱的 32 条、2 MiB 上限及丢失计数继续按原规则处理。

## UI 投影失效条件

| 投影 | 重新计算的条件 | 保持刷新的其他内容 |
| --- | --- | --- |
| 实时进程行 | details Arc 版本、排序方向、排序列、展开集合版本、确认退出版本 | 图标、签名、Geo 查询结果、操作回执、保存结果 |
| 进程历史行 | 历史视图 Arc 版本、查询范围、排序列及方向 | 历史独立于进程实时快照刷新；查询不匹配时清空行并保留重试 |
| 上传/下载 Top 5 | ranking Arc 版本 | 图标目标和排行渲染共用两份排序结果 |
| 主机历史查询 | 日数据变化、日期范围、分组、排序、周起始日、日历模式 | 仅状态变化时更新状态文本；单位和比例尺仍按原入口保存 |
| 主机历史呈现 | 新查询结果、单位、比例尺、页码 | 虚拟行借用共享结果和页内索引，布局继续由渲染器处理 |

实时进程缓存使用上游 details Arc 作为来源身份，界面本地的已确认退出覆盖通过 `replace_activity` 合并。下一次采样到达时仍保留与 retained 成员对应的退出标记；累计流量保持采集所有者提供的数值。覆盖集合随生命周期淘汰旧键。

进程历史视图每次独立读取。历史 worker 的午夜、平均速率分母、导入与错误恢复均可以产生新 Arc，即使实时进程视图没有变化，界面仍会接收。已发布查询匹配时，worker 自己按时钟刷新；查询未匹配时每两秒重试，覆盖有界队列暂时拒绝查询的情况。

主机历史保留最近发布版本与有效数据源的 Arc，重复读取同一版本直接返回；新发布只改变状态时，复用原数据源。后台查询持有共享输入，分页 VirtualSource 持有共享 BrowserResult；整表最大值随每次后台查询计算一次，接收结果时缓存。结果仍携带 generation，过期回复不会覆盖较新的查询；结果变短时页码按新长度收敛。

历史视图设置的保存错误独立保存；成功回执清除该错误，日期或查询错误仍由各自的后续操作处理。因此单位、比例尺保存恢复后可以立即更新错误提示，无需依赖额外查询。

## 历史保存批次与持久化边界

进程历史仍只有一个串行 owner。公共 `observe` / `observe_date` 保持一次入账后立即保存；worker 使用内部 `record_date` 累计同一批次，然后调用原 `save` 路径。

批次从收到的首条 Observe 开始，只通过 `try_recv` 继续取已经到达的相邻 Observe，最多 32 条（包括首条）。不等待后续采样。无积压时只有一条，仍立即保存。队列里的 Query 或 Import 截断批次，先保存前面的 Observe，再按 FIFO 执行该命令；记录失败也立即结束当前批次，后续 Observe 留在队列。断开时保留最终保存路径，关闭 admission 后仍排空已接纳命令。

保存继续使用原临时文件、写入、`sync_all` 与替换流程；保存失败保留 dirty 数据，后续命令、每秒超时及最终关闭会重试。每条 interval 仍按自己的本地日期入账，session watermark 去重继续逐条执行。记录和保存同时失败时，界面保留保存错误及其原生错误码，记录错误另外进入诊断；保存成功而记录失败时发布记录错误。

这一调整改变有积压时的保存点：首条 Observe 的同步保存最多推迟到额外 31 条已排队 Observe 完成内存入账后。进程在该批次保存完成前异常终止时，该批次尚未落盘的数据可能丢失。批次上限限制额外入账条数，保存耗时仍取决于历史文件和磁盘。

## 验证入口

本批加入连接表版本共享、退役与慢查询竞争、单 lease 裁剪隔离、原 JSON 表示、邮箱前缀确认、UI 缓存命中与失效，以及真实历史 worker 保存批次的回归用例。执行以下命令时复用本机既有 E: target 目录，保持增量编译，串行运行 Windows 测试：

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

缓存命中测试直接验证投影闭包没有执行；保存批次测试观察真实文件保存结果与次数。运行结果应随本机验证记录，收益用实际采样和磁盘数据评估。
