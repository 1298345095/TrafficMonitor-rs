# 33：Windows 10 classic 宿主代码就绪性

本票目前无需新增生产适配代码：正式实现已具备与固定原版 Windows 10/classic 相同的窗口链、横向按钮区预约和受保护恢复机制，可以沿这条路径进入明确目标版本的原生 Windows 10 验证。**这不是 Windows 10 实测通过或支持任意 Win10 build 的结论。** 尚未取得真实 Native10 版本/布局/数据/恢复耗时材料，原六 AC 全部保持未勾，Blocked by 03/05、03 通知区宽度缺口及 31/49（原主线 31/48）不变；不实施 34。

## 固定来源与决定

- 独立工作树 `ticket33-native-windows10/TrafficMonitor-rs`，clean/base `d69475044edec16d4fc0d07ec5829bfad541e6c8`，分支 `codex/ticket33-native-windows10`；无 `.codegraph`，未索引。
- 主权研究 `E:/RIIR/TrafficMonitor-rs-notes/ticket33-34-native-taskbar-source-map.md`，已核 SHA256 `11EAD15EE10F5D2E2CEEAD5E99F74B6E0A7329326E5B227E97CEC7C1D81794A4`。研究者不作为本票最终审查者。
- 原版固定 `930f17533d6098989ebad62f210aa97d75ef174b`；本次核其 HEAD 与 `TrafficMonitor/ClassicalTaskbarDlg.cpp` 无偏离，直接读取该文件。`:70–83` 发现 `ReBarWindow32`/`WorkerW` 与 `MSTaskSwWClass`/`MSTaskListWClass`，`:4–38` 横向缩按钮区留监控位置，`:86–96` 恢复按钮大小。
- 下列 Rust 行号均锚定上述 `d694750`，不是 32 作者 WIP。`src/taskbar.rs`、`src/desktop.rs`、`tests/taskbar_display.rs`、`tests/desktop_exit.rs` 的 Git blob 分别为 `3bcdc1f1e9aca9ec8bf054ad012dd08f8d0de455`、`30eba46142fbbedc049c4a5431fd8ef12c9d93ee`、`be2ea0d04058a1e84015e36fe63c12945e2ae541`、`4ab0f6035263af5bbeda2abf882749ed16bf0e73`。

当前代码**没有**显式 Native10/Native11/StartAllBack enum 或 OS/build gate；`TaskbarDisplay::attach` 总是尝试 classic hierarchy。因此不能写成“已识别并拒绝所有原生 Win10”，也不能由同一 class 名宣称目标 OS 已验证。当前实际拒绝条件是缺少 classic root/parent/buttons、PID 不同、可见竞争 sibling、空/越界几何、宽度不足、字体/测量/child 分配失败或写后核验失败。尚无真实 Native10 反例证明这些保护需要放宽；不为票号新增 backend 框架、OS 号分支或通用宿主接口。

## 已有接缝与逐条验收差距

| 原 AC | 固定源码与可复用机制 | 仍缺的 Native10 证据 |
| --- | --- | --- |
| 1 明确版本的 Win10 x64 原生主屏横向真实数据嵌入 | `taskbar.rs:143–203` 按上述 classic 链发现并核 PID/独占/geometry；`:232–314` 以已有 DisplayContent 实际测宽、创建自有 WS_CHILD、缩 buttons，并核 child/visible/view/buttons rect。没有服务安装或新进程入口。 | **没有已验证的 Win10 build。** 真实 Explorer hierarchy、原生主屏横向、普通权限可写预约、真实指标与可见像素均待目标机；私有同类名窗口不是 Win10。 |
| 2 设置/菜单及通知区、按钮、DPI 变化 | `taskbar.rs:321–339` 更新现有内容；`:408–530` 重新测内容和 host DPI，用 current buttons/parent 与原 right inset 推 baseline，再核预约；`:624–638` screen→parent client 坐标后 SetWindowPos。`desktop.rs:2742–2784` 复用 process/menu/open 消息，`:2887–2901` 环境通知走已有 reconcile。 | Native10 上真实通知区/按钮占用及 DPI 变化是否反映在这些 geometry 中尚未知；不能把模拟 parent resize 当真实通知区通过。字体/颜色/graph/measure 由 32 完成，33 不复制渲染实现，也不声称当前已有 WM_THEMECHANGED 专门处理。 |
| 3 持续显示、重建 ≤5s、不能只托盘 | `taskbar.rs:409–423` root/ancestry/PID 改变后 reattach；`:424–495` 自有 child 丢失时只在原预约 strip 重建，避免再次扣宽。`desktop.rs:2421` 250ms timer；`:2726–2739` TaskbarCreated 仅记录、清 tray 标志，延后恢复以避免原生同步消息下的 RefCell 重入。 | 250ms 调度不是 ≤5s 保证。需实际 Win10 每次 root 首次重建观测→唯一 child 可见的单调时间与正常退出/菜单；SAB 的 248/419ms 或私有循环不能充当 Native10 结果。 |
| 4 普通权限，不加 C++/额外 UI 进程 | `taskbar.rs:640–659` 在桌面进程创建 owned child，借用 Explorer HWND；`:86–106` 仅当前 UI thread 的 DPI context guard。既有桌面/服务双进程与普通权限基础功能边界不变。 | 代码可复用不等于已在目标 Win10 完成普通权限真实运行；该目标环境仍待。没有新增 DLL 兼容层或启动服务的特殊路径。 |
| 5 复用状态/诊断，不破坏 SAB | `desktop.rs:1174–1251` 保持 Unchanged/LayoutChanged/Recovered、pending 错误去重及 unavailable 单调耗时；`taskbar.rs:533–586` 用自有 state-bearing child、ancestry/PID、parent rect 和 reserved rect 共同证明可恢复 generation，只销毁自有 child。 | 本次不改生产代码，保留已有 SAB 保证；03 本身通知区宽度 AC 仍未完成，不能改写成“全部 SAB 布局已通过”。32 后续正式绘制/测量变化须继续保全这些宿主边界。 |
| 6 保存版本、布局、重建耗时，未实测版本保持未验证 | 已有 AttachmentStatus 记录 root/PID/parent/child/view/DPI/visible/text；reconcile 诊断与 03 工具/证据体系可复用。 | 本次没有 Native10 系统版本或运行材料可保存。未来实际验证必须另存精确构建、OS/build、布局、before/after geometry/像素与逐次耗时；现在明确标为未验证，不填写虚构版本。 |

旧 C++ 在退出时直接恢复原按钮宽度，不能据此弱化 Rust 的 generation/几何保护。合法竞争工具栏是否存在、哪些 sibling 能安全共存，只能由目标机证据决定；本次不删除 visible-sibling 拒绝检查。Native11 的 XAML/ContentBridge root-host 形态属于 34，不伪造 classic buttons 让当前路径通过。

## 复用既有验证，不重复 build/native 操作

已核 `9fbbc94df4b3c03dce1e2c04d2e52b093f594f92` 到本票 base 的**全部非 Markdown diff 为空**，不只是上表四文件相同。根此前在 exact handoff `839de1495346129596c039c075302f97027bd01c` / source `9fbbc94` 完成 fmt0、strict all-target Clippy0、84 harness / 336 pass / 0 fail / 7 ignored，树未改变；可复用该源码的检查，无须为无代码差异重新 build、镜像一套测试或运行私有桌面。

- `E:/RIIR/TrafficMonitor-rs-notes/ticket20-root-final-tests-839de14.log`，SHA256 `6EB2CB0C18151F64EA888444C23D9033DAAEA9779D9428A47B320DEF03F35556`。`:681–700` 现有 `taskbar_display` 15/0/0，覆盖实际私有 class-chain child/内容、菜单、竞争占用拒绝、动态布局、不二次扣宽、反复重建与 stale generation/child 清理；`:134–146` `desktop_exit` 8/0/0，含原生预约变化中同步 TaskbarCreated 的恢复/退出回归。
- 同目录 `ticket20-root-final-result.json` SHA256 `1E35B635D8C1466DFA101100A977003AE5D458AA3C00F90BCC5FE3B517C9956D`，及 `ticket20-root-final-summary.json` SHA256 `930C6A52CA5B0BAD15E3B5EFC894AD39F6B0DF74EEB561DF52E6CC5CA9DE38F0` 固定来源与汇总。它们是**既有**根 gate，不是33本轮重跑结果，更不是 Native10 OS 证据。
- `tests/taskbar_display.rs:195–267,298–328` 明确在子进程自有非输入桌面注册 `Shell_TrayWnd`/`ReBarWindow32`/`MSTaskSwWClass`；该 fixture 没有加载真实 Win10 Explorer，也未覆盖 fallback class 在所有 Windows build 的行为。`:599–629` 模拟 parent/buttons resize、`:633–723` 重建，是机制验证，不能据此勾实际 OS AC。

32 作者已知会调整同文件的 font/measure/paint/frame，并确认保留 attach/update/reconcile API 及 discovery/exclusive/cleanup/reservation 公式；33不读、不写其 WIP。最终合入32后由根按实际差异决定是否需要窄复核；本笔记不提前接受未冻结实现。

## 后续真实验证的进入条件（本次未执行）

根需先取得一个明确 build 的 Windows 10 x64 原生 Explorer 主屏横向环境，核该机实际 hierarchy/PID/geometry 与所用 Win32 API 可用性；不能把当前 SAB 或私有 fake class 当作该环境，也不从版本号猜窗口树。之后才协调真实数据/现有菜单、通知区与按钮占用、DPI 的逐项 before/after、每次 Explorer root 重建到唯一可见 child 的 ≤5s、以及正常清理结果。发现合法布局被拒或实际重叠时，先保存事实，再只修对应最窄宿主缺口，不先放宽资源保护。

本次只读源码、Git 对象和既有证据并新增 readiness 文档；未运行 Enum 当前任务栏、GUI/private GUI、重启 Explorer、DPI/theme、UAC/服务/网络、VM 安装，也未读实际用户设置/历史。无生产/测试/依赖/运行参数改动，没有新 build/test/实机结果；33保持 in-progress，交独立 Spec/Standards 审查就绪性结论，正式 OS 验收等待根协调。
