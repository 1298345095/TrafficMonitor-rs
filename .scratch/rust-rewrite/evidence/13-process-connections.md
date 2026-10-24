# 13 进程连接详情：实施记录

2026-10-23最终状态：11已由v2实际DPI / 像素补齐。经[独立原六AC审计](11-13-37-closure-audit.md)，本记录的四表 / worker / 实际IPC / 私有生产UI证据已逐项满足13，Progress现为resolved，详见票内Answer。此前held及“待实际交付”属于当时记录，不把未执行的current GUI真实ETW另加成原票没有的门槛；原始范围仍如实保留，03 / 23 / 48不因此完成。

2026-10-17 从 clean integration `d37b9e3e40690ad3a00699aaee2bd94b4bdf322b` 在独立 managed worktree / `codex/ticket13-connections` 开工。用户明确允许基于已实现并审查的 11 先行编码；11 的阻塞、人工 DPI 验收及本票正式 closure 条件均保持。

## 原版依据与现有缺口

- ProcessNetMonitor 原仓库当前固定 `45e192bad3ee275c5986f3a3194b2a8230a226a8`，只读未修改。`plugin/src/capture.h:31–38,70–94` 和 `capture.cpp:620–698,941–1082`：独立四张 TCP/UDP IPv4/IPv6 表约每 3 秒刷新；同一行集供计数和详情，包含监听、TCP 全部适用状态和 UDP 本地端点；并不按宿主网卡选择过滤。
- UDP 远端 `*:*`、状态 `-`；TCP 无远端 `*:*`，其他 TCP 使用原版可识别状态文字；IPv6 保留 scope。原版“子进程”指同名聚合成员，不声称操作系统父子树。
- 当前 `FlowTraffic` 是区间字节观察，不能用其长度作实时连接数量；未观察字节不表示连接关闭。复用现有 collection lease、controller worker、身份 PID+creation FILETIME、虚拟详情表与 PMv2 窗口。

## 公共测试 seam（协调器已确认，逐项 red/green）

1. 独立有界连接快照通过既有服务快照/IPC 发布：四表、时间/版本、身份/路径、每表错误/截断。连接数据不改变 ETW 字节、Interrupted 或网络归属含义。
2. `ProcessDetailsModel` 行及按完整身份获取连接详情：同一份行集派生成员/同名组计数；无新流量也能更新连接；切换、退出、复用 PID、权限失败和未知身份不能沿用旧连接。
3. 生产原生详情窗口：保留组展开/排序/滚动；选具体成员可展开路径与协议/端点/状态表，640×360 DIP 最小窗口仍可操作；异步更新只读共享结果。
4. 既有本地 IPC 的实际有界传输与释放租约行为；不可见私有桌面原生交互。实际服务/ETW/网络或当前输入桌面操作须另行协调，不计为已有授权。

容量和失败策略待最小切片验证：进程 512、连接 2048、单表原始缓冲最多 4 MiB，3 秒刷新；IPC 仍不超过既有 1 MiB。超过容量显示部分/不可用，不能用被截断行数声称精确总数。路径超出明确限制时报告错误，不把截断路径当成功。

初步身份方案曾考虑枚举全部进程并保留只读 handle。实际首轮发现当前机器进程超过 512，截断为 512 条时会漏掉本票自身较晚启动的 PID（只记录 aggregate：512 processes / 134 rows / 114661 bytes，无其它进程路径/端点）。协调器确认改为只为实际已观察/保留成员提供连接：后台接收 PID+creation FILETIME 目标，保留 query/synchronize 只读 handle，读取四表后以 WaitForSingleObject(0) 和同一 handle 的创建时间校验；路径也用该 handle。没有新增 Toolhelp feature 或 crate。

## API 依据

Context7 检索了 Win32 API 的 GetExtendedTcpTable/GetExtendedUdpTable 文档；补充枚举与生命周期规则时 Context7 未返回所需段落，转读微软官方文档及本地 windows 0.62.2 bindings，没有安装或增加第三方运行依赖。

- [GetExtendedTcpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable)：OWNER_PID_ALL、大小协商及 ERROR_INSUFFICIENT_BUFFER。
- [GetExtendedUdpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedudptable)：UDP endpoint 表，IPv4/IPv6 及大小协商。
- [Taking a snapshot, viewing processes](https://learn.microsoft.com/en-us/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes)：Toolhelp 进程枚举及无法打开受限进程的情况。
- [Process handles and identifiers](https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers)：process object / handle 与 PID 生命周期。
- [GetExitCodeProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getexitcodeprocess)：只读查询权限；退出码 259 可能造成歧义，最终存活检查应避免将它单独当作生命周期证明。

## 冻结源码与已执行范围

候选源码 `c2f1c74e5459522705f48fd810e085a2d6edbbfb`；独立作者分支 `codex/ticket13-connections` 已合 exact integration `4105979d9883d3e9eec9df0febaee87ed517cefc`，FF 无冲突。原仓库只读。正式 Progress 保持 in-progress；11 的人工 DPI 条件及本票实际交付验收没有被自动测试替代。

- `ProcessSnapshot.connections` 是独立有界系统表快照，不由区间 FlowTraffic 推测；缺 payload 显示未提供/不可用，无旧 ABI/兼容层。
- 独立 `ConnectionMonitor` background worker 约每 3 秒读取四表，只接收已知生命周期目标；现有 service collector 会话创建/释放它，不增加 collection lease，不在 UI/ETW consumer/pipe poll 查询系统表。会话替换/释放阻止旧异步结果回填，新 worker 从空结果开始。UI 采样失败、断连、旧会话或超过 6.5 秒的数据均不沿用。
- 最近活动目标最多 512 个；新生命周期替换旧 PID 目标，超限淘汰最早活动目标。被淘汰/未知/无法验证成员显示不可用，其他已验证成员仍有精确计数。四表行/字节超限或 IPC 缩减会标记不完整；每个成员有自己的 rows_complete，不拿不完整行数声称精确 count。同名组只有所有成员计数已确认时才合计。
- 本地/远端 SocketAddr 保留 IPv6 scope；TCP 使用原版完整状态文字，UDP 显示 `-`，没有远端为 `*:*`。连接与计数明确为所有网卡、含监听/UDP端点，字节流量的选择口径保持原样。
- 原生详情表新增所有网卡连接数列；组展开保持原行为，双击具体成员或选择成员后使用“连接详情”可展开 PID、可读/不可用路径和协议/端点/状态子表；收起、切换、动态关闭和失败反馈均读取共享模型。生产 PMv2、保存/排序/滚动和 640×360 DIP 最小窗口语义保留。
- service 记录 connection table state、身份失败数量、超限/恢复状态；不在常态日志输出真实端点或完整路径。原生 query 失败的 operation / Windows code / message 保留在可见反馈中。

### red/green 与针对性验证

原始日志在 [13-process-connections](13-process-connections/)；canonical 原件另存 `E:/RIIR/TrafficMonitor-rs-notes/ticket13-*.log`。

1. 公共模型首次 red 是缺 ConnectionSnapshot / connection_details / connection_count；green 证明同名组/成员 count 与详情同一行集，零 socket 为 0，无新流量也能移除关闭连接。
2. 生命周期/状态 red→green：错误/未知 birth、PID 复用、部分表、过期/停止和缺失目标不沿用旧计数；IPv6 scope、LISTENING / ESTABLISHED 和 UDP `-`。额外验证一个缺失/权限失败成员不会污染另一个已验证成员的 0；全局 worker 错误无成员结果时仍显示具体诊断（另有独立 error red→green）。
3. 协调器明确授权的本机 loopback fixture：本进程 TCP IPv4/IPv6 监听及 UDP IPv4/IPv6 端点均在四表中找到，关闭后移除；只打印 own PID 和校验结论。错误 birth / 未知身份被 reader 拒绝；独立 worker 在没有新 observe/流量时刷新关闭结果，新会话空启动；目标超限仍保留其他成员 rows_complete。没有外网请求、ETW 启动或管理员权限。
4. 实际本地 pipe red 因超出 1 MiB 断开；green 改按整个实际 serialized traffic/diagnostics 的剩余字节分配连接预算，缩减后明确 partial。最终 stress 包含 512 traffic processes、256 flows、每名 256 个 4-byte Unicode 字符、32 opt-in rejected flows、32×32 最大 IPv6 诊断地址、2048 connection rows、1024-byte 含 JSON 反斜杠/引号 escaping 的路径：**1,045,172 bytes** 成功交付，traffic/selection 保留，release 后 payload 清空。未将超限 count 伪装为精确。
5. 生产 HWND 不可见私有桌面 red 是缺失连接子表；green 覆盖展开同名组/成员、切换 TCP/UDP、动态关闭、不可用文字、收起，以及最小窗口各子表/信息框在 client 内、无重叠、字体存在。没有切换输入桌面或操作当前用户窗口。共享回归 22 项通过，含既有 11 虚拟 5000 行排序/展开/滚动/重开、PMv2 / caller restoration 和 service IPC。

冻结源码 fmt check、diff check、strict all-target Clippy 通过。`cargo test --all-targets` 在 exact `c2f1c74` 为 **237 passed / 0 failed / 3 existing ignored**；3 项是既有专用 crash/controller 探针及手工 bounded CPU-load 观察，未运行 CPU 空闲/负载验收。原始日志为 [ticket13-all-targets-c2f1c74.log](13-process-connections/ticket13-all-targets-c2f1c74.log)。

精确源码 archive 和四个公共/私有测试 EXE/PDB 已保存 `E:/RIIR/TrafficMonitor-rs-notes/ticket13-final/c2f1c74/`，完整路径/字节数/SHA256 见 [artifacts.json](13-process-connections/artifacts.json)。source archive SHA256 `2ed378011d11c6c6dbbafc418b80d040694b43a78cd613948ffe64d0b60d7d52`。这些是本次私有/公开测试产物，不是当前桌面/真实服务端到端验收包；没有改动冻结 DPI 验证包。

用户随后要求本轮收尾后暂停：仅完成当前冻结候选的最终验证、独立审查必要修正、证据与合流；不再开启新功能票或新的系统实测。

### 独立审查与最终收敛

- [Spec 原始报告](13-process-connections/ticket13-spec-review.md)：exact `c2f1c74` 对 `4105979`，0 actionable findings，明确实际桌面/OS DPI 验收不由这些测试证明。
- [Standards 原始报告](13-process-connections/ticket13-standards-review.md)：唯一 P3 为测试侧两处 GetDlgItem unsafe block 缺 local SAFETY，不是已确认的无效 handle 使用。
- 独立 comment-only 修正 `934f8f1fdd8959871cad71d5876898fe7b28ae05` 仅加两行 SAFETY；fmt/diff check 通过，未重复 build/suite。[窄复核 closure](13-process-connections/ticket13-standards-closure.md) PASS，无剩余项；原报告原样保留。
- 合 exact docs-only root `2d42ae9dfa1c5802f04570dd29d4aee2c7f28c1a` 得 `0880d94d4d42d88a72ca54f1eaab9e91823c01e0`，无冲突。与测试冻结 `c2f1c74` 的 `src/`、Cargo.toml、Cargo.lock 完全相同；`tests/` 唯一差异为上述两条注释。因此复用 c2f 的运行门禁，不为文档/注释重复运行或创建新包。
- 后续 37 只保留既有只读定位指针 `E:/RIIR/TrafficMonitor-rs-notes/ticket37-signature-frontier-notes.md`；37 仍 pending，未认领/实施。用户已要求本轮后暂停，不由这份笔记开启新的任务。

### 未验证与正式 closure

本轮未安装/启用真实采集服务、未启动 ETW、未对真实用户进程建立/关闭连接进行端到端采集，也未执行当前桌面的点击试用或系统 DPI 过渡。当前仅有公共模型/实际本地 IPC、只读本机 socket/系统表及不可见私有原生窗口证据；归属地属于 39。独立两轴审查已经收尾，但正式 closure 仍等待 11 的相关人工条件、本票剩余实际交付验收及专属 merger 复核；不将代码完成标为 resolved。
