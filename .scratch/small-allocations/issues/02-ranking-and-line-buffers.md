# 借用排行首项并复用显示行缓冲区

Status: ready-for-agent
Progress: resolved
Implementation: complete
Acceptance: passed
Updated: 2026-12-05

- [x] 记录排行首项和显示投影的分配基线。
- [x] 首项查询单次遍历并借用结果，保留既有 Top 5 顺序与筛选。
- [x] 显示行在原容量上重建，保留 Unicode、增长/缩短及派生文本同步。
- [x] 验证状态、平滑分数、并列顺序、渲染与分配结果。

本批不新增依赖，不改历史入账、持久化、Top 5 弹窗的结果形式或缓存策略。

## Answer

ProcessRanking::first 单次遍历返回借用的 RankedProcess，和 top 共用候选筛选及比较器。保持实际速率/最近活动分数、身份并列顺序、Partial 当前区间筛选和不可用状态语义。任务栏/浮窗的单行进程指标改为借用首项，Top 5 仍按原方式排序并返回最多五个自有行。

DisplayContent::edit_rows 在编辑完成后清空派生行、预留最终字节容量，再追加标签和值；容量足够时不重新分配。派生行与 process_parts、宽度提示和原始监控项的同步边界不变。

## Allocation evidence

同一独立探针、相同预热输入，每项运行 1,000 次，链接常规 debug 库；仅统计 Rust 分配/重分配请求，不报告 CPU 时间或整体吞吐量。baseline 的直接首项查询使用既有 top().first()，optimized 使用新 first()；显示投影两次均调用相同公开入口。

| 操作 | 修改前请求次数 | 修改后请求次数 |
| --- | ---: | ---: |
| 32 行排行取首项 | 5,000 | 0 |
| 512 行排行取首项 | 9,000 | 0 |
| 32 行排行的上传/下载显示投影 | 54,000 | 42,000 |
| 512 行排行的上传/下载显示投影 | 62,000 | 42,000 |
| 默认紧凑浮窗投影 | 20,000 | 16,000 |
| 默认大浮窗投影 | 36,000 | 28,000 |
| 显示内容克隆（控制组） | 20,000 | 20,000 |
| 克隆后更新今日流量，无该监控项 | 28,000 | 20,000 |

默认紧凑/大浮窗每次分别减少 4/8 次请求。无今日流量行时，该编辑阶段不再产生额外行缓冲区分配。字符串增长超过现有容量时仍会正常扩容。

## Validation

新增 3 项回归：首项与 Top 5 在 0/1/5/32/512 行、双向及各采集状态下保持一致；并列身份、空闲保留与 Partial 筛选；显示行增长、缩短及中文/emoji 标签的精确输出。既有最近活动分数用例增加新首项查询断言，原有显示/DPI、排行、历史及采集回归继续通过。

cargo test --workspace --locked --offline（串行测试）713 passed / 0 failed / 8 existing ignored。全工作区/全目标/全特性 Clippy（-D warnings）、fmt 和差异检查通过。

探针源码、feature 选择、独立 manifest、冻结 EXE、baseline.log、optimized.log、tests.log 和 clippy.log 保留在 `E:/RIIR/TrafficMonitor-rs-notes/ranking-lines-20261205/`。
