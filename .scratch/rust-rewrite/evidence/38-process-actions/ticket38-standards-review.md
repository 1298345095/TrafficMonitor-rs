# Ticket 38 — Standards / FFI review

Range: `be4491b097763d148be40d25af469d79d8fd8ce5...29fe8a4667437c35314453808bd238df5a1fa32e`.
Commit: `29fe8a4 Implement exact-instance process context actions`.

## Standards

No actionable documented-standard breaches or Fowler baseline smells found in this candidate.

Reviewed root `AGENTS.md`, `docs/agents/`, `Cargo.toml`, `GLOSSARY.md`, and applicable ADRs 0001–0003 and 0005–0007. The change preserves the ordinary-permission desktop/service boundary in ADRs 0006–0007 and the native Windows UI decision in ADR 0005. Tool-enforced style was excluded from findings.

## FFI

No actionable FFI ownership or soundness defect found. `src/process_actions/native.rs:129–184` checks creation time, performs termination, and confirms exit through the same owned handle. Its handle, COM apartment, PIDL, and UTF-16 storage have bounded ownership. `src/process_details_window.rs:729–781` releases model/row borrows before the modal menu and confirmation and carries the owned target into the worker.

Checked the Shell contracts against Microsoft documentation: [SHOpenFolderAndSelectItems](https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shopenfolderandselectitems) permits a fully specified item PIDL when `cidl=0`; [SHELLEXECUTEINFOW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/ns-shellapi-shellexecuteinfow) supports a filesystem path with `SEE_MASK_INVOKEIDLIST` and requires `SEE_MASK_NOASYNC` for callers without a message loop. The implementation follows these contracts. Context7 supplied the ShellExecute documentation; the direct official page filled its missing selection-API details.

Read-only code review only: no build, test, native action, service/process query, or visible UI execution. This report makes no runtime-validation claim. Findings from the separate Spec axis remain separate.

Total: **0 Standards findings; 0 FFI findings**.
