# 固定皮肤网速文字超宽时减少小数位

Status: ready-for-human
Progress: packaged

用户只批准先实现这一条：使用当前字体和 DPI 测量完整标签、网速及单位；超出皮肤该项宽度时，将网速从一位小数四舍五入为整数，再绘制。不超宽时保持原样。

图片、皮肤坐标、字号、单位选择、窗口尺寸和其他监控项保持既有行为。不新增设置或依赖，不追加自动扩宽、自动换单位或新的裁剪策略。

## 验证

- PNG 和 BMP 两条实际渲染路径：窄文字框的输出应与整数值参考帧完全一致，宽框保留小数；覆盖 96、144、192 DPI 以及左、右、居中、两端对齐。
- 原始 DisplayContent 保留完整值，单位、标签和非速率／状态文字不受影响。

## 实现与结果

- PNG（GDI+）和 BMP（GDI）复用原有完整文字测宽；只有宽度超出该项矩形时，才将网速四舍五入为整数并重新测宽，继续沿用既有对齐方式。
- 精度只影响当前皮肤绘制的临时文本，DisplayContent、数值单位、标签和其他视图不变。图片和皮肤文件未修改。
- 新增 3 项检查通过：两条实际渲染路径分别覆盖三种 DPI、四种对齐及窄／宽框的像素输出；共享规则覆盖舍入进位、单位／标签保留，以及状态文字和非速率监控项。
- 既有 legacy_skins、skin_personalization、total_today_skins、xml_skins 共 17 项兼容测试通过；产品 Clippy、格式和差异空白检查通过。
- 日志：`E:/RIIR/TrafficMonitor-rs-notes/skin-rate-precision-{final,policy,compat,clippy}-20261201.log`。

## Comments

- 修复前 `cargo test --lib png_rate_precision --target-dir E:/RIIR/TrafficMonitor-rs-notes/build-ticket49-target` 确定失败，96 DPI 左对齐的窄框仍绘制小数。日志：`E:/RIIR/TrafficMonitor-rs-notes/skin-rate-precision-red-20261201.log`。

## 交付

- 源码提交：`01bd8d3dba98fce6ebf5fc331d7e2eb0bb34b749`。
- ZIP：`E:/RIIR/TrafficMonitor-rs-notes/skin-rate-precision-package-20261201/TrafficMonitor-rs-0.1.0-01bd8d3dba98-1796158169625-windows-x64.zip`，6,105,090 字节。
- SHA256：`E81015428D9B0DB55FAFD2D84F4EF07DB61782661D8A134C85AC6CC8CB155692`。
- 精简 framework-dependent 包的 52 个文件已通过干净解压与逐文件哈希检查，未启动真实桌面产品或服务。
