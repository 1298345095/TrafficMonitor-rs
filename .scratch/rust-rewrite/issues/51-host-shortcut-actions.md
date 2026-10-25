# 51: 宿主双击动作及任务管理器入口

**What to build:** 用户分别设置主悬浮窗和任务栏监控区的双击动作，打开已有连接详情、历史、设置或任务管理器等目标，也能从宿主菜单直接打开任务管理器。

**Blocked by:** [05：基础显示设置与保存](05-basic-display-settings.md)；[24：主悬浮窗及日常操作](24-floating-window.md)；[30：网络详细信息](30-network-details.md)；[31：历史流量完整浏览](31-history-browsing.md)；[16：原版配置导入](16-import-host-settings.md)

**Status:** ready-for-agent

**阶段：** 后续功能补齐；固定 Lite /ProcessNetMonitor 基准漏项

**依据：** [已确认规格](../spec.md)及[48原AC8](48-final-compatibility-acceptance.md)的范围明确后续问题规则。

**Progress:** resolved

**执行状态：** 2026-10-25固定bb45第一批根门禁通过，独立合并者按原六AC及父05/24/30/31/16已resolved完成闭票审计，Progress为resolved；原Status、Blocked by及此前认领/验证范围记录保留。

## 验收条件

- [x] 在现有原生设置分别提供两个窗口基准适用的双击动作：连接详情、历史、更多信息、设置、任务管理器、指定程序、不执行；主窗另含换皮肤，任务栏不因共用enum自动增加原版没有的动作，并有宿主菜单任务管理器入口。
- [x] 应用后下一次实际双击/菜单操作即执行所选行为，复用当前已有窗口和控制器；指定程序由用户明确选择触发，不经采集服务提权；现有进程行点击/排行交互不误触发宿主双击动作。
- [x] 两套动作及指定程序选择独立保存，重开/重启保持；不把主窗选择覆盖任务栏，或在普通单击/设置加载时执行动作。
- [x] 正确映射已确认的主窗/任务栏旧double_click_action和double_click_exe，按各自实际选项处理ordinal；原生新版选择优先，未知值保留并明确未应用，不改旧配置。不能把任务栏的旧“不执行”ordinal误当主窗“换皮肤”。
- [x] 目标文件缺失、启动/访问失败、无效动作或保存失败有可理解反馈；不声称启动成功、不静默执行另一目标，已有基础监控和菜单保持响应。
- [x] 以已有窗口和自有无害目标验证两个入口的动作映射、一次触发、保存/重开、导入保护、取消/失败及排行共存，经独立Spec/Standards双审，记录实际操作/构建；不引入通用命令执行框架或额外进程服务。

## 来源与责任边界

固定宿主基准为930f17533d6098989ebad62f210aa97d75ef174b，进程监控基准为45e192bad3ee275c5986f3a3194b2a8230a226a8。逐项源码路径与差异取证保存在 [基准对照](E:/RIIR/TrafficMonitor-rs-notes/lite-final-source-crosswalk-draft.md)及[补漏来源与调用链](E:/RIIR/TrafficMonitor-rs-notes/lite-gap-followup-draft.md)；后者SHA256为EBC2A5C7CD29A05903591EEBAC5A98BA6485DCBD93835BE9F8843EF9F84EFA45。源码存在不等于实测通过，未通过不得计入完整替代结论。

## Comments

2026-10-25：用户取消本轮50/43/55收尾后的暂停，要求继续。51依正常依赖前沿认领；独立实现须保留主窗与任务栏不同ordinal及新版选择保护，实际操作范围按本票六AC记录。本次仅docs认领，不增加系统、服务、网络或桌面输入操作授权，不把50未通过的根门禁视为通过。

## Answer

2026-10-25：已随 `bb45deafdac142f4415adca8da2c187e943c097d` ff-only合入canonical；固定双轴、未用聚合P3清理、desktop fixture两行及三个example六行接线closure均PASS并保留原报告。根fmt/strict all-target Clippy/serial tests均0，独立FIFO核得99目标453/0/7，原六AC逐项见[合流闭票审计](../evidence/20261025-first-batch-merger-acceptance.md)。主窗八项/任务栏七项及不同“不执行”ordinal、独立保存/原生优先导入、真实Win32消息/控件、同一dispatcher的13次既有窗口调用、自有无害EXE一次marker、失败及排行隔离共同支持闭票；MoreInfo保留进程内容与共享外观。未实际打开系统Task Manager、未作物理双击或完整生产适配器端到端执行，不把这些未测范围改写为已执行或新增原AC门槛。d91/9fd仅Clippy失败、tests未运行记录保留；后续bb45成功另有身份。本次仅docs核对，无新build/test/桌面/服务操作。

