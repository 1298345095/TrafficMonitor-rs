# Ticket 25 Standards review

Candidate: `bf2ee34875de92cc1ad0ab33333a3e785f614f59`.

Comparison: `git diff 8ba04ae7979820addb1c71a38e7a1453db2e123a...bf2ee34875de92cc1ad0ab33333a3e785f614f59`.

Commit range inspected: `bf2ee34`, `827c6f6`, `5aab976`, `fa5e4d7`, `b941e97`.

## Documented standards

**No actionable documented-standard violations identified.**

Reviewed AGENTS.md, agent issue/triage/domain conventions, glossary, applicable ADRs, Cargo lint configuration, and unsafe-checker ownership requirements. Lint/formatter-enforced issues were excluded.

The new `DpiContext` in `src/floating/native.rs` saves the calling thread's previous context and restores it through Drop on successful, error, and early-return paths. Creation and geometry/layout entry points scope PMv2 locally; no global manifest policy changes. Native callbacks keep boxed state alive until HWND destruction, and native strings/buffers live through their synchronous calls.

`src/floating/skin.rs` owns loaded BMPs, destroys temporary mask DCs/bitmaps/regions, restores selections, and transfers a successful SetWindowRgn region to Windows. Failed bitmap queries destroy their acquired handle. Partial resource loading drops previously acquired bitmap owners. Font selection and window destruction order are consistent with ADR 0005's lifecycle responsibility.

`SkinSettingsStore` persists relative selections as canonical paths and uses create-new temporary writes before replacement. Skin reads preserve original resources. Retained import promotion uses the authorized snapshot, protects an existing native skin choice, and removes its new native settings if receipt persistence fails, consistent with ADR 0002's independent-data requirement.

## Fowler baseline

**No new actionable heuristic findings.** The existing optional DisplayContent parallel-vector observation from ticket 12 is not repeated as a new ticket 25 finding. This change introduces typed metric/label/value records without adding an unrelated collector or compatibility abstraction.

Source inspection only, using immutable Git objects. No author fixes, builds, native windows, actual system DPI transitions, SCM/ETW/UAC/Run changes, or other runtime actions were performed. The documented single-monitor 144-DPI run is not treated as actual system-DPI-transition coverage or as a final integrated-artifact verification.
