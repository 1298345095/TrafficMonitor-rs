# 减少身份克隆和监控项投影的堆分配

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

- [x] 记录修改前的分配基线。
- [x] 消除无用诊断身份克隆和浮窗设置副本。
- [x] 仅在有明确分配收益的位置采用 SmolStr/SmallVec。
- [x] 保留字符串/排序/IPC 和显示设置、空投影与诊断语义。
- [x] 对比分配结果，完成相关回归、静态检查与分发许可说明。

## Answer

ProcessIdentity.name 使用 smol_str 0.3.7，缩短采集缓存、流量归集和快照副本的名称复制路径。启用 serde，IPC 字段及其 JSON 字节表示不变。可变详情显示名和持久化历史名称键继续使用 String，在原边界复制或复用其容量。

DisplaySettings.items 及浮窗临时监控项列表使用 smallvec 1.16.6。内联容量取 MonitorItem::ALL.len()，覆盖当前全部 11 个小枚举；union feature 使当前 x64 设置对象的大小保持不变。构造参数继续接受 Vec，校验后按迭代器收集，避免保留输入 Vec 的过大容量。公开 items() 仍返回切片，保存格式不变。

未启用或未匹配固定诊断时借用已有身份，不再构造额外诊断副本；匹配时仍独立查询原生身份。浮窗按借用的监控项切片投影，保留空紧凑视图，不再为了替换列表而复制整份设置。大行表、网卡 ID 列表及可变显示文本没有批量替换。

SmolStr 的实际依赖树只启用 serde_core；Cargo.lock 同时记录其可选 borsh/cfg_aliases 解析项，但当前特性不编译这两项。两个 crate 均按 MIT 选项更新分发许可。

## Allocation evidence

独立单线程探针在相同输入及预热后执行 10,000 次操作，计数 Rust GlobalAlloc 的分配/重分配请求。链接项目常规 debug 库，只比较分配，不报告 CPU 耗时或整体吞吐提升。原生身份查询、首次流表节点插入及设置构造在计数区间之外。

| 操作 | 修改前请求次数 | 修改后请求次数 |
| --- | ---: | ---: |
| 短进程名身份克隆 | 10,000 | 0 |
| 超过内联容量的中文长名称身份克隆 | 10,000 | 0 |
| 已有流记录重复归集（短名称） | 20,000 | 0 |
| 已有流记录重复归集（中文长名称） | 20,000 | 0 |
| 默认显示设置克隆 | 10,000 | 0 |
| 紧凑浮窗投影 | 230,000 | 200,000 |
| 大浮窗投影 | 390,000 | 360,000 |

两种浮窗投影每次减少 3 次请求。当前 x64 ProcessIdentity 均为 48 字节，DisplaySettings 均为 112 字节。baseline.log/optimized.log 中的 requested_bytes 是请求字节数累计，不是工作集或峰值内存。

## Validation

新增 5 项回归覆盖名称内联边界、长中文/转义名称的既有 JSON 字节、字符串顺序、诊断身份独立核验、完整监控项设置往返及空/完整浮窗投影。既有协议预算、PID 复用、历史、排行及原生显示回归继续通过。

cargo test --workspace --locked --offline（测试串行）710 passed / 0 failed / 8 existing ignored。全工作区/全目标/全特性 Clippy（-D warnings）、fmt 和差异检查通过。

探针源码、独立 Cargo manifest、冻结 EXE、构建日志、baseline.log、optimized.log、tests.log 和 clippy.log 均保留在 `E:/RIIR/TrafficMonitor-rs-notes/small-allocations-20261205/`。
