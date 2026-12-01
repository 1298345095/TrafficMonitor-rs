# 内置原版皮肤目录并接入选择列表

Status: ready-for-agent
Progress: automated-verification-complete

## 验收

- [x] 15 套皮肤、45 个资源文件原样复制并附来源及许可文本。
- [x] 常规资源目录进入发布脚本，选择列表合并内置与已有自定义皮肤。
- [x] 全部皮肤大小布局读取通过，PNG 原生绘制通过。
- [x] 既有皮肤和外观设置回归通过。
- [x] 私有桌面验证内置 PNG/BMP 皮肤选择、明确保存和读回。
- [ ] 精简 ZIP 干净解压、原始资源和清单哈希核验。

## Comments

- 原版仓库及真实用户设置保持不变。本轮不需要安装服务、UAC 或网络设置操作。
- 原生资源测试 1 项、既有皮肤/窗口/主题回归 25 项、WinUI 私有桌面夹具 1 项通过。WinUI 夹具 EXE 与 15 套资源放在同一独立目录，实际测试部署目录发现、中文显示名选择、明确保存和读回，并保留自定义皮肤的独立草稿行为。
- Clippy、`cargo fmt --check` 通过；代码差异的空白检查通过，未格式化上游皮肤资源。资源另作逐字节核验。
- 日志保存在 `E:/RIIR/TrafficMonitor-rs-notes/bundled-skins-{native,regressions,winui,clippy}-20261201.log`。
