# 内置原版皮肤目录并接入选择列表

Status: ready-for-human
Progress: packaged

## 验收

- [x] 15 套皮肤、45 个资源文件原样复制并附来源及许可文本。
- [x] 常规资源目录进入发布脚本，选择列表合并内置与已有自定义皮肤。
- [x] 全部皮肤大小布局读取通过，PNG 原生绘制通过。
- [x] 既有皮肤和外观设置回归通过。
- [x] 私有桌面验证内置 PNG/BMP 皮肤选择、明确保存和读回。
- [x] 精简 ZIP 干净解压、原始资源和清单哈希核验。

## Comments

- 原版仓库及真实用户设置保持不变。本轮不需要安装服务、UAC 或网络设置操作。
- 原生资源测试 1 项、既有皮肤/窗口/主题回归 25 项、WinUI 私有桌面夹具 1 项通过。WinUI 夹具 EXE 与 15 套资源放在同一独立目录，实际测试部署目录发现、中文显示名选择、明确保存和读回，并保留自定义皮肤的独立草稿行为。
- Clippy、`cargo fmt --check` 通过；代码差异的空白检查通过，未格式化上游皮肤资源。资源另作逐字节核验。
- 日志保存在 `E:/RIIR/TrafficMonitor-rs-notes/bundled-skins-{native,regressions,winui,clippy}-20261201.log`。

## 交付

- 产品源码提交：`c9fc11b205cd278b13a81a880ce81f152dcef80a`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/bundled-skins-package-20261201/TrafficMonitor-rs-0.1.0-c9fc11b205cd-1796144191941-windows-x64.zip`，6,013,737 字节。
- SHA256：`C80E82038EE637E9CCE0E680D9D3E74CF00A3441F7263CA29CB548C0A8EE8D8E`。
- 清单包含并核验 52 个文件。干净解压后的 15 套皮肤共 45 个配置/背景文件与固定原版逐字节一致，中英文许可证也与原版一致。
- `receipt.json`、`extraction-verification.json` 和 `skin-resource-verification.json` 保存在同一输出目录。打包校验未启动产品程序，未修改真实用户皮肤选择。
