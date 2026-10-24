# 50：浮窗不透明度与越界选择实施证据

2026-10-24。实施候选，尚未取得根协调器的独立 Spec / Standards 双审或合流批准；本文件不勾选票据 AC，不更改 24 / 26 / 16 的既有结论。

## 来源和构建身份

- 独立工作树 `C:/Users/ctrls/.codex/worktrees/ticket50-floating-preferences/TrafficMonitor-rs`；分支 `codex/ticket50-floating-preferences`。
- clean 创建基点 `a7e5a263db1c4afb7e50a2c75b9a4da23b0f6c9c`，先 FF 根的票据认领提交 `78bc92befdd54c3b710d853558f4e31d16979120`。
- 原双轴审查固定候选为 `4a749d9f431a589ead7a86d051b027625c881188`；自查恢复修正为 `6311ec7f5377e34f0de6d7889ed05d271af558b9`。后者保留菜单恢复调用 `view.recover()` 清除全屏临时隐藏状态，有私有 native 回归。
- 已真实合入 clean canonical `6ce43205d02db884c7d912e4fc357fccf2dd25c4`，合并提交 `c36b936aa05bbe634b4fdf45281f17aff5ac4c4f`。唯一冲突为英文目录顶部独立新增 key 的并集，解析通过；desktop / host_settings 为实际自动交汇，没有借机修改根组件。
- 最终非 MD 源码为 `9162bc68317629867d4f853ed6aee72c2b04944e`，另含独立 Standards 指出的导入 Windows 错误码修正；最终测试和严格 Clippy 均在此 clean source 执行。后续交付仅补 MD，不冒称原 4a 审查覆盖新修正或合并交汇。
- 冻结 [manifest-9162bc6.json](E:/RIIR/TrafficMonitor-rs-notes/ticket50-floating-preferences/manifest-9162bc6.json)，SHA256 `BA9A40689567ED4A9369EC6CB5D93889736CFAE12E9B18C9556D445B228D708F`。它包含9个非MD改动文件、全部原始日志及3个实际测试 EXE/PDB 的 SHA256，冻结副本在同目录 `frozen-9162bc6/`。desktop 测试构建内嵌身份为 `0.1.0-9162bc683176-1792873713678`；Windows `10.0.26200.0`、Rust/Cargo `1.98.1`。
- 固定 Host 源码为 `930f17533d6098989ebad62f210aa97d75ef174b`，核对 `TrafficMonitorDlg.cpp:239–254`（百分比整数换算，BMP window alpha / PNG 全局 alpha）、`:344–346`（仅关越界时约束）与 `TrafficMonitor.cpp:95 / :145 / :309 / :352` 的旧 key。没有读取原用户配置或修改皮肤原件。
- 原始日志全部保留在 [外部证据目录](E:/RIIR/TrafficMonitor-rs-notes/ticket50-floating-preferences)，未覆盖 RED、编译错误或中间 fixture 失败日志。复用既有可变缓存 `E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target`；`CARGO_INCREMENTAL=0`、build jobs=2。缓存不是冻结交付物。

## 六项 AC 对应的实施和证据

| AC | 实际结果与对应边界 |
| --- | --- |
| 1，普通权限选择 | 现有共享浮窗菜单增加 100 / 80 / 60 / 40% 和允许越界；检查状态由当前 `FloatingWindow::settings` 投影。原生 controller fixture 实际发送四个 WM_COMMAND，读取 live HWND alpha 分别为 255 / 204 / 153 / 102，并通过公共 store 重新读取对应选择。该路径不要求服务安装。 |
| 2，即时效果和恢复 | BMP 用 `SetLayeredWindowAttributes`；PNG 用现有 `UpdateLayeredWindow` 的 `BLENDFUNCTION.SourceConstantAlpha`，不把固有 alpha 替换为全局值，不重复预乘源像素。私有 HWND 上代表 `legacy11` BMP 与 `xml_test` PNG 的四档更新、BMP→PNG→BMP→default 成功；PNG 参考像素保留原 RGBA(18,33,47,204) 的 alpha=204。允许越界时负坐标和 WM_MOVING 建议保留，关闭时即时 refit 且 WM_MOVING 受限，恢复入口回到可访问位置并保留允许越界选择。原置顶/锁定/穿透/全屏隐藏及任务栏共存回归继续执行。 |
| 3，独立保存 | `floating-settings.json` version 1 增加 optional `opacity` / `allow_outside`，旧文件缺字段仍可读。None 表示该新增项尚无明确选择，与显式 100% / false 区分。DPI、位置及其他旧浮窗操作保存不把 None 变成选择。store 保存重开、负坐标、DPI 记账与原生菜单保存均覆盖；不写皮肤资源。 |
| 4，保留导入 | 从既有确认收据的 snapshot 读取 `config/transparency`、`config/alow_out_of_border`；不重新打开 source。可在已有 pre-50 native 文件上激活新增项，保留既有位置/锁定等；每项已有有效 native Some 值均受保护，包括显式默认值，且覆盖策略也在预览中说明保护。无效值、非四档 transparency 保留原值并说明；源文件删除后的激活、receipt 保存失败撤回/重试、首次导入/再次导入保护均已覆盖。 |
| 5，失败反馈 | 原生设置先 apply，再保存实际适用位置。保存失败明确提示“当前悬浮窗已生效，但未能保存到 [具体路径]：[实际系统原因]”；不会显示已持久化。fixture 在私有 store 放置临时写入 blocker，读取真正 MessageBox 静态文本、确认旧 durable 值仍为40%，关闭对话框后恢复写入并重选80%保存成功；之后仍能穿透/隐藏/恢复/切换任务栏。该失败按既有 desktop sticky error 规则保留到 run result/log，fixture 明确断言此预期，不把它当正常无错退出。公共 native apply 拒绝50%且不改变先前逻辑状态；已销毁自有 HWND 的 apply 返回实际失败并保留先前逻辑选择。 |
| 6，验证和边界 | 原实现39项针对性回归通过。最终9162源码（含根组合交汇）41项通过：desktop_exit 9、floating_import 7、floating_window 4、legacy_skins 6、xml_skins 6、localization 9；`green-closure-merged.log`、`clippy-closure-9162bc6.log`、`fmt-closure-9162bc6.log`、`diff-closure-9162bc6.log` 对应最终定向测试/strict all-targets Clippy/fmt/diff检查全部成功。独立双审及新fix/真实merge交汇的窄closure由根安排，实施者不自称完成。 |

## RED → GREEN 与中间失败

1. `red-store.log`：公共 store 加载带 `opacity=80 / allow_outside=true` 的记录后做 DPI/位置记账再保存，原实现把 opacity 丢为 Null（预期80）；`green-store.log` 和后续 focused GREEN 验证保存重开。
2. `red-native.log`：真实私有 HWND 请求80%后 readback 255（预期204）；`green-native-store.log` 和后续 focused GREEN 验证本机原生 API 路径。
3. `red-import.log`：已有 pre-50 native 文件时，确认收据的新偏好未激活；后续 `green-import-window-v2.log` / focused GREEN 的 retained 与 fresh 行为通过。
4. 原始中间失败保留：`green-import.log` 是命令范围 usize/u16 编译错误（已修）；`green-import-window-v2.log` 的 WM_MOVING 测试误在“允许越界=true”阶段要求 clamp（修正为开时保留、关时 clamp）；`green-focused-v3/v4.log` 与 `diagnose-*` 记录 intentional save-failure 后既有 sticky run-error/normal marker 的 fixture 预期修正。它们不是新的产品支持结论。
5. `clippy-v1/v2/v3.log` 分别保留分号、可合并 if、测试局部变量 shadow 造成类型错误；`clippy-v4.log` 为成功。最终 `green-focused-final-premerge.log` 39 passed / 0 failed。
6. 独立 Standards 的诊断 finding 已在 `red-import-windows-code.log` 通过公共 `HostSettingsStore::commit` 实际 block-save 重现：outcome.windows_error=None，期望相同 create_new blocker 的真实 Windows 码 Some(80)。9162 仅复用既有递归 `windows_error(&error)`；最终7项 floating_import 全绿，实际码进入公开 outcome，供既有 confirmed-import 日志使用。
7. `green-merged-final.log` 是第一次 merge 出现目录冲突后 PowerShell 未停在 git 非零退出而继续启动的定向构建；它不计入任何通过结论，原输出保留。冲突解决、merge提交及诊断修复后，另起完整的本票定向 `green-closure-merged.log`（41/0）与最终 fmt/strict 记录，不覆盖前一次尝试。

## 实际覆盖和未测范围

所有原生窗口均在新建、未切换为输入桌面的私有 desktop 上创建；操作限于自有 HWND、原生控件消息与独立 fixture 数据。没有鼠标/键盘自动化、修改系统 DPI、重启 Explorer、安装/改动服务、读取旧用户数据或生成网络流量。production controller 使用既有基础采集读数和服务状态路径；没有把它冒称受控真实网络采集验收。

实际私有 HWND DPI 为144，见 `private-native-dpi-9162bc6.log` 四档实际成功更新记录；测试另发 WM_DPICHANGED=144 验证记账与可访问位置，未声称发生真实 OS DPI 过渡。BMP 的 alpha 是 live HWND readback；PNG 的证据是实际原生 ULW 更新成功、原有 per-pixel 源参考、以及官方 BLENDFUNCTION 组合契约。**没有执行当前输入桌面的 DWM 实际复合截图或视觉观察**，也不声称此受控边界等同于该观察。无全显示器矩阵、第二显示器或系统主题切换验收。

API 查证先走 Context7，再补微软原始说明：[BLENDFUNCTION](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/ns-wingdi-blendfunction) 规定全局与每像素 alpha 组合且要求预乘；[SetLayeredWindowAttributes](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setlayeredwindowattributes) 说明在切回 ULW 前须重置 layered style。既有皮肤模式切换 reset 路径继续复用。

2026-10-24 根门禁后续：原0b完整门禁的 hidden child fixture 失败已找到实际空正文断言并定位为 MessageBox 子控件初始化时序；产品源码未改。原始失败、捕获、单变量观测、最窄正文ready等待及最终测试源码b48的窄验证/冻结均见 [根门禁诊断补充](50-root-gate-diagnosis.md)。原9162 manifest与本文件既有记录保留，最终集成仍待根裁定。
