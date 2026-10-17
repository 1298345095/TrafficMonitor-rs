# Ticket 14 SCM-delay fix: Spec review

Immutable candidate `2114c6e5d4d49f9f3b57d6066f2780f16f01cabb`; fixed base `f1c349cf6a19ca04bed1e2020d87ae757f72d20a`. Reviewed the exact three-dot diff, `5cb1eea` plus convergence merge, ticket/spec/recovery contract, diagnosis, and preserved private one/two-client red logs.

**No actionable Spec findings or scope creep established. The source correction addresses the identified ordinary-client bypass of SCM's failure delay.**

Ticket 14:23 requires “恢复尝试不会阻塞 UI 或形成持续快速重启”; spec:39 assigns abnormal-exit recovery to the configured recovery mechanism. `src/service/installation.rs:143-166` now preserves a stopped lifetime's native Win32/service-specific failure codes. The production controller uses that exact query (`controller.rs:108-114`) and its failed-stop branch (`:402-419`) clears live rates and waits without calling the ordinary Start closure. This global status also covers a newly opened controller during the delay; no local timer or ever-running latch can permit a second client to bypass SCM.

Clean stopped code 0 and never-started 1077 retain requested ordinary activation. The existing explicit user Start still calls the verified service-management path. Stop/uninstall accept both stopped variants, and Update preserves its prior stopped-versus-running transaction decision (`installation.rs:286-306`, `:516-547`). The change leaves selection epochs, accepted-sequence/retired-session fences, worker-owned retained summaries, and terminal shutdown intact. Failed-stop publication invalidates current rates without erasing confirmed retained totals.

The added tests reach the actual worker with private real pipes: one/two existing clients, a late new client, resumption when the query becomes Running without client Start, and false→true collection activation after a clean stop. Native fixtures distinguish 0/1077 from 1067 and service-specific 1066/42. The archived red logs show the original one/two ordinary Start calls; I did not rerun tests, and current post-merge gates were still being coordinated separately.

The frozen-33 machine run remains a timing failure. These isolated seams do not establish that the corrected installed service honors 2/10/60 seconds, nor exclude an independent SCM-side cause of the observed fast restart. Fresh frozen-artifact machine reacceptance remains required; ticket 14 stays in progress. No source/git writes, builds, tests, UI, SCM, ETW or other runtime actions were performed in this review.
