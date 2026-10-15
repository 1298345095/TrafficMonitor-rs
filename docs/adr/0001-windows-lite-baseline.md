# 固定 Windows Lite 重写边界

为集中改善原版经常崩溃退出的使用体验，本次 Rust 重写以原版提交 `930f17533d6098989ebad62f210aa97d75ef174b` 的 Lite 功能为基准，仅支持 Windows 10/11 x64，并保留原版皮肤兼容。跨平台、其他 CPU 架构和完整版不属于当前交付范围；完整版仅作为以后可能追加的范围，避免这些需求同时扩大系统集成与验证工作。

插件兼容范围按 [ADR 0003](0003-processnetmonitor-functional-compatibility.md) 单独限定：保证 ProcessNetMonitor 功能，暂不要求通用旧 DLL 二进制兼容。
