# 39：离线连接归属地（实施记录，未闭票）

2026-10-23，13 resolved 后正常进入前沿；基线 `e15f105`，独立分支 `codex/ticket39-geolocation`，认领 `ac7c87c`，后端实现 `f0820e1`。本票尚待生产 pane 接线、最终冻结门禁和独立审查，未标 resolved。

## 行为及范围

- 纯 Rust 读取 ip2region xdb：v2 IPv4，v3 IPv4/IPv6；metadata / index 小端、IPv6 边界网络序；vector 和 header end 按 inclusive 最后索引处理。装载验证头部、两族、pointer width、vector 范围/对齐、全部段排序/范围、data pointer/length、UTF-8 和五字段。单文件读取上限 128 MiB，无新 crate、FFI 或程序执行。
- 两族分别报告缺库/无效库，不把它们或无匹配混为真实地理。基准特殊 CIDR 优先于数据库；IPv4-mapped 使用 IPv4 规则，fake-IP 所在 `198.18/15` 不生成国家/省市结果。
- 结构化 `Region` 保留 country/province/city/ISP/ISO；局部 Chinese/English formatter 按原基准处理，当前应用使用中文，不按 OS 单独切换归属地语言。中文国家名表来自固定 ProcessNetMonitor `45e192b`；`0` 字段不当真实数据展示。46 后续注入统一当前语言。
- 单后台拥有者加载、查询本地文件；请求/回包 channel 各 16，当前目标和结果最多 2048。UI 用 owned IP 请求、非阻塞 refresh/result；新代次清除成功和 NoMatch，旧代次回包不生效；关闭功能不提交加载/查询，Drop 不 join 文件 I/O。
- 默认生产数据目录为当前用户 Rust `UserData/geolocation/`，文件名 `ip2region_v4.xdb`、`ip2region_v6.xdb`。本票只持久化显示启用开关于 `geolocation-settings.json`；40 复用此开关再做下载、代理、周期与更新切换；20 的旧 `geo_*` 导入尚未实施，没有声称已激活导入值。

## 实际数据库身份与离线样本

根任务明确授权只读已有原版插件安装目录的两份库用于本票验收。没有下载、复制原始库入 repo、修改源文件或调用 IP 查询服务；不声称它们是上游最新版本或已认证的上游 commit。合成字节 fixtures 保存在测试源码中。

| 文件 | bytes | SHA-256 | header `(version, policy, generated_unix, start, end, family, ptr_bytes)` |
| --- | ---: | --- | --- |
| 原安装 `ip2region.xdb` | 11122036 | `8e31bbdccb5bf21028af10592d4312ec975da0bffa108c0c5d862a12190f9ad3` | `(3,1,1787892181,3366666,11122022,4,4)` |
| 原安装 `ip2region_v6.xdb` | 37277813 | `939f6b46bd2b8bec3cf7c5ceb8ba782266ae9b1f35b5ba7916700dec0b7506ed` | `(3,1,1786685921,9349599,37277775,6,4)` |

源文件修改时间分别为 `2026-09-12T14:36:27.450002Z` 与 `2026-09-16T01:15:18.357921Z`。源头描述是“现有原版插件安装目录”，不是数据发布方时效保证。

独立 Python 标准库脚本线性扫描选定 vector 的段记录，保存覆盖地址范围、原始 payload offset/length 和数据；生产 Rust 二分查询与这些独立期望逐字段一致：

| 明确公共样本（仅离线） | 该本地库的 payload |
| --- | --- |
| `1.1.1.1` | `Australia\|Queensland\|Brisbane\|0\|AU` |
| `8.8.8.8` | `United States\|California\|0\|Google LLC\|US` |
| `114.114.114.114` | `中国\|江苏省\|南京市\|0\|CN` |
| `2001:4860:4860::8888` | `United States\|Florida\|Miami\|Google LLC\|US` |
| `2606:4700:4700::1111` | `United Kingdom\|England\|London\|Cloudflare, Inc.\|GB` |
| `2400:3200::1` | `中国\|浙江省\|杭州市\|阿里\|CN` |

上述是固定库的观测，不是对这些服务实时物理地理位置的认证。

两份真实库都有一处格式兼容事实：FFFF vector 的 end 为 EOF（v4 header end+14 / v6 end+38），header end 仍为最后有效段。最初严格装载因而 RED；合成 FFFF 尾桶复现后，仅允许此已观察到的末桶 sentinel 并 clamp 到 header end，其他越界/对齐仍拒绝。随后真实双族测试 GREEN。

## 已执行 red → green

外部原始证据根为 `E:/RIIR/TrafficMonitor-rs-notes/`；构建根 `E:/RIIR/TrafficMonitor-rs-build-ticket39-geolocation`，离线 Cargo、jobs=2。

- `ticket39-parser-red/green1.log`：IPv4 单条桶末地址由 None 变全字段结果。
- `ticket39-v6-red/green.log`：IPv6 网络序、末地址及族不匹配。
- `ticket39-validation-red/green.log`、`ticket39-payload-red/green.log`：坏 vector / 坏 UTF-8 从装载未拒绝变明确数据库错误。
- `ticket39-format-red/green.log`、`ticket39-special-red/green.log`、`ticket39-states-red.log`：两语言字段、特殊地址和状态区分。
- `ticket39-database-red/green.log`：Found / NoMatch / FamilyMissing / Invalid。
- `ticket39-worker-red/green.log`：慢文件加载不阻塞；切换端点后旧结果不能替代当前结果。
- `ticket39-reload-red/green.log`：成功和 NoMatch 代次失效。
- `ticket39-disable-red/green.log`、`ticket39-settings-red/green.log`：关闭无加载/无显示、关闭不 join、开关持久化及失败不覆盖原设置。
- `ticket39-tail-red.log`、`ticket39-local-db-green.log`：实际双库末桶差异及窄兼容；最终 `ticket39-backend-green.log` 为 16 合成/后台/设置测试及 1 显式本地双族测试通过；`ticket39-backend-clippy.log` 为对应 strict Clippy 通过。

`ticket39-offline-reference.py/json`、`ticket39-local-db-identity.json` 是独立 reference 与原始身份材料。数据库测试是显式 ignored，普通 suite 不隐式依赖旧安装目录。

私有生产 pane 测试已在控件不存在处观测正确 RED（`ticket39-window-red.log`）；等待 38 已审合入后接共享 UI，不互合未审 feature。

## API 格式依据

先通过 Context7 官方 `/lionsoul2014/ip2region`，再核对官方 [README](https://github.com/lionsoul2014/ip2region/blob/master/README.md)、[Header](https://github.com/lionsoul2014/ip2region/blob/master/binding/java/src/main/java/org/lionsoul/ip2region/xdb/Header.java)、[Searcher](https://github.com/lionsoul2014/ip2region/blob/master/binding/python/ip2region/searcher.py)、[字节序与版本](https://github.com/lionsoul2014/ip2region/blob/master/binding/python/ip2region/util.py)。固定功能基准是本地 ProcessNetMonitor `45e192b` 的 `plugin/src/ip_geo.cpp/h` 与 `detail_window.cpp`；具体调查见外部 `ticket39-geolocation-frontier-notes.md`。
