# 三 package workspace 拆分

当前状态（2026-12-04）：本次三 package 拆分已完成；之后按 [ADR 0016](../../docs/adr/0016-native-taskbar-xaml-layout.md) 增加 taskbar-layout DLL crate。当前为四个 Cargo package、两个产品进程，见 [当前组成](map.md)。

从 5bc0909 在 codex/workspace-desktop-collector 分支实施，保留原有依赖隔离分支。

desktop → core ← collector。保留两个 EXE、采集语义、协议帧、数据格式、图标与资源、桌面入口和原生资源生命周期。依赖由各 package 声明，去掉过渡方案的 desktop feature。core 的一个 Build ID 来源服务于两个产品；打包脚本同时核对两个产品包及共享身份包。

迁移并按职责拆分原测试，验证独立 collector、全 workspace、图标/资源路径、构建来源跟踪、EXE/PDB 与正式 ZIP。沿用 Cargo 默认增量行为及既有 release profile 和动态 CRT。
