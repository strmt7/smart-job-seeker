# Independent scoring for whole saved-form journeys

20 November 2026 · [Corpus contract](../FORM_EVALUATION.md) · [Stable release execution plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

The earlier corpus gate graded exact field values and could check a declared
terminal identifier. The new gate reads the actual saved-form report. It checks
the ordered views, native controls and terminal URL identity against frozen
expectations. It then checks native final rows, scoped visual confirmation and
the retained bytes of each selected PDF. A manual outcome can also pass when
the recorded reason and observed barrier match the case.

The owned-model qualifier binds the archive manifest and fictional profile
before launch, stages input without the case annotations, and scores the
observed result after the runtime exits. The previous corpus versions keep
their original interpretation. The current scope is local saved-form
rehearsal.

## Frozen cases

Each case used independently authored content and a read-only native inventory
before inference. The original field-lab and sign-in cases were frozen in
corpus revision 2, SHA-256
`a3941b5b6150d05a7882b0af3fc7a6eca0aa8434192ee4dc83ed3fbdfde8b87b`.
Revision 3 retained both and added the materials-first museum layout,
SHA-256 `1c96b298b069f5c61f8dc67fb92f79fa4a025e750e1c54290c84a53dfceb02d9`.
All inputs and native proof are private under
`target/independent-journeys-1a379e97/` and the respective owned qualification
folders.

The contact-first field-lab case reached the review screen with three correct
entries and its optional portfolio field untouched. The review displayed both
filenames and the correct email. It had no retained file contents available
for verification at that screen, so the two attachments remained
`attachment_content_unverified` and the whole journey stayed unqualified.
The original report is under
`target/private-rehearsal-qualification-t_m2id44/`. A separate replay of the
scorer against the unchanged native result identifies missing attachment
content proof. The original expected outcome and result remain intact.

The sign-in case stopped at the native password barrier with zero entries.
Its ordered view and barrier satisfied the declared manual outcome. The
runtime issued zero image requests in this case. The report is under
`target/private-rehearsal-qualification-yzxa2z62/`.

The museum case selected both PDFs before the contact step. It advanced across
two archived document changes and reached the expected review page. The native
review matched the email and both file rows. The browser read the two PDF
digests from browser-local links at final review and confirmed that they matched
the independently expected documents. The result contains three verified
final rows and two retained files. All 46 recorded source digests match the
current implementation. The native result SHA-256 is
`b7aecba016c3e8c91b6946a3da59d5ae90f077f9f42530205ef12fc466d2e2bc` under
`target/private-rehearsal-qualification-mf71fbq6/`.

## Outcomes and resources

| Declared case | Verified field values | Independent terminal result | Seconds | Minimum sampled available RAM bytes |
| --- | ---: | --- | ---: | ---: |
| Contact first, filenames at review | 3 of 3 | Pending attachment review | 298.266 | 20,947,456,000 |
| Sign-in required | 0 eligible | Expected manual stop | 34.875 | 22,583,607,296 |
| Materials first, review exposes both local PDFs | 3 of 3 | Three final rows and both PDF digests verified | 332.848 | 21,632,471,040 |

One of the two declared final-review cases completed independently. The one
expected manual stop passed its own gate. There were zero false-ready outcomes
and zero entries for the three controls with withheld answers. These counts
cover three fictional layouts on their first measurements. The larger
held-out panel, representative live discovery and employer server validation
remain open.

The owned Qwen 3.8 27B runs used Ollama 0.40.16 with a 16,384-token context.
All 42 image requests across the two entry cases reached a natural stop.
Ten `xhigh` requests recorded separate thinking. Peak observed job commit
across the three runs was 14,485,762,048 bytes. All three owned runtime
processes exited and their listeners were absent. The isolated replay
reported zero blocked requests, non-read replies, unobserved transports and
external delivery in the three runs.

The focused scorer and launcher checks passed 36 tests. They retain legacy
semantics and reject skipped sections, stale view references, changed images,
modified terminal text and unverified attachment contents.

Four alterations of an in-memory copy of the successful native report
preserved all field credit but withheld whole-journey credit. The changes
were a different final email, a different PDF digest under the same filename,
an unexpected terminal document, and a skipped section. The original native
result remained unchanged.

The Windows workspace passed 1,496 tests with 642 opt-in cases ignored.
Warnings-denied Clippy, formatting and the Windows debug build passed.
The closing host audit observed no matching processes, resident models,
services, tasks, startup entries, browser profiles or AppContainer mappings.
It recorded 39,480,705,024 available RAM bytes. Windows showed 20 temporary
rule creations with 20 matching removals and zero matching firewall
notification events.
