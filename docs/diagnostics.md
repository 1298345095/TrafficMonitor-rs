# 运行诊断管线

桌面、采集服务、watchdog 和维护程序继续调用 `diagnostics::RunLog::record(Event)`。此入口现在发出有类型字段的 tracing 事件，由每个 RunLog 独立的 `Dispatch`、`tracing-subscriber` 过滤器及应用 schema Layer 接收。未安装全局 subscriber；同时运行的日志和测试不会竞争全局初始化。默认记录 INFO/WARN/ERROR，持久化的详细调试开关只控制 DEBUG。

保留一行 `key=value` 格式、字段顺序、`operation`/`event` 同义字段、原生 Windows 错误码及构建/运行/进程/线程关联。module/operation/result 保留原有 48 字符 token 策略；details 仍最多 256 个 Unicode 字符，转义控制字符并写出 `truncated`。原有诊断脚本仍可搜索 `module=... operation=...`。禁止向日志提供包内容或凭据。

## 文件与边界

用户根和机器根的选择、四种角色及各自的 `last-<role>-run` 标记未改变。当前文件采用后端命名 `<role>-<run>_rCURRENT.log`，轮转段为 `<role>-<run>_r00000.log` 等；`RunLog::path()` 在运行中保持稳定，并传给崩溃材料关联。消费方应使用该实际路径或材料中的 `log_path`，而不是自行拼接历史文件名。保留目录同时识别历史 `<role>-<run>[.<segment>].log`，只清理已识别的三个数字段运行编号；角色前缀的用户文件、目录和链接不属于日志清理。

默认每文件 1 MiB、每角色跨运行最多 8 个文件（含当前文件）。完整事件写入前检查预算，超限先调用后端的显式轮转；不拆开一条事件。后端维护本运行的轮转段，应用只补充跨运行的角色预算。进程内同时打开的当前文件有小型所有权目录保护；预算全被当前运行占用时，新运行返回错误，不删除活跃路径或替换运行标记。该目录只保护本进程的 RunLog，并非跨进程租约；未新增跨进程锁定策略。

## 写入与退出

writer 使用同步 Direct 模式，清理也同步执行。没有异步队列、日志 worker、丢弃模式或隐藏的退出队列；调用者可能因文件系统 I/O 而阻塞。Layer 完成实际写入、flush 和必要清理后，通过本实例 receipt 将 `io::Result` 返回给 `record`。缺失 receipt 不能确认关键事件成功。`FlexiLoggerError::OutputIo` 保留原始 `io::Error`，包括 `raw_os_error()`。

写入、flush、显式轮转或清理失败会返回错误；出现这些故障后，此 writer 拒绝后续事件，避免依据不确定的部分写入或文件状态继续确认成功。事件可能已部分或全部可见而返回错误，这不构成持久化成功确认。`normal_exit` 只有在退出事件成功后才更新标记，且 `Drop` 不代写正常退出。flush 保留原来的 OS 写入确认语义，不承诺 `sync_all` 的断电持久性。崩溃材料的独立 `event.txt`/dump 流程仍使用其原有 `sync_all` 和明确结果状态。

崩溃紧急 manifest 保留最小独立 I/O：故障线程可能正在持有或已毒化 tracing sink 锁，预启动转储线程不能依赖该锁完成工作。原生回调本身仍只复制预分配上下文并通知 worker，不在回调中调用 tracing、格式化或文件操作；未处理异常、panic、材料缺失和未记录正常退出继续按原有语义区分。

## 组件选择

| 能力 | 采用组件 | 具体适配原因 |
| --- | --- | --- |
| 有类型事件及分派 | tracing 0.1.44 | 每实例 Dispatch，避免全局初始化冲突 |
| subscriber 与过滤 | tracing-subscriber 0.3.23，仅 std/registry | 动态过滤 DEBUG；小型应用 Layer 维护既有 schema 和真实同步 receipt。其 fmt Layer 会消费部分 writer 错误，且不逐事件 flush，不符合此入口的错误契约 |
| 文件 writer/轮转/本运行清理 | flexi_logger **固定 0.31.8**，关闭默认 feature | 原始 `ArcFileLogWriter` 的 `Write`/`flush` 和显式 `rotate()` 返回错误，由 crate 实际打开、写入、重命名、轮转及清理文件 |

flexi 的自动轮转根据已有长度判断，会消费轮转错误；普通 `LogWriter::write` 路径也不适合作为完整错误边界。因此配置 `Criterion::Size(u64::MAX)`，由应用在较小预算达到前调用已检查的显式 `rotate()`；没有复制 crate 的轮转实现。独立运行 basename 下的跨运行角色预算不在其单 basename 清理能力内，保留最窄的角色目录策略。

评估过 tracing-appender 0.2.5：只有时间轮转，NonBlocking 的队列接收/flush 也不确认文件成功。rolling-file 0.2.0 的自动大小检查允许超限且会消费 rollover/删除错误。file-rotate 0.8.0 允许分割记录，文档明确某些旋转失败可丢弃写入，均不适合替换本契约。依据：[tracing Dispatch](https://docs.rs/tracing/0.1.44/tracing/dispatcher/fn.with_default.html)、[subscriber Layer](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/layer/trait.Layer.html)、[flexi writer](https://docs.rs/flexi_logger/0.31.8/flexi_logger/writers/struct.FileLogWriter.html)、[tracing-appender rotation](https://docs.rs/tracing-appender/0.2.5/tracing_appender/rolling/struct.Rotation.html)、[file-rotate 文件系统错误](https://docs.rs/file-rotate/0.8.0/file_rotate/#filesystem-errors)。

tracing/subscriber 声明 Rust 1.65，flexi 0.31.8 声明 Rust 1.83；flexi 0.31.9 起要求 1.87，因此使用精确版本和 Cargo.lock。新增锁定的 Windows 依赖均为 MIT 或 MIT/Apache-2.0，完整锁图的新目标依赖也已核对相同许可证声明。许可证/声明 MSRV 的原始清单及真实 Windows x64 Rust 1.85 编译结果见本票新证据；未将非 Windows 锁图声明核对当作那些目标的编译验证。发布应继续保留所用依赖的上游许可证和 notice。当前验证不代替新一轮 Windows 10/11 双系统实机、SCM 或当前桌面验收。
