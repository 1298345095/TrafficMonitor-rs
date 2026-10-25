# 34：授权的一次 Native11 Bridge 几何实验

2026-10-25，根向用户协调当前实机时段，用户答复“现在执行”后，仅运行一次冻结 v2 外部 helper。运行前根核对原版 `TrafficMonitor` 进程为 0，全部十项 packet 哈希匹配。实验结束后根已告知用户可以继续使用电脑；该桌面 session 已结束，未授权自动重试。

本次获得当前空闲布局的正向实验结果，支持继续实现最窄的 Native11 geometry lease；**尚未实现或合入 Native11 嵌入，34 原六 AC 全部未勾**。Blocked by 03/05、其他票状态及 35/56 resolved（原主线 31/48）不变。实际 NativeLease 实现已另行委派到从 `5dd40525` 开始的独立 `codex/ticket34-native-reservation` 工作树，作者须在交付前合入最新 canonical；本次 canonical 只有文档更新。

## 冻结 helper 与双审链

外部包：`E:/RIIR/TrafficMonitor-rs-notes/ticket34-bridge-experiment-packet-v2-20261025/`。

- script SHA256：`86CE7419DAB3C6F383098B68EEEDF22F2A39EA0E2A5D2860DE38CBC0365C5E3C`。
- manifest SHA256：`36304FE71699508F35BAD310B41AB91D4FA5D04723C824A0F4C4F7456E276E20`；merger 独立核对全部 10 项 size/hash。
- 原 `ticket34-bridge-experiment-spec-review-20261025.md` 是 FAIL / 两项 P2：after 图片失败必须使证据结果不完整并非零退出，以及 hold 结束前缺少 late PNG。原 `ticket34-bridge-experiment-standards-review-20261025.md` 为 PASS；两份原报告及 v1 包保留。
- v2 加入 shared after-evidence failure handler 和 late taskbar-only PNG，私有 regression 的 baseline exit0 / controlled failure exit1 保留。独立 `ticket34-bridge-experiment-spec-closure-v2-20261025.md` 与 `ticket34-bridge-experiment-standards-closure-v2-20261025.md` 均 PASS / 0 actionable findings，merger 已读取。closure 只接受 helper 修正，不替代真实 XAML 像素或本票功能验收。

## 一次实际运行的原始材料

根记录 launch exit0。原 receipt 的 result 为 `geometry-experiment-completed; independent-pixel-review-required`，restore 为 `restored-and-verified`；hold intent 4 秒，实测 hold 4015 ms / 全程 4137 ms，UTC `2026-10-25T15:30:03.3578859Z` 至 `15:30:07.4995361Z`。同步原生调用、截图与 I/O 的耗时不被四秒 intent 当成严格全程 deadline。

- raw 目录：`E:/RIIR/TrafficMonitor-rs-notes/native11-bridge-actual-20261025-01/`，含 before / during-250ms / during-1000ms / late / after 五张 2560×72 taskbar-only PNG 及 `receipt.json`。
- `receipt.json` 与外部 `native11-bridge-actual-20261025-01-launch.log` 的 SHA256 均为 `DF23874F13AEBAF6E00676168BAB252248FBE093F0F113009433B3F3CA09B49F`。
- 七项 size/hash inventory：`E:/RIIR/TrafficMonitor-rs-notes/native11-bridge-actual-20261025-01-inventory.json`，SHA256 `E4DFE19EAE809205D0C0B8CE698E95ADFDC4C129BC26C41E9A8D1F6E50215FD1`；merger 独立重算全部七项，无覆盖或改写。

各 sampled 读数保持同 Explorer PID12972 / creation FILETIME134374137817442535、root HWND65810、Bridge66182、TrayNotify65820、DPI144。root 为物理 `(0,1528)-(2560,1600)`，TrayNotify 为 `(2092,1528)-(2560,1600)`，前后及 hold 样本均相同。

| 观察阶段 | elapsed ms | Bridge 物理 left / width / right |
| --- | --- | --- |
| before PNG | 84 | 0 / 2560 / 2560 |
| during-250ms PNG | 354 | 96 / 2464 / 2560 |
| during-1000ms PNG | 1139 | 96 / 2464 / 2560 |
| late PNG | 4105 | 96 / 2464 / 2560 |
| after PNG | 4135 | 0 / 2560 / 2560 |

每次 screen copy 前后的 bridge/tray rect stable 标记均 true。finally 后 receipt 再读回原 Bridge 矩形并报告恢复 verified；这是同一代 HWND 的本次条件恢复结果，不是任务栏重建恢复计时或可排除并发 Explorer 布局变化的原子保证。

## 解释与仍未完成的条件

根及 merger 已查看保存的 before、during-1000ms、late、after PNG：hold 中左侧出现约 96 physical px 空白，Start 与应用按钮向右移，右侧通知图标、日期和时钟仍完整可见；after 恢复原左对齐位置。独立审计 `E:/RIIR/TrafficMonitor-rs-notes/ticket34-bridge-actual-01-evidence-review-20261025.md` 已形成，merger 在提交前读取并核 SHA256 `A46104104AEF7B1801EC6F0AF3752CE6CC96969E997708D10DBD230ED40C61E1`；其结论是 qualified positive idle evidence，另行核过全部七项 hash、四帧及 receipt。该观察是当前空闲布局下“右移 Bridge origin 并缩小 width 可产生空位”的必要正向证据，不是公开 XAML 预约契约，也不证明满栏、hit testing、菜单、widgets、居中、通知区占用变化、主题/DPI过渡、普通权限生产附着或重建 ≤5s。记录只覆盖 sampled stability，不宣称连续几何/像素覆盖；稀疏按钮不能证明满栏压力下的容量。

环境沿用先前独立记录的 Windows 11 25H2 build26200.9457 x64、用户禁用 SAB taskbar enhancement 后重启的 native-style 左对齐任务栏；Explorer 仍加载 SAB DLL，不能宣称 wholly uninjected 或已卸载。先前坐标不一致的 raw、修正后只读 metadata、所有 v1/P2/原 PASS/closure、03 失败及原代码门禁限定均保留，旧观察不被新结果回写。

本次 merger 只读 packet/review/raw/保存的 PNG，核对 hash，并更新本收据、34 评论及索引。没有运行 helper、build、test、UI、网络、service/SCM/UAC、系统设置、重启、cleanup 或生产代码写入；后续实际输入桌面动作须另行协调。
