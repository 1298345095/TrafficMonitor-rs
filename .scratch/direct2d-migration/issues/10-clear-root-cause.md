# 调查不透明 Clear 的根因

Status: resolved
Type: research

用户要求在 issue 09 功能恢复后继续调查根因，判断 FillRectangle 是否只是规避。保留当前可用修复；用最小独立 HWND / Surface 绘制复现，分离任务栏宿主、Clear/Fill、clip、提交与读回时机。官方 API 契约核验见同目录上级的 `clear-contract-research.md`。

现有真实屏幕回放可稳定检出失败：`tests/taskbar-background.ps1` 对 `baseline-v2-01` 黑色命中为 0/596（退出 1），对 `explicit-fill-01` 为 596/596（退出 0），证据位于仓库外 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-taskbar-background-20261201/`。

## Answer

根因是旧调用方的 Rust FFI 悬垂指针，而非 DirectComposition 对不透明 Clear 的限制。

windows-rs 0.62.2 的 Clear 接受 `Option<*const D2D1_COLOR_F>`。旧代码的 `Some(&colorref(palette.background))` 在 if/else 分支尾部生成临时值并转换为裸指针；分支结束时临时颜色已失效，然后才进入 Clear。Rust 2021/2024 的无解引用 Drop witness 均证明先销毁后调用；原始无 Drop 颜色结构的优化 LLVM IR 删除了颜色初始化，只将未初始化栈空间的地址传入 FFI。这解释了未优化测试偶尔通过、Release 实际读到错误颜色/Alpha 的差异，不能将未定义行为归因于系统合成。

将颜色改为拥有值的局部 Option，调用中临时借用并转为裸指针，使存储持续覆盖 Clear；移除额外 FillRectangle。没有修改 Surface、clip、DPI、EndDraw/Commit、窗口样式或配置格式。

同一生产桌面入口的 Release 独立程序，在不增加 Flush、父重绘或环境开关时，黑、白、透明三组实际屏幕取样均 596/596 通过。`owned-clear/source.patch` 和 manifest 保存该候选的代码差异及 EXE 哈希。6 项绘制测试在 Release 下通过，包括硬件/WARP、三种 DPI、不透明/透明往返和旧数字清除。完整证据、规范引用和最小复现见 [研究笔记](../clear-contract-research.md)。

调查原型已归档到仓库外 `composition_clear_probe.rs`，默认项目构建中不保留临时交互程序。相邻绘制模块未发现同样的 if 分支临时颜色返回裸指针形状；直接在调用实参中构造临时值与该分支尾部返回形状的作用域不同，不据此进行无关重构。

验证收尾：84 项 Debug/原生相关测试和另 6 项 Release 绘制测试均通过，共 90 项执行。库 Clippy 沿用既有抑制后通过；全目标编译、格式和 diff 检查通过。实际屏幕验证由独立程序执行并正常退出；没有新一轮 UAC、服务或 Explorer 重启操作。

根因修正提交 `8b268fe`；正式框架依赖 ZIP 的 52 个文件校验通过，回执为 `E:/RIIR/TrafficMonitor-rs-notes/dcomp-clear-lifetime-8b268fe-20261201/receipt.json`。上轮日常数据基线到本轮之间存在用户实际产品进程 `188c5df` 的运行/偏好保存/正常退出记录；这批变化保留原样，不进行备份恢复。
