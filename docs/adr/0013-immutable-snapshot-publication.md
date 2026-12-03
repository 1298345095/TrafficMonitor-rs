# 不可变快照发布与按需工作线程

本轮沿用 [ADR 0007](0007-all-rust-two-processes.md) 的两个进程，以及 [ADR 0010](0010-projection-and-native-ownership.md) 的采样、投影和原生资源所有权边界。优化对象是跨线程快照的读取、重复投影与无需求时的工作线程创建。

## 快照、消息与写入事务

| 边界 | 采用方式 | 保留的语义 |
| --- | --- | --- |
| desktop → WinUI | `Arc<ArcSwap<Snapshot>>` | 各组件持有当前 `Arc`，一次事件处理及其后续绘制使用同一版本 |
| base / GPU / disk 采样结果 | `ArcSwapOption<(Instant, T)>` | 真实观测时间、独立采样、设备选择与 5 秒失效投影 |
| 主机历史结果 | `ArcSwapOption<HistorySnapshot>` | 读取共享已发布行；导入提交后先发布快照，再发送事件和完成结果 |
| 主机历史导入完成 | `mpsc` FIFO | 每次导入的完成结果按顺序保留 |
| 进程监控视图 | `ArcSwap<ProcessMonitorView>` 加写入 `Mutex<()>` | UI 保存失败与采集发布在同一写入门内完成读改写，读者直接加载快照 |
| 进程历史视图 | `ArcSwap<ProcessHistoryView>` | 历史线程单独发布，读取保留旧版本的完整生命周期 |
| 网络详情请求 | 最新请求槽加 `sync_channel(1)` 唤醒 | 单个查询线程完成当前查询后取得最新待执行请求；结果携带原 generation |

`arc-swap` 用于完整替换、不可变、多处读取的快照。工作区锁文件已经包含 `arc-swap 1.9.5`；desktop 将其声明为直接依赖。该版本使用 MIT / Apache-2.0 双许可证，适用于当前 Rust edition 和 Windows 目标，依赖来源见 [crate 文档](https://docs.rs/crate/arc-swap/1.9.5)。

进程视图的两个写者需要一次完整的读改写事务，因此继续使用短写入门；ranking/details 的主要投影在门外计算。这里 `RwLock` 的读者锁没有需要保护的原地修改。历史 admission gate、线程 join 所有权、ETW 计数事务和设备选择等现有可变状态继续由各自拥有者及锁维护。

网络详情槽中的 `Mutex` 只保护最新请求和关闭状态。容量为 1 的 channel 负责唤醒，待执行请求由槽替换。关闭清除尚未开始的工作，已经进入原生调用的查询在其线程上结束。

## 按变化发布与提交

desktop 先借用当前输入并与上次发布比较，确认发生变化后再构造 UI 快照。比较包括有效 base 值、独立 GPU / disk 结果及失效状态、history / process 的发布身份、设置、Geo 状态与数据库版本、浮窗状态、设备选择、本地日期。静态诊断文本和未变化的设备列表复用已有结果。

任务栏使用完整 `DisplayContent` 相等判断；`TaskbarFrame` 的 observation、主题、外观和图形值均参与比较。新 observation 继续推进图表。同一 observation 的不可用值仍可替换当前图形点。窗口身份检查先于跳过逻辑，失效的 composition surface 继续恢复。待提交标志在文字、绘制及输入同步全部成功后清除，失败的相同内容在后续 tick 重试。

## Geo 与详情页工作线程

数据库 revision 独立于下载进度和设置 generation。后台首次成功探测文件状态、后续长度或修改时间变化、文件移除，以及成功安装都会使数据库版本前进；检查、下载和失败进度本身不使版本前进。首次探测也通知已创建的缓存，覆盖详情页先加载、后台后建立文件基线的时序。外部变化沿用后台每分钟检查，文件查询留在后台线程。

成功安装在原有 install gate 内执行文件替换和版本更新；取消后的旧进度仍按 generation 丢弃。`GeoUpdateManager::poll()` 的返回值继续表达成功安装通知，`database_revision()` 表达供查询缓存使用的数据库状态版本。

Ranking 按需创建图标缓存。Details 在存在选中进程及实际路径时创建签名缓存，在有公网地址且启用归属地时创建 Geo 缓存，在实际提交操作时创建 action worker。已有缓存的结果接收、关闭和 epoch 校验继续由原拥有者负责。

## 进程历史计算

入账仅把 interval 结束时间转换为本地日期。查询按范围计算必要的本地日长度，同一秒和范围复用时间转换结果。聚合缓存使用可见数据 revision、查询范围和本地日期；行投影另外跟踪实际平均速率分母及排序参数。因此午夜、范围切换、数据或导入变化、平均速率随时间变化和错误恢复仍能发布新视图。

本轮每个已接纳 interval 继续走原保存路径；session 去重、保存失败保留 dirty 状态、关闭 admission 后排空队列和最终保存的顺序保持一致。后续 [ADR 0014](0014-shared-tables-and-bounded-history-batches.md) 记录连接表共享、UI 投影缓存与这一逐条持久化边界；行为保持和实验分离的决策见 [ADR 0015](0015-preserve-behavior-and-overlapped-pipes.md)。

## Windows 验证入口

沿用本机现有的固定 E: Cargo target 目录并串行运行，保持 incremental compilation 开启：

```powershell
$env:CARGO_INCREMENTAL = '1'
cargo +stable check --workspace --all-targets --locked
cargo +stable test -p TrafficMonitor-rs --lib --locked -- --test-threads=1
cargo +stable test -p TrafficMonitor-rs --bin TrafficMonitor-rs desktop::bridge::tests --locked -- --test-threads=1
cargo +stable test -p TrafficMonitor-rs --bin TrafficMonitor-rs dialogs::process::tests --locked -- --test-threads=1
cargo +stable test -p TrafficMonitor-rs --locked --test host_history --test host_history_import --test process_history --test process_import --test network_details --test geolocation_updates --test geolocation_updates_network --test taskbar_display --test taskbar_appearance -- --test-threads=1
```

回归重点包括快照版本共享、并发写者字段保留、导入可见顺序、慢查询后的最新选择、关闭期间请求清理、同帧提交跳过与失败重试、Geo 初始探测与取消世代，以及午夜和本地日长度下的历史平均速率。
