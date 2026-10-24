# Ticket 40 Spec review — 2 P2

固定 `a2f086e2c015a1e964a0da724b409411ddd8f382...5440fe626247c73ddfcd1a7e70045c765c689632`；实际merge-base为a2f086e，clean HEAD=5440fe6。21-file diff是40实现/接线/fixtures/证据；继承46的实现不重审。源码相对 `C:/Users/ctrls/.codex/worktrees/ticket40-geodb-updates/TrafficMonitor-rs`。独立Spec轴，未读Standards；未运行测试、网络、native、UI或服务。作者最终full gate仍进行中，本文不预填通过。

## [P2] 保存更新设置可丢掉已提交安装的cache失效通知

**规格：** 40票:22要求验证可读后切换；39查询结果应切到新库（40证据:21）。

`src/geolocation/update/worker.rs:123、222–227` 已rename后发送installed=true。若此回复仍在channel中，用户通过管理窗保存新的proxy/update_days且保持enabled=true，`update.rs:249–269` 会递增epoch；随后的 `poll` 在 :307–309 连同成功安装事实一起丢弃旧代回复。新代检查新文件有效且未到期，worker.rs:168–169只产生Current，不再通知installed。`desktop.rs:479–490` 因而不触发reload，`process_details_window.rs:254–257` 对enabled不变直接返回；既有GeoCache内存库和Found/NoMatch持续保留旧值（geolocation/worker.rs:117–120、153–164），直到另一次成功更新/开关/重启。应独立保留已提交的安装失效事实，不能随可取消进度代丢弃；仍须丢弃旧代未提交结果。该触发不需要真实外部源。

## [P2] 新初始化失败提示绕过统一语言

**规格：** 46票:19/24明确设置遵循统一语言、后续新增界面沿用约定；40票:19/21要求设置/失败反馈。

`src/desktop.rs:2177–2178` 直接 `format!("更新器初始化失败：{error}")` 后交给result。English启动且geolocation配置格式/周期/代理无效或工作线程启动失败时，新管理窗仍显示这段应用自写中文前缀；它既未走catalog，也无对应英文key。应仅本地化该模板，保留error、路径与provider/OS原文。

## 其余映射与验证边界

AC19–24的桌面owner、分钟调度/默认严格超过7天、首次/手动、两族回退及部分状态、128MiB/超时、有界channel、预校验/旧库保留、窄锁epoch取消、共享开关与持久化均有实际接线。blank proxy显式None；HTTP CONNECT/SOCKS5的认证/DNS由固定依赖实际调用，SOCKS冒号凭据保存前明确拒绝、保旧配置/0请求；原六AC未要求全curl语法，本限制透明，不另报推测性缺口。fixtures已显式disabled或注入loopback sources，未见暗发九真源路径。证据:11、30–43仅证明受控loopback行为并记录实际来源，**不证明九真URL当前可达或真实外部DB已下载**；未据此新增票外真实网络门槛。除上述两项，未发现具体漏项或范围扩张。
