# Ticket 38 Properties — independent Spec review

Base: `9e658859adfa7cc097286035beaa9a583aae7888`
Candidate / reviewed HEAD: `fc49b2301f2be5d77e7550b94c6a0b2492d1ae11`
Commit: `fc49b23 fix: bind process file properties to owned absolute PIDL`
Diff: `git diff 9e658859adfa7cc097286035beaa9a583aae7888...fc49b2301f2be5d77e7550b94c6a0b2492d1ae11`

**Spec: PASS; 0 findings.** Read AGENTS.md, GLOSSARY.md, ADRs 0003/0005/0007, the original six ACs, all three changed files, controlled tests/logs, and frozen bcc source/raw events/user witnesses. Did not read the parallel Standards report.

Properties binds the selected file using an owned absolute PIDL and null lpFile. Parse failures retain Windows feedback; preflight, ordinary permissions, messages/localization, worker/STA and termination remain intact. PIDL destruction precedes COM teardown. The callback intercepts the real builder; RED fails at missing PIDL, GREEN checks canonical path, volume/file identity and Desktop/null negative controls. This establishes target binding, not visible property success.

The bcc control matches production's target expression, mask, verb, owner, show mode and STA lifetime. Raw events/user witnesses support correct Locate, exact baseline Desktop failure and correct control EXE Properties. Evidence correctly limits this to one ordered session, without claiming universal lpFile invalidity or excluding cache/order effects.

Original AC mapping: AC1/3 retain explicit member/consent and same-handle birth checks; AC2 has visible Locate/Properties and missing/deleted-file feedback; AC4 has ordinary-permission owned-child success and controlled denial display/logging without service privileges; AC5 covers UI/history/final-interval, cancellation, prior exit and denial; AC6 combines controlled Shell actions with previously passed owned-child native termination/private-window tests. Preserved logs record those older behavior tests passing. Original ACs do not require repeating Cancel/End in this new GUI run; no such repetition is claimed. Evidence supports root's closure audit after integration; this report changes no ticket state.

Limits: only static reads/read-only Git were performed; no tests/native/UI/Shell verbs/service/process experiments, full-suite rerun or independent raw-file rehashing. Old results are not presented as new. No repository file was modified.
