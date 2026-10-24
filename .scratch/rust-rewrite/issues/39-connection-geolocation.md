# 39: 连接归属地显示

**What to build:** 用户在连接详情看到离线查询的 IPv4/IPv6 归属地，保留地址和长文本得到正确显示。

**Blocked by:** [13：进程连接详情](13-process-connection-details.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** resolved

**执行状态：** 2026-10-23 专属merger已核原六AC、源码 / 两轮实物 / 完整门禁及P3窄closure，从clean `38937bb` ff-only合入final `f45721c`，runtime等于 `ed055a2`，正式resolved。13已完成，原Blocked by和Status标签不变；完成数27 / 48，40解除依赖待实施。没有下载 / 在线IP请求或新实机验证，38可见Properties失败记录保留。

## 验收条件

- [x] 使用明确来源的离线数据库读取能力，对已有连接端点显示基准所需的国家、省市和 ISP 信息。
- [x] IPv4 与 IPv6 分别验证，缺失匹配、库不可用与有效地理结果清楚区分。
- [x] 按基准处理内网、环回、链路本地、组播、测试网络、fake-IP 等保留地址，不为其生成误导地理位置。
- [x] 展示遵循当前界面语言，长结果可换行或以可读方式完整查看，不破坏连接表布局。
- [x] 查询不依赖每条连接的在线请求，不阻塞详情界面；数据库开关关闭时不显示归属地。
- [x] 用已知地址样本验证查询与展示，数据库下载和更新交给 40；本票可使用预备的离线样本库验证。

## Comments

- 2026-10-23：作者推荐闭票。完整候选 `9a4474e` 已通过原六 AC 和单轮全目标门禁；Spec 0，Standards 唯一非阻塞重复代码 P3 以 `ed055a2` 私有 helper 收敛并经两轴窄 closure PASS 0，追加 17 后端 + 1 真实双库及 strict Clippy / bins build 验证。9a / ed055 两轮实物和 BuildID 分别保留，不混称；最新 root `38937bb` 的 38 失败文档已合并，runtime 仍为 ed055。见[实施记录](../evidence/39-connection-geolocation.md)的原始日志 / 审查 / 身份指针。正式 Progress resolved 由根任务的专属 merger 完成复核后落地。

## Answer

2026-10-23合流后完成，原六AC无剩余缺项；[实施证据](../evidence/39-connection-geolocation.md)和[专属合流复核](../evidence/39-merger-review.md)逐项支持：

1. 明确来源的旧安装双xdb、独立线性reference和六个公共双族地址，生产Rust逐字段核country / province / city / ISP；不声称库是上游最新或实时物理定位。
2. IPv4 / IPv6边界、Found / NoMatch / 缺族库 / 无效库 / Unavailable均有独立测试，实际双库显式案例通过。
3. 基准CIDR、mapped IPv4、内网 / 环回 / 链路本地 / 组播 / 测试 / fake-IP先于查库处理，不生成误导归属地。
4. 当前中文与基准English格式化通过；私有生产连接列 / 原readonly多行pane验证完整1k以上ISP尾部、滚动 / 选区保持和DPI布局，46后续统一语言注入不提前声称已完成。
5. 有界后台 / generation失效 / typed端点身份映射保证非阻塞，关闭不加载 / 查询且隐藏结果；无逐连接网络请求，持久开关 / 保存失败回滚与诊断通过。
6. 合成库、只读现有双库及私有pane覆盖已知样本、失败和显示；下载 / 更新仍交40，20旧设置导入独立，不扩大本票范围。

完整9a门禁75 suites /270 passed /0 failed /7 ignored；唯一P3后ed055只改私有xdb helper，补17后端+1双库、对应strict Clippy / build及两轴closure PASS。两轮8个EXE/PDB与独立BuildID分别核准，final src树及runtime等于ed055；本次合并者只读既有记录并fmt / diff检查，没有重跑suite、打开真实库或执行native / UI / 网络 / 服务。38 Properties实际失败和其他票未完成条件不被覆盖，27 / 48 resolved，40仅解除依赖。

