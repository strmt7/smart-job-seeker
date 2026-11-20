# Embedded review evidence and local model effort

## Document identity

A saved application can move between documents inside the same iframe while
the surrounding page keeps its URL. Each saved view now binds to the document
that supplied the controls or review. The driver checks the bound frame owner,
loader and frame inventory again after capturing the image and reading the
review. If the scope changes, the app retains the capture for manual review.
The independent grader requires the archived response receipt when successive
sections or the terminal review identify different URLs.
[HTML iframe specification](https://html.spec.whatwg.org/dev/iframe-embed-object.html#the-iframe-element)

The matched replay used archive
`951e0177dfa79642fce700c6d9d2578266694fcf0ef575745a3dafa1793a047f`.
At `73d20a22`, all three recorded views identified the shell. The same
archive now records the application, questions and review documents in order.
Both runs reached two matching native answer rows. Earlier view bindings are
refused after a document change. An existing negative case still stops when
an iframe owner is replaced, even when its replacement loads the expected URL.

| Windows headless replay | Observed result |
| --- | --- |
| Nested frame | Three document identities, two archived transitions and two review rows |
| Separately captured frame | Three document identities, two archived transitions and two review rows |
| Top-level form | Three document identities, two archived transitions and two review rows |
| Replaced owner | Stopped at `document_changed` |

Each replay closed its browser and recorded zero blocked requests, archived
non-read replies, unmanaged child sessions and unreplayed transports. The
replay receipts record no external delivery. The nested review image shows
both expected answer rows. Thirty-eight independent grader tests passed.
Regrading five unchanged reports preserved two complete reviews, one
qualified manual stop and two unqualified outcomes.

## New held-out family

A separately authored fictional residency form places two editable documents
and a summary inside a persistent same-origin iframe. The oracle declares
five supported contact answers, one optional reference to leave blank, and
five expected review rows. It was frozen before model use at
`fce48662e52205342c7461c2aa578c3bb5c47780e0284dc2ff7a47376b91ed9f`.
Its archive digest is
`120a8dce328dea0d4cd9c0a877cfe8230759f54df94d829199185fb25b4e359e`.

The app's read-only capture recorded the first three fields, their stable
frame ownership and the child document URL. Direct inspection of the second
and terminal documents verified three further field descriptions and a
review with zero editable controls. All three image digests matched their
receipts. The held-out score awaits a model-driven journey, including the
embedded transition and final readback.

## Thinking controls

The default Qwen 3.8 27B build reports `xhigh` as its highest level. The
adapters select `max` above `xhigh` when both are advertised. They refuse
contradictory metadata and multiple named levels whose order is unknown.
Models with a boolean-only thinking control use its enabled value.
[Default Qwen measurements](RANKED_COMPLETED_HISTORY_2026-11-20.md)

The 11-case model evaluation runner now takes its context, sampling and
maximum-effort setting from the same generation policy as the app. A
mocked native runtime verified all 11 requests at `xhigh` and all 11 at
`max`, including reasoning budgets, context sizes and recorded thinking
presence. Unordered metadata produced zero generation requests. The
historical reasoning-disabled benchmark receipt remains available under
its original configuration.
[Historical benchmark](LOCAL_MODEL_EVALUATION_2026-10-29.md)

The full held-out model journey was deferred while the host GPU was in use.
Private native results, screenshots, frozen truth and validation logs are
retained in `target/embedded-proof-73d20a22/`.

The final Windows workspace passed 1,501 tests with 643 opt-in tests
excluded. Warnings-denied Clippy, formatting and the debug build passed.
The closing host snapshot measured 30,480,187,392 bytes of available RAM and
zero matching processes, isolated browser mappings, background registrations
or resident models. Zero of 38 new Windows firewall records matched a prompt
for the browser or model tooling.
