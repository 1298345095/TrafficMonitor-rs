# Application messages

`zh-CN.json` and `en-US.json` use rust-i18n's version 1 JSON format. The pinned
rust-i18n 4.2.4 crate (MIT) compiles them into the library; release ZIPs do not
need separate language files or runtime resource loading.

Message IDs such as `ui.taskbar_transparent_background` are permanent identifiers.
Edit translations without renaming their IDs. The initial IDs were assigned once
during migration; builds do not regenerate IDs from Chinese or English wording.
The initial translations retain the previous catalog's reference provenance:
TrafficMonitor `930f17533d6098989ebad62f210aa97d75ef174b` and ProcessNetMonitor
`45e192bad3ee275c5986f3a3194b2a8230a226a8`.

The native presentation API still accepts an ordered argument slice, bridged to
rust-i18n variables `%{arg0}`, `%{arg1}`, etc. The crate performs substitution.
Values such as paths, process names, provider errors and skin labels are inserted
verbatim, without recursive expansion. Literal braces no longer need escaping.

`build.rs` rejects invalid resources, missing IDs, empty values and different
argument sets between languages. Integration tests check source IDs and the
actual compiled rust-i18n backend. Add each message to both locales.

Language settings and retained import receipts keep their existing file formats.
The immutable startup language is passed explicitly to rust-i18n; saving a new
choice takes effect after restarting. Only `localization::legacy_status` accepts
canonical Chinese statuses from old import receipts. New UI code uses IDs through
`localization::text`, `lookup`, or `format`.

Some import messages therefore have no literal ID references in source. Keep
their Chinese text and translations when pruning unused messages.
`tests/fixtures/legacy-import-statuses.json` freezes known import phrases and
their English translations; the localization tests check the compiled backend.
