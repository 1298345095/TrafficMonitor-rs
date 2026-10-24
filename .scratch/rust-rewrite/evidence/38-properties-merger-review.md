# 38 Properties修正：专属合流与六AC完成（2026-10-24）

从clean integration `9e658859adfa7cc097286035beaa9a583aae7888` 以 `git merge --ff-only 0ab133489518dc17b76f07c95fb8bec0cad71d54` 合入，无冲突。受测 / 独立审查runtime为 `fc49b2301f2be5d77e7550b94c6a0b2492d1ae11`；fc49后的5处变化全为scratch文档，**226个non-scratch对象逐一相同**。生产只改process_actions/native.rs的文件目标绑定，不合407行debug GUI host或旧诊断代码。

## 必要身份与验证

- 外部 `fix38-properties-pidl-delivery.json` 原始SHA **`c944cc78d48b4f44f7c9b0ff03aa3487307fbec0ad8e08954e0d450bd3e478b2`**；12份raw材料size / SHA逐一匹配，candidate三个source blobs均核。repo [delivery](38-process-actions/properties-delivery.json) 是Git LF规范化版本，SHA **`026f50271bebd4beb56505a76c67630ee5c3c6ac9eb283ff61a280d6fbb47f21`**，与外部CRLF原件逐字节LF化后相同，不混称原始SHA相等。
- 独立[Spec](38-process-actions/properties-spec-review.md)与[Standards / FFI](38-process-actions/properties-standards-review.md)均固定fc49、PASS /0发现；两份报告的Git blob与外部原件字节完全一致，原SHA分别961a5bfa…d9c3154b / b0857db9…dd448a5。
- 真实file_action构造路径的只读callback RED→GREEN：捕获原目标PIDL缺失，修正后核canonical文件 / 卷及file ID、lpFile=null、null / Desktop负控；没有调用Shell verb。该1项加既有5项非UI动作回归，**6 passed /0 failed**。最终fmt / strict all-target Clippy / bins build成功，原Clippy模块位置失败保留，不把旧252/0/6称为本次全suite运行。
- `E:/RIIR/TrafficMonitor-rs-notes/ticket38-properties-gui-bcc3e84-run01-analysis/inventory.json` SHA **`7fbb8826c5f44d00c66a27edd1facd7ffd6c99384d76d66f707a1a1d38b133c5`**；**17组original/copy** 的size与两侧SHA独立核对全部相同，包括两份用户见证 / 原handle退出 / frozen source和receipt。对应SUMMARY3599字节 / SHA `1cb3098f25f0fc2ae161890ce2533019d050ea6546445cbbe7c1aabd7f8375ea`。

## 真实GUI证据及范围

同A36924 / birth134372978430171975、同worker38120，用户确认真实主窗及Locate正确；actual production baseline复现“桌面 / 此项目的属性未知”，正常关错框后根只放一次explicit PIDL control，用户确认正确显示process_actions_manual.exe属性并关闭。raw-backslash frozen目标 / hash、properties / mask0x50C / null owner / SW_SHOWNORMAL / 每次STA guard / 无worker pump保持；before→after间隔13ms /8ms是所记动作边界，不冒称纯Shell调用计时。

BOOL / Dispatched不是可见成功本身；正反结论来自用户见证。顺序固定为Locate→baseline→用户关错框→control，未随机化或重复以排除cache / order；不把它推广为所有Windows lpFile不合法或已证明OS内部通用根因。

gui_shown至normal_finish **151.911秒**，deadline_incomplete=false；A36924 / B40336各stdin EOF Exit0，helper27608原handle Exit0，0 terminate。BCC EXE / target hash前后不变，无额外用户数据 / registry等价性比较。本批没有GUI Cancel / End，不改称做过；旧794 / 5072路径P2 / b44无主窗预期澄清、原失败和全部raw保留。

## 正式闭票

父11已resolved。原AC1明确成员、AC3同handle birth与确认、AC5累计 / 末区间 / 取消 / 早退 / 拒绝由既有owned-child native / private生产窗口和desktop replacement回归覆盖；AC2由真实Locate / Properties及缺失路径补齐；AC4普通权限owned-child与受控denial显示 / 日志、实际普通GUI文件动作且无服务特权；AC6结合上述三类受控动作。Spec明确没有额外“这轮GUI须重复所有End/Cancel”门槛，六条证据齐备。

38 Progress置resolved，Status / Blocked by不变，**29 /48**。10 /14仍in-progress、服务批次已清理的既有消息不改成fault pass；40仍实施中，后续由根安排合流。本次merger仅source / hash及fmt / diff核查，未重跑gate / native / UI / Shell / 服务或清理worktree。
