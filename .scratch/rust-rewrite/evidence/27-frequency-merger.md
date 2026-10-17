# Ticket 27 quiet-observation merge — 2026-10-17

Final `adc626dc66ca1254f9e2254043fd2fdf9377d8c8` merged without conflicts as
`6240131733b20b680750ed2ffbb0bb4e67555173`, preserving exact root `5b92d586`.
The complete merge tree equals the author handoff. The only code delta is one
diagnostic println in the existing ordinary frequency test, frozen at `c2cab0d`;
product code, assertion and Cargo.lock are unchanged. The frozen test-source and
lock hashes match the preparation receipt.

The [qualified raw record](27-frequency/quiet-c2cab0d/qualification.md) preserves
the original narrow no-run build and single exact-test execution. Five raw
copies were independently checked against canonical SHA-256/size and committed
raw blob bytes. No raw time, value or result was rewritten. The receipt's
pre-execution actual_executed=false remains distinct from the later execution.

The ordinary read was valid at 3.1257605752386644 GHz with Exit0, but all five
CPU observations exceeded the predeclared ≤10% idle criterion (13.4701–23.1757%).
This is **not idle acceptance**. Provider-derived timestamp_utc values disagree
with the external UTC envelope and remain unverified as UTC sample times;
separate intervals cannot support point-by-point Rust/reference equality.

Ticket27 remains in-progress, its remaining box stays unchecked, total stays
23 / 48. The user's latest instruction governs: await notification when their
computer use/load ends; do not autonomously probe for another quiet window.
The merger performed no build, test, counter/native query, quiet probe, added
load or UI action; only source/raw identity and metadata whitespace were checked.
