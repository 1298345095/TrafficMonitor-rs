# Ticket52 actual driver V2：参数导入失败，workflow未开始

2026-10-25 根在standing away-time有限普通测试授权下仅执行一次reviewed V2。原V1 Standards FAIL两个P2、Spec FAIL一个P2及旧packet保留；V2窄closure双方PASS后才运行：manifest `977DA49D2A3B60440B90FB51C73EADCC17A89DCCE4BE7B7467D3C5F0EA0D2A62`，driver `348A68BCB29233E251E91BD7009020816C85DEE7244ABEEAB9AF689A59B09BE7`，invocation `D83BC4B1F801EB08F78B2EC5614341AE952B4CFAA94C6FD9850D06D1E177F4AA`（packet的 `INVOCATION.txt`）。merger核对22项execution/evidence、原FAIL review pins、双方closure及冻结20a app/manifest `EFD21E49…14B5AE86` / `B0EB1B49…F20FB235`。静态PASS不改写这次实际failure。

raw `E:/RIIR/TrafficMonitor-rs-notes/ticket52-real-reviewed20a-v2-20261025-01/` 及 `-root/`；sibling inventory SHA256 `23D6E9E97DA2D5638EC761BB3CB22525CC92A30145975DA44AF46D83712F4A0D` 的14项size/hash逐项匹配。原report SHA256 `E7964E9046A61255F3AAAE5B7501855A395DC4C0BD0A32219E0165DCAB83BDE6`：result failed、workflow null、startup_stage controller_readiness、error为 `$DiagnosticText` 未设置，Driver31388 exit1/TerminalError null；没有到达六choice、hide/show、restart workflow，没有图像。

具体导入缺陷在external `tray52-production.ps1:74`：`Set-Item function:script:<name> -Value $definition[0].Body.GetScriptBlock()` 只导入Body，丢掉原 `FunctionDefinitionAst.Parameters` 的inline参数。helper `Assert-IndependentDataRoot([string]$DiagnosticText,[string]$Root)` 在line294读取该变量时抛错；line238在controller/control1002 ready之后调用它，`$c.log` 尚未赋值。是driver参数绑定集成漏检，不是app/tray产品故障；本提交不修改driver或产品源码。

V2独立cleanup仍正常：main28972/birth134374376841827928 owned public Exit后exit0、cleanup_needed=false，DPI restored true/restore error null，selected15路径/11存在文件/两个Run值preservation前后逐字节相同。原report `normal_exit_log_verified=false` 保留：抛错时driver未绑定log，不用后来检查回填它。

根另读取唯一private run log，postcheck inventory保存其matching PID28972/BuildID `0.1.0-20a3f3261661-1792954745299` start与最后 `normal_exit result=ok` at1792964086045，原进程birth gone；merger对原日志首尾与postcheck内容/哈希 `CC334B659CCA4ADFA2CB8D433B16CDCAFA80F5A9DF3E6ED99BF22155C4FAEBD0` 核准。这是单独后置证明，不把原false字段或failed workflow改判成功。

用户已获告知parameter-import integration缺口。author的V3仅准备完整Extent/script-qualified导入及actual pure CN/EN/out-of-root RED/GREEN，尚未实际retry；未来须双方closure再由根在现有away范围协调，无新增方便时段询问阻塞。本次没有六图标/主题/Explorer/导入/失败矩阵或任何AC验收结论，52六AC/Progress/Blocked by与35/56 resolved（主线31/48）不变。旧PASS/FAIL及raw保持；merger仅docs/hash/source读取，无suite/build/native query或产品修复。
