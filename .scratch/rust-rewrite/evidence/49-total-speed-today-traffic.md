# 49 代码候选证据（未闭票）

起点与已合正式 root：`19f55bd18dcdbdf8a87043211a967444954716d9`。独立分支 `codex/ticket49-total-today`，源码内容检查点 `f301a8255cb2f0104ee764fd6fc5ff5ca11355dd`；作者定向验证时为该提交的同一工作树内容，编译时 Git HEAD 仍为19f55，未把产物内 BUILD_ID 冒报为新提交。最终文档尾与源码对象相等证明、日志指纹见外部 manifest；根最终 gate 在双审后对冻结候选执行。

## 原六AC的代码与行为路径

1. `NetworkRate::total_bytes_per_second` 只合并同一 `BaseSnapshot.network` 的上下行B/s。任一方向非有限值/负数或合计溢出保持不可用，采样/失败不补零。纯显示复用该快照，不调用进程指标或新采集。
2. `HistorySnapshot::today_bytes(LocalDate)` 查询已有缓存，使用 `DailyTraffic::total_bytes`，包含已确认旧历史与独立native记录的既定合并；错误返回None、ready空日返回0。桌面每次刷新按本地日期投影，跨日不靠86400秒计算；绘制不读盘、不记录。异步历史导入先发布已提交rows再发布完成结果，不等待另一采样才更新source cache。
3. `MonitorItem` 在原9项后追加两项，字符串key保存/重开保留项目顺序、设备与单位。任务栏、默认原生浮窗、外观预览和按项目取数的皮肤共用投影；实际私有原生窗口确认有效值与不可用值可更新。今日量按固定原版整数KB起步，MB/GB/TB为1024进制两位，独立于速度bit/byte/隐藏单位；总速沿既有速度单位，不改变共享SI与32保留1024 bit选择。
4. 确认导入和旧receipt promotion应用mask、raw labels、label/value颜色；仅已知且相符baseline允许旧保留值激活，缺/Null不补造授权，已改native选择继续获保护，明确Replace仍可应用。source删除后仍使用已确认快照。receipt失败恢复原native选择与receipt，可移除自有blocker重试。旧9槽外观只append新两槽默认，不重置原0..8/font/layout；colors/preset上下文保持正确。
5. XML既有 `total_speed` /`today_traffic` 键接真实binding，原placement/自定义文字/颜色/PNG透明布局保持；仅真实支持后移除对应不可用警告，未知项仍保留。固定原版INI只定义四placement，因此按根授权更正AC5并保留INI原布局，不发明新INI语法。总速复用32的B/s图形量程与发布身份；今日累计没有速度图。重绘不推进图历史，missing仍是gap。
6. 源码内容f301的最后定向验证 `12-final-targeted.log` 为16 harness /105 passed /0 failed /0 ignored；`11-author-strict-clippy.log` 为strict all-target Clippy exit0，fmt/diffcheck exit0。独立Spec/Standards及根唯一broad gate待执行，本作者不自报验收通过。

## 固定原版映射与外部材料

基准 `930f17533d6098989ebad62f210aa97d75ef174b` 的 enum /bit /Lite ordinal /taskbar颜色offset不得混同：

| 项 | enum /mask bit | Lite ordinal | label/value offset |
| --- | --- | --- | --- |
| 总网速 |10 /1<<10|6|12/13|
| CPU频率（保持）|11 /1<<11|7|14/15|
| 今日流量 |12 /1<<12|8|16/17|

来源：`DisplayItem.h:7–19`、`DisplayItem.cpp:176–178,201–224,267–270,448–467`、`Common.cpp:404–415`、`TaskBarDlg.cpp:278–286`、`TaskbarDefaultStyle.cpp:36,42`、`SkinFile.cpp:345–390,723–727`。完整只读源表 `E:/RIIR/TrafficMonitor-rs-notes/ticket49-total-today/baseline-source-map.md`；32颜色更正报告仍为既有固定报告，不被本票改写。

外部原始RED/GREEN、TDD摘要、导入作者交接及最终manifest均在 `E:/RIIR/TrafficMonitor-rs-notes/ticket49-total-today/`。真实行为RED包含confirmedmask遗漏、任务栏总速单位/graph遗漏、XML绑定缺失、未知baseline被重新授权及新locale fallback；新增接口缺失的编译RED独立标明，不冒称运行失败。后续补充回归为已有已实现行为的集成验证。

实际target为 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`，jobs2 /incremental0 /locked /offline /默认dev-test debug2。所有导入/历史为自有temp与fixture，原生验证使用私有非输入桌面或GDI内存DC，geo更新fixture设置禁用。未操作actual用户AppData/配置/流量、当前桌面/DPI/系统主题/Explorer、SCM/UAC、网络下载或CPU idle探针；未对真实不同OS/任务栏环境做视觉验收。32冻结树与证据不动。

原依赖、六AC未勾、Progress in-progress及31/49保持；32正式仍held03，49代码先行不构成闭票。

## 独立审查P3修正及正式root合流

原e771候选的独立Spec为PASS0，Standards为两项非阻塞P3，原报告 `E:/RIIR/TrafficMonitor-rs-notes/ticket49-spec-review.md` /`ticket49-standards-review.md` 保留。`ad35995`只让旧磁盘保留激活/确认导入两处分支复用已有 `partial_display_entry`，保留各自状态文案及本地plugin分类；为原生fixture的 `GetWindowTextW` 补充live-owned同线程HWND、初始化bounded UTF-16 buffer的SAFETY说明。无新行为要求，按指示未机械增加测试。

`cf46874578863ddd2095f3a13d1976a73ac9da8f` 无冲突合入已审正式root `75e692463350890d8a2c8a6ba43bbf0231bd2513`，增加root10的3份Markdown及7个工具/ETW/protocol/runtime/fixture文件，无49手工冲突hunk；未运行actual TUN或系统探针。该精确HEAD的必要交汇验证为 `15-review-merge-targeted.log`：5 harness /42 passed /0 failed /0 ignored（导入/桌面退出/私有管道fixture），`16-review-merge-strict-clippy.log` strict all-target exit0、`14-review-fix-fmt.log` fmtcheck exit0、diffcheck exit0。原105与编译HEAD19f55记录不被替换为本轮42；本轮检查期间HEAD为cf468。

新docs尾与cf468非Markdown对象等价证明、原候选/报告与新日志指纹在 `ticket49-total-today/review-fix-manifest.json`。等待原两轴独立窄closure、根唯一fullgate；本作者不自报closure/闭票，六AC、依赖和计数不变。
