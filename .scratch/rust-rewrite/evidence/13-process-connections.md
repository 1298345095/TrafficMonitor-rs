# 13 进程连接详情：实施记录

2026-10-17 从 clean integration `d37b9e3e40690ad3a00699aaee2bd94b4bdf322b` 在独立 managed worktree / `codex/ticket13-connections` 开工。用户明确允许基于已实现并审查的 11 先行编码；11 的阻塞、人工 DPI 验收及本票正式 closure 条件均保持。

## 原版依据与现有缺口

- ProcessNetMonitor 原仓库当前固定 `45e192bad3ee275c5986f3a3194b2a8230a226a8`，只读未修改。`plugin/src/capture.h:31–38,70–94` 和 `capture.cpp:620–698,941–1082`：独立四张 TCP/UDP IPv4/IPv6 表约每 3 秒刷新；同一行集供计数和详情，包含监听、TCP 全部适用状态和 UDP 本地端点；并不按宿主网卡选择过滤。
- UDP 远端 `*:*`、状态 `-`；TCP 无远端 `*:*`，其他 TCP 使用原版可识别状态文字；IPv6 保留 scope。原版“子进程”指同名聚合成员，不声称操作系统父子树。
- 当前 `FlowTraffic` 是区间字节观察，不能用其长度作实时连接数量；未观察字节不表示连接关闭。复用现有 collection lease、controller worker、身份 PID+creation FILETIME、虚拟详情表与 PMv2 窗口。

## 拟议公共测试 seam（待协调器确认后逐项 red/green）

1. 独立有界连接快照通过既有服务快照/IPC 发布：四表、时间/版本、身份/路径、每表错误/截断。连接数据不改变 ETW 字节、Interrupted 或网络归属含义。
2. `ProcessDetailsModel` 行及按完整身份获取连接详情：同一份行集派生成员/同名组计数；无新流量也能更新连接；切换、退出、复用 PID、权限失败和未知身份不能沿用旧连接。
3. 生产原生详情窗口：保留组展开/排序/滚动；选具体成员可展开路径与协议/端点/状态表，640×360 DIP 最小窗口仍可操作；异步更新只读共享结果。
4. 既有本地 IPC 的实际有界传输与释放租约行为；不可见私有桌面原生交互。实际服务/ETW/网络或当前输入桌面操作须另行协调，不计为已有授权。

容量和失败策略待最小切片验证：进程 512、连接 2048、单表原始缓冲最多 4 MiB，3 秒刷新；IPC 仍不超过既有 1 MiB。超过容量显示部分/不可用，不能用被截断行数声称精确总数。路径超出明确限制时报告错误，不把截断路径当成功。

身份校验拟在后台先枚举进程并保留只读 handle，读取四表后核对原 handle 的创建时间和存活状态；无法证明的 PID 不附会到生命周期。路径通过同一个 handle 查询。进程表枚举失败、权限不足、表读取失败各自可定位，UI 不执行这些查询。

## API 依据

Context7 检索了 Win32 API 的 GetExtendedTcpTable/GetExtendedUdpTable 文档；补充枚举与生命周期规则时 Context7 未返回所需段落，转读微软官方文档及本地 windows 0.62.2 bindings，没有安装或增加第三方运行依赖。

- [GetExtendedTcpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable)：OWNER_PID_ALL、大小协商及 ERROR_INSUFFICIENT_BUFFER。
- [GetExtendedUdpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedudptable)：UDP endpoint 表，IPv4/IPv6 及大小协商。
- [Taking a snapshot, viewing processes](https://learn.microsoft.com/en-us/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes)：Toolhelp 进程枚举及无法打开受限进程的情况。
- [Process handles and identifiers](https://learn.microsoft.com/en-us/windows/win32/procthread/process-handles-and-identifiers)：process object / handle 与 PID 生命周期。
- [GetExitCodeProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getexitcodeprocess)：只读查询权限；退出码 259 可能造成歧义，最终存活检查应避免将它单独当作生命周期证明。

## 已执行范围

目前只认领、读取规格/基准/源码和设计公共 seam；尚未写测试或实施行为。当前没有执行 build/native/GUI/网络/服务/UAC/用户数据操作。后续每项验证记录具体 source SHA 和实际覆盖，不把私有 DPI 消息冒称真实 OS 缩放。
