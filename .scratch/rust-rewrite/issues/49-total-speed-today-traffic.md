# 49: 补齐总网速与今日流量显示

**What to build:** 补齐固定 Lite 基准已有的总网速、今日流量显示项目，在共享显示设置、任务栏、主悬浮窗及旧皮肤中使用真实数据，并应用此前保留的导入设置。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)；[17：宿主历史流量记录](17-host-traffic-history.md)；[26：XML 与透明图片皮肤兼容](26-legacy-xml-png-skins.md)；[32：任务栏外观与图形显示](32-taskbar-appearance-graphs.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；原48票图的 Lite 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。原 Lite 基准 `930f17533d6098989ebad62f210aa97d75ef174b` 已有 TDI_TOTAL_SPEED / TDI_TODAY_TRAFFIC；本票不新增原基准外功能。

**Progress:** in-progress

**执行状态：** 2026-10-24 核对32时确认遗漏：05原AC仅覆盖当时已有上下行、CPU与内存；当前 `MonitorItem` 无这两项，XML的 `LITE_ORDER` 虽认识 `total_speed` / `today_traffic`，实际 binding 仍返回尚不可用。32只负责原定外观，不将保留的颜色项等同于已有指标。随后32代码在942bc09合流，独立双审 /三P2 closure及精确源码88 harness /356 passed /0 failed /7 ignored通过，05 /17 /26已resolved；现按用户既有先行编码许可认领本票到独立工作树。32正式仍待03等实际验收，原依赖与本票全部条件不变；正式闭票不得仅凭代码完成。48继续负责最终验收，未补齐时不能给出完整 Lite 替代通过结论。

## 验收条件

- [ ] 总网速取同一有效基础网络快照的上下行 B/s 之和；任一所需读数不可用时明确不可用，不混入进程网速或把未知值补为零。
- [ ] 今日流量使用既有宿主历史的当前本地自然日累计，包含已有宿主导入与新版独立记录的既定合并规则；加载或读取错误不可伪装为零，真正空日可显示零，跨日自动更新。
- [ ] 两项可在共享显示设置中选择、保存、重开，并贯通任务栏和主悬浮窗；单位、标签、布局和语言沿既有约定，基础采集与历史累计不因显示或重绘而重复执行。
- [ ] 旧配置中的显示掩码、标签与逐项颜色按真实 enum /颜色序映射；此前保留值可应用，明确保护原生新选择，不重置其他设置。颜色顺序依据 `E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance-source-map-color-order-addendum.md`，不混淆 enum、ordinal 与颜色 offset。
- [ ] XML皮肤中这两项从既有保留的不可用绑定接到真实指标；INI皮肤保留原版四项及原布局，默认原生浮窗可显示新两项；保留用户文字。32的外观和适用图形复用同一有效数据及明确量程，不将累计字节当作 B/s。
- [ ] 用有效零值、失败状态、网络数据同区间、自然日跨日、保存重开、保留导入保护及旧皮肤样本验证；经独立 Spec /Standards 双审及适当集成检查，未实测的系统环境仍如实列明。

## 来源与责任边界

- 代码取证：`src/display_settings.rs` 的 `MonitorItem::ALL`，`src/skins/xml.rs` 的 `LITE_ORDER` /binding，`src/host_settings.rs` 的 legacy item /mask，以及 `src/desktop.rs::evaluate_notifications` 已有的 `MonitorWorker::history_snapshot` /本地日期 /`DailyTraffic::total_bytes` 路径。
- 只复用已有基础快照与宿主历史数据；不增加采集服务职责、第三个进程、通用指标供应方接口或原版 DLL ABI。
- 本票已认领先行编码，尚未验收。原48张票的状态、Blocked by与验收条件均保留；新增任务使总数为49，当前已完成数仍为31。
- 2026-10-24 固定源码复核纠正早期笼统“INI /XML”描述：`SkinFile.cpp:345–390` 的 INI reader 只读取 up/down/cpu/memory 四项 placement；total_speed /today_traffic 的真实键映射在 XML 路径。AC5据此明确 XML 接既有绑定、INI保持原布局，不删基准功能、不扩造未经授权的 INI 格式。原草案由 Git 历史保留。

## 代码候选（未闭票）

2026-10-24 代码内容f301a82已实现共享显示/旧设置保留激活/32外观图形/XML及本地自然日缓存投影；16组定向105 passed、strict all-target Clippy/fmt通过，等待独立双审与根唯一集成gate。详见 [49候选证据](../evidence/49-total-speed-today-traffic.md)。本记录不勾AC、不改依赖/Progress或31/49计数，不替代实机验收。

## Comments

2026-10-24：原Spec PASS0、Standards两P3及各自closure0均保留；交付d9非MD等cf468，随e92组合经独立双轴PASS0、同源fmt/strict0及根唯一95 harness /415 passed /0 failed /7 ignored后ff-only合入，见[42/34/49 merger收据](../evidence/42-34-49-combined-merger-review.md)。原105与后续42定向结果不叠加计入组合总数。正式父32/03实际缺口、六AC、Blocked by及in-progress保持，31/55不增；本次不新增真实OS/主题/DPI视觉验收结论。
