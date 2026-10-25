# 27: CPU 频率监控项

**What to build:** 用户以普通权限启用 CPU 频率监控项，在现有显示界面查看读数并保存选择，不可用时获得明确状态。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐

**依据：** [已确认规格](../spec.md)、[领域术语](../../../GLOSSARY.md)及规格引用的现行 ADR。ADR 0004 已被 ADR 0007 替代。

**Progress:** in-progress

**执行状态：** 实现、真实普通权限显示/保存、导入及故障恢复已验证；2026-10-25 单独安排late窗口，CLI/tests暂停、settle10秒后仅测一次，有效频率3.30049545068543GHz，但5个CPU样本11.013409995417023–20.824022644426975%全部>10%，仍pending-not-idle-or-invalid。本away期间不再尝试quiet。保持in-progress，旧失败材料保留，最后验收不勾。

## 验收条件

- [x] 使用 Rust 完成 CPU 频率读取，定义展示值及单位并对照基准功能语义。
- [x] 从监控项设置选择后在已有显示界面呈现，标签、格式与排列机制一致，重启后选择保留。
- [x] 应用已有导入的相关设置；对尚不存在的皮肤或悬浮窗只使用既有监控项绑定机制，不创建额外兼容接口。
- [x] 基础频率监控不要求安装权限服务或强制提权，不可用和真实有效值有明确区别。
- [x] 采样不阻塞窗口，失败与恢复进入已有诊断路径。
- [ ] 记录受控负载、空闲及读取失败的验证，说明与对照工具的口径差异。

## Implementation / remaining acceptance

2026-10-17：实现提交 `93982db`，交付前已合并集成分支 `01ca895`。普通权限真实任务栏选择、750ms 保存/重启、完整可见 GHz 截图、原配置恢复及正常退出通过；五项布局越界经过真实 Win32 私有桌面 red → green 修复；私有采样故障得到真实 PDH `0x800007D5`，重新建立查询后恢复。最终 fmt / check / 严格 Clippy / build 通过，90 tests passed、2 ignored。

仍保持 in-progress：受控 20 线程 3 秒负载已测，但两次无额外负载观察仍有 44–94% 背景 CPU，不能冒称空闲。父代理将在编译/其他负载结束后协调短时空闲比较。完整事实、构建 SHA、错误/恢复、测试、截图和命令见 [27 实施验证](../evidence/27-frequency-verification.md)。

2026-10-17 导入验收补充：16 已按 `cpu-frequency` / 原版 bit 11、Lite ordinal 7 应用频率选择及顺序，字面配置保存重开和真实私有原生控件验证均通过，并经独立复核合入。见 [16 验证记录的“27 的合入验证”及“独立复核批准与集成”](../evidence/16-host-settings-import.md)。因此勾选导入条件；本次未执行新的 CPU 负载或空闲探针，空闲比较仍未完成。

2026-10-17 单次 quiet-stage：干净工作树FF到 `5b92d586`，`c2cab0d` 仅在原普通频率测试assert前增加一行数值diagnostic；offline/jobs2窄no-run build后才经协调释放quiet slot执行一次。Rust有效3.1257605752386644GHz，独立5×1秒CPU为13.4701–23.1757%，未达预声明全部≤10%，故空闲仍未验收，无重试/新增负载/GUI。正常Exit0、PID31716消失并立即释放slot。raw provider-derived Timestamp UTC值与外部UTC包络不一致，分别原样保留并限定，不纠正/猜因/宣称同步；具体身份、哈希及全部样本见 [本次限定记录](../evidence/27-frequency/quiet-c2cab0d/qualification.md)。最后一框不勾，27仍in-progress，README仍23/48。

2026-10-17 用户说明仍在使用电脑，因此存在负载，使用完后会通知；27剩余空闲验收明确等待用户通知，停止新的quiet探测/采样/负载，不再自主寻找quiet时机。当前非空闲结果和预声明全部5样本≤10%的门槛不变。

2026-10-17 专属合并者将最终 `adc626dc` 无冲突合入为 `6240131733b20b680750ed2ffbb0bb4e67555173`，核对 frozen test/lock 身份与五份 raw 的原件 SHA / size / blob，确认仅既有测试多一行 println、产品和断言不变。见 [窄合流记录](../evidence/27-frequency-merger.md)。无新的 build / suite / native / quiet 动作；13–23% 不达≤10%，provider UTC 不作时间对齐依据，仍等待用户通知，Progress / 最后一框 / 23-of-48 不变。

2026-10-23 用户明确允许性能观察后，根用冻结 EXE（SHA256 `783DAF2C5BDC5F411546698051CD642D10974E8CF9998090260583DB1C646591`）执行一次现有真实频率测试，无编译 / GUI / 主动负载 / 重试。Rust 有效 2.431368474865095 GHz，5 个独立 CPU 样本 6.997996513640093%–19.98634829578323%，未全部 ≤10%，故 `pending-not-idle-or-invalid`，不能算空闲通过。对照名义 MHz 来自本次 runtime CIM；原始 provider timestamp / kind 和外部 UTC 包络分别保留，不沿用旧时间偏移假设，样本区间不声称精确同步。测试 Exit0 / PID 消失。见 [本次限定记录](../evidence/27-frequency/quiet-20261023-once.md)；旧 raw 原样保留，最后一框不勾，Progress / Blocked by / 23-of-48 不变，后续空闲比较须再协调。

2026-10-23 DPI后新协调窗口：全部DPI进程结束且代理build/native暂停，settle10秒后根用同一冻结EXE执行一次probe。频率有效2.769492480394814GHz，CPU5样本3.13059665843769%–21.766759798725367%，未全部≤10%，仍 `pending-not-idle-or-invalid`，exit0 / 已退出，不追加重试或负载。monitor源码c2cab→121无差异已只读核对；时间 / kind及本次raw哈希见 [DPI后限定记录](../evidence/27-frequency/quiet-after-dpi-20261023.md)。旧窗口raw不覆盖，空闲不算通过，最后框 / Progress / Blocked by / 23of48不变。

2026-10-25 用户away期间免重复方便时段询问的有限普通测试授权下，build/GUI/新增负载暂停、settle10秒后测一次：同冻结c2cab EXE、SystemCounters源码与20a相同，test仅println rustfmt差异，不宣称整个worker相同。第一版format预检在CIM/probe/counter前失败、ZERO measurement；修正预检后仅一次measurement，PID38632 exit0/已退出、Rust有效2.8918924138869055GHz。五reference status0、CPU0–27.986464114214794%，三项>10%，未达全部≤10%，最后AC仍open。见[away单次限定收据](../evidence/27-frequency/quiet-away-20261025-once.md)的raw/script哈希及provider原时文/kind、外部UTC与非同步口径；用户away不作空闲证明，不追加query/重试。旧证据/Progress/Blocked by/count35/56（主线31/48）不变，本次仅docs及只读Git/hash。

2026-10-25 单独安排late窗口（不是retry-until-green）：距20:20窗口>1小时，GUI停约25分钟，三authors暂停CLI/tests到测量结束；settle10秒，仅一次观察，PID39680 exit0/保存postcheck原进程gone。有效3.30049545068543GHz，五reference CPU11.013409995417023–20.824022644426975%全>10%，仍pending-not-idle-or-invalid；不追加CPU query/负载/retry，本away期间不再尝试quiet。见[late收据](../evidence/27-frequency/quiet-away-late-20261025-once.md)：原AC无10%数值但前置protocol不追溯放宽，四raw与fresh目录唯一diff已核，时间/非同步口径保留。原最后AC/Progress/Blocked by/35/56（主线31/48）不变，本次仅docs/hash/Git。
