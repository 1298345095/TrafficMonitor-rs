# 44 final acceptance — 2026-10-17

Ticket 44 is accepted from the combined public/private regressions, valid v2
actual checks and the separately authorized v3 edge-only actual result. The
coordinator independently read v3's raw report and both PNGs: the native tooltip
text and the ranking popup/footer are complete and readable. No additional live
action, rebuild or duplicate test suite followed this acceptance.

## Six acceptance criteria

| Ticket criterion | Implementation and evidence | Accepted boundary |
| --- | --- | --- |
| Optional transparent taskbar entry and width, independent of visible process items | Public settings/formatting and native taskbar fixture; private Options saves 246 and rejects 501. Actual v2 uses CPU/memory rows only and a 120-logical-pixel entry measured as 180 physical pixels at 144 DPI. | The entry is hit-testable, has no metric text and works without selected process rows. |
| Floating hover, taskbar click, keep/hide | `tests/ranking_interactions.rs` covers 400-ms hover, 300-ms leave grace, pin/menu/disable transitions. Actual v2 raw fields record pre-delay hidden, floating/transparent hover, popup traversal, grace/expiry, click-to-pin across leave and second-click unpin/hide. | Public decisions and actual owned-window input agree; observation adds no collector or collection lease. |
| Native tooltip coexistence, avoidance and applicable switches | Public avoidance checks cover the 32-scaled-pixel approach freeze and 500-ms clearance. Host import tests cover separate taskbar/floating tooltip switches; production-native private test covers measured text lifetime, work-area containment and cleanup. V3's owner-qualified visible tooltip and popup have disjoint, fully contained physical bounds; root independently accepted both captures. | V2's clipped tooltip is retained as failed full-tooltip acceptance. Only v3 establishes the corrected actual edge result. |
| Right-click/leave close behavior, no input theft or repeated reopening | Public menu suppression and leave transitions; private native `WS_EX_NOACTIVATE` and caller-context checks. Actual v2 records popup dismissal, owned native context-menu observation/cancellation and subsequent normal cleanup. | Popup remains nonactivating; explicit Options uses normal product activation. No external focus/topmost override was used. |
| Fixed width, long names, theme and DPI readability; existing ranking/data states | Private native test feeds eight long-named processes and verifies unchanged popup bounds; ranking tests retain ordering, current-zero/interruption and identity rules. Private light/dark pixel checks and synthetic 144/96 DPI-message layouts restore an unaware caller. The exact 1920×1040 work area at 192 DPI has a public regression, with native small-work-area footer containment. Actual v2 Light→Dark Options/save and current-144 popup/footer checks remain valid; v3 shows complete disabled-service text/footer. | System/dark/light selection follows the pinned/native theme contract. Actual theme verification changes the application's own preference, not OS theme. Cross-DPI evidence is private geometry/messages, not a real OS scaling or monitor transition. |
| Save/apply retained settings; entries, edges, coexistence, theme and hide | Public exact legacy-options conversion and host import/promotion tests cover fresh import, old retained receipt, newer-choice protection and receipt failure/retry. Native Options round-trip plus actual v2 saved dark/width/tooltip preferences cover persistence. Actual v2 entry/placement/theme/hide and v3 corrected edge coexistence complete the runtime mapping. | Host `TransparentArea` and documented tooltip settings are actually applied. ProcessNetMonitor JSON conversion is ready for ticket 20; no plugin-20 receipt, actual plugin import or unknown-key interpretation is claimed. |

The current all-target source gate is **224 passed, 0 failed, 2 existing
intentional ignored probes**, strict Clippy/fmt/diff checks passing. Both edge
reviews have zero findings at `41fef0ac`; original size/font review corrections
and their closures remain in the earlier evidence. Test names and pinned-source
citations are detailed in [verification](../44-ranking-interactions-verification.md)
and [edge correction](tip-edge-fix.md).

## Actual v3 identity and result

The authorized helper ran **once**, after verifying all frozen hashes and that
the independent store did not exist. It performed pointer hover only, with a
30-second input deadline. Source was
`83ef46316c4ae0f53d8fc9aca0afe983fff7bde2`; production/examples/tests/build inputs
equal reviewed `41fef0ac0caad6e3b711151aa39bf918e75d03d7`. Evidence-only closeout
first fast-forwarded exact integration `6c2c58b` without production changes.

| Frozen input | SHA-256 |
| --- | --- |
| `ranking_acceptance.exe` | `485FBBC08186FFDB263E78FD3A00B93A8EF5BC2A294C06D1DEC1ECAC4CB261B5` |
| `ticket44-edge-v3.ps1` | `EAA5D290A6DB1C9DE36604A97DF6369CE62BB574F401EE006BCF69CDA0769186` |
| `ticket44-native-v3.cs` | `4D41C6DEA3AB769EE6C33422DD567216A06925628E74ABC16B2DBD3BB94FC8E3` |

At actual **144 DPI**, PID **11260** observed point `(2103,1570)` and anchor work
area `(0,0)–(2560,1540)`. The complete tooltip was
`(2119,1484)–(2539,1536)`; the ranking popup moved aside to
`(1126,604)–(2101,1534)`. Both passed full work-area/physical-monitor containment,
owner/visibility and five owned interior-point checks before copying pixels.
The rectangles are disjoint. The two independently reviewed PNGs show complete
tooltip text and ranking/footer controls.

Input elapsed **2.0678729 seconds**, total **2.1060454 seconds**. Pointer and
helper-thread DPI context restored before the bounded normal-exit wait. Exit was
**0**, transparent child and native tooltip were removed, and a subsequent
read-only process lookup confirmed PID 11260 absent. The exclusive desktop slot
was released immediately. No clicks, menu/theme changes, source edit, retry,
service/ETW/UAC, system DPI, foreground/topmost, login/Run, Explorer or network
configuration operation occurred in v3.

Unmodified copied raw records are in [actual-v3-83ef463](actual-v3-83ef463/identity.json):
[report](actual-v3-83ef463/report.json),
[native tooltip](actual-v3-83ef463/edge-native-tooltip.png),
[ranking popup](actual-v3-83ef463/edge-ranking-popup.png),
[execution log](actual-v3-83ef463/execution.log) and
[pre-execution receipt](actual-v3-83ef463/ready.json). The receipt intentionally
retains its preparation-time `actual_executed: false`; the report and identity
record establish the later run. SHA-256 equality was checked for every copy.
Canonical originals remain in `E:/RIIR/TrafficMonitor-rs-notes/ticket44-v3-edge-store`
and `E:/RIIR/TrafficMonitor-rs-notes/ticket44-v3-edge-attempt.log`.

The failed first attempt and [v2 raw qualification](actual-v2-9e4652b/qualification.md)
remain unchanged. Their source identities are not relabeled as v3. No real
OS DPI transition, physical multi-monitor traversal, live positive Top-5/ETW
collection or successful basic metric sampling is asserted by these UI fixtures.
Those broader runtime obligations remain with their own tickets; they do not
alter the accepted interaction/layout/settings scope of ticket 44.

## Dedicated evidence closeout merge

The dedicated merger accepted this six-item mapping and inspected the retained
v3 report and both PNGs. All five raw copies match their canonical external
SHA-256 values and the exact committed blob bytes; the pre-execution ready
receipt stays unchanged. Old `17a2dbe` and clipped-v2 raw/qualification trees
were verified unchanged.

Docs/evidence closeout `b4e9b1f47056443e6f7f857b98663b3fcf6a8005` merged without
conflicts as `8cad112f61a5c8e3910b907d1d1958c317f7bfe6`, preserving exact
03/11 tooling root `4421e6d`. There is no source/example/script/manifest/build
delta from that root; the reviewed ranking source and frozen v3 executable
identity are not relabeled. No rebuild, test suite or live/native action was
performed for this documentation-only merge.

The 48-ticket dependency graph was checked: only ticket44 changes to resolved,
total **23 / 48**; active tickets are **03 / 10 / 11 / 14 / 15 / 27**. No pending
unclaimed ticket is newly unblocked. The first-preview, seven-day and final
acceptance milestones remain incomplete.
