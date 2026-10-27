# 22：当前ZIP第一阶段实际结果与清理

2026-10-27。接受本阶段普通无服务启动、取消一次安装UAC、四类样本导入 / 重复、两次正常退出与重启持久化的**限定组件事实**；不将其提升为22原八AC完成。ProcessDetails闪烁为本阶段用户明确报告的未解决问题，后续最小源码修复见[代码接受收据](process-details-history-flicker-code-acceptance.md)，实际可见修复观察仍待完成。22保持pending / 八框未勾，23七日未开始；40/56（原主线36/48）不变。

## 冻结实际证据

- [phase1 manifest](E:/RIIR/TrafficMonitor-rs-notes/ticket22-phase1-live-evidence-20261027.json)，SHA256 `957513B3392BF220FFAFC95693AB03BED89E2EA544FC6C4F6F76F7F2F38889DD`；59份文件大小/hash由两位独立审查者及merger核对，均匹配。
- [冻结结果说明](E:/RIIR/TrafficMonitor-rs-notes/ticket22-current-zip-phase1-result-20261027.md)，SHA256 `8554B9243DF4346286A311169173493D7CEAA76B976E2136A7A4B5155807457A`；保留步骤、用户原话、未通过项与恢复限定。
- [实际Spec审计](E:/RIIR/TrafficMonitor-rs-notes/ticket22-phase1-live-spec-audit-957513-20261027.md)，SHA256 `AD715097896046CB418B9DF004B443E9179811009CBA2A9E3ECFEF37D46F80FC`；[实际Standards审计](E:/RIIR/TrafficMonitor-rs-notes/ticket22-phase1-live-standards-audit-957513-20261027.md)，SHA256 `8265AB8A545A92A4E769DFEB3844028507910570207135514AD6200EFE2ABDC0`。两轴接受限定事实与清理，零新阻断，明确保留闪烁及未验范围。

实际运行的是[已冻结正式ZIP](22-current-static-package-preparation.md)的normal main，source `2550111aa6631a6cea4ff7c332a021a7111dfb4a`、BuildID `0.1.0-2550111aa663-1793078419179`、main SHA256 `20B66EBCAD609F95F75832C71FB165C362DB6C03D2E37B4B8D7AE7547AED8E36`，空参数，非开发wrapper。两次均由verified ordinary Explorer子进程启动，medium / 非提权；各自原生birth/image/hash与保留的原Process/SafeHandle绑定到exit0。第二gate关联第一次完整after-exit快照，恢复关联第二次快照。身份、实际路径及关联值只保留在外部证据，不复制到仓库。

## 已观察与持久化边界

| 组件 | 本阶段事实及限定 |
| --- | --- |
| 普通无服务启动 / 取消安装 | 用户确认“已找到，基础正常，取消 UAC 后仍正常”；唯一一次安装UAC选否，未实际安装服务，基础功能继续可用。 |
| 四类导入与同源重复 | 已审非个人主配置、宿主历史、进程设置、进程历史样本经用户首次和重复导入；四份来源hash保持。受保护设置不强制覆盖，unknown42保留未应用，win_w因DPI转换后超原生范围保留原值而未应用。 |
| 存储及重启 | 宿主owned三日历史10240B，进程owned样本 worker.exe 上行120 / 下行240B；两owned组件digest重启前后相等、native不减少。持久化快照 / 清理备份还核主刷新500ms、Imported进程刷新700ms、popup=false / 宽80 / sort等。用户没有逐项确认全部主刷新或宿主三日UI值，不能将存储核对冒称全部界面人证。 |
| 退出 | 用户普通退出两次，两个原handle均exit0；由root重启同包读回，未以PID重新查找的退出码替代原handle。 |

[用户截图](E:/RIIR/TrafficMonitor-rs-notes/ticket22-phase1-process-history-ui-20261027.png)，SHA256 `296693D3A1DFF996946D13CDA876EB0F80763AC5CBB807AE21CB11D6E417DBBA`，显示近30天按进程名汇总、选中worker.exe累计上行120 / 下行240，没有逐日日期列；“启动时间”不是导入日。Root此前让用户在该页找本地日期的说明不准确，已更正，不新增日期UI要求。

用户原话：“我退出了，但我没找到worker.exe的本地日期。而且实时进程详情界面会闪烁”。截图为静态证据；闪烁依据该明确观察，不声称静态图测得时序，也不让旧主控制台 / 浮窗 / 黄色tooltip接受范围覆盖ProcessDetails。后续修复只针对所见无服务历史汇总的不变内容重绘，动态live table的泛化仍未验证。

## 定点恢复完成

`restore01/restored.json`为RESTORED，当前无未完成清理义务。19项设置恢复原presence/bytes/hash：原有两份精确恢复，其余17份恢复缺失；改变的八份设置原件与两份baseline备份均保留。仅清除两份经digest确认属于本轮的legacy_import / imported，最终均null；两历史非导入语义与清理前一致。宿主合法新增native上传28,805,744 / 下载21,756,490字节保留；进程native19行、原3 sessions digest不变，未整份复制或回滚历史。每次helper核四来源hash，来源未改。

两次after-exit及最终restore均记录Main0、SCM0、fixed collector image不存在、own Run absent；不触碰原版autostart选择。默认桌面日志这里只保留匹配启动身份的metadata和normal markers，原件仍在真实profile；不冒称已核完整日志内容、故障重建或22 AC6。

本阶段未执行Explorer重建、实际服务安装 / 卸载、登录注销、网络切换、休眠或故障注入；旧构建组件证据仍保留原身份。实际AC1 / AC4的完整UI覆盖及全部八AC不因组件事实自动勾选。merger本次只读冻结材料并记证，未重复实际操作、测试或构建。
