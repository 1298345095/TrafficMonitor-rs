# Ticket 37 — Standards / FFI independent review

Reviewed `6074886794ad67e37a662f45292469961afc7492...7c2d4a0e45992a592dd0abf77fdde02bfbc639df` in the clean `resume37-signatures` checkout. Read all changed implementation and test files. No build, test, trust/native execution, sample execution, certificate-store change, GUI or service action was performed.

**Findings: 0 documented-standard violations; 0 actionable Fowler-smell judgements; 0 demonstrated FFI defects.**

Rules considered: root `AGENTS.md`, `docs/agents/*`, `GLOSSARY.md`, ADRs 0003/0005/0007, `Cargo.toml`, code-review's complete smell baseline and unsafe-checker's lifetime/documentation requirements. Repository decisions override the smell heuristics; tool-enforced checks were excluded.

- `src/process_signatures/native.rs:175–301`: RAII pairs every VERIFY return path with CLOSE before borrowed file/catalog/settings inputs expire. Provider/signer/certificate pointers remain inside the successful state lifetime; publisher text is copied before cleanup. Only exact native zero yields Verified. Specific embedded signature index is checked (`258–262`, `303–345`). These match [WinVerifyTrust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust), [signature settings](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_signature_settings), and [state/offline flags](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_data).
- `native.rs:347–456`: CAT member verification retains its hash/tag/path/read handle and matching hash administrator through trust cleanup. Early returns release the current catalog cursor before its administrator. Enumeration follows Microsoft's [CodeSigning sample](https://github.com/microsoft/Windows-classic-samples/blob/main/Samples/Security/CodeSigning/cpp/codesigning.cpp); member inputs match [WINTRUST_CATALOG_INFO](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/ns-wintrust-wintrust_catalog_info).
- `native.rs:118–171` and `process_signatures.rs:121–204`: bounded channels/current targets/cache, version checks and full identity/path keys prevent demonstrated PID-reuse contamination. UI operations only exchange owned messages. Dropping the cache disconnects channels without joining native work.
- `process_details_window.rs:508–635,1023–1049`: signature text is rebuilt with the same row projection before native display callbacks. Added RefCell borrows end before calls that can reenter window procedures. Group membership uses all retained confirmed members; unavailable members prevent an unqualified group verdict.

This static review does not replace the parent's final frozen-source test gate or ticket 11/37's outstanding manual acceptance conditions.
