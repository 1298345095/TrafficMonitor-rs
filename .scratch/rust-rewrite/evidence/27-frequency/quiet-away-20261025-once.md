# Ticket27 away-time quiet observation：空闲门槛未达

2026-10-25 用户离开电脑期间对已准备、有限普通测试免重复方便时段询问的授权适用；用户不在电脑前不等于实际 CPU 空闲。本次保存证据只支持一次measurement：其他代理build/GUI/新增负载暂停，settle10秒后执行一次现有频率probe，added_load=false、retries=0；不追加quiet query或重试。没有全局设置/服务/UAC权限扩展。

第一版script `E:/RIIR/TrafficMonitor-rs-notes/run-ticket27-away-quiet-20261025-once.ps1` 的预检因 `git diff -w` 仍显示rustfmt换行而停止，发生在CIM/probe/counters之前，ZERO measurement。预检原件 `ticket27-away-quiet-preflight-20261025.json` SHA256 `E6EE42EA31520EB356556F7072E1D230C81620333ABE98A7D67C4CACD559C661` 保留 `SamplingOccurred/ProbeLaunched/CounterQueryPerformed=false`；原script SHA256 `6B50F7FA230E7D19096379111D73569602D6CA366833B474A82AF69F79831DD3`，修正预检的 `-once-v2.ps1` SHA256 `0E6E9F7ACBFE7F26F769F72149B7439356DA650164A20AAA2EADCF752EA010AA`。这不是实际采样retry。

实际用冻结 `ticket27-artifacts/c2cab0d/cpu_frequency.exe`，SHA256 `783DAF2C5BDC5F411546698051CD642D10974E8CF9998090260583DB1C646591`。只读Git核对c2cab0d→20a的 `src/monitor/system.rs` 及 `src/monitor/system/` 完全相同；`tests/cpu_frequency.rs` blobs分别为 `14f1af333fdc1c18bfb9d37ed83ccbc3729a0673` / `be26caefabc97effa1ee1ec3bd663a295b610663`，唯一差异是同一println表达式的rustfmt换行。此reader/test口径不声称whole monitor/worker全部相同，也不是20a重新构建/全套测试。

保存的report记录settle UTC20:19:58.6457394至20:20:08.6528045（10.0070651秒），runtime CIM nominal2600MHz。probe PID38632，test_exited=true、exit0；`rust-frequency.log`记录现有单项测试1passed/0failed、有效 `2.8918924138869055GHz`。五个reference样本均有效、两个counter status均0，CPU分别 `0.6646599388413166, 24.160609627355566, 27.986464114214794, 0, 15.877355914735213`%，min0/max27.986464114214794，三项>10%。预声明的全部五样本≤10%不满足，原status `pending-not-idle-or-invalid` 保留，最后AC不勾。

provider timestamp原文及kind=Local与外部observed UTC/包络分别保留；前者显示次日04:20而外部记录当日20:20，不修正/猜因/用于精确对齐。probe与reference区间并未精确同步，performance百分比×本次nominalMHz的reference estimate不是等值oracle；不以读数接近或用户away替代空闲条件。

raw目录 `E:/RIIR/TrafficMonitor-rs-notes/ticket27-away-quiet-20261025-once/` 已核SHA256：

| 文件 | SHA256 |
| --- | --- |
| report.json | `90E9C409591906BAFFF1625820B29A4B3200B762FC4404CFD9554D8EE7D94E44` |
| reference.json | `071BE1E4050D0CA7278C03F6273F191202D92F9FF66409D906D876554463E0BB` |
| rust-frequency.log | `7AC379D57E5D22F265F2481F723C9B6EA7D55946C0F53688D83B796AF74C3A16` |
| rust-frequency-stderr.log（空） | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |

旧quiet窗口及失败记录不覆盖。27 Progress/Blocked by/最后AC、35/56 resolved（原主线31/48）不变。本次merger仅保存文件读取/hash/Git源码对照与docs，无source修改、build/test、新CIM/counter/process查询、原生/UI动作或cleanup。
