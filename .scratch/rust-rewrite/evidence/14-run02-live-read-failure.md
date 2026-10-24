# 14：run02 活动日志读取失败与正常清理

2026-10-24 用户另行表示“可以配合，继续”，根按已双审的 R2 补充开始一个新批次。冻结产品仍是 `f45721c03ebbdf2bc37b77941542f83aac3b9196` / BuildID `0.1.0-f45721c03ebb-1792819016788`，不是当前集成源码的新发行包。八项必要产品 / 工具 / 补充哈希先核一致；初始 SCM1060、固定安装目录不存在。

## 本轮实际结果

- 两次实际 UAC 仅为安装与卸载，均 exit0；**故障注入 0 次**，没有 SuspendConsumer / ExitProcess 或新的恢复耗时 / orphan 证明。
- 普通 GUI PID40980、elevated=false 正常启用采集，service PID19420；observer PID39548。服务日志记录双请求 `[40980, 39548]`，随后 GUI 正常释放 / exit0，observer 自身300秒期限结束 / exit0，最终请求0 / Idle。
- 首次读取正式健康窗时，外部 `run02-readiness.ps1:7` 的 `[IO.File]::ReadLines` 被活动 writer 的共享模式拒绝。保存的 inner HRESULT 为 `-2147024864` / `0x80070020`，旧脚本 SHA `B5DBDDBDF742D10EA230A29FD97473BC2E92128955860F4E0B79DAC00F49C1A9`。尚未得到正式 Ready 或调用故障脚本，根按约停止后续故障并清理；不将协调读取错误记成产品心跳失败。
- 原补充及其 Spec / Standards PASS 保留；它们漏验了活动文件读取边界。该缺口另记为新的 live-adapter P2，不覆盖原报告或回填故障通过。

## 清理与数据边界

安装 PID32724、GUI40980、observer39548、service19420、卸载5868 共五个记录 PID 均已消失；GUI / observer / install / uninstall 原句柄 exit0。卸载后 SCM1060，固定 EXE及安装目录均不存在，机器诊断保留。

四份旧配置 / 历史的本轮前后 SHA 完全相同，HKCU/HKLM ×32/64 四个 Run 视图内容一致。新版 `display-settings.json`、`floating-settings.json`、`login-settings.json`、`process-details.json` 前后 SHA 相同，采集偏好恢复 false；`host-traffic.json` SHA 有变化，不声称全部新版 JSON 字节相同或仅凭哈希证明历史只增长。正常监控期间的新版历史不回滚覆盖。

## 外部原件

相对 `E:/RIIR/TrafficMonitor-rs-notes/process-reacceptance-runtime-f45721c-20261024-run02-135223/`，全部运行 raw、五份协调脚本副本、注册信息及网络观察留在外部，不复制个人 flows / 端点到 Git。

| 文件 | SHA256 |
| --- | --- |
| inventory.json（42项） | ACC671D612177C5BCD116786FBBAD6CA7A9812CB9D658FE9CDA8E346CB5EF3F4 |
| after-summary.json | 978B0012F184F89228D0C3F8CF5750FE59C0F4A41F343BA10031096521435464 |
| coordinator-read-error.json | B9A1D3A59B1896231A2E154E4F5E75E58C642B89ACADF31CF9F4E4F3376B893B |

14维持 in-progress、原验收框不勾；总数30/48。当前批次已结束，不把尚未执行的两个故障提示转为另一批次的授权。后续只准备共享读取快照修正与独立双审，产品 / R2 健康判据保持原样。

## 外部协调修正与独立双审完成

`E:/RIIR/TrafficMonitor-rs-notes/consumer-live-snapshot-prep-20261024/` 已冻结，8项 `SHA256SUMS.txt` 的SHA为 `DD6D9BF84728D762B13DE0FD0571815BEEF2529ABB55FBC60E2F8080E8F506C1`。自有Windows writer保持写句柄的真实红例复现旧读取共享错误32 /原R2 InvalidJsonl（exit1）；新adapter用明确ReadWrite|Delete共享句柄复制固定长度前缀，metadata与未改R2读取同一只读snapshot。绿例exit0同时验证append后旧snapshot哈希不变、新transition拒绝、partial原样保留拒绝、malformed拒绝。Now仍来自捕获后现取的原保留Stopwatch，At=Now /deadline300000；未裁尾、删行、retry或放松健康判据。

独立Spec及Standards均PASS /0 findings，支持新P2的静态 /自有夹具closure；报告分别为外部 `consumer-live-snapshot-spec-review.md`（SHA `1AD49E908C4B6D6467B0F829579F2A1E2BC1423AB5284D8BBF3B678EA7DA5763`）及 `consumer-live-snapshot-standards-review.md`（SHA `73628FDA9E7738DB737EE6C23D95CEA5B8D0C85F17F5064DB83052A73629F655`）。原补充、原两轴PASS、旧脚本 /R2和本次失败均保留；未合入产品代码、未重建发行包或执行新服务复验。下一批次仍须重新协调用户UAC时段，不闭14。
