# 以 ProcessNetMonitor 功能兼容为接入目标

ProcessNetMonitor 是必用功能，其现有 C++ DLL 依赖原版窗口行为且与宿主共享进程。兼容目标是用户功能与数据迁移，不要求原 DLL 保持不变运行，也不承诺其他旧 DLL 的通用兼容；按 [ADR 0007](0007-all-rust-two-processes.md)，相关界面与采集逻辑全部用 Rust 重写，不保留 C++ 适配层或旧插件 ABI。
