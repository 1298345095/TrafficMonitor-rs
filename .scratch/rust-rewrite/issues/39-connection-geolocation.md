# 39: 连接归属地显示

**What to build:** 用户在连接详情看到离线查询的 IPv4/IPv6 归属地，保留地址和长文本得到正确显示。

**Blocked by:** [13：进程连接详情](13-process-connection-details.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 2026-10-23 13 已 resolved，本票正常前沿实施；独立 `codex/ticket39-geolocation`，基线 `e15f105049d49771caea6ebe666b9877c41ab464`。原六 AC 合成 / 真实本地双库 / 后台 / 私有 pane 验证、9a 完整 75 suites / 270 passed / 0 failed / 7 ignored 门禁及唯一 P3 的 ed055 窄修 / 窄门禁 / 两轴 closure 均已通过，见[实施记录](../evidence/39-connection-geolocation.md)。推荐专属 merger 复核后合流并正式闭票，作者不越权落 root closure。没有下载数据库、在线 IP 请求或用户 GUI / 服务写操作；40 管理更新、20 导入均保持独立。

## 验收条件

- [x] 使用明确来源的离线数据库读取能力，对已有连接端点显示基准所需的国家、省市和 ISP 信息。
- [x] IPv4 与 IPv6 分别验证，缺失匹配、库不可用与有效地理结果清楚区分。
- [x] 按基准处理内网、环回、链路本地、组播、测试网络、fake-IP 等保留地址，不为其生成误导地理位置。
- [x] 展示遵循当前界面语言，长结果可换行或以可读方式完整查看，不破坏连接表布局。
- [x] 查询不依赖每条连接的在线请求，不阻塞详情界面；数据库开关关闭时不显示归属地。
- [x] 用已知地址样本验证查询与展示，数据库下载和更新交给 40；本票可使用预备的离线样本库验证。

## Comments

- 2026-10-23：作者推荐闭票。完整候选 `9a4474e` 已通过原六 AC 和单轮全目标门禁；Spec 0，Standards 唯一非阻塞重复代码 P3 以 `ed055a2` 私有 helper 收敛并经两轴窄 closure PASS 0，追加 17 后端 + 1 真实双库及 strict Clippy / bins build 验证。9a / ed055 两轮实物和 BuildID 分别保留，不混称；最新 root `38937bb` 的 38 失败文档已合并，runtime 仍为 ed055。见[实施记录](../evidence/39-connection-geolocation.md)的原始日志 / 审查 / 身份指针。正式 Progress resolved 由根任务的专属 merger 完成复核后落地。

