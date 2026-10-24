# 39：离线连接归属地（作者验收完成，待合流审查）

2026-10-23，13 resolved 后正常进入前沿；基线 `e15f105`，独立分支 `codex/ticket39-geolocation`，认领 `ac7c87c`，后端实现 `f0820e1`，生产 pane 切片 `3f0ef96`。已吸收 38 已审源码的 root `a52dd13`（合并 `d2ab065`），保留原 confirmed-exited overlay / `connection_details` 接缝；冲突仅为 import 和控制 ID 常量的 union。作者功能验收已执行，最终冻结门禁及独立两轴 / 专属 merger 审查仍待记录，本票未提前 resolved。

## 行为及范围

- 纯 Rust 读取 ip2region xdb：v2 IPv4，v3 IPv4/IPv6；metadata / index 小端、IPv6 边界网络序；vector 和 header end 按 inclusive 最后索引处理。装载验证头部、两族、pointer width、vector 范围/对齐、全部段排序/范围、data pointer/length、UTF-8 和五字段。单文件读取上限 128 MiB，无新 crate、FFI 或程序执行。
- 两族分别报告缺库/无效库，不把它们或无匹配混为真实地理。基准特殊 CIDR 优先于数据库；IPv4-mapped 使用 IPv4 规则，fake-IP 所在 `198.18/15` 不生成国家/省市结果。
- 结构化 `Region` 保留 country/province/city/ISP/ISO；局部 Chinese/English formatter 按原基准处理，当前应用使用中文，不按 OS 单独切换归属地语言。中文国家名表来自固定 ProcessNetMonitor `45e192b`；`0` 字段不当真实数据展示。46 后续注入统一当前语言。
- 单后台拥有者加载、查询本地文件；请求/回包 channel 各 16，当前目标和结果最多 2048。UI 用 owned IP 请求、非阻塞 refresh/result；新代次清除成功和 NoMatch，旧代次回包不生效；关闭功能不提交加载/查询，Drop 不 join 文件 I/O。
- 默认生产数据目录为当前用户 Rust `UserData/geolocation/`，文件名 `ip2region_v4.xdb`、`ip2region_v6.xdb`。本票只持久化显示启用开关于 `geolocation-settings.json`；40 复用此开关再做下载、代理、周期与更新切换；20 的旧 `geo_*` 导入尚未实施，没有声称已激活导入值。
- 生产连接表原协议 / 本地 / 远端 / TCP 状态四列不改口径，追加归属地列。顶栏 2808 为真实显示开关；复用既有 2805 readonly multiline EDIT 显示原身份 / 路径 / 状态及当前所选连接完整结果，没有额外 2809 控件、shim 或新增布局高度。内容相同不再 SetWindowText，保留选择与滚动；后台结果按当前身份及 typed 端点映射，未保存可串行的旧行索引。
- 默认诊断沿已有 `set_log` 记录缺库 / 错误状态与恢复，变化去重；设置保存的成功 / 失败也落盘，失败保留原设置及实际 checkbox 状态。日志记录库路径及结果，不默认逐条记录远端 IP。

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

## 生产 pane 和组合证据

最初拟新增 2809，`ticket39-window-red.log` 在不存在的控件处观测 RED；核实 13 已有 readonly multiline EDIT 后改为直接复用 2805，随后 `ticket39-pane-red.log` 在真实连接第 4 列尚未显示归属地处再次得到正确 RED，`ticket39-pane-green.log` GREEN。

`ticket39-pane-lifecycle.log`、`ticket39-pane-logging-red/green.log` 与 `ticket39-functional-green.log` 验证：

- 私有非输入桌面上的真实生产 view：IPv4 / IPv6 异步更新、原 TCP 状态 / 连接计数 / 累计流量不变；通过 native list selection 切换远端，完整内容随 typed 端点切换。
- 超过 1k 字符的中文 ISP 字段包含完整尾标记；readonly、多行及真实滚动可用；5 次未变化刷新保留 EM_GETSEL 与 first-visible-line。
- 当前 DPI 的新列宽度按 96-DIP 比例正确；关闭列宽归零而原路径状态仍可读，重建 view 后保存的关闭状态仍生效。
- 远端变化后旧 ISP 不留在选择内容中；复用 PID、改变 birth 后旧 pane 不贴旧端点；38 的退出过滤仍经模型工作，没有复制/绕过其 overlay。
- 移除私有合成 v6 fixture 后明确显示 IPv6 数据库不可用，重复刷新只记录一次该错误；损坏私有设置后保存失败回滚 checkbox、保留原文件并记录失败。缺少保存失败事件曾得到正确 RED，补齐同一 run-log 桥后 GREEN。
- `0|0|0|0|0` 完全未知记录按 NoMatch，避免“有效但空白”的结果；`ticket39-unknown-red.log` → `ticket39-functional-green.log`。

与 38 协商精确 hunk 后在独立分支接线，没有互合未审 feature；38 合入 root 后才 merge root。组合的 geo / action / connection / DPI 四个私有 target PASS（`ticket39-merge-targeted.log`），对应 strict Clippy PASS（`ticket39-merge-clippy.log`）。后续补充功能后将运行一次最终 all-target 门禁。

所有 view 只在 child 创建的新 desktop 上运行，没有 SwitchDesktop / 当前 GUI 操作。fixture 使用既有默认 disabled controller，可能进行只读 SCM 状态查询；没有服务写操作、启停、collection 请求、ETW、CPU 采样或用户进程操作。真实系统 DPI 过渡与当前桌面手工试用未执行，不把上述私有控件证据扩展为 03 / 23 / 48 的验收。

## API 格式依据

先通过 Context7 官方 `/lionsoul2014/ip2region`，再核对官方 [README](https://github.com/lionsoul2014/ip2region/blob/master/README.md)、[Header](https://github.com/lionsoul2014/ip2region/blob/master/binding/java/src/main/java/org/lionsoul/ip2region/xdb/Header.java)、[Searcher](https://github.com/lionsoul2014/ip2region/blob/master/binding/python/ip2region/searcher.py)、[字节序与版本](https://github.com/lionsoul2014/ip2region/blob/master/binding/python/ip2region/util.py)。固定功能基准是本地 ProcessNetMonitor `45e192b` 的 `plugin/src/ip_geo.cpp/h` 与 `detail_window.cpp`；具体调查见外部 `ticket39-geolocation-frontier-notes.md`。
