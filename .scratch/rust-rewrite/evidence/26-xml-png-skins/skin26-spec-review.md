# Ticket 26 independent Spec review

Reviewed immutable candidate `1a98a299ba45799e589e2ddca6cef13e650c1f49` against base `99f5b640d0deeafe607cd286ca46337d2f1aa18c` using `git show`/the exact three-dot diff. Commits: `58ff1d066cc463cd68ef7b4b93a288c9906a99ba`, merge `7b7ef28d77e631471ade4b469b762c4f3b05ed68`, `1a98a299ba45799e589e2ddca6cef13e650c1f49`. No builds or runtime actions performed.

**Actionable findings: none. Scope creep: none identified.**

Ticket 26:19–23 requires existing-item XML binding, baseline PNG layout behavior, explicit unavailable placements, persisted appearance, and locatable errors without changing resources. XML priority, built-in Lite item order/colors, labels/font/alignment and plugin-map retention follow pinned legacy `930f17533d6098989ebad62f210aa97d75ef174b` (`SkinFile.cpp:89–155,158–300`). Unknown/plugin and unimplemented total-speed/today-traffic placements remain visible as unavailable, while GPU/Disk/frequency use the shared typed snapshot (`skins/xml.rs`, `skins.rs`, `desktop.rs` floating-content path).

PNG selection falls back as a pair to BMP, rather than mixing formats. The renderer preserves alpha and implements legacy aspect-preserving centered FILL (`skins/render.rs:105–123`); optional BMP masks apply to PNG too (`floating/skin.rs:101–102,111–219`). Public transitions reset layered-window mode and cover PNG→BMP→PNG→default. Existing settings/import protection and four override fields remain intact; no DLL ABI was introduced.

Inspected targeted test source and existing logs for XML diagnostics, unavailable nodes, PNG-pair failure, crop semantics, retained import/restart, mask behavior and private native transitions. External `ticket26-render/comparison.json` records zero differing pixels for all 16 reference frames (two original fixtures, both sizes, 96/144 DPI, default/overrides). These are controlled renders/private-desktop checks, not actual desktop or OS DPI acceptance. Ticket 26:24's live representative acceptance remains open.

The suggested post-load error-retention concern is not promoted: `floating/native.rs:184–186` commits before native layout/render, but no concrete accepted font/resource input establishing such a failure was supplied or executed. The malformed-image test specifically covers failure before replacement; it does not prove arbitrary later native-error rollback.
