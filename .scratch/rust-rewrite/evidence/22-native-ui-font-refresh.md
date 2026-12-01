# Native UI fonts and settings text refresh

After the closed fcb83ef icon window, the user reported intermittent number/text
flicker in the opened main/settings window and pixel-like fonts outside process
details. The clean baseline for this change is037305e. Prior service cleanup and
Restore19 remain complete. Current tests use private desktops and temporary data.

## Reproduction

`cargo test --test desktop_exit native_settings_ -- --nocapture --test-threads=1`
reaches actual SettingsControls creation/update_gpu and native control pixels.
Logs are external under
`E:/RIIR/TrafficMonitor-rs-notes/ticket22-native-ui-font-refresh-20261105/`.

- red-native-settings-run03.log: four native controls have WM_GETFONT0 and actual
  TEXTMETRIC pitch33 (no TrueType bit); first assertion fails on combo3501.
  The real read-only GPU status EDIT has20 disappearing-glyph samples out of2587.
- red-native-settings-minimal.log narrows the font check to one real control and
  retains the single status EDIT refresh loop. Both failures recur.
- With only the system-font fix, the font check passes, but text still disappears
  in136/2543 samples. red-changing-settings.log separately catches131/2648 missing
  samples while the actual snapshot value changes. These are independent issues.

The early fixture attempted to switch back/close an EDIT/IME desktop before all
native helpers finished; ERROR_BUSY was a fixture failure. The final loop uses
the existing hidden-child runner, with one private desktop per short-lived child.
Compile/setup failures are retained and excluded from product RED counts.

## Correction

Native controls were never assigned a UI font. The existing windows0.62.2 binding
already supplies the required capability. native_ui_font reads the system
NONCLIENTMETRICS message font at the dialog's creation DPI, assigns current
children, and attaches ownership to the root's NCDESTROY. Repeated application
reuses the same font. It centralizes the Win32 lifetime policy while keeping
custom skin/taskbar drawing and process-details font handling in their modules.
Settings/import/history/help/language/login/notification/network/skin/shortcut,
ranking/appearance/geolocation dialogs and the service panel call this adapter.

The GPU/disk/status read-only EDITs used SetWindowText on every observation.
They now use the existing native buffered-text adapter, including equality
suppression. The main selection EDIT is also buffered. The adapter preserves
native read-only rendering, colors and font while presenting one completed frame.
EDIT needs explicit background erasure into the buffer before WM_PRINTCLIENT;
the borrowed memory DC's state is saved/restored around native drawing.

A strengthened fixed-light-palette check caught a prototype that preserved dark
pixels by leaving an unpainted background. Native erasure corrects that result;
both glyph presence and readable background are required. Font release is checked
with GetObjectW returning0 descriptor bytes after parent destruction. An initial
GetObjectType==0 assertion was unsuitable: DeleteObject succeeded while that query
still reported the encoded font type. Temporary release instrumentation confirmed
the successful native call and was removed.

GetWindowSubclass introduced a loader failure in the isolated native test binary;
the adapter now uses the existing User32 window-property APIs for idempotence.
No new crate or common-control export is required. Context7 did not supply the
focused API documentation; official references were read directly:

- https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi
- https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-nonclientmetricsw

## Verification state

green-ui-consumers-final.log passes27 distinct tests across10 native UI targets:
desktop_exit16, details3, and8 other targets with1 each. Child-runner summaries
are included in those totals. New changed/unchanged status checks collect2729/
3020 samples with0 missing glyph frames and valid light backgrounds. Four real
controls have assigned TrueType fonts (pitch39); repeated apply preserves the
handle, and the destroyed parent's font descriptor is no longer readable.
Existing controller/details live/history raster checks also pass.

Production strict Clippy and fixture Clippy all/pedantic checks pass after a
branch-order style correction. The native fixture retains a preexisting unused
process-details test helper warning, outside this diff. Independent review and
actual fixed-ZIP visual observation are pending. No new ordinary-user product, installation or service window has
started. Ticket22 acceptance boxes/counts and ticket23 retain their prior state.

## Complete controller follow-up

Independent source review of f99fa5b returned Standards PASS0 and Spec P2: the
main controller creates six diagnostics/buttons/BuildID controls after WM_CREATE
has applied fonts. A new probe uses the existing complete-controller fixture
after its real ready marker and inspects all native text controls. Against f99,
red-late-controller-fonts.log catches55 controls with six defaults: IDs1002,
1003,1004,1300,45100 and0, each WM_GETFONT0/pitch33. This is a genuine production
creation-order failure, independent of the smaller SettingsControls fixture.

The controller now reapplies the cached font after its last control is created,
before ShowWindow. Native font querying is shared by the small/full probes.
green-full-controller-fonts-final.log passes all16 desktop tests and reports
55 controls/missing=[], changed2677 and unchanged2969 samples/0 missing glyphs,
valid light backgrounds and0 remaining font descriptor bytes after destruction.
The other11 consumer tests already passed; no distinct-test double counting.
clippy-complete-controller.log passes all/pedantic for production and desktop
fixture, retaining only the previously documented test-helper Rust warning.
Final source follow-up review and corrected-package observation remain pending.

## Frozen corrected package and UI-only operator

Final source ad62adf5bce66ffbcb72328b9d1f4e4f945ae6f1 received independent
Spec/Standards follow-up PASS0. The unchanged package pipeline completed once
with serialized target49/incremental1/jobs2. Static artifact follow-ups also both
PASS0. Source tree26054cf9b9a60184fae7347f39a81fc6c3b045db; BuildID
0.1.0-ad62adf5bce6-1793953036746. Later documentation commits keep this compiled
identity separate. Package root is
`E:/RIIR/TrafficMonitor-rs-notes/preview-static-package-ad62adf-20261106-run01`.
ZIP35,517,254 bytes/SHA
A71AD69E4B80EA11A6CB401E260EDBB811156EA3200D3CE6832DB77C8E968FEB;
receiptCD3028DE794F0F3C7C5336B0107AD8F6B475EED8B51CBDF1C005707967A8BB16.
Main642F57B0EC98365EABC7D527A99A5F8604D75D917E1D70E9A2E1A75EF172EAB0;
serviceF5E247CC42246EBF3C06A078356EE0FE3BCA28A14ADF9A89F2436F9F46520292.

Compiler root/release/BuildID,12 files across staging/ZIP/extraction, raw imports
with static CRT, role archives and both actual EXE/PDB GUID-age agree. Desktop
75DDBD23-CA7C-4DD6-823D-52AF9292D0E3/age1; service
E9B773D9-B776-4120-BE05-6C3E15079BF3/age1. README/source and license notice agree.
No product binary was run during these static checks.

Fresh UI-only packet
`E:/RIIR/TrafficMonitor-rs-notes/ticket22-ad62adf-ui-operator-20261106-run01`,
manifestB2B6A72F2586A3B77C257E5C3BCBB18E44D403ABF4D77EB5B2798635DE0DC1EB.
133 authored files copied from the closed C5D parent, without runtime leaves.
Only pins, adapter pins, CURRENT-CONTRACT, dispatcher and worker differ.
Dispatcher/worker parameter binding accepts baseline, held main and restoration;
service/fixture actions are rejected. The held supervisor waits normal main exit
then invokes the original After actor, and Restore uses that fresh after receipt
and the unchanged ordinary profile/identity/backup/restore checks. AST, five inert
defaults, rejected service/fixture controls and current12 package pins pass.

Proposed ordinary-permission observation is about1minute: main number/text
refresh and one or two settings windows, then tray Exit -> original exit/logs ->
AfterSHA -> ordinary Restore19. This scope has no UAC or collector/traffic work.
Preparation queried no native/profile/SCM state and launched no GUI. Actual fixed
ZIP visual result remains pending fresh user availability; prior cleanup closed.

## Actual ad62 UI observation and restoration — 2026-11-06

The user observed that main-window text no longer flickers and the font style is
normal, but main/settings text is blurry while process details remains clear.
The optional process collector service panel retains the underlying window's old
pixels, including after dragging. This UI observation therefore failed; the
earlier automated font/glyph checks did not cover these two symptoms.

The user exited through the tray. The original main handle exited0, with
user_exit/normal_exit and no after_error. After receipt
3542E38FAFCF357C2FC794D1675FBECA699A05021A5FFE763EEF0C2419DA0777
reports history_errors=[] and temporary_changes=[]. Original ordinary actor
Restore19 matched baseline presence/bytes/SHA; restored receipt
4839AD95D70BC5CB0F3E68B5E1A85BBFCE17FA98C01C02358BB3A9BBB3C7A254
records history_written=false and run_written=false. Final main/service/fixture0,
SCM1060, fixed image absent and Run absent. The UI-only window performed no UAC,
installation, service start, collection request or traffic. Cleanup is complete.

The closed operator packet contains154 frozen files plus its manifest. Runtime
evidence manifest in the external font-refresh directory has SHA256
18D465EF7758D64A3110056D7DFE21DC40F4FF42D72568435EF9E988AC8388AF.
The next change must reproduce background retention and compare actual native
DPI/font rendering before correction. Ticket22 remains pending.

## DPI and background correction

`cargo test --test desktop_exit native_ -- --nocapture --test-threads=1`
now includes two real complete-controller probes. The first compile attempt had
a fixture COLORREF/u32 mismatch; red-dialog-background-dpi-run02.log is the
executed product RED: controller and service awareness0/DPI96, details awareness2/
DPI144; native service erasure returns0 and preserves seeded colorE127B3 instead
of the expected system window backgroundFFFFFF. Both tests fail independently.

The service class now supplies the system COLOR_WINDOW brush. The isolated
green-service-background.log reports erasure1 andFFFFFF. DPI-aware creation is
scoped to the native dialogs/controls that used fixed96-DPI coordinates. The
native_ui_dpi adapter enters PMv2 only while creating those HWNDs, converts their
coordinates, restores its caller's context and handles subsequent DPI notices.
It keeps native combo dropdown extents and refreshes fonts before repainting.
Existing independent skin/taskbar/details/ranking/appearance renderers retain
their own creation/layout paths. History's resizable layout converts native
geometry to logical coordinates before calculating its layout, then scales the
result back to physical pixels.

The existing windows0.62.2 binding supplies the native DPI/context/geometry APIs.
No extra crate is needed for this Win32-specific policy. GDI enhanced scaling was
evaluated but rejected here: Microsoft's documentation describes an intermediate
integral-scale render and downsampling at150%, with remaining fuzziness, while
PMv2 renders at the monitor's actual DPI. Official references:

- https://learn.microsoft.com/en-us/windows/win32/hidpi/high-dpi-desktop-application-development-on-windows
- https://learn.microsoft.com/en-us/windows/win32/hidpi/dpi-awareness-context
- https://blogs.windows.com/windowsdeveloper/2017/05/19/improving-high-dpi-experience-gdi-based-desktop-apps/

green-dpi-consumers.log passes119 library tests and29 distinct native consumer
tests across10 UI targets, including18 desktop tests. Existing complete-controller
glyph/unchanged-frame regressions pass. The DPI probe reports all three windows
awareness2/DPI144. Synthetic144→192→144 native notifications verify child geometry,
font heights-18→-24→-18, retained combo dropdowns and released replaced fonts.
These notifications exercise the transition path on a single display; they are
separate from an actual monitor move. The added real-history layout assertion
also passes (probe-history-dpi-layout.log). Strict lint and independent source
review precede the next formal ZIP. A new ordinary-user visual observation is
still required for perceived sharpness/background behavior.

### Fractional-DPI review follow-up

Review of67557e0 found no Standards violations. Spec initially passed, then both
reviewers confirmed a P2: scaling the previous rounded physical rectangle causes
drift over fractional DPI transitions. The strengthened actual service HWND test
fails in red-fractional-dpi-roundtrip.log: the30-logical-pixel Save button returns
to144DPI with height46 instead of45 after96→120→144. The prior divisible
144→192→144 probe missed this behavior.

The adapter now retains each fixed child's original logical bounds through that
child's NCDESTROY and calculates every DPI layout from those bounds. This also
retains the declared combo dropdown height without sampling its closed native
rectangle. Child movement defers repaint until geometry and fonts are ready.
History retains its own resize-driven layout after the suggested root rectangle
is applied. The complete controller18 and history1 tests pass again in
green-fractional-dpi-controller.log, including the newly red-capable fractional
round trip. Final source follow-up and remaining consumers are checked before
packaging; the original67557 review result/P2 remain historical evidence.

Follow-up3ecd9f3 received independent Spec PASS0 and Standards PASS0, closing P2.
Their portability suggestion was applied: the regression explicitly visits144
after120 before returning to the display's initial DPI, so96-DPI runners also
exercise the failing96→120→144 sequence. green-portable-dpi-roundtrip.log passes.
The remaining10 native consumer tests pass in green-other-consumers-final.log;
the prior19 controller/history and these10 account for29 distinct UI tests.
clippy-final02.log passes all/pedantic for production and changed fixtures, with
the known unused test helper warning; clippy-production-final.log passes strict
production warnings. This last follow-up changes only the regression sequence
and this evidence. Actual ZIP perception remains pending.
