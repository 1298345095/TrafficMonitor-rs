# Ticket 44 font-lifetime closure review

**PASS — the preserved P3 is resolved at both sites. No new finding within this narrow closure scope.**

Reviewed candidate `aff675a641f7b9aba90d199044584dc95bb740fe`, including fix `3157334d2fd0dbcae0f772c1ba2aa08ced24b6a6`, against the original `ranking44-standards-review.md` finding on `17a2dbe7e41cb4bebc4fb13806b14e9e7f3a6676`.

Both popup `State::layout` and `OptionsState::layout` now complete all fallible child lookups/placements and top-level placement before sending a replacement font to any control. Early failure therefore drops an unpublished replacement while the old owned font remains active.

After successful placement, each path moves the replacement into `self.font` before publication. The previous Font owner stays in a local variable until all synchronous WM_SETFONT messages complete, then drops. No fallible operation remains between the first control update and completion. This restores the claimed control/font lifetime relationship and ADR 0005's resource-lifecycle requirement.

The preserved native regression removes a late Close control, sends WM_DPICHANGED, and checks that an earlier control retains its original font and that GetObjectW still recognizes the live handle. It covers both popup and options. The recorded red fails on premature publication; the recorded green passes. I inspected the logs and native seam but did not rerun them.

The original P3 report is unchanged. This is a source-level closure review only: no builds, UI/input, native execution, SCM, or live desktop actions were performed, and no new actual DPI-transition claim is made. Other ticket 44 interaction changes and ticket 26 concerns remain outside this narrow closure result.
