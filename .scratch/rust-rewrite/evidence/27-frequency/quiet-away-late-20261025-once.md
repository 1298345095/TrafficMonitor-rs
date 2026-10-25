# Ticket27：单独安排的late quiet观察仍未达到空闲门槛

2026-10-25 根单独安排一次late窗口，与20:20窗口相隔超过一小时，距上次GUI约25分钟；三个active authors确认暂停CLI/tests，结束后才恢复。10秒settle后只测一次，无额外CPU query/主动负载/retry，不是retry-until-green。根明确本away期间不再尝试quiet；用户离开/屏幕空闲不等于实际CPU quiet。

script `E:/RIIR/TrafficMonitor-rs-notes/run-ticket27-away-late-quiet-20261025-once.ps1` SHA256 `E9D9907A57B2156C6C719FB644F62BB69C1BDEBE2D34A3B175A9ABE166E1A907`；merger核对相对原v2 `0E6E9F7ACBFE7F26F769F72149B7439356DA650164A20AAA2EADCF752EA010AA` **仅一个fresh输出目录替换**。preparation JSON SHA256 `4B43351811635F77AAE630D590D3ABBE1B626660BA9B1A3F55C6F10C535CA357`；raw `ticket27-away-late-quiet-20261025-once/` 的4项size/hash与sibling inventory `E8CF89A6533D6DF4F9160B14559175281B3B379D4EDD79D8756359CDD7D1D0B3` 全匹配。

UTC21:29:07.7284239开始settle，21:29:17.7414412开始观察，21:29:23.7705206结束。PID39680记录正常exit0；root后置inventory记录OriginalProcessGone=true（ExpectedPid39680/ExpectedBirth134374373570000000，CurrentBirth null），按保存记录陈述，不新增process query。runtime nominal2600MHz，Rust有效 `3.30049545068543GHz`，现有单项测试1passed/0failed。五reference样本status均0，CPU为 `12.111744593588247, 20.824022644426975, 16.017839778148023, 15.20841138468314, 11.013409995417023`%，全部>10%，原status `pending-not-idle-or-invalid` 保留。

原最后AC要求记录受控负载/空闲/读取失败及口径差异，并未规定10%数值；全部五样本≤10%是后来前置声明的保守观察protocol。独立[原AC审计](E:/RIIR/TrafficMonitor-rs-notes/ticket27-original-ac-audit-20261025.md) SHA256 `DB54802D958B771E3652E381A3698DB029FEB2CD0FE59B3F7D6E94B8B7FD404B` 区分两者，本次不追溯放宽protocol或改判旧pending；qualified idle及idle-versus-controlled-load比较仍缺。

冻结c2cab EXE SHA256 `783DAF2C5BDC5F411546698051CD642D10974E8CF9998090260583DB1C646591` 已核；SystemCounters `system.rs`/subdir至20a无差异，test blobs `14f1af333fdc1c18bfb9d37ed83ccbc3729a0673` / `be26caefabc97effa1ee1ec3bd663a295b610663` 为既有println格式差异，不声称整个monitor/worker相同。provider原始timestamp/kind与external UTC分别保留，不猜偏移/修正；采样区间未精确同步，reference估算不是逐点等值oracle。

旧观察及raw不覆盖，27最后AC/Progress/Blocked by与35/56 resolved（主线31/48）不变。本次仅保存证据/hash/Git与MD，无source/build/test/native/counter query；本away期间没有后续quiet尝试。
