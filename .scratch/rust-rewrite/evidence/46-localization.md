# 46 统一界面语言：实施记录（进行中）

从 clean integration `168cd5d9283ec70589ab582adf0613789a8b6536` 在独立 `codex/ticket46-localization` 开工；claim-only `27aeb13a1072bd019af3e2989b3ea21e22b81fb5`。11 / 24 均 resolved，按正常前沿实施。统一选择明确为下次启动生效；不自动重启、注销或更改系统语言。最终验收尚未完成，46保持in-progress。

## 资源依据和真实覆盖

原Host基准 `930f17533d6098989ebad62f210aa97d75ef174b` 有18份语言INI / 17个唯一tag（两份es-ES），只嵌入中简 / 中繁 / 英三语，默认资源为英文。PNM基准 `45e192bad3ee275c5986f3a3194b2a8230a226a8` 仅随附English95条，中文由原文key回退；95个直接TR字面key解码后与该英文表匹配。文件名映射中的Indonesian等不代表实际已提供译文。

当前Rust seed为 `src/localization/english.json`：将Host英文433个非general键按同section/key对应简中原文，再覆盖PNM95条，得到504个不同原文词条。相同中文可能在原Host对应全称/缩写不同key（如Upload/UP）；Rust基础指标显式采用完整Upload/Download/Memory。该seed不等于当前Rust所有窗口已英文化，后续逐窗口补齐新增Rust文案英文并列实际覆盖；不将18种语言标为全部提供。

## 公共接缝逐行为 red → green

所有日志在 `E:/RIIR/TrafficMonitor-rs-notes/`，没有外部翻译API或翻译依赖。

| 行为 | 首个red | green / 结果 |
| --- | --- | --- |
| 保存英文后当前session仍中文，重新启动才应用英文 | `ticket46-public-red1.log`：缺localization模块 | `ticket46-public-green1.log` |
| 未提供语言 / 缺词条仍有非空中文及明确回退原因 | `ticket46-public-red2.log`：缺Catalog接口 | `ticket46-public-green2.log` |
| Host指标与PNM类别 / 协议 / 语言词条保留英文能力 | `ticket46-public-red3.log`：程序类别仍中文 | `ticket46-public-green3.log`；原资源同中文缩写覆盖冲突已显式纠正 |
| 坏JSON拒绝，坏占位符回退中文，参数数据原样保留 | `ticket46-public-red4.log` | `ticket46-public-green4.log` |
| Host tag/显示名/译者原别名、未知有效tag、空/0System及坏tag | `ticket46-public-red5.log` | `ticket46-public-green5.log` |
| 用户确认Host导入保存统一语言，下一次启动生效且原bytes不变 | `ticket46-public-red6.log`：仍system | `ticket46-public-green6-fixed.log`；首次接线误放preview作用域的编译失败保留在green6原日志 |
| 原生新选择优先，仅显式Replace覆盖，并保护其后新版修改 | `ticket46-public-red7.log`：覆盖了原生中文 | `ticket46-public-green7.log` |
| 旧retained快照源文件移除后一次promote，已有native选择不覆盖 | `ticket46-public-red8.log` | `ticket46-public-green8.log` |

阶段窄回归 `ticket46-import-regression.log`：8项localization + 21项既有Host导入通过；fmt已运行。尚未执行全套最终门禁或原生English窗口验证。纯会话实例测试不改变进程全局locale，不污染其它测试。

第9轮 `ticket46-public-red9.log` → `ticket46-public-green9.log`：共享指标label/value/width_hints开始使用启动只读catalog。English/CN分别在独立child进程初始化，设置pending为相反语言仍不改变当前内容，English显示Upload/Download Sampling与Memory Unavailable。没有启动MonitorWorker、当前桌面或真实CPU采样。全局只允许启动时一次初始化，不提供运行期setter。

## 后续界面接线与边界

38将提供Action label/outcome/native选择和结束确认文本，机器operation/result不翻；39提供结构化Region/GeoResult和纯GeoLanguage formatter。46等二者审查合root后吸收实际字符串，不互合未审查功能提交。所有Win32文字调用先取owned文本、释放RefCell；不为重启生效加入跨窗口即时刷新。

计划继续主界面 / 任务栏与统一语言入口tracer，继而覆盖其它已实现自有窗口、动态状态、内置默认label、37/38/39显示。用户 / 皮肤明示文字、路径、进程名、publisher、原始provider/Win32消息和机器标识保持原数据。20旧PNM导入仍pending，不引入第二语言设置或偷偷读取其文件。
