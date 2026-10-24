# 40专属合流与原六AC完成（2026-10-24）

从clean integration `7a79786122d353cd167d4e44e7d018f7a9ffa0c6` ff-only合入 `4389925fb4979a1e29395381d02887919132f684`。父39已resolved，原[40六AC](../issues/40-geolocation-database-management.md)与[实施记录](40-geolocation-database-management.md)逐项证据齐备，正式resolved，**30 /48**；Status / Blocked by不变。

## 源码及既有门禁身份

- 外部 `ticket40-final-author-receipt.json`：2546字节，SHA **`533794209b810ef123e25a562437028cd643f91834a57ea8525a84a3986ad11e`**。`ticket40-final-inputs-4389925.txt`：15538字节，SHA **`72380c79881bc427ce9307a118c40219010a4baacf79504a851d86963e036acd`**，**190个最终对象逐项匹配Git对象**。
- 40引擎受测 / 受审 `c15ce9f0d8d39ca93601d2a16dfbdcd028805da9`；相对它唯一运行时代码差异是继承正式root38 / fc49的 `src/process_actions/native.rs`，blob `a15b29a8ffcafe3a1cd009ec5ba8c31c07cb9380`，与父root完全一致。不能称全src等c15；40 geo/settings/worker/proxy/transport/Xdb、locale、tests/examples/Cargo/build保持受测对象。
- 原5440两轴共三项独立P2（跨epoch安装失效通知、初始化文案、SOCKS scoped join无界）及全部原报告 / red-green保留。c15两独立closure均PASS /0 remaining；四核心报告与外部原件按Git LF规范化核对一致。
- c15原始全目标日志重汇 **80目标 /297 passed /0 failed /7 ignored**，SHA **`dd25753154b65949aec42c228767fc40adc8f82eb62a045710742a7b5a77a71b`**。对应strict Clippy及fmt成功；本次合流fmt / 工作树及父root..final diff check通过。此为c15原门禁；根随后执行的38+40组合门禁另见末节。本次及随后closure仅scratch文档、受测source/Cargo不变，不因docs重复gate / native / UI / network。

## 已结束的真实来源结果

旧Direct仅两official各一次：connect timeout、exit1、files=[]、两离线查询FamilyMissing，原包 / 失败JSON / log保留，不归因URL不存在或程序缺陷。

另一次显式HTTP代理批次在独立两轴静态PASS后由根协调执行：只使用当时现有无auth loopback `http://127.0.0.1:7891`，不改OS代理 / DNS / TLS；相同两official rawGitHub URL各一次，无mirror / tick / retry。`07:40:05.1799626Z`–`07:40:52.3864602Z`，约**47.2065秒**，Exit0；两族Updated / available=true / Xdb_family_readable=true。本次merger仅hash实际已下载文件，不重新下载、解析或查询数据库。

| 外部实际文件 | bytes | SHA256 |
| --- | --- | --- |
| ip2region_v4.xdb | 11122642 | 27ECBA8C9A6D5E3B280AEDBE7EE15C65372B179FBD0DAD3845D8C608F2FCACE1 |
| ip2region_v6.xdb | 37277813 | 939F6B46BD2B8BEC3CF7C5CEB8BA782266AE9B1F35B5BA7916700DEC0B7506ED |

两文件size / SHA已亲核；全Xdb可读与本地public IPv4 / IPv6 Found(US / Google)取自保存的生产路径日志，不冒称merger再次lookup或现实地理认证。HTTP probe的15个engine对象与c15 / final一致，其EXE SHA记录匹配冻结build receipt。Direct / HTTP的7份repo build/result/log/input副本均与外部原件LF规范化后一致。

HTTP原JSON `ticket40-real-source-http-probe/result-20261024-074005-320cee66.json` SHA **`a3148858463d5a6c2a2f743d2ddddcd0f5fd425d84189c52929e5aed1691cc60`**，log SHA **`3219f3843a1298495bc1937e32f5c1ef485aeab461531417c75e4615641cfdab`**。原包、四份probe静态审查及大DB仅在外部notes保留，repo只收小证据；其余七候选未实测，不声称Direct成功、九源全可达或上游永久最新。

## 六AC与保留范围

设置保存重启、默认7天 / 首次及回退、HTTP / SOCKS认证与DNS / 绝对期限、验证后替换 / 旧查询保护、禁用无后续下载或显示、首次 / 更新 / 中断 / 来源失败的受控及实际两源证据逐项覆盖，详见票Answer。此前跨epoch revision、SOCKS拒绝无直连 / 凭据泄漏、TLS ClientHello及中英private管理窗验证均保留。

10 /14新批次结论另见[独立脱敏收尾](10-14-f457-final-batch.md)，仍in-progress；根前置脚本失败不是已证实产品heartbeat故障。03 /15 /27及23 /48也不随本票完成。原工作树暂留；实际下载已结束，本次未启动任何新操作。

## 精确438集成组合门禁完成

根在 `4389925fb4979a1e29395381d02887919132f684` 只运行一次38+40组合门禁：fmt、locked offline全目标strict Clippy、全目标串行test全部exit0，finished UTC `2026-10-24T08:08:34.4630879Z`。合并者只读原log，以case-sensitive外层 `Running` 分段并取各段最后test result，独立重汇 **80 outer harness /298 passed /0 failed /7 ignored**。没有把小写 `running N tests`重复计作harness，未重跑。

外部notes的 `integration-38-40-4389925-` 原件：fmt.log 0B SHA `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`；clippy.log 141B SHA `2be8b00e33caa78c17496f3d360b3ca6972232e3b3f166d975f8109d143add60`；tests.log 49580B SHA `c87163be5bfeace6c269e0bc503aae5c34c0d875620eac0b2ba99c806e9ea73d`；result.json 159B SHA `f7f371319d79f818c0656324905d927f34c3595a2cb6ca1b09ca11d64a42d425`；derived summary.json 28976B SHA `28a688a8a70f64e0829d35f95a939225761434c1d3736aa8891482db31d32ade`。原件保持外部，无构建路径复制。

438之后closure及10 /14收尾仅 `.scratch` 文档，non-scratch全树逐对象与438一致，包含source / tests / Cargo / build / resources；无需因文档再跑suite。此组合通过不填补10实际TUN、14故障或其他人工票缺口。
