# 34：第一次生产 Native11 app run01 在嵌入前失败

2026-10-25，用户明确批准第一次 Native11 app 的约一分钟实机时段，根仅执行一次已经独立双审的 coordinator，SHA256 `56448779292644D02A2D692A252F8D138BAF44B2721868B0965C9D16B3D8CB4F`。实际在 startup 即失败，未完成持续观察。此前 observer/core 收据的“actual app 尚未 launch”为当时历史；**现在已有一次实际失败，不能记录为嵌入或 Native11 支持通过**。

根已结束本次实际 session 并告知用户可继续使用电脑，没有自动重试授权。34 的六 AC 仍全部未勾，Blocked by 03/05、35 code-only claim、其他状态和 35/56 resolved（原主线 31/48）不变。此前代码审查接受和 exact42 的 503-pass gate 保留为代码/自动验证事实，不替代此实际失败。

## 原始证据与精确身份

raw 目录为 `E:/RIIR/TrafficMonitor-rs-notes/native34-first-app-42c5eb0-20261025-run01/`。外部 `native34-first-app-42c5eb0-20261025-run01-inventory.json` SHA256 `658B8B06D67CFE6FB8F258CB904DA20FBD3C4E94F1D08DEA46ADBE778D4B2E3D`；merger 独立核准全部 13 项 size/hash，保留 observer-launch、smoke/startup、coordinator、preservation snapshots、postexit metadata、run-local settings 和原 tracing log，不覆盖任何 raw。

- BinarySource `42c5eb01aa5d7b381230fac634ebeac343eec184`；冻结正常 `skin_desktop_probe.exe` SHA256 `D40F60056D526F63693B0D91A267468456C3A59A3B2E65228DEACE334F34E7A1`，日志 BuildID `0.1.0-42c5eb01aa5d-1792944310056`。ObserverSource `deab608ed99592ab0b6460518b7161f4d8e87343`。普通权限 PID18184，独立 `run01/data`，非真实用户 DataRoot。
- `taskbar-smoke.json` SHA256 `62C8B6960F285FEEFFD6519913A80E8BDB9D75C5B5C6FFEE30F654573FED6A71`，result `failed`；coordinator 记录 ObserverExit1、PreservedStateUnchanged true。启动诊断 child 由 pending→found→read-ready（3/207/215ms），不是此前诊断未 READY 的失败。
- `data/logs/desktop-1792946386619-18184-0_rCURRENT.log` SHA256 `A3EFD67DA8539C938E8F20C07174231CF9E016E5FF39018114064E5FEDAAAFAE`，记录本次 attach failed 与相同 reconcile pending，随后 `normal_exit result=ok`。观察者的异常为 `Taskbar view missing`，附带下面的实际产品诊断。

## 实际拒绝与代码路径

同 Explorer PID12972 / birth FILETIME134374137817442535，root HWND65810、Bridge66182、DPI144，root/Bridge 原物理范围 `(0,1528)-(2560,1600)`。产品错误为：

`native taskbar occupied by an unknown visible child: hwnd=HWND(0x1011a), class=TrayDummySearchControl, pid=12972, rect=RECT { left: 0, top: 1528, right: 0, bottom: 1528 }`

这是同宿主 root 的 direct child，按 visible 判断进入 unknown-child guard，宽与高均为零。当前实现只允许既有 shell skeleton class，未包含这个确切 class；不从零面积推断任意其他窗口都安全，也不把未知 class 全面放行。

merger 只读核对 exact42/current 同一输入的流水线：`src/taskbar.rs:164` 先调用 `NativeLease::discover(root)?`，成功才进入 `attach_native`；`src/taskbar/native_lease.rs:121` 的 `exclusive(None,None)?` 在 discover 内先执行，`:145–170` 对 direct child 的可见性/PID/class 判断产生上述错误。owned view 创建在 `attach_native` 的 `:259`、Bridge `apply` 在 `:278`，均晚于该拒绝。因此本次在 owned taskbar view/相应显示资源创建和外来 Bridge 写入之前停止，没有形成一次成功 reservation。后续截图、菜单、occupied second-instance、二十色块/full-row 或鼠标命中均未执行；没有实际恢复耗时通过声明。

## 退出与限定的保留检查

根报告 PID18184 已消失；原日志保留普通退出而非 crash 结果，未据此猜测一个未记录的数值 app exit code。根随后只运行一次冻结9166只读 postexit probe，exit0/`observed`，elapsed64ms、root_changed=false，Win32/UIA coordinate verification 保持；同 PID/birth/DPI144 的 root/Bridge 均为原 `(0,1528)-(2560,1600)`。`postexit-taskbar.json` SHA256 `B8C2C91330FB08935A37E61E470CEFD852462C9C5A74993AAD43E89C3AAFC51F`。这是未写 Bridge 后的当前几何核对，不把它冒称成功附着后的 lease 恢复验收。

preserved-before/after 两 JSON 字节相同，SHA256 均为 `7F6A89840F9184691E36045C68956EB9DAD61947983E57B143BF77C2CA97FAC7`；选择范围是 8 个已命名 legacy 路径（4存在/4缺失）、7 个真实 Rust 顶层文件、两个 app-owned Run 值，共15路径/11存在文件及2值。根 coordinator 的比较为 true；不扩大为所有用户数据、全目录或注册表均已完整核对。环境仍为记录的 Windows11 build26200.9457 / native-style taskbar、SAB DLL 加载的限定，不宣称未注入或已卸载。

## 后续边界

根已将这一具体缺口另派到隔离修正分支：只考虑同宿主 direct child、精确 `TrayDummySearchControl` 且宽/高均零的窄例外，先以同形 owned private RED 及有面积等负例证明边界，再独立双审；本次没有合入该未审修正。35 作者继续独立代码工作并在冻结前等待已审修正，不因本次失败正式关闭33/34或领取36。未来实机重试需根另行协调，当前 session 不延续。

本次 merger 只读 raw、hash 与具体拒绝流水线，更新此收据/34评论/README；无代码 hunk、build/test、live query、桌面/鼠标/Explorer、服务/SCM/UAC、网络或 cleanup。没有为本次已明确的启动失败新增实际审计运行，也未删除或改写旧503 gate、包装失败、observer回放、96px实验或各次03失败。
