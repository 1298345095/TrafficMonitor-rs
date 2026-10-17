# Ticket 26 Standards review

Candidate: `1a98a299ba45799e589e2ddca6cef13e650c1f49`.

Comparison: `git diff 99f5b640d0deeafe607cd286ca46337d2f1aa18c...1a98a299ba45799e589e2ddca6cef13e650c1f49`.

Commits: `1a98a29`, `7b7ef28`, `58ff1d0`.

## Documented-standard finding

**[P3, safety documentation] Explain the ownership proof at the four new GDI+ destructor blocks.** `src/skins/render.rs:274–304` adds `Graphics`, `Font`, `Format`, and `Brush` Drop implementations containing bare `unsafe { GdipDelete…(self.0) }` blocks. None has a SAFETY comment explaining that the pointer came from a successful creation, is uniquely owned, remains under a live GDI+ runtime, and is no longer borrowed when destroyed. The applicable [unsafe-checker skill](C:/Users/ctrls/.agents/skills/unsafe-checker/SKILL.md) requires `// SAFETY: <why this is safe>` under “Required Documentation.” Add the local lifetime/ownership justification at these four sites. This is a documentation gap, not an identified invalid deletion; the enabled all/pedantic lints do not enforce this restriction-lint rule.

## Other standards and heuristics

No additional actionable documented-standard or Fowler-baseline findings. Image wrappers dispose the native image before their runtime token; frame graphics/fonts/formats/brushes drop before the DIB surface. Pixel reads follow synchronous GDI+ flushes. UpdateLayeredWindow receives live surface/value storage for its synchronous copy. Layered-style reset distinguishes per-pixel PNG from ordinary BMP/default mode, and region ownership remains with Windows after successful SetWindowRgn. Reader dimensions/font ranges and paired-background fallback are explicit; unsupported plugin entries retain layout/status without introducing an old ABI.

Reviewed repository/domain/ADR/Cargo rules, immutable source, reader/native regressions, and the stated reference-frame scope. Supplied tests, fmt and Clippy were not rerun; full-suite completion is pending in the author evidence. A post-load rendering-error retention question was sent separately to root/Spec review and is not counted as a Standards violation here.

No builds, UI, input, GDI execution, SCM, or other runtime actions performed. This source review does not certify actual desktop rendering or final integrated artifact identity. Prior ticket 44 P3 and recovery 14 reports remain unchanged.
