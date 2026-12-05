# Workspace 当前状态

Updated: 2026-12-04

## 当前组成

当前有四个 Cargo package：`desktop`、`core`、`service` 和 `taskbar-layout`。桌面和采集服务仍为两个产品进程；`taskbar-layout` 是用户接受的 Explorer/XAML 布局 DLL，不是第三个常驻产品进程。

依赖方向：`desktop → core ← service`，以及 `desktop → taskbar-layout`。

## 已完成

[01：三 package 拆分](issues/01-three-packages.md) 已完成。后续按 [ADR 0016](../../docs/adr/0016-native-taskbar-xaml-layout.md) 增加布局适配 crate；无需继续进行旧拆分任务。当前依赖与交付边界以根 Cargo.toml 和 ADR 为准。

## 待办

没有剩余拆分工作。产品功能与验收状态见 [当前索引](../rust-rewrite/README.md)。
