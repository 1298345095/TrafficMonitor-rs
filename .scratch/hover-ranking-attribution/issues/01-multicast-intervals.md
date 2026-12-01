# 悬停排行遇到无法归属的组播接收时整段消失

Status: ready-for-human
Progress: packaged

## 真实输入

2026-12-01，用户确认忙指针已解决，但悬停卡片经常显示“采样中断”。当前桌面与服务均为 `f0b74fa88ffa`；选择 Automatic、周期 500 ms。短时诊断共取得 39 份快照，其中 3 份归属中断，10 条被拒聚合 flow 全部为 UDP mDNS 接收，涵盖 IPv4、IPv6 全局地址及 IPv6 链路本地地址。它们均没有本机单播端点，原因全部为 `NoExactConnectedAddress`。ETW events/buffers lost 与诊断截断计数均为 0。

原始地址只保存在仓库外私有 notes。诊断前请求数 1、诊断时 2、明确释放后恢复 1；周期始终 500 ms，用户设置保持原样。没有安装、卸载或重启当前服务。

## 判断与行为

经典 ETW 网络记录未提供组播接收的入站网卡。多个接口具有相同链路本地前缀，默认路由也不能证明组播从哪块网卡接收。因此本票不按前缀或默认路由猜测网卡，也不将不完整区间标为 Available。

- 增加明确的 `Partial` 状态：仅当原始采集正常、区间非零、没有丢失／先前未归属事件、仍有所选接口，且新增被拒流量全部为端点明确的 UDP 组播接收时使用。
- 排行可使用这个区间已成功归属的进程流量；卡片与独立排行均提示“部分组播无法归属网卡；排行仅显示已归属流量”。这属于已归属部分的排名，不能声称是完整流量排行。
- Partial 时不显示仅保留在历史排行中的空闲进程，避免把未观察到的流量当作测得的 0；不沿用上个区间速率。任务栏进程监控项以 `≥` 标明已测得的下界，无当前观察时显示破折号。
- 完整速率视图、连接快照、详情累计及历史入库仍只接受 Available；本票不改变它们的完整区间准入规则。Partial 不会冒充完整区间进入这些路径。
- 真实捕获间隙、丢失、未知单播、未知源地址、失败与缺失所选接口仍不可用。Partial 同样经过现有的新鲜度、去重和会话边界处理，停止进展后清除实时排行。

这是针对已证实数据源能力缺口的呈现与消费修复，不声称已经补齐组播网卡归属能力。复用现有类型、serde 和排行算法，无新增依赖或全新采集后端。

## 验证

- `cargo test --test multicast_attribution ...` 修复前确定性失败：正常传输进程在组播加入后从当前排行消失。脱敏回归输入保持被拒流量的端点关系、方向和字节数。
- 已新增 UDP 双地址族组播复发、真实丢失与未知单播不放宽、空闲记录不冒充零速率及非零区间要求的回归。
- 真实隔离命名管道回归覆盖 Partial 从服务归属到控制器排行，以及同序号停止进展后约 5 秒清除实时速率；不操作 SCM 或真实桌面。
- 原始 38 个有测量数据的快照离线回放通过：35 个 Available、3 个明确 Partial，初始 Starting 选择边界保留。所有被拒组播仍未分配网卡；当前排行字节速率来自同一原始区间。
- 31 项针对性数据测试通过：4 项新增组播回归、18 项网络协议与选择／诊断、7 项排行、1 项 Partial 管道及过期回归、1 项既有长期历史阻塞／新鲜度回归。
- 独立启用的真实 WinUI 夹具以 `TM_WINUI_FEATURE=ranking` 收窄运行，通过悬停 Partial 提示、当前进程名称显示及两列各 5 行排行和统一退出。首次未收窄运行已通过悬停核验，后续在无关 Skin/Appearance 阶段耗时较长；核实夹具路径、命令行及进程活动后仅结束该私有桌面夹具，不将该轮记为全界面通过。
- 格式、差异空白检查和库／桌面／新增回归 Clippy 通过，沿用既有四项 lint 排除。WinUI 测试构建仍有既有 `disable_process_lookups_for_test` 未使用警告，产品 Clippy 无新增警告。
- 当前真实用户服务与桌面未替换；已安装旧服务仍给出旧判定。交付需成对更新桌面和服务；本票不声称已经完成真实用户运行验收。

## Comments

- 私有样本及一次性离线回放工具：`E:/RIIR/TrafficMonitor-rs-notes/hover-attribution-probe-20261201/`。
- RED：`E:/RIIR/TrafficMonitor-rs-notes/hover-multicast-red-20261201.log`。
- 针对性测试／管道回归日志：`E:/RIIR/TrafficMonitor-rs-notes/hover-multicast-{green,controller}-20261201.log`。
- 离线回放、历史回归、收窄 WinUI 和 Clippy 日志：`E:/RIIR/TrafficMonitor-rs-notes/hover-multicast-{replay,history,winui-scoped,clippy}-20261201.log`。

## 交付

- 源码：`2a476cdb1e4137b29684e9ec7d6d96d698196b98`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/hover-multicast-package-20261201/TrafficMonitor-rs-0.1.0-2a476cdb1e41-1796152183530-windows-x64.zip`，6,044,935 字节。
- SHA256：`D1E8EA3D26834B622675BE2A6E4702EA0B9758BABACFF4F04C13E86553C91809`。
- 52 个文件干净解压及逐文件哈希核验通过，`binary_launch_performed=false`。沿用精简 framework-dependent 分发，无附带 DLL/MUI；符号归档保持在 ZIP 外。
- 本轮没有启动真实桌面产品、操作 Explorer、改变系统网络／TUN 或替换当前真实用户服务。短时诊断请求已释放，当前服务的用户原请求与 500 ms 周期保持不变。更新服务和真实用户观察仍待协调。
