# Ticket 38 — Narrow Standards closure

**PASS — no new actionable Standards or FFI findings.**

Reviewed only `29fe8a4667437c35314453808bd238df5a1fa32e..794318a9816535313649d27d4f7763ad89ded376` (seven files). The original Standards/FFI report remains unchanged.

`ProcessDetailsModel::replace_activity` replaces the authoritative activity Arc while retaining only locally confirmed exit keys present in the incoming retained members. `mark_exited` updates the separate presentation set; traffic accumulation and collector ownership remain unchanged. The desktop releases its mutable model borrow before refreshing the window. The added regression covers replacement, final-interval totals, collector independence, PID reuse, and removal of orphan exit keys.

The action feedback dirty flag covers initialization and both mutation paths, so ordinary refreshes no longer reset the EDIT selection. The controlled window test checks selection retention. The native fixture is explicitly ignored during ordinary harness discovery and launched with `--ignored`, preserving its ready/EOF check. DPI tests now include control 2807, its font, containment, readable height, and ordering between buttons and list without pinning the obsolete top coordinate.

No new native API boundary, service permission, or speculative abstraction was introduced. Review used the same documented standards and Fowler baseline as the initial pass.

Code inspection only; no build, test, native/Shell/UI execution, service query, or process operation. The pending final gate is not claimed to have passed.
