# 40: 归属地数据库管理

**What to build:** 用户控制归属地功能和数据库更新，在需要时首次下载、手动更新或按周期自动更新，并可配置代理和查看结果。

**Blocked by:** [39：连接归属地显示](39-connection-geolocation.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-23，39 已正式 resolved，本票按正常前沿认领实施；独立分支 `codex/ticket40-geodb-updates`，基线 `a1d1548d50e867cd1da1aa3f24a39600682d10f5`。Status 为分流标签，Progress 记录 pending / in-progress / resolved；未完成的验收不得标为 resolved。

## 验收条件

- [x] 设置提供归属地启用开关、更新状态、立即更新与代理选项，配置保存后重启保留。
- [x] 启用且无可用数据库时能完成首次下载，按基准实现默认 7 天更新及可用下载来源回退。
- [x] 支持基准的 HTTP/SOCKS5 代理设置，下载失败明确呈现原因及当前数据库是否仍可用。
- [x] 更新完成后核对新库可读取再切换；下载中断或无效文件不破坏已有可用查询。
- [x] 关闭功能后不发起数据库下载或显示归属地，界面反映实际开关状态。
- [x] 验证首次获取、已有库更新、代理、来源失败、下载中断及关闭后无更新行为，记录实际使用的数据来源。

## Comments

- 2026-10-23 认领 / 计划：沿已确认的用户设置、后台更新结果、离线查询与原六 AC 接缝逐项 TDD。扩展39的独立 GeoSettings（启用、1–365 / 默认7天、raw proxy URI），纯 Rust 后台下载与取消 generation，默认空代理显式直连，保留原候选源顺序、SOCKS5本地DNS / socks5h远端DNS及基准缺省端口1080。安装前复用 Xdb 全校验，更新时旧查询保持可用，每族部分结果真实呈现，只清本任务 staging；成功后复用 GeoCache.reload。生命周期由仍在运行的桌面端驱动，不依赖详情窗可见，也不扩服务 / ABI / 20导入。先 backend 与本地 HTTP / CONNECT / SOCKS5 fixture，再和46协调现有UI稳定接缝。仅自有数据目录和 loopback 受控网络；不启动当前桌面 / 服务、不下载真实外部 DB / 查询在线IP、不改原版库或用户数据。实际外部来源可达性未验证；最终冻结门禁、独立两轴及合并复核完成前不关闭本票。
- 2026-10-23 实施 / 冻结门禁：`5440fe6` 完成桌面生命周期单worker、每族真实状态、保存/立即更新/代理/1–365天设置窗及中英文目录，安装前复用全XDB校验、旧库保护与GeoCache reload；loopback真实HTTP/CONNECT/SOCKS5、DNS、回退、截断/无效、禁用/取消、共享锁安装失败、Found/NoMatch失效及私有窗口红绿验证完成。fmt/strictClippy PASS，唯一 all-targets 80目标/292通过/0失败/7既有忽略。固定ureq SOCKS凭据冒号按明确支持边界在保存前拒绝，HTTP含冒号密码可用；真实外部来源可达性未测。详见[证据](../evidence/40-geolocation-database-management.md)。独立两轴及合并复核待完成，Progress/六AC暂不提前关闭。
- 2026-10-23 独立审查窄修：首轮两轴共三项具体问题（已提交安装通知跨设置代丢失、初始化前缀漏本地化、固定SOCKS握手超时无效）。真实red确认后，安装revision独立消费；初始化模板接46目录；仅为SOCKS接必要private公开TcpConnector/TransportAdapter及官方Rustls链，每次握手I/O同绝对deadline，无新worker/detach/依赖升级。该必要接缝自然分离凭据，旧冒号限制已撤销，真实认证/DNS/拒绝无泄漏及TLS记录验证。原审查/门禁保留；新冻结和独立closure尚待完成，仍不提前闭票。
- 2026-10-23 窄修冻结门禁：`c15ce9f` 的 fmt/strictClippy PASS，最终有理由 all-targets **80目标/297通过/0失败/7既有忽略**，无真实外部库请求/当前桌面/服务写或采集请求；原两轴窄复核待完成，详见证据，不提前resolved。
- 2026-10-24 作者收尾：原Spec/Standards窄复核均PASS、各原两P2关闭且delta无新增具体finding，四份原审/closure逐字收录于证据目录。runtime/test/build维持受测及受审 `c15ce9f`；六AC按受控验证与独立闭环勾选，Progress仍为in-progress交唯一merger正式合流复核，不由作者提前resolved。真实九外部来源当前可达性/实时数据仍未测，实际来源仅loopback合成XDB，详见证据限定。
- 2026-10-24 正式父分支及必要真实补证：吸收38/root `7a79786`，唯一继承生产差异为已独立审定 `fc49` 的 native.rs，40引擎与相关Cargo/tests/locale对象仍c15，未为文档重gate。root另协调两个独立静态双轴PASS0的opt-in小探针：Direct一次两族connect timeout/exit1原件保留；显式当前已启用无auth loopback HTTP代理（不改OS/DNS/TLS）下，同两个official rawGitHub URL各一次、无fallback，实际两族Updated/available/Xdb family可读/exit0。v4 11,122,642B、v6 37,277,813B，SHA及原始result/log/build/input清单、四份probe原审均已归档；离线public-IP lookup读到US/Google记录，无逐IP在线请求。只验证本次HTTP代理路径的一对official真实文件，不声称其余七候选镜像可达或上游永远最新。DB大文件/冻结probe留外部，代码无新改动；仍由唯一merger做组合门禁及正式Progress resolved。

