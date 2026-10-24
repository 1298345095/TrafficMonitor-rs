# 20：进程监控设置与历史导入实现候选

源码候选：`8b0c5980646ca6d9728f3204be5561fdaa42f85a`，工作分支 `codex/ticket20-process-import`。初始 clean/base `05eb2501ed5c2b8953e22f693cac15f5b7b2ced1`；实现 `eff357f`，合入集成 `c189708b2620539d1b08153038883c3628c4913a` 经 `9c1dd480`，随后修正定时刷新回归。本文是作者实现/针对性验证记录，**不是独立审查或正式闭票**；本票原六 AC、Blocked by 12/19、19/10 实测条件及 31/48 状态均保留。

## 来源与格式

未读取实际用户插件设置/历史。依据固定 ProcessNetMonitor `45e192bad3ee275c5986f3a3194b2a8230a226a8` 的两个已核笔记：

- `E:/RIIR/TrafficMonitor-rs-notes/ticket20-legacy-import-source-map.md`，SHA256 `ADE6A3A26547FA113C216B1CD4DC3FE6ED95895149036D15D3203D8B55D70A61`。
- `E:/RIIR/TrafficMonitor-rs-notes/ticket19-baseline-history-semantics.md`，SHA256 `0D81FF0F56EB278C8D8C3F4FCCC4865163DDCD219FDC1CAE75B8F4BDF91314A8`。

原生菜单“导入进程监控设置与历史…”要求显式输入来源目录，无自动读取真实 AppData 的默认路径；分别识别 `settings.json` 与 `history.dat`。设置以 JSON object/已知字段识别，历史以小端 magic `0x504e4d48`、version 1..4 和完整结构识别，不根据扩展名猜版本。设置限 1 MiB、历史限 64 MiB；字符串按原基准 UTF-16 长度上限与有效性检查，tier count 按基准加载上限检查，短读/尾部数据/不支持版本均带来源和原因拒绝。单类读取失败仍预览/确认另一类。

v1 只有 raw，v2..4 四 tier。v1..3 每 tier 的首累计项保留，后项差分；计数下降按当前 counter 作为重置后的 delta。v4 原项就是 delta 字节。按精确进程名聚合；不制造 PID、birth/session 归属，不从速度估算缺口。UTC tick 复用 19 的当前本地自然日转换；平均 B/s 复用 19 的自然日跨度分母，包括无采样时段。

**v1/v2 不含 epoch/boot 锚点，原始日期不可唯一恢复。** 按基准算法用预览固定的 wall/uptime 转换，未来 uptime tick 取预览 wall。预览明确显示 ESTIMATED、两参考值及规则，确认不重新计算时钟；同一个 receipt 保存 source 原字节、版本及参考钟。没有宣称恢复了原日期/原历史时区。

## 独立保存及覆盖规则

`process-traffic.json` 保持 19 的 native days/session 去重边界，新增可选 `imported`，将旧快照贡献与确切原字节/规范化来源路径/版本/参考钟同一次替换保存；旧版 native 文件缺该字段时仍可读。只保留一个旧历史快照，再次导入（同路径更新、同内容换路径或全新明确来源）均**替换旧贡献**，不会叠加旧导入。新版已采集数据和 session/sequence 记录始终保留，重叠日期/进程名相加。失败保留前一磁盘文件与内存 pending，重启/重试不会重计；明确来源预览展示替换规则。

设置 receipt 为 `process-import-settings.json`：保存 source 路径、全部原字节/原值、目标 DPI、逐字段状态及成功写入的 native baseline；不监视旧目录。已存在且无导入 baseline，或当前值不同于上次 baseline 的原生组默认 protected；只有勾选明确覆盖并预览确认后才替换选中字段。每个目标组单独保存，坏 native 文件/非法旧值保留并报告，其他组继续。receipt 写失败会报告目标错误；此前成功组有效，重试遇无可信 baseline 则保守保护。

已有排行宽度/popup/native tooltip/颜色、实时与历史独立 sort/direction、详情刷新毫秒、窗口尺寸映射到实际 native 设置。旧窗口物理像素按预览冻结的实际详情 HWND DPI 换算到外窗 DIP；缺 DPI/越界保留未生效。类别/连接等无对应排序只保留该 tab，另一 tab 可应用。刷新只节制 timer tick，显式刷新立即生效，不改变 collector cadence。已有 40 的 geo proxy/update days/enabled 复用其验证规则，语言映射到全局 native 选择；两者明确保存待下次启动，导入不发起网络。plugin debug/未知/无对应字段保留原值与 not applied 原因，不启用旧 unsafe takeover 行为。

默认日志只记录提交/持久化摘要与错误，不逐进程输出历史名或设置敏感原值；用户选择的预览与正常历史表按需展示数据。

## 作者验证及保留失败

构建始终用 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket20-target`，`CARGO_BUILD_JOBS=2`、`CARGO_INCREMENTAL=0`、locked/offline，默认 dev/test debug。没有全 suite 重跑；最终全 gate 由根代理在双审修复收束后安排。

- `ticket20-slice1-red.log` → `ticket20-slice1-green.log`：新公开导入/历史 seam 不存在 → v4 预览、确认/重复、重启、原字节不变。
- `ticket20-slice2-red.log` → `ticket20-slice2-green.log`：设置提交/预览 seam 不存在 → native 保护/显式覆盖/未知与未实现值保留。
- `ticket20-slice3-red.log`（4 pass/1 fail，坏 native 排行组错误阻断）→ `ticket20-slice3-green.log`，后续最终测试覆盖逐组继续。
- `ticket20-slice4-red.log`（有效实时排序被另一 tab 的无对应列阻断）→ `ticket20-slice4-green.log`：独立 tab 处理；private native preview 也通过。
- `ticket20-import-native.log` 保留第一次 native fixture 失败：测试用 5 字节 `short` 已足够读取 magic，实际正确报 magic；改成 2 字节短读 fixture 后通过，没有改变解析器去迎合错误断言。
- `ticket20-targeted-premerge.log` 保留真实回归：节流整个 refresh 导致连接列表显式更新延迟。窄修为仅 tick 节流后，`ticket20-targeted-final.log` 六 harness **23 pass / 0 fail / 0 ignored**：import 10、private import window 1、history 7、details 3、details DPI 1、connections window 1。
- `ticket20-denied-backend-final.log`：注入首次授权 1223 拒绝后，settings commit 与 history worker durable import 仍可用，1 pass；无实际服务管理操作。
- `ticket20-clippy-source-final.log`：strict `cargo clippy --locked --offline --all-targets -- -D warnings`；fmt check 见最终外部 manifest。

所有 fixture 只使用自有 temp/source/target。原生窗口位于子进程自有非输入桌面；geo fixture 更新显式 disabled，loopback proxy 仅保存/验证、不启动 transport。未运行当前 input desktop/鼠标/系统 DPI/Explorer 操作、实际用户历史导入、真实注册项变更、服务安装/启动/停止/删除/配置/UAC、公网下载、实际 ETW/crash/CPU load 探针。实际用户资料导入与原票正式依赖实测仍未执行。

外部最终清单：`E:/RIIR/TrafficMonitor-rs-notes/ticket20-source-final-manifest.json`（固定源码 SHA、非 Markdown Git 对象摘要、原始日志及测试可执行文件 SHA256）。
