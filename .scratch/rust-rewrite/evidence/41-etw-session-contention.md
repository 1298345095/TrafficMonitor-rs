# 41：ETW 会话占用实现与受控边界证据

本票保持 `in-progress`；原 `Blocked by: 10`、原六项验收与实际 TUN / 受控安装环境实测门槛不变。此记录是实现与自有夹具证据，不是管理员受控 ETW 会话共同运行验收。基于 `7788c2e71ac414652eda695db4f31d85df290030`，在独立 `codex/ticket41-etw-contention` 工作树开发；冻结 SHA 及最终受测 SHA 由交付记录保存。

## 实现范围

- 保留固定名 `TrafficMonitor-rs Process TCP` 的 owned-first 路径。只有 `StartTrace=183` 才查询同名候选；不把普通另名 WPR 会话视为冲突，不枚举或随机改名选择其它源。1450、权限等错误保留原始 Windows 状态。
- attached 资源没有 controller handle。退出、打开失败及 worker 创建失败只关闭自己的 consumer；不对 foreign 执行 STOP、UPDATE、FLUSH、EnableTraceEx2 或修改其配置。私有 provider 仅注册与写入；不替 foreign 启用它。已失败的 183 创建尝试只移除本次自己的 ownership proof，不进入 foreign controller cleanup。
- `CaptureSource` 将模式、已查询 GUID、无法证明的 owner、必要配置、实际已见 schema、同路径 heartbeat 与具体不可用原因分别传至 IPC、界面及日志。未知占用者保持未知，provider PID 不作 owner。配置满足不代表已观察到全部 schema；不要求用户先产生 TCP/UDP × IPv4/IPv6 四种流量。
- foreign 必须已有所需实时 system network / process 配置，且真正收到本 PID / 本 attempt 的 fresh 私有 heartbeat，才可在新基线后的完整区间成为 Available。network-only 候选从未验证 heartbeat 时保持能力不足，不伪零、不必然每 10 秒重建。
- 曾真正 Available 的 reader 失去 fresh 收件时清掉当前速率，报告“附加进度无法确认”，沿服务既有 `CaptureRetry` 有界重建本 consumer。新 reader 的证明重新开始；缺少 heartbeat 时不会沿旧健康状态反复失败。foreign GUID 更换、查询失败、ProcessTrace 错误分别保留。
- 附加前队列按 ProcessTrace 默认转换的 FILETIME 截止点丢弃。激活、恢复及配置变化都重新建立基线。配置移除生命周期事件会清掉 PID lifetime cache；loss 仍保持原有不完整区间规则。owned 的 10 秒同路径 heartbeat、丢失处理和 durable ownership 回收规则保留。

## 原六项验收的当前证据与剩余项

| 验收 | 代码 / 自有夹具边界 | 剩余实际验收 |
| --- | --- | --- |
| 区分 ownership、只释放自身资源 | `Session::release_with` 受控 controller / consumer；attached 不提供 STOP handle | 安装环境确认外部会话及已有 consumer 仍在 |
| 可附加与说明能力 | native callback 私有 heartbeat + TDH fixture；新基线后 idle / 有流量 Available；中英文 `CaptureSource::description` | 受控真实 realtime session 的 OpenTrace / ProcessTrace 与四类数据兼容性 |
| 具体不可用、不伪零 | network-only 20 秒仍 Interrupted、Windows 5 QUERY 保留、配置不足与重建清空速率 | 权限、非实时、会话结束等受控 native API 状态 |
| 占用提示可核实 | 固定名、GUID、配置与原始错误；owner 始终不猜测 | 对应实机诊断日志核对 |
| 状态变化不阻塞基础/UI | controller / 真实本地 pipe fixtures；配置变更清 cache；健康丢失后 bounded reader 重建和恢复 | 安装环境与基础监控同时运行、退出清理 |
| 受控共同运行 | resource policy / native payload / callback 自有夹具 | 本 AC 的实际共同运行保持 pending；42/43 不在本票接入 |

## 验证指针

逐 slice red / green 日志位于 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket41-slice1..9-*.log`；第 1 次 red 的补充日志为 `slice1-red2`。第 5 slice 首次尝试被 E 盘空间不足挡住，`slice5-red2` 是临时 `debug=0` 的真实行为 red；`slice5-green` 已恢复默认 debug，并使用 C 盘独立 target。未修改 Cargo profile。

- `process_monitor::etw::attached`：私有 heartbeat 能力、backlog、激活与健康变化基线。
- `process_monitor::etw::tests`：能力不足不 stall、不伪零；foreign resource release；QUERY 原始错误；配置变化清 PID cache；native callback / TDH 精确字节与 backlog；曾 Available 的 reader 失收、只关本 consumer、replacement 无能力不循环及 fresh 收件恢复。
- `process_monitor::controller::tests`：本地 pipe 下 lease、退出、通信、基础 UI 响应与附加状态文案。
- `service_panel::capture_status_tests`：模式、能力与未知 owner 也在可滚动采集文本区呈现，避免上方 60px 静态状态控件截断完整原因；只验证格式化，不操作窗口。
- 复跑既有 14 的 heartbeat / ownership / loss 回归，以及 `tests/network_protocols.rs` 的 TCP/UDP IPv4/IPv6 decoder 与网络选择边界；未开启 ignored 探针。

所有正式必要命令使用 `CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、默认 dev/test debug、`--locked --offline`。首冻结 `829fb54de8824a40cc016408454dc6dbac3b23f0` 的 fmt、clippy、27 项 monitor 与 35 项 decoder / 网络选择 / pipe / 语言边界检查使用 `CARGO_TARGET_DIR=C:/Users/ctrls/.codex/tmp/trafficmonitor-build-ticket41`；日志为 `build-ticket41-freeze-829-*`。用户清理 E 盘后明确偏好回到 E 盘，slice 9 与合流 19 后最终交汇验证使用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket41-target`；C 盘产物保留，没有删除或搬移。各轮真实 target 与 source SHA 分开记录。

日志保存在 E 盘 notes；没有调用真实 ETW 创建/停止/查询，没有服务管理、UAC、当前桌面、实际 AppData、旧文件、公网或负载测试。查询与消费的 API 研究参见 `E:/RIIR/TrafficMonitor-rs-notes/ticket41-attach-feasibility.md`，SHA256 `2D07992DC99001151CDF419D48D5BBCB03AA260AEE75C24A26066924A1C9143F`。

当前作者验证不代替独立 Spec / Standards 审查；正式闭票仍由原依赖、原六 AC 与后续真实受控实测决定。
