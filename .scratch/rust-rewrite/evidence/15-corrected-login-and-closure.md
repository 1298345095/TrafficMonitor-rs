# 15：普通Explorer上下文真实生命周期验收与闭票

2026-10-26（Singapore），用户新授权的8–12分钟 /两UAC /临时own Run及偏好 /一次真实注销登录 /一次精确owned-main意外断连已完成。用户确认“我重新登录了，Rust版正常自动启动了，也没有UAC”。[完整结果](E:/RIIR/TrafficMonitor-rs-notes/ticket15-corrected-login-result-20261026.md)、[65项实测inventory](E:/RIIR/TrafficMonitor-rs-notes/ticket15-explorer-live-5a18145-20261026-run01/artifact-inventory.json)、独立[原六AC Spec审计](E:/RIIR/TrafficMonitor-rs-notes/ticket15-corrected-login-spec-audit-20261026.md) /[Standards审计](E:/RIIR/TrafficMonitor-rs-notes/ticket15-corrected-login-standards-audit-20261026.md)均已核；两轴PASS0支持六原AC完成，15正式resolved，**37/56（原主线33/48）**。

本轮固定source `5a1814595a7b9eb57c99a558d88dcb273243694a` /runtime `68c287b`、BuildID `0.1.0-5a1814595a7b-1792980825292`，main SHA256 `BF735DE512E04845FD659F54483FC82B967EF223BC086E1E0353CC1F8E2E3416`、service `765407FD41C9DEC1C4ED9FE69B2C7C9F6A5468DF00C273E3A2B096C4289B0E82`不变。所有实际profile /Run读写与恢复均经verified ordinary Explorer operator；不是旧Codex cache profile迁移或手动替补登录启动。

## 原六AC映射

| AC | 实际证据与结论 |
| --- | --- |
| 1 保存选择 /普通登录自启 /无强制服务及UAC | 实际Run与已保存选择匹配；真实登录自动main8760、native birth FILETIME134374639789718431、session3、同SID、medium非提权、精确image /完整`--login-startup`命令、普通数据根日志`login_launch=true collection_enabled=true desired_startup=true`。登录后无手动重启；用户确认无UAC。安装服务前普通main1664已有基础数据及缺失服务提示。 |
| 2 自动连接与采集 /缺失服务基础功能 | 同service29388 /machine run1792989871014-29388-0，自动main在1792990379223产生唯一请求，新epoch1792990379218624201，1792990381326到Available并有新快照 /历史，无手动重新启用。结合安装前实际基础数据及既有15回归；保留Interrupted /Available归属切换，不称连续完整采集。 |
| 3 退出 /注销 /失联释放，关详情不退出 | 详情隐藏时请求仍1；1664正常菜单Exit一次，原held handle /supervisor均exit0。真实注销旧12384有`session_ending stop_requested`1792990294291，机器1792990294421释放 /Idle0，直至自动8760新请求。自动8760的一次精确owned断连后也释放 /Idle0。 |
| 4 无writer时历史停写 /服务空闲 | 普通host /process在正常Exit后各hash /大小 /mtime稳定约6.963秒；断连后两份直接普通Explorer边界及最终hash仍相同，无main且service Idle0。签出停写依据旧main终止 /终止日志 /无租约 /Idle及到新登录前无请求的关联推断，未签出时直接采样。 |
| 5 正常停止与故障可区分 /退出不重启采集 | `user_exit` /`normal_exit`、`session_ending stop_requested`和`session_end released` /Idle清晰；与既有14已验真实fault /recovery证据结合。Exit后仅显式预备重开、登录后仅新的自动main引入请求；断连后到卸载无重启请求。 |
| 6 真实登录 /退出 /注销 /失联 /Idle及历史记录 | 同轮实际行为、关联desktop /machine日志与直接历史边界齐备；已审断连脚本用原SafeHandle及native birth /image /hash /SID /session /完整command复核后，只终止自动8760一次（intentional exit-1）。04:57:54.9425239Z观察退出，04:57:55.129Z释放、.130Z Idle0；无其他kill或替补main。 |

## 必须保留的限定

`04-history-stability.json`顶层7.2950418秒是报告ObservedUtc间隔；逐文件实际采样间隔为**host7.1385684秒 /process7.1383313秒**，均超过两个1秒周期，hash /mtime /大小相同。`logout-old.json`观察时新的自动main已运行；`HistoryDuringActiveMain=false`仅针对old PID分支，不能作为signed-out无writer证据。签出期间没有直接文件hash或numeric native STOP返回，沿用已审no-writer关联推断。

登录日志的`previous_exit not_recorded`只说明旧main未落正常退出marker；旧main另有明确session_ending /释放记录，不等同crash，也不宣称已修marker。首次[失败与context差异](15-login-run01-context-mismatch.md)、pre-mutation token失败及[修正准备](15-explorer-preparation.md)原件全部保留；本轮独立成功不重写旧Run历史可见性或产品诊断限制。

## 清理与当前范围

经已审exact restore，Explorer30420 /session3 /medium备份精确own Run与89字节测试偏好，再仅删除该value /偏好并读回缺失，恢复实际ordinary baseline原不存在状态。保留普通根、新合法两历史 /三desktop日志、cache、legacy自启选择与StartupApproved。第二次授权UAC卸载原maintenance handle exit0，SCM Missing /fixed image不存在；最终Explorer11288 /session3 /medium读回own Run /偏好不存在、无main /service，历史与机器诊断保留，没有历史回滚或目录删除。

用户随后新报**主控制台（类似设置界面的“主窗口”） /浮窗 /黄色tooltip闪烁，仍未解决**，由独立修复工作处理；本票不提供全部UI无闪烁结论。34原生Windows11满栏仍延期未完成，10实际TUN、19 /20依赖、22首版 /23七天及其余原条件不随15闭票完成；所有Status /Blocked by不改。

合并者从clean60746fe只读核对65项size /SHA全匹配及以下保存pins：

| 保存文件 | SHA256 |
| --- | --- |
| live inventory | `AD8D355FB22A41D15B95783B7D4798C06483726817C555665BB2C3D848950771` |
| 结果摘要（报告 /逐文件间隔口径已纠正） | `FDE348A68DA98DC2FFA3F0E5E33C4BC6D79D54D6628219E87299ECDAAF6AA3A9` |
| 原六AC Spec审计 | `BF5CE518FBE476097AACAEE5D8D045DC179BD7A0E52633A6B2BDBEE17E6ECF86` |
| Standards审计 | `956627A5E8A951315806084AFC5A1B041752DA5FB36FA6D0AE9EBB6B0CA8B196` |

本次仅canonical三处MD及external checkpoint记证 /保存hash /Git核对；未执行产品或脚本、未做UAC /live query /build /test /native /网络动作，非Markdown树保持60746fe不变。
