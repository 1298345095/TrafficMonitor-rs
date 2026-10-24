# 11 / 13 / 37：按原验收条件的独立闭票审计

用户日期2026-10-23。独立只读审计原件为 `E:/RIIR/TrafficMonitor-rs-notes/closure-audit-11-13-37.md`，**3215字节**，SHA256 **`1be41d231f178a0021ffc49bfd6660f1f0f6bcd3c5f4ceca4cf5eadbb73d7778`**。其结论为：11可完成；11解除后13可完成；37在审查源码合入后可完成，前提为专属merger核对最终raw/产物身份并落盘Answer。这里收录其逐条映射及合并者执行结果，不复制外部原件中的用户工作树路径。

| 票 | 原六条验收逐项证据 | 独立审计与合并者结论 |
| --- | --- | --- |
| 11 | 1：[实施记录](11-process-details.md)的共享controller/同名展开、排序滚动及普通权限可见合成窗口。2：同记录PMv2 geometry / save-recreate和[v2实际DPI及像素](03-11-dpi-1216818c-v2-final.md)。3：PID+birth、短命名字与未知身份边界。4：真实私有pipe A→空区间、一次累计与退出/空闲，原P2已修复并复核。5：5000行/响应、immutable controller reads及关闭不释放lease。6：前述生命周期/排序重开加v2真实缩放合并覆盖。 | 剩余第2/6项已补，无未满足原AC；先resolve11。 |
| 13 | 1：[实施记录](13-process-connections.md)的生产成员PID/路径/协议/端点子表。2：成员/组与详情共同行集计数。3：四表实际loopback、关闭/退出/PID复用及quiet worker刷新。4：TCP完整文字/IPv6 scope/UDP非TCP状态。5：后台、权限/失败/过期诊断、实际有界本地IPC。6：私有生产窗口展开/切换/动态关闭/失败/最小布局。 | 代码、两轴及唯一P3 closure/实物身份已在[合流记录](13-merger-review.md)核对；11解除后无其余原AC缺口，resolve13。 |
| 37 | 1：[实施记录](37-process-signatures.md)及同源码native2实测的Microsoft embedded/CAT、Google、unsigned/invalid/error。2：后台Pending、有界worker及私有生产列响应。3：缓存版本、修改/替换/删除失效。4：Unavailable和去重native诊断。5：完整birth/path键、晚回包及混合组。6：受控离线样本和私有生产UI，244/0/5加显式native2/0、两轴0发现。 | [37合流复核](37-merger-review.md)确认最终src/Cargo/tests/examples/build与7c受测/审查源码一致，11已解除；六项无缺口，合入后resolve37。 |

票文没有另外要求当前GUI展示真实ETW或七天试用；七天试用属于23。13/37未执行的current-desktop、真实服务、在线吊销等范围继续如实保留，但不凭历史held表述给原六条AC永久增加门槛。

专属merger已核v2全部39项raw、同原PID/birth/HWND/EXE/hash/context/monitor的四capture与成对过渡；四PNG由根独立视读接受。37最终 `a82ca1e0a814bc79d1d9c6aa0eed3e05dd0ab687` 已从clean `0409071` ff-only合入，8 EXE/PDB、10 source blobs、18份raw及脱敏日志、2份原始审查完成身份核对；日志换行规范化限定见37合流记录。未重跑suite/build/native。

按 **11 → 13 → 37** 解除依赖并在各票勾六AC、写Answer；Status仍canonical `ready-for-agent`，Blocked by链接不变，Progress置resolved。已resolve总数由23变为 **26 / 48**。03通知区专项、其他票、23 / 48均不随本审计自动完成；121真实DPI不冒称37新增列的当前桌面像素验证，37只有该源码独立私有/native证据，48仍待整体最终验收。
