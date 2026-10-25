## Agent skills

### Issue tracker

Issues and specs live as Markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Use the canonical labels `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, and `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

This is a single-context repo with root `GLOSSARY.md` and `docs/adr/`. See `docs/agents/domain.md`.

## Dependency selection

Before writing generic infrastructure, evaluate existing dependencies and maintained crates against the concrete behavior, supported Rust/Windows versions, and license requirements. Prefer a suitable mature crate when it meets that need. Keep domain-specific compatibility and Win32 policy behind thin adapters, and document actual capability gaps that require custom code. Add or replace a dependency for a concrete capability; preserve domain behavior rather than replacing it merely to use a crate.

## Build cache

Enable Cargo incremental compilation for routine development and tests. Reuse a small fixed pool of target directories on E: across tickets, serializing builds that share a target. Keep logs, scripts and frozen verification packages outside disposable target output. Disable incremental compilation only for a concrete diagnostic or acceptance requirement, and record the reason.
