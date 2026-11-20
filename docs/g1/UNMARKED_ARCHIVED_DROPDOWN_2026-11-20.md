# Delayed dropdowns without a loading marker

20 November 2026 · Implementation `3a90312c43a47124fc447f11eec1a634099490d7`

The frozen fictional form loads its city options from a saved JSON response
after the country changes. It updates the original city control after 2.8
seconds. This variant has neither an explicit busy state nor a visible loading
notice. The previous driver stopped on the unchanged schema. The archive
manifest SHA-256 is
`d01ba136ac8cd37c629516afa42425fa7c1c3e005d676d28999cf6d2634d4e4f`.
The native before, after and Qwen runs used byte-identical archived data.

Immediately before choice entry, the replay driver takes a cursor into the
broker's bounded read receipts. For a previously empty required dropdown in
the active document, a fresh matching-frame archived Fetch/XHR response can
keep observation open under the existing browser load deadline. The broker
records completion when Chromium acknowledges its fulfilled request. The
driver also requires an actual option refresh in a fresh form inspection.
The existing native control, retained values, mapping and visual checks then
govern whether the form can continue. [Code](../../crates/waypoint_browser/src/captured_frame.rs) · [Playwright network reference](https://playwright.dev/docs/network)

## Native replay

The final native test saw one successful catalog fetch. Its independent resource
observation matched the broker receipt bound to the active frame, URL, 200
status and archived body digest. The same city control acquired the new
options. The old plan and retired option were refused. Final review showed
the correct country, city and two scoped employment start dates, with the
optional portfolio field untouched. The replay closed after three served
responses with zero blocked requests or non-read replies.

The negative matrix used an omitted response, a successful response with an
unfinished marked update, and a successful response with an unfinished
unmarked update. All three stopped for review and closed. The missing catalog
produced one blocked request. Each of the other two served the catalog but
reached the deadline without a verified refresh. The earlier marked success
also passed. The focused native evidence and baseline are under
`target/implicit-choice-loading-4a6ac689/`.

## Managed local model

The owned run used Qwen 3.8 27B `ud-q3_k_xl` under Ollama 0.40.16 with a
16,384-token context. The app replanned once after the archived response,
verified all four filled fields and matched all four rows at final review
with fresh native revalidation. The summary had zero extra rows. Its
review image was byte-identical to the independent native review.

All 21 native image requests returned with a natural stop. Eight used
`xhigh` and returned separate thinking. The run took 477.395 seconds under a
15 GiB outer job limit. Its observed job commit peaked at 14,468,874,240 bytes,
available host RAM reached a sampled minimum of 17,227,730,944 bytes, and the
runtime reported 13,770,308,974 VRAM bytes and zero CPU model bytes. The owned
runtime exited and its private port had no listener. All 44 checked source
digests match. The offline replay recorded zero refusals, non-read replies,
unreplayed transports or external delivery. Native result SHA-256 is
`7a98ac2ca1d1a2e58868088525b218431c89fb00543c32fab097c76ed51377f5`
under `target/private-rehearsal-qualification-0zim1owp/`.

## Integration and lifecycle

The Windows workspace passed 1,496 tests with 642 opt-in cases ignored.
Warnings-denied Clippy, formatting, the debug build and 88 replay tests
passed. The isolated checks left no rehearsal profile or AppContainer
mapping. Windows recorded fourteen temporary rehearsal rule creations and
fourteen matching removals. The only two event 2099 records in the observed
interval named an unrelated firewall service. The closing host check found
no model residency, associated service, task or startup entry. Its matching
shell was the inspection's transient command and had exited on recheck.

This case covers one delayed archived option refresh. Delayed application
states without observable read or DOM evidence, multiple related pending
controls, and live employer server behavior still need qualification.
