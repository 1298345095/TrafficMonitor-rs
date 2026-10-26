# 主控制台 /浮窗 /原生黄色tooltip闪烁：代码接受与合流

2026-10-26（Singapore），从clean `ccafaadb3991662a126fad46bff689d1b20535d3` **ff-only** 合入最终 `ad079c653d5d83a03d5441a7a599921e0fec6615`。生产实现为 `a6f32fd71fa3dec051d3a33179b323160caa74cf`；后续59620ab /ad079c6仅test lint allowance、返回值显式丢弃、raster_worker改名及closure分号，生产 /Cargo /build不变。七文件600+/60-，无crate或服务 /权限 /数据生命周期范围扩展。此为代码接受，**三个位置的实际桌面观感仍待协调验证，不宣称用户已确认闪烁消除**；15既有闭票与旧taskbar文字接受范围不变。

## 改动与反馈

- 主控制台（用户所指类似设置界面的“主窗口”）：变化STATIC指标仍由原生renderer绘制，经小型subclass buffered WM_PAINT一次呈现；WM_SETTEXT期间抑制中间绘制，保留child自身visible状态。全部指标跳过相同UTF-16文本，真实变化照常更新；allocation失败直接绘制当前内容，原生销毁移除subclass。
- 浮窗：保留既有布局 /字体 /DPI /default /BMP /PNG路径；变化内容使用完整buffer提交，invalidate无单独erase，原字体与DC资源归还。原生黄色tracking tooltip仅变化文本更新、仅首次显示激活，保留同步文本指针生命周期、hover延迟 /hide /重入 /work-area clamp。
- 保存的private native反馈：controller重复替换9→1；实际变化值temporal稳定311 glyph anchors，旧33次丢glyph→最终3729样本0次。WS_EX_COMPOSITED候选182/11212失败与仅WM_PAINT候选37/4161失败均保留。浮窗等宽变化erase /paint `(1,1)→(0,1)`、相同内容 `(0,0)`；tooltip相同观察不重复update /activate，变化文本仍更新原生extent并保持active。计数反馈不替代用户实际DWM观感。

详见[实现 /RED-GREEN /资源边界](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-implementation-20261026.md)。独立[Spec](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-spec-review-a6f32fd-20261026.md)与[Standards](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-standards-review-a6f32fd-20261026.md)及两次test-only addendum最终均PASS0；不将其视作实际可见验收。

## 既有gate与合并核对

唯一完整suite在a6生产源码执行exit0；合并者已按FIFO独立重汇同一[flicker-all-tests.log](E:/RIIR/TrafficMonitor-rs-notes/flicker-all-tests.log)：**103 target results /540 passed /0 failed /7 existing ignored**，无未匹配announcement或计数差异。原log两处unused BOOL警告与首个strict Clippy失败原件保留，不能称旧run无警告。最终ad的三个相关target窄复验 **12+4+1=17 passed /0 failed /0 ignored**，fmt /strict all-target Clippy /普通main＋既有skin_desktop_probe build均exit0。只有test lint修正，未重跑完整suite。

合并者核对最终10份保存note /review /gate /manifest pins，冻包两EXE长度 /SHA及BuildID已知字节匹配；canonical ff后仅再次fmt /Git diff /源码identity核对通过，未build /suite /native /UI /产品launch。

| 保存文件 | SHA256 |
| --- | --- |
| implementation note | `D93CF01F31F8A991B8A7A25251B7782E9BBEB18A32525FA3FDE37E1B399F02FB` |
| 最终Spec | `5BC9709E3D92AE3D2D77F9B1BAAB8A260E17552FEB0881C5A63036638735D0DD` |
| 最终Standards | `FC46086C8C9C7E72D2B6B7DAA8980F654EAC90C1C67310181A21C0AE0A974CE6` |
| 唯一full suite | `8494B1EE2B487ADDB7D5EC30A527AB3F4042DD2A46EA2FF7F129077E94733B7D` |
| 最终native17 | `23169062CDCC10640E546821D5BAE198C95E092AA43A347AC44A95A4C563C340` |
| 首次Clippy失败 | `5CF688AB3BAA22391C1CD227B3448BA08F7D48088CD4FFD840EF8A3317889B83` |
| 最终strict Clippy | `80EF2DC3517606F4BFBF1420A52F656E06E500C00A08DCA6DC43826665A445F7` |
| 最终fmt（空log） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| 最终main＋wrapper build | `2D4C4952BB8910F02EFE3BA5BA2F7948A436B03A59BA9F3C865050C1C07AF4F8` |

## 冻结包与后续范围

[ad079c6 manifest](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-acceptance-20261026/ad079c6/manifest.json) SHA256 **`532ECF299EE0C28637D0CDC9A58E76D8474057717452C8C97CB7548C9FF3406A`**，dev /incremental，BuildID **`0.1.0-ad079c653d5d-1792992063028`**：

| 冻结EXE | Bytes | SHA256 |
| --- | ---: | --- |
| 普通main | 15208960 | `82B5F5475941E83DEA7A5BFD2DCB95F01CFC4FD6019D94580582E2E9F59F7B18` |
| 既有skin_desktop_probe wrapper | 15239168 | `DF70E9AE02C056FD90F7E0194542BF084171C48C9D9F27818F112C7601FC290B` |

wrapper需显式独立data root；它编译同一生产controller /floating /tooltip代码。包为后续协调实际观察冻结，不冒称新的正式static ZIP或旧5a相同身份；本合并者未启动任何包。根随后另协调约1分钟实际观察；当前视觉未验，**37/56（原主线33/48）**不变，不关闭其他票或变更Blocked by。34原生满栏延期、10实际TUN及19 /20 /22 /23等缺口保留；15原库存与全部失败raw未改。

## 后续实际可见观察与用户确认

同日用户另批准1–2分钟观察（“现在可以观察”），根使用同一冻结wrapper在普通Explorer23844 /session3上下文实际运行；[started.json](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-live-ad079c6-20261026-run01/started.json)记录PID24956、native birth FILETIME134374659490009507、非提权、精确wrapper SHA /完整command、main HWND16712898及有效基础内存16857 /65150 MiB。显式使用external E:独立data root，日志记录collection=false /desired_startup=false，无服务采集；BuildID与上述ad079c6冻结包一致。

用户实际确认 **“三处均看不到之前的闪烁”**，覆盖主控制台（类似设置界面的主窗口）、浮窗及黄色tooltip。[completed.json](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-live-ad079c6-20261026-run01/completed.json)关联同PID /birth；start观察至Exit请求66.6138109秒，约67秒。这是当前桌面的**fixed-only实际人证**，没有同session OLD /FIXED pair或连续screen frames，不泛称全部theme /skin /DPI或启用collector的动态top列表已验。前文“待协调 /视觉未验”为代码合流时的阶段历史，本轮当前观察已获用户确认。

正常Exit菜单仅一次，原handle等待exit0，RemainingMonitors /RemainingService均为空；[同run desktop log](E:/RIIR/TrafficMonitor-rs-notes/window-flicker-live-ad079c6-20261026-run01/data/logs/desktop-1792992349108-24956-0_rCURRENT.log)有user_exit /taskbar detach `Ok(Restored)` /normal_exit。独立测试数据和日志保留，实测已退出清理，不需新测试或重复询问。本合并者只读三原件并重新核对manifest /两EXE pins匹配，没有产品 /native /系统query /build /test动作；源码 /旧raw /15闭票与库存不变，**37/56（原主线33/48）**不变。

| 实测保存文件 | Bytes | SHA256 |
| --- | ---: | --- |
| started.json | 926 | `CFB2866FD523847CAD3256DDB4ED576BC59DB47A0093A1595D8EBD8E5F4AD56F` |
| completed.json | 620 | `6D2D857FA26AB1A1CF5041F27131D298717E51F6CE42E886423FB158F5B1BD97` |
| desktop log | 12029 | `5885661D77BD9F4731E0BD72CC35DB00BEAFD611B0D27A25E7B9A00E8058BEC8` |
