## Agent skills

### Issue tracker

Issues and specs live as Markdown files under `.scratch/`. See `docs/agents/issue-tracker.md`.

### Triage labels

Use the canonical labels `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, and `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

This is a single-context repo with root `GLOSSARY.md` and `docs/adr/`. See `docs/agents/domain.md`.

## Dependency selection

Before writing generic infrastructure, evaluate existing dependencies and maintained crates against the concrete behavior, supported Rust/Windows versions, and license requirements. Prefer a suitable mature crate when it meets that need. Keep domain-specific compatibility and Win32 policy behind thin adapters, and document actual capability gaps that require custom code. Add or replace a dependency for a concrete capability; preserve domain behavior rather than replacing it merely to use a crate.
