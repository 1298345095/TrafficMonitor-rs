# Ticket 12 screenshot cleanup fix review

**PASS — original P3 finding resolved; no new findings in the narrow delta.**

Reviewed `ddcd59961410822efa8b5129fa51475471e53ffb..88899f841f11613cb1827bc947b41a3f0bf0a6a3`; verified the latter is a direct child of the former. Inspection used immutable Git source only.

`CaptureResources` immediately owns each successfully obtained screen DC, memory DC, and bitmap. Failed screen/memory/bitmap allocation, initial bitmap selection, and explicit restoration all return through its destructor. An invalid or `HGDI_ERROR` selection result is rejected before being stored as the borrowed previous object.

Cleanup restores the borrowed selection when necessary, destroys the owned memory DC, then deletes the owned bitmap and releases the screen DC. Destroying the DC first also removes its bitmap selection if the best-effort restoration fails. A successful explicit restoration clears `previous`, avoiding a second restoration. The previous object is never deleted. Successful capture explicitly drops the owner before propagating copy/read errors or performing file I/O. Thus all allocation/selection/error branches now have a resource-lifecycle owner, satisfying ADR 0005's resource-management responsibility.

No production API or `DisplayContent` change is included. The original optional Data Clumps suggestion remains nonblocking and outside this correction. The original Standards report is unchanged.

Supplied example check/strict Clippy/fmt/diff checks were not repeated. No runtime allocation-failure injection, UI, ETW, SCM, elevation, source, or Git mutation was performed. The evidence correctly limits this correction to source review and compile/static checks.
