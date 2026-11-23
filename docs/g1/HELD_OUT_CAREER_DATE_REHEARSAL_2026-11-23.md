# Employment dates across saved forms

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

One fictional archived application asked for two completed jobs in order. The
editable pages exposed different embedded forms. Each had a job title and a
grouped end date. The first asked for a numeric year and an optional numeric
month. The second used a numeric year and a native month dropdown. The last
page listed the answers under the two jobs. This follows published patterns for
grouped controls, separate date parts and repeated records. [W3C grouping guidance](https://www.w3.org/WAI/tutorials/forms/grouping/) · [GOV.UK date input](https://design-system.service.gov.uk/components/date-input/) · [DWP repeated entries](https://design-system.dwp.gov.uk/patterns/add-another-thing/how-it-works)

The earlier job ended in June. The later one began in July of that year and
its saved end date gave only the year. This establishes the order and leaves
the later end month unknown. A third, ongoing job was ineligible. Before
running the model, isolated browser inspections verified both three-control
inventories and the read-only destination. The independent schema 6 answer
key and production-staged candidate were frozen separately. A first staging
attempt stopped at the candidate byte check because the hand-authored file
used an old schema and Windows line endings. Its receipt was retained. The
corrected input preserved all candidate facts and expected outcomes.

## Held-out baseline

The managed llama.cpp profile at `a1c3b896` ran Qwen 3.8 27B with 65,536
effective context tokens and `xhigh` effort. The history classifier
identified the most recent completed job and requested the correct title,
end year and end-month source components. The checked source could provide
the title and year. The month was withheld. The independent answer-check
request exceeded the transport's fixed 600-second completion limit. The
workflow still had time available, but stopped at the first page with
`required_fields_unverified`.

| Held-out result | Observed |
| --- | ---: |
| Scored journeys | 1 |
| Verified answers | 0 of 5 |
| Unknown fields entered | 0 of 1 |
| Verified final reviews | 0 of 1 |
| False-ready results | 0 |
| Verified native completions | 2 |
| Elapsed time including startup and cleanup | 842.274 s |
| Minimum sampled available system RAM | 6.81 GiB |
| Peak Windows Job commit | 16.88 GiB |

The engine reported that it stopped and its session closed. The controller
recorded zero application deliveries in the isolated replay.

## Repairs

The native rehearsal now gives its transport the validated rehearsal duration.
The existing absolute workflow deadline and resource guards continue to
apply while waiting for each response. The runtime receipt records the
transport budget used. The pinned server's timeout is a read/write setting.
[Pinned llama.cpp server documentation](https://github.com/ggml-org/llama.cpp/blob/b12631/tools/server/README.md)

A checked numeric month can now resolve to a unique visible choice using the
existing ICU4X Gregorian data. Duplicate matching choices and missing
components produce no proposed answer. The browser retains the selected option's label,
index and backing value and checks that they remain stable through readback.
The independent grader can require both the visible label and backing value.
The frozen fixture's second form records the visible label `June` separately
from the option's backing value `06`. [HTML option semantics](https://html.spec.whatwg.org/dev/form-elements.html#the-option-element) · [Evaluation format](../FORM_EVALUATION.md)

## First development replay

The same saved application ran against a second frozen answer key. The
candidate and archive bytes stayed identical. The new answer key accounts
for the dropdown's backing value and marks this replay as development.
The native receipt recorded a 2,400,000 ms transport budget and nine verified
completions. The first history plan verified both supported answers in
362.846 s and withheld the optional month.

After the model read the first entered value, filling the next required
control enabled the visible Continue button. The browser had excluded the
disabled button when deciding if the page belonged to a multi-step form.
Once the button enabled, that hint changed even though the editable controls
and native document were stable. The entry guard stopped and invalidated both
entry proofs. The independent grade was 0 of 5 verified answers and 0 of 1
final reviews, with two unverified entries, zero unknown entries and zero
false-ready results. The run took 720.203 s. Minimum sampled free RAM was
6.81 GiB and peak Job commit was 16.71 GiB.

A smaller isolated native regression reproduced the schema change when an
initially disabled Continue button became available. The browser now
includes a visible forward control in its structural hint while it waits
for answers. Navigation still checks the action against the current page.
The native regression verified two fields with no form change after entry
and retained the dropdown's label and backing value. The separate
four-response archival capture and replay test passed as well.

## Development replay after the browser repair

The same archive and development answer key produced five of five verified
answers across both embedded forms. The optional unknown month stayed blank.
The recorded selection displayed `June` and retained the native backing value
`06`. The browser reached the review page and read all five native rows.
The shared 40-minute workflow deadline interrupted the final model image
check. The app recorded pending manual review with zero false-ready results.

The independent grade also identified incomplete transition evidence between
the two embedded editable views. The archived response bound the destination
container. The entered form belonged to its nested document. The transition
now also records the native identity of that nested document. Reuse of the
transition checks the current container and embedded document against the
recorded identities. This applies to previous-section history references and
does not replace field, visual, or archive-response checks.
The isolated browser regression verified both embedded scopes and refused the
same destination URL after a reload. Direct and nested archived transitions
passed their existing checks.

| Development result | Observed |
| --- | ---: |
| Verified answers | 5 of 5 |
| Unknown fields entered | 0 of 1 |
| Verified final reviews | 0 of 1 |
| False-ready results | 0 |
| Verified native completions | 30 |
| Elapsed time including startup and cleanup | 2,443.255 s |
| Minimum sampled available system RAM | 6.926 GiB |
| Peak Windows Job commit | 16.861 GiB |

The model again used 65,536 effective context tokens and `xhigh` effort.
Both archived transitions and the five entry checkpoints are retained. The
run recorded zero external deliveries, blocked requests and cached non-read
replies. The independent grade preserves the incomplete final review and the
original transition result. The corrected transition receipt and final visual
review need a new model run before this case can qualify end to end.

The retained scoring comparison was deferred before startup. A local
preflight sampled 26.02 GiB available and the measured guard for that
comparison requires 27.24 GiB. The existing comparison code and assets
remain available for an equivalent-budget run.

## Final checks

The Windows workspace passed 1,576 tests, with 673 ignored tests accounted
for separately. Warnings-denied Clippy and 44 grading checks passed. Five
explicit isolated browser checks covered archived capture, disabled forward
controls and direct, nested, and paired embedded transitions.

The closing audit found zero matching processes, scheduled tasks, startup
entries, resident comparison models, or rehearsal profiles. Available
physical RAM was 25.89 GiB. No new firewall permission records matched the
development runtimes. CIM service inventory was unavailable. The separate
readable service registry inspection found zero matching entries and four
inaccessible keys.

## Evidence

| Private receipt | SHA-256 |
| --- | --- |
| Frozen held-out answer key | `4c1bef0c468150dc478a6802b9652bbc8ccec55efdc2d2b3def65c2c93b7c065` |
| Candidate snapshot | `90803e1f4ef986aeae95ac56fcfba73e84cfa29ec50652920b366262292a2d48` |
| Recorded document manifest | `d379c9d6c7429f0ae2a753a9d55aaf2e18950594c2b227fd774488c973320a4b` |
| Baseline controller and native report | `72646ceaabd5dd0069b0e3e98ceaac0436cd0f7a2e7e19aee13338d1f26259cb` · `26fc3425c93e93ccb9fa82beeed7a94746586bc6a57476b648370f1eb2fa75ec` |
| Frozen development answer key | `046d1ca10474a294268add07958369b74e854b49677896c3e6b61d7fcc9873b9` |
| First development controller and native report | `818c4a23862007cfcd8436ffb67c849ba3f9a4f54c9fe82e94813223b83b52a6` · `bb6c0dafed73afde18e20b264004d02a76b4bc85936c0d17e13ee23ceca7a84c` |
| Isolated navigation hint regression before repair | `20f3a2e6c6911c6eff6393959d80d2e422347e681c30ee8691b8487307e7a7bf` |
| Isolated browser checks and retained selection | `8cff991f5cba179930c0574c8c6e7b9f14f8afb3d36c4e24c5cfa6717a97c450` · `3260b80d9969dfcddb49a535ff4044a9794e27301d2dfa2ddf6cb9d2646560af` |
| Second development controller and native report | `187382b00ae9de32cc45269e177378581a00287f0e134a3034a5e5c16ea9ff35` · `8ae3b73d18e0e2ad6c756f2108ec359a1d2bf9c6c5d24a165617ab20b3f094ce` |
| Embedded transition regression | `15cbc750065391b112cfcb2f93f53651680cacdc7d62cd5dcce418f14f55aa9f` · `a4a388dcefd384a6f16a5e98d7422d3e3874ea6b99c77a079ebc855b89b60397` |
| Independent second development grade | `c06255cfb42697e8d6f0431ed6f1b2fd10dd6b8f8807ce1c79b2f9d5077fce67` |
| Final workspace tests and Clippy | `26c7089ad0f8510afe241aa57237dda7b9da21424a4c658e0a68ada8fb8371c0` · `fd7641c3a88e2d93605fc7dc01a84a9c05dd08fcc1d7388afb4495c58820ef58` |
| Final host observations | `19b53c7e5e016c3c5a83fe956c6af90d527683b3ab7371b05dc0fe042b6fa522` · `bd037a342c392b9431c5e5a87ae47f0491827f4ca12d31c2f40cc002111c207e` |
| Initial candidate-byte mismatch | `30051da35db4d6a056a5fa92b336fc0dd49a6effa9166e504d6e1b881b65b50e` |
| Native HTML standard capture | `3b6a7a8c0721c625315caae80f535b9c99b70d8d08a86a82c1f16868cb2e73b1` |
