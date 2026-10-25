# 35：原AC1–4行为证据核准，AC5–6保持open

2026-10-25，按原验收文字复核，仅勾AC1–4的已演示行为。此前“六项都是physical AC”的概括过宽；[代码合流收据](20261025-ticket35-code-acceptance.md)的全未勾记录保留为当时阶段历史。原六条AC正文不改，没有向前四条另加人工门槛，也不把受控fixture转写成物理双设备通过。

独立Spec audit：`E:/RIIR/TrafficMonitor-rs-notes/ticket35-original-ac-evidence-audit-20261025.md`，SHA256 `9C9A4D156AC761539469835710B7952B6124AB995AE1E166D5A10753D00798FE`。merger读取audit并静态核对以下source/test pointers，与已双审/闭环及522-pass gate绑定的exact493输入相同；本次无重跑。

| 原AC | 已接受受控证据 |
| --- | --- |
| 1 单一主/副屏选择 | `tests/taskbar_display.rs:21` 的owned combo选择/保留/explicit primary；`src/taskbar/targets.rs:37`只返回一个effective root。 |
| 2 先释放再切换、保存恢复 | `tests/display_settings.rs:9` save/reopen；`tests/taskbar_display.rs:132,156` classic/native switch；已审veto RED/GREEN证明failed-release保留witness、retry不越过旧预约。 |
| 3 增删/编号/失效fallback | `tests/taskbar_target.rs:14,37` identity/loss/reappearance/legacy bind-once；`src/taskbar/targets.rs:178` same-count replacement/primary reassignment的controlled topology。 |
| 4 目标DPI/布局/文字/命中与恢复 | `tests/taskbar_display.rs:156`私有selected-root awareness/DPI/negative origin/ranking；`tests/taskbar_appearance_native.rs:94` simulated96/144/192 bitmap；`src/taskbar.rs:910,985` hit/paint共享measured widths，已接受hit/recovery fixtures及regression gate。 |

这些证据包含private HWND、controlled topology和simulated DPI，未新增真实unplug/mixed-DPI/dual-device结果。原AC5版本化Native10/11/SAB matrix、AC6真实双屏/不同DPI/拔除/重建证据仍缺，保持未勾；旧34 f032主屏run03不是35当前实机验收。

35继续in-progress/ready-for-agent，Blocked by33/34不改，36原代码认领不变；resolved仍35/56（主线31/48）。本次仅docs资格修正、source/hash静态读取，无实现、build/test/live query或系统动作。
