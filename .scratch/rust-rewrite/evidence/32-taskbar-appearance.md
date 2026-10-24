# 32 实现候选证据

本记录是代码候选与自有 fixture 验证，不是正式闭票。原六项 AC、03/05 依赖及 Progress 均保持；03 通知区宽度实测尚未完成。原48主线31/48，补漏49后总数31/49不变。

## 范围与接缝

- 原生 Win32 设置窗口提供字体、逐项 label/value COLORREF、自定义标签、四组颜色预设、系统深浅主题/强调色、单位布局、数值对齐、位数、间距、边距及图形量程。编辑先预览；Apply 校验、保存后立即重新测量/绘制任务栏。新文案沿用统一 active catalog/中文 fallback，用户标签原样保留。
- `taskbar_appearance` 拥有明确的类型、校验、原子保存和导入映射，存为用户数据根的 `taskbar-appearance.json`。加载损坏文件报告路径并保留原字节；保存失败保持旧文件和已应用模型。确认导入及 retained promotion 沿用16的选择保护与 receipt，普通 helper 不自行写真实用户数据。
- 文本与图形由同一有效 `BaseSnapshot` 投影。沿用已有 mailbox 的发布身份，重绘不采样、不推进历史；coalescing 仍存在，发布序列不声称是完整原始采样序列。有界512发布点；缺失值为 gap，真实0可绘制；改量程清理旧图缓存。利用率100%饱和；网速图按原始 B/s 除独立 KiB/MiB/s 量程，与文本 bit/byte 选择独立。
- 公共 attach/update/reconcile 接口不变；测量和绘制使用同一实际 HFONT。字体、位数、项目、布局变化重新测量，运行时进程名使用省略号且不驱动宽度，恢复保留设置与图形。经典宿主发现、exclusive ownership、reservation 和归属清理规则保留。
- 共享 DisplaySettings/浮窗原有 SI bit 含义保持。任务栏无独立速度选择时继承共享值；确认导入的旧 bit 值明确为1024，存为实际单位选择；无新增兼容模式。preset 只改颜色相关值，保留字体/标签/单位/项目。

## 固定基准依据与差异

原版固定源码 `930f17533d6098989ebad62f210aa97d75ef174b`，只读报告：

- `E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance-source-map.md`，SHA256 `02CE8301E53DB15C5A9993B107BFECDF3146DE0A830426A7CF18808703B9A4F0`。
- 更正覆盖原报告颜色顺序：`E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance-source-map-color-order-addendum.md`，SHA256 `A2DD757B18EBECD340443C7BA7F01D6F6293AB2D14B904277169F267DE8A553C`。Lite total 在 frequency 前，frequency 为 ordinal7 / offset14、15；两彩色预设缺 today pair 时回退首整数4574711/31957，尾逗号不生成额外0。

按原用户行为映射 pt×DPI/72、字体 style、颜色/预设、SystemUsesLightTheme、条图/滚动图和独立网络量程；不复制无用户差异的 paint 开关。未支持项目/皮肤项的保留值仍如实显示为未应用。正式 enum 暂无 TotalSpeed/TodayTraffic，明确交由 [49](../issues/49-total-speed-today-traffic.md) 承接；本票未假称其已兼容，未引入通用 metric/provider 框架。

## 验证与边界

起点 `c189708b2620539d1b08153038883c3628c4913a`；实现检查点72f7bbc，合root20为eea5d5c，最终受测源码 `ebde1a5`；合最新root59791后的 `92d16f3ec14fa550cad1b3673ae53acd89bf148e` 仅增加Markdown。最终候选及对象/日志指纹见外部 manifest。

- `12-integrated-targeted.log`：10 harness /73 passed /0 failed，覆盖模型/导入/原生窗口、GDI图形、任务栏恢复和布局、共享显示、16导入、统一locale、桌面退出及20详情刷新。
- `13-layout-regression.log`：新增长标签、位数和运行时进程名的私有宿主回归1 passed /0 failed。此新增测试及省略号修正后，`14-final-author-clippy.log` strict all-target Clippy exit0；fmt与diffcheck exit0。
- TDD原始 red/green 与行为摘要：`E:/RIIR/TrafficMonitor-rs-notes/ticket32-appearance/tdd-completion.md`。原始记录保留，包括新增接口缺失的编译RED与真实行为RED，未把前者称为运行时失败。
- 命令均 locked/offline，jobs2 /incremental0 /默认dev-test debug2；实际 target 为 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket32-target`。无 all-target 广泛测试套件重复运行；最终集成 gate 由根代理安排。

所有测试为自有temp、私有非输入桌面或GDI内存DC，未导入实际用户配置/流量。未对当前任务栏、Explorer、输入、系统主题/DPI或真实StartAllBack做新操作；未启动服务/UAC/负载探针。私有fixture不是不同真实OS/主题/DPI过渡的视觉验收，AC6及原03实测仍保留。独立Spec/Standards待另人审查，本作者不自报双审通过。

## 独立审查后的窄修候选

原固定候选49830e7的独立Standards为PASS0，独立Spec提出三项P2；原报告 `E:/RIIR/TrafficMonitor-rs-notes/ticket32-{standards,spec}-review.md` 及原73+1日志/manifest原样保留，不以本节改写原结论。

受测修正源码 `2a0a91861b5657923c0315f424581875b02ee16b`：进程名称/速率使用不重叠矩形后再应用数值对齐；公共标签列宽排除运行时进程名称；短导入颜色串分别以当前设置白色、四预设白色/4574711/31957/黑色补齐每个缺失label/value槽，未支持颜色原值仍保留未应用。

三项均有真实行为RED：15-render-align-red、16-render-mixed-red、17-import-short-colors-red；分别观察像素交叠、CPU数值像素丢失、短串缺槽黑色与预期白色不符。15/16各自GREEN以及18-review-fixes-targeted-green通过，后者6 harness /56 passed /0 failed；19-review-fixes-clippy为strict all-target exit0，fmt/diffcheck exit0。详细原始日志/新指纹见外部 `ticket32-appearance/review-fixes.md` 与 `review-fix-manifest.json`。未重跑广泛suite、未操作实际桌面；等待原两轴独立closure与根唯一最终集成gate。本节不闭任何票、不勾原AC。
