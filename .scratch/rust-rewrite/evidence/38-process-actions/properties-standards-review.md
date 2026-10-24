# 38 Properties PIDL — 独立 Standards / FFI 审查

固定 base：`9e658859adfa7cc097286035beaa9a583aae7888`。
固定 candidate / HEAD：`fc49b2301f2be5d77e7550b94c6a0b2492d1ae11`。
范围：`git diff 9e658859adfa7cc097286035beaa9a583aae7888...fc49b2301f2be5d77e7550b94c6a0b2492d1ae11`。
完整提交列表：`fc49b23 fix: bind process file properties to owned absolute PIDL`。审查时工作树干净。

**Findings：0。** 文档硬规则违规 0；Fowler 判断性 smells 0。

依据：现行 AGENTS.md、GLOSSARY.md、docs/agents/domain.md、ADR 0005/0006/0007，以及 code-review 的 Fowler 基线、rust-router 与 unsafe-checker。跳过工具已覆盖的格式/lint。

- `src/process_actions/native.rs:80–115`：原绝对路径、内嵌 NUL 拒绝和文件 preflight 保留；UTF-16 缓冲区补终止符后持续存活。SHParseDisplayName 的失败直接进入既有 failure 映射；成功遵循 API 返回有效 owned PIDL 的合同。无需为该成功合同另造 null fallback。
- `:107–138`：Apartment 先创建、Pidl 后创建；正常返回及展开均先 CoTaskMemFree，再同线程 CoUninitialize。Properties 的 lpIDList 指向该仍存活的绝对项，lpFile 由 Default 保持 null。同步 mask、verb、owner、nShow 保留；unsafe 块附有具体存活期说明。
- `:57–66,123–131,247–284`：私有 FnOnce seam 只替换真实构造后的最后调用，没有复制参数构造或新 public API。现有生产闭包与测试闭包均同步消费参数，未存储/返回借用或指针。测试在该存活范围内只读解析 PIDL，核 canonical 路径及卷/文件 ID，并有 null/Desktop 负控。
- Locate 仍调用同一 SHOpenFolderAndSelectItems；terminate 的内容无改动。未触犯普通权限主程序、Rust/Win32 或服务边界 ADR。共用解析与私有测试边界有当前用途，未见具体重复、Middle Man 或 Speculative Generality 问题。

核对完整三文件 diff、生产源与外部 SUMMARY/inventory 描述；未读取另一审查轴报告。6/0、fmt、Clippy、bins 为既有记录，未自行重跑。未运行测试、被审程序、native API、Windows Shell 动作、UI、服务或网络；只执行静态 Git 与文件读取。单次 GUI 对照与原 manual Cancel/End 未执行的限制在证据中明确保留。
