# 40：归属地数据库管理验证记录

2026-10-24最终：专属merger从正式root7a79786合入final4389925，按原六AC及父39完成后正式resolve40，总30 /48，见[合流复核](40-merger-review.md)。190最终对象与c15仅继承已审root38 native.rs差异；80/297门禁不冒称组合后重跑。下述作者待合流及未测真实来源描述为各阶段历史，Direct失败 / 两official HTTP成功与七候选未测分别保留。

状态：首轮两轴三项具体问题的窄修、新冻结门禁及两轴窄复核完成；作者验收完成，正式合流复核前不表示 Progress resolved。

## 范围与实际数据来源

- 基准：原 ProcessNetMonitor 固定 `45e192bad3ee275c5986f3a3194b2a8230a226a8` 的数据库设置/下载实现，原票六 AC。39 离线 XDB 读取、GeoCache 和独立设置边界保持复用；不增加插件 ABI、服务下载职责或20导入行为。
- 设置仍为独立 `geolocation-settings.json` version1；保留39的 enabled 和未知键，新增 update_days（1–365、默认7）及 raw proxy URI。空代理通过 ureq `.proxy(None)` 显式直连；不继承环境代理。默认缺省代理端口1080；HTTP、SOCKS5本地DNS、socks5h代理DNS分别处理。
- 生产 IPv4 来源顺序：cdn.jsdelivr.net 的 lionsoul2014/ip2region master/data/ip2region_v4.xdb → ip.adysec.com/ip2region/ip2region.xdb → fastly.jsdelivr.net 同上 → gcore.jsdelivr.net 同上 → raw.githubusercontent.com/lionsoul2014/ip2region/master/data/ip2region_v4.xdb。
- 生产 IPv6 来源顺序：raw.githubusercontent.com/lionsoul2014/ip2region/master/data/ip2region_v6.xdb → cdn.staticaly.com/gh/lionsoul2014/ip2region@master/data/ip2region_v6.xdb → fastly.jsdelivr.net 同库 → gcore.jsdelivr.net 同库。源常量保留基准顺序；失效来源会记录失败后继续下一项。
- **首轮及窄修冻结门禁使用来源仅为测试创建的 `127.0.0.1` HTTP/CONNECT/SOCKS5 服务，DNS 名仅 localhost；响应为仓库测试生成的结构完整 XDB、404、无效文件及截断响应。这些门禁没有向上述真实外部来源发出数据库请求，没有在线IP查询；当时真实来源可达性、实时数据新鲜度未验证。后续root单独协调的必要真实补证见本文末尾，不改写原门禁范围。**
- 自有私有桌面通过 CreateDesktop/SetThreadDesktop 隔离，未 SwitchDesktop，未启动当前交互桌面上的应用窗口。App 原有 SCM 只读状态查询允许；没有 SCM 写入、服务启停、安装、lease/collection 请求或采样负载。所有 run_with_data 的测试/手工 probe 显式保存 disabled，避免 fresh enabled 默认引发真实来源请求；未改变生产默认或引入通用测试阻网开关。
- 原版数据库和用户数据未修改；只写自有临时数据目录。清理只针对本次 create_new 成功的 staging 文件，不扫描/删除其他临时文件。

## 对外行为和所有权

- 桌面生命周期持有唯一更新器，分钟间隔检查有效性/修改时间，默认严格超过7天到期，首次缺库即下载，立即更新强制检查两族。隐藏或关闭详情/数据库窗口不会停止后台策略；应用退出/会话结束永久取消本生命周期，不改下次启动偏好。
- 下载使用 pinned ureq3.1.3（仅启用 socks-proxy feature），单工作线程、有界请求/结果通道、128MiB响应/文件上限、连接60秒/全局300秒超时。UI不读整库或等待网络线程。
- 每族独立报告可用性、来源、尝试记录、操作、原生错误码及结果；v4失败/v6成功按真实部分结果呈现。失败不把旧可读数据库标为不可用。
- 同目录独立 staging 写入、落盘，复用39的 Xdb 全格式校验后替换。epoch取消和最终替换共用窄锁，锁不包网络/读取/解析；配置禁用或 shutdown 返回后旧 generation 不能执行文件替换。正在阻塞的网络调用协作停止，UI明确显示收尾，后续来源及另一族不会启动。
- 成功安装在最终替换锁内递增 committed revision，poll 独立消费该事实，配置取消只丢弃旧进度，不丢已经提交的安装失效通知。事件触发已有 GeoCache.reload；旧查询在下载中继续可用，Found/NoMatch 都按新 epoch 重新解析。详情开关与管理窗共享实际 settings，保存后才改变行为；无效设置保存失败保留旧配置和运行方式。
- 日志不记录 proxy URI/凭据；用户提供的代理、URI、路径和 provider/OS 原始错误保持数据身份，不把它们作为本地化模板。

## 固定依赖问题与窄修

首轮曾为固定 ureq SOCKS 凭据按最后一个冒号拆分的问题使用保存前明确拒绝；真实错误认证 red 保存在 `ticket40-socks-colon-red.log`。独立 Standards 随后发现更核心的 SOCKS 握手无界问题：固定 ureq3.1.3 在 recv_timeout 后仍 thread::scope join，而 socks0.3.4 的 TCP/握手没有超时。真实受控 red 配置 connect150ms/global200ms，服务器 withholding greeting700ms后必释放，client702.8ms才返回（`ticket40-socks-deadline-red.log`）。

为已证实的有界故障处理问题，SOCKS 路径采用必要的私有 Connector：复用固定 ureq 公开 TcpConnector 的关联输出类型和 TransportAdapter，每次握手读写使用同一个绝对deadline，再链官方 RustlsConnector。TcpTransport 在固定版并未公开，未复制其实现、未新增自写 Transport/无限detach线程/worker、未升级依赖或构建通用下载框架；HTTP/空代理保持默认连接器。DNS语义及原有取消epoch保留。greeting/认证/CONNECT三个停滞阶段实际约159/154/151ms超时返回，服务器700ms后释放；HTTPS实际发送TLS ClientHello（`ticket40-deadline-tls-template-green.log`）。

该必要接缝自然保存用户名/密码两个独立值，因此旧“SOCKS凭据冒号暂不支持”限制已撤销；真实RFC1929 fixture覆盖密码及用户名中的percent编码冒号，HTTP Basic含冒号密码也保持可用。认证拒绝明确失败且0直连旁路，错误/Debug不含凭据；未宣称完整curl参数兼容。当时未实测真实外部来源，后续两条official实际补证见末尾，其余镜像未测。

## 已完成的受控验证

| 场景 | 可观察断言 | 证据 |
| --- | --- | --- |
| 默认/保存/重启读取 | 默认7、1–365校验、raw proxy/未知键保留、39开关不丢新字段、失败保持原字节 | settings red/green；`tests/geolocation_updates.rs` |
| 首次下载/来源回退 | 404→v4有效→v6有效，精确请求顺序，新库实际 lookup 成功 | first-download red/green；network fixture |
| 失败/中断 | 无效完整响应、Content-Length截断明确不同操作；旧两族字节保持、无本次 part、无关文件保持 | interruption-green、backend-green |
| HTTP CONNECT 代理 | 实际 CONNECT/Proxy-Authorization，包括含冒号密码；origin无直接旁路请求 | http-proxy red/green-v3 |
| SOCKS/DNS | 实际 RFC1929 percent解码 user/p@ss；socks5 ATYP1本地解析、socks5h ATYP3 localhost代理解析 | socks5-green、proxy-scope-green |
| SOCKS 冒号凭据 | 保留原错误认证red；窄修后实际RFC1929用户名/密码分别发送，密码/用户名含冒号均成功，认证拒绝无凭据泄漏/直连旁路 | socks-colon-red；review-fixes-targeted / 新冻结门禁 |
| 周期/立即更新 | 正好7天不更新、61秒下次检查只更新到期v4，手动再更新两族 | period-disable-green-v2 |
| 禁用/取消 | 半响应屏障期间保存立即返回，UI报告Disabled/cancelling，无fallback/另一族/替换/late activation | disable-red、period-disable-green-v2、install-cancel-gate |
| 安装失败/部分成功 | 自有文件共享锁拒绝v4替换，保留旧库及原生5/32；v6成功；释放锁后重试成功 | install-red/green |
| 查询切换 | 安装后既有Found/NoMatch仍旧值，reload后均为新Found | cache-install-green |
| 应用寿命 | shutdown保留enabled偏好且本实例不再接受请求；七种私有桌面退出/恢复场景通过 | shutdown-red/green-v2、app-integration-green |
| 管理窗/详情同步 | 间隔和代理保存、无效设置保留、日志无凭据、状态选择不因周期刷新丢失；隐藏详情同步开关 | status-selection-red/green、app-integration-green |
| 中英文管理窗 | 独立进程一次初始化 zh-CN/en-US，实际窗口按钮、帮助及错误显示；数据 URI/凭据不做模板解释 | localization-red/green |
| 空代理直连 | 子进程设置六种 HTTP/HTTPS/ALL_PROXY 环境变量并移除 NO_PROXY，环境代理 trap 0请求；正常 origin 首次下载/回退仍通过 | localization-red 内 network 9/9；最终 all-targets |
| 已提交通知跨代 | 实际安装后不poll即保存enabled不变的新周期；缓存失效通知仍能且只能消费一次 | committed-install-red/green |
| SOCKS绝对期限/TLS | 服务器分别停滞greeting/auth/connect且700ms必释放，client150ms配置约151–159ms返回Timeout；HTTPS保持TLS ClientHello | socks-deadline-red；deadline-tls-template-green |

日志均位于本任务外部 notes，前缀 `ticket40-`；测试文件不嵌入宿主敏感路径或真实代理凭据。上述 red/green 文件是开发证据，最终冻结门禁结果另记，不将中间失败当最终通过。

## 最终冻结及审查

- 首轮冻结源码：`5440fe626247c73ddfcd1a7e70045c765c689632`；其 runtime 包含40及46固定候选1420。随后合入正式46/root `9e65885` 仅文档，当时 src/tests/examples/Cargo.toml/Cargo.lock/build.rs 与该冻结源码逐对象相等；其后发生了下述有独立发现依据的窄修。
- `cargo fmt --all -- --check`：PASS，`ticket40-final-fmt-5440fe6.log`。
- `cargo clippy --all-targets -- -D warnings`：PASS，`ticket40-final-clippy-v4.log`。该 gate 运行于 `efddef4`，与冻结源码上述 runtime/test/build 路径逐对象相等；前面的局部 lint 失败已修复，未在失败源码上启动完整套件。
- `cargo test --all-targets -- --test-threads=1`：PASS，**80目标 /292通过 /0失败 /7既有忽略**；`ticket40-final-all-targets-5440fe6.log`，exit0。全套仅运行一次；未显式运行既有 ignored CPU负载、当前桌面或本地样本人工验收项。
- 源码对象清单：外部 `ticket40-testedsource-5440fe6.txt`。所有构建保持 jobs2、自有外部 target；未创建当前桌面窗口或真实来源流量。
- 首轮独立 Spec / Standards 报告分别为外部 `ticket40-spec-review.md`、`ticket40-standards-review.md`：共享发现安装通知跨settings epoch丢失；Spec另报初始化失败前缀漏本地化，Standards另报固定SOCKS无界握手。原5440审查/gate保留，不伪写零发现。首轮阶段保持 Progress in-progress、六AC未勾选；其后三项窄修、新固定源码门禁及独立closure见下，正式resolved由独立合并复核决定。

### 独立发现后的最终固定源码

- 窄修冻结 `c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`，基于已合正式46/root `9e65885`。原review报告及5440门禁不覆盖此后窄修，现分别保留。
- `cargo fmt --all -- --check` PASS（`ticket40-final-fmt-c15ce9f.log`）；`cargo clippy --all-targets -- -D warnings` PASS（`ticket40-review-fixes-clippy-v2.log`），与冻结源码对象相同。
- 针对已证实的缓存切换/核心握手/TLS变化，再跑一次有理由的 `cargo test --all-targets -- --test-threads=1`：**80目标 /297通过 /0失败 /7既有忽略**，exit0（`ticket40-final-all-targets-c15ce9f.log`）。未重跑忽略负载/当前桌面/真实来源下载。
- 固定对象清单 `ticket40-testedsource-c15ce9f.txt`，外部研究与实际受控 red/green/API边界 `ticket40-socks-bounded-transport-notes.md`。原初始化中文前缀已改为目录模板，纯Catalog测试确认英文且provider花括号保持原文；管理窗中英文私有进程均通过。
- 两原独立轴对 `5440fe6..c15ce9f` 的窄复核均 PASS，原各两项 P2 已关闭，delta 无新增具体 finding；均为独立静态复核，没有冒称运行作者 gate。原报告与closure逐字收录为 [Spec原审](40-spec-review.md)、[Standards原审](40-standards-review.md)、[Spec closure](40-spec-closure.md)、[Standards closure](40-standards-closure.md)。首轮三项发现及实际red/green不删除，最终297项门禁由作者独立执行。
- 2026-10-24 作者收尾只含本证据、原审查报告副本及票据AC标记；runtime/test/build对象维持 `c15ce9f`。六AC按已完成的受控验证和两轴闭环勾选，Progress仍留 in-progress 交唯一merger正式复核。真实九来源可达性仍未验证，未据此增设票外网络门槛。

### 正式父分支组合的对象边界

2026-10-24 吸收正式38/root `7a79786122d353cd167d4e44e7d018f7a9ffa0c6`，作者HEAD为 `bc79b2b8d9a7158e4dea5e497b0a03706b636fd1`。相对c15，40的geo/update/worker/settings/proxy/transport/Xdb/countries、localization、tests/examples/Cargo/lock/build仍逐对象相同；唯一生产差异是继承root已独立受审 `fc49b230` 的 `src/process_actions/native.rs`（blob `a15b29a8ffcafe3a1cd009ec5ba8c31c07cb9380`）。不能将此组合笼统说成“全src对象等c15”，也不把c15的297项门禁冒称在组合后重跑。Root负责必要的组合合流门禁；此处未启动额外suite。外部HTTP probe的 `ENGINE-INPUTS.json` 保留逐项对象对照。

### 必要真实来源补证：Direct实际失败

Root随后协调了与loopback门禁不同的真实首次获取/格式兼容补证：外部49行opt-in探针复用c15生产路径，只用原v4第五/原v6第一的两条official rawGitHub URL；每族一个候选、一次request_update、不tick/重试镜像，fresh外部root、显式Direct、普通TLS校验与原限长/期限。两独立静态审查均PASS0后，由root执行一次；未修改生产API、原版库、正常AppData或服务。

实际 `2026-10-24T07:22:31.5972858Z` 到 `07:23:13.9538263Z`，exit1，两族均 `phase=Failed / available=false / HTTP request: timeout: connect`，各一次attempt；`files=[]`，两条离线查询分别 `FamilyMissing(V4)` / `FamilyMissing(V6)`。外部原始 `ticket40-real-source-probe/result-20261024-072231-9b151f4b.{json,log}` 及冻结包/EXE/源码/收据保持不变。该结果**不证明来源不存在、不证明程序缺陷，也不表示任何下载/格式验证成功**。

Root只读发现当前启用的常规用户网络为无userinfo的loopback HTTP代理，于是另准备独立HTTP代理/TLS/首取探针包，仍只相同两official各一次；默认不联网，未更改系统代理/DNS/TLS或原版/AppData。这是实际HTTP代理路径的单独必要验收；旧Direct冻结包/失败原件没有修改，不将它改写为成功。

### 必要真实来源补证：显式现有HTTP代理实际成功

独立新包经过 [Spec静态PASS0](40-real-http-probe-spec-review.md) / [Standards静态PASS0](40-real-http-probe-standards-review.md) 后，root协调执行冻结runner一次。仅只读确认并显式使用当前已启用的无凭据 `http://127.0.0.1:7891`；没有改系统代理或DNS、绕过TLS、请求其他路由/镜像、GUI或服务。冻结EXE为 `48624BC980A11ACE3AC5A6D99B3E8288E0BA4B11DC0AAFFB28CE679FB4B01D71`，[build receipt](40-real-sources/http-build-receipt.json)记录准确source/runner/lock/input清单哈希；其 `executed=false` 为执行前冻结快照，后续执行事实由独立结果证明。

实际 `2026-10-24T07:40:05.1799626Z` 到 `07:40:52.3864602Z`，**exit0**。原v4第五/原v6第一的两条official rawGitHub URL各一次attempt、无fallback/tick重试；两族均 `Updated / available=true / Xdb_family_readable=true`，实际安装于全新外部notes目录。原始 [result JSON](40-real-sources/http-result.json) / [log](40-real-sources/http-result.log)逐字归档；旧 [Direct result](40-real-sources/direct-result.json) / [log](40-real-sources/direct-result.log) / [build receipt](40-real-sources/direct-build-receipt.json)和 [原两轴静态审查](40-real-source-probe-spec-review.md)、[Standards](40-real-source-probe-standards-review.md)同时保留。

| 实际文件 | bytes | SHA256 |
| --- | ---: | --- |
| ip2region_v4.xdb | 11,122,642 | `27ECBA8C9A6D5E3B280AEDBE7EE15C65372B179FBD0DAD3845D8C608F2FCACE1` |
| ip2region_v6.xdb | 37,277,813 | `939F6B46BD2B8BEC3CF7C5CEB8BA782266AE9B1F35B5BA7916700DEC0B7506ED` |

两条查询均为下载后本地离线 lookup，没有逐IP外部请求：`8.8.8.8` 读到 United States / California / Google LLC / US，`2001:4860:4860::8888` 读到 United States / Florida / Miami / Google LLC / US。这证明本次真实官方文件可被既有parser/安装/读取路径使用，不证明任意地域内容的现实精度。

数据库大文件及两个原冻结probe包均留外部，不入Git。只实测上述两个官方URL在本次显式HTTP代理路径的可达性/格式首取；不声称九项候选全部可达、Direct已成功、上游永远最新或公网SOCKS已测。原c15的297项gate范围未扩写成真实外网验收；本节为root协调的独立实际补证。40代码仍是c15，唯一继承生产差异为前述正式38 native.rs；后续只文档尾，不重建运行或额外请求。
