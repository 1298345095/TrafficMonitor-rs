# Standards review

Candidate: `439af8a8777c18717c8641f1af08b855ae127da7`.

Comparison: `git diff 593b215442f114cb48f9c9d39021be5276b61aa0...439af8a8777c18717c8641f1af08b855ae127da7` (merge base `b03963a8cfa78ce182541c44f3bd508f88a423c1`).

No actionable documented-standard violations or baseline-smell findings identified in the reviewed changes.

Standards checked: repository `AGENTS.md`, `docs/agents/domain.md`, `GLOSSARY.md`, ADRs 0001–0003 and 0005–0007, and the supplied Fowler smell baseline. Native UI and service separation follow ADRs 0005–0007; imported preferences retain independent Rust storage as required by ADR 0002. The changed production FFI paths document owned handles, callback state lifetimes, initialized buffers, and synchronous payload reads. The review did not identify an unsupported lifetime or aliasing claim in these paths.

The standalone `tools/inject-collection-fault.ps1` was inspected as source only. Its script sets `$ErrorActionPreference = 'Stop'`, pins the fixed executable, SCM PID and creation FILETIME, validates the named consumer thread's process ownership, and keeps native handles open through timed restoration/disposal.

Reviewed pinned source using `git show`; no checkout moves, source changes, builds, UI operations, SCM/ETW/UAC/network/DPI/Run changes, or fault injection. Existing formatter/lint checks were not repeated. This report covers the Standards axis; functional acceptance and missing runtime evidence belong to the independent Spec review.
