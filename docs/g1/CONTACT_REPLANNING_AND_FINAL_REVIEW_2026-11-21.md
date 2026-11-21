# Contact replanning and final review

21 November 2026 · Windows development checkpoint `c63cba1f` ·
[Previous matched run](SELECT_PROMPTS_AND_REHEARSAL_TIMING_2026-11-21.md)

On a refreshed form, contact planning now skips entries with prior visual
verification and fresh native readback. The complete inspected form stays
available for validation. An explicit applicant decision can stay pending
through a refresh when the contact facts, native document and control, and
question evidence still agree. Question evidence includes the label,
section, native choice list and empty-choice caption. Changed questions are
eligible for fresh planning. Reused review decisions carry no answer or action.

## Frozen replacement-catalog case

Both runs used the same fictional archive and independent answer key, managed
Qwen 3.8 27B, Ollama 0.40.17, 65,536-token context, Q8 cache, `xhigh` effort
and a 1,200-second rehearsal deadline. The controller times include startup
and teardown. The application ran in the isolated headless replay.

| Observation | Previous run | Scoped replanning |
| --- | ---: | ---: |
| Initial contact plan | 257.259 s | 672.088 s |
| Contact plan after catalog refresh | 492.903 s | 34.518 s |
| Native generation requests across both contact plans | 4 | 4 |
| Controller elapsed | 1,230.425 s | 1,227.780 s |
| Independently verified entries | 3 of 3 | 3 of 3 |
| Unknown optional answers entered | 0 of 1 | 0 of 1 |
| Final review answers verified | 0 of 3 | 3 of 3 |

The refreshed plan omitted one verified entry and one unchanged question
requiring the applicant's decision. It proposed the two remaining answers
after one native request. The previous refreshed plan used three requests.
Qwen used three requests for the initial plan this time, including a separate
assessment of the optional question. Initial planning remains a major source
of timing variation.

The local model read all three final rows in the saved viewport. Native
revalidation agreed with the same rows, and the independent grader verified
the declared final review. There were no wrong, unverified, unbound or
unexpected entries, false-ready outcomes, or external deliveries. The result
covers one repeat of a previously diagnosed layout. Completion across new
platform families remains open.

## Validation and host

The Windows workspace passed 1,515 tests with 655 ignored. Formatting, Clippy
and the Windows build passed. The focused contact-planning and plan-coverage
tests passed. One isolated native test exercised the main document and a
same-origin iframe. In each case it retained the unchanged question and
invalidated the changed prompt, changed catalog, replaced control and
reloaded document.

The controller collected 2,404 host memory observations. Minimum available
RAM was 15.20 GiB and peak owned job commit was 13.39 GiB. The private model
runtime and its endpoint closed. The scoped host audit found zero surviving
processes, rehearsal profiles, resident shared models, persistent
registrations or new matching firewall events. Windows boot time was unchanged.

| Private receipt | SHA-256 |
| --- | --- |
| Isolated binding test | `5f0e6a880067fdb3b94c4804b5b639d9b13ca76c49b3467e7205302d0b6de674` |
| Windows workspace validation | `ca53424fba36ba76c9f925a52be24b8ddebacbd96c4e09466f1d99444df728e8` |
| Rehearsal controller and independent grade | `7fc6328bd604f1aba2fd35eef14f47d6738372a4b39d293667a1624feca0e984` |
| Native rehearsal result | `921472343aa13222442fe00eb878f57f69707c85899134a796451d4519169afb` |
| Headless final-review image | `208c98fc1e00ca3a2ba162c71d993c887d7ffe0ce64337cd4ed203d7af430b1b` |
| Final host snapshot | `51316ba6c4b6586132302e70d1ca347c19693feb805c21ac17fc332030501d2f` |
