# 19：进程历史流量代码候选证据

正式状态仍为 **in-progress**：原六项验收未勾选，Blocked by 10/11 保留；10 实际 TUN 条件未完成，正式完成数维持 31/48。以下是代码验证和审查证据，不是本票或父票的闭票记录。

## 固定源码与最终 gate

- 初始干净基线：`36f1bbb6b9b5d4c4e213e09ff423ee89a08fe3d4`。
- 初始实施与合入 integration 文档后的候选：`d10329fd275e28cea5b59822568e33b8a30fb363`，当时 69 个针对性测试通过；对应外部 `candidate.json`、`implementation.md` 和 `11-candidate-tests.log` 保留原样。
- 退出活性修复及最终受测源码：`9950341bc2b1126034341c4fc895bee4bb597825`。原候选与此修复的验证范围分别记录，**308 通过是 995 的最终全 target gate，不是原 69 项候选结果**。
- 根代理在 995 上完成唯一最终 gate：fmt exit 0；strict all-target Clippy `-D warnings` exit 0；locked/offline、串行 all-target tests exit 0，81 个外层 harness，308 passed / 0 failed / 7 existing ignored。没有启用 ignored 原生负载/手动探针。
- 构建目录 `C:/Users/ctrls/.codex/tmp/trafficmonitor-build-ticket19`，`CARGO_INCREMENTAL=0`、`CARGO_BUILD_JOBS=2`，默认 dev/test debug=2。本次文档收束没有新增代码或重跑 suite。

最终 gate 的根目录为 `E:/RIIR/TrafficMonitor-rs-notes/ticket19-process-history/`，精确文件：

- `15-final-fmt-9950341.log`
- `15-final-clippy-9950341.log`
- `15-final-all-targets-9950341.log`
- `15-final-gate-result.json`
- `15-final-gate-summary.json`

最终测试原始日志 SHA-256：`3182D3044FCA50F351199D5372435F0AEB9D7CD9F90A83E410A244D874A81275`。这里只引用自有 fixture 证据，不复制用户流量或实际历史内容。

## 两轴审查与修复链

以下独立材料保留在 `E:/RIIR/TrafficMonitor-rs-notes/`：

1. `ticket19-spec-review.md`、`ticket19-standards-review.md`：原 d103 候选独立两轴 PASS / 0 findings。
2. `ticket19-spec-addendum-shutdown.md`：另行确认 P2；管理 callback 占用 controller 时，旧历史 join 等待 Quit 消费，影响退出活性。该发现不声称 Manage 清除 client 后仍保留旧采集 lease。
3. `ticket19-process-history/12-shutdown-red.log`：私有阻塞管理 backend 的真实超时 RED；fixture 在失败时也释放并 join callback。`12-shutdown-green.log`、`13-shutdown-related.log`、`14-recorder-after-shutdown.log` 对应修复及定向回归。
4. `ticket19-spec-shutdown-closure.md`、`ticket19-standards-shutdown-closure.md`：995 窄修复分别 closure PASS，原 P2 关闭，0 new findings；原 PASS 和 addendum 不改写。两位审查者只做静态及冻结证据审查，没有声称自行运行最终 gate。

995 由退出 handle 直接关闭共享历史输入，所有 producer 的发送与关闭共用短锁和同一可移除 sender；已接纳区间位于 FIFO 关闭标记之前，关闭后不能再入队。历史 flush/join 不等待无关服务管理 callback，没有 timeout 丢弃已接纳数据、强杀线程或新增公共测试 API。

## 计量与范围

桌面显式绑定当前用户目录，controller 在最新视图合并前投递有效完成区间；独立 worker 负责加载、累计、保存和查询排序。详情是否可见不拥有计量，普通无历史 controller 和采集服务不解析用户历史目录。原生详情提供实时及今日/昨日/近 3/7/30 个自然日；历史行按精确名称合计，不冒充仍在运行的 PID 实例，不提供实时进程操作或连接。

新 JSON v1 `process-traffic.json` 保存字节、区间结束本地日期和 session/sequence 判重围栏。整笔区间归观察结束日期，不估算区间内跨午夜传输、不填补无采样字节、不自动删除历史。平均 B/s 的分母包含无采样时段；今日/近 N 日从范围起始本地午夜算到查询时刻，最少 1 秒；昨日使用两个本地午夜之间的完整实际秒数，保留 23/25 小时日长。已保存日期保留观察时的本地标签，不承诺在之后更改时区时重标历史日期。

固定 ProcessNetMonitor 基准为 `45e192bad3ee275c5986f3a3194b2a8230a226a8`。精确名称合计、字节单位、日历跨度平均及整笔观察结束归属依据保留；其固定 86400 秒 DST 偏移和 PID-only 缓存缺陷不覆盖本票自然日/生命周期要求。源行研究为 `E:/RIIR/TrafficMonitor-rs-notes/ticket19-baseline-history-semantics.md`。

## 实测边界

回归覆盖已知总量、五种范围及月界、自然日分母、无窗口累计、重复围栏、服务 session/PID 替换、保存失败重试/诊断、重启重读、5,000 行原生历史查询排序响应，以及管理 callback 未释放时退出前已接纳 4096 字节可重读、退出后 8192 字节不入账。

这些验证使用自有临时目录、私有管道/注入 backend、loopback fixture 和私有非输入桌面；没有用实际用户历史作为 fixture。没有宣称本轮完成实际安装服务下的历史采集、实际 TUN、真实时区切换、实际桌面/Explorer/缩放操作、旧插件历史导入或七天日常试用。上述正式验收和原依赖继续保留。
