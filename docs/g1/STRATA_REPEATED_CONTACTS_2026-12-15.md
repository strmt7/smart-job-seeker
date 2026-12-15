# Repeated contact fields

The [procedure](../LOCAL_VISION_QUALIFICATION.md#identical-labels-for-different-people)
uses two fictional pages frozen with their independent selector keys in
`a8aad6dd`. The first places a professional reference above the applicant.
The second places the candidate above an emergency contact and reverses the
order of the two questions. Each page has two name and two email fields.
No live employer site participates. Both pages are development cases once
examined and cannot count as untouched promotion evidence.

## What the camera could see

On the initial run the browser located all eight controls. None of the
eight detail results supplied the associated section and label boxes.
The schema reader recognized named regions and sections, while the
crop query recognized fieldsets and groups but skipped those ancestors.
The workspace also used a generic rectangle for a targeted review.

The shared capture query now includes explicitly labelled sections and
regions. A targeted review of a field with explicit section names checks
the label, caption boxes and ordered names before using the detail image.
The crop geometry and captions are measured again after capture. The
same path is used to check the result against a fresh frame.

The instrumented browser check found all eight controls, labels and
captions after the change. Native and recorded queries agreed. A hidden
heading, a duplicated reference ID and a missing target all failed to
produce a section box. The first repeat stopped at the worker deadline
while inserting the test script. Direct evaluation of the same read-only
query completed. The isolated browser reported cleanup. Geometry report
SHA-256 `0a9b09632103f305b2a08ecc475f1d87a0433ecd3841b4dfb611949cea5dae04`.

## Memory and admission

The first launch was refused before inference with 20.80 GiB of RAM
available. Ten previous rendered-form trials included eight completed
runs. Their highest Windows Job commit was 4.91 GiB. This measurement
excludes some system-wide allocation and file caching, so it cannot
replace a host reserve.

The first experimental limit was 12 GiB of aggregate Job commit,
including an 8 GiB worker. Each experiment kept 8 GiB of RAM outside
the Job. The pack, projector, KV type, context, reasoning effort and
device remained the same.

The first smaller run stopped before returning a plan. The original
monitor combined physical and commit diagnostics so the exact trigger
was unknown. The sampled physical minimum was 21.41 GiB. The browser
closed with zero observed non-read requests. Native report SHA-256
`1bc50ae23b92ffddc6abce9dce5b88419851bb46969d2af6e3b5941077cfcde3`.

The monitor now distinguishes a missing sample, a reserve breach and a
drop in each resource. Physical RAM may fall by at most the selected
worker budget. System commit retains the original 24 GiB startup
requirement and 16 GiB maximum fall. Both retain an 8 GiB reserve.
These are whole-host observations, including unrelated changes.

The second 8 GiB trial mapped the two applicant controls correctly,
held the two reference fields and left them empty during entry. During
mapping, available system commit fell by 12.52 GiB while physical
availability fell by 2.87 GiB. The visual worker returned an incomplete
response. The outer Job peaked at 8.61 GiB, which does not establish
which allocation or operation caused the incomplete response. The
case failed. Native report SHA-256
`2e9f2cef54bbe79774fa4e48e8494756cdacd56d19a5b4a3be4e6b2d5fa07a49`.

The 8 GiB worker setting was removed. The revised test profile uses
a 12 GiB worker in a 16 GiB Job when available RAM is at least 24 GiB
but below 28 GiB. With more headroom the original 16 GiB worker and
20 GiB Job apply. This change only applies to isolated Strata rendered
form tests. Production memory limits remain unchanged.

## What happened with the two people

The 12 GiB worker ran Qwen4 under Strata on HIP, with the shared pack,
32,768 tokens of context, xhigh reasoning and the CPU projector. The
fixtures contain no submission controls. A scoped plan must identify
both applicant selectors and hold both other controls for review.
Each page then requires independent readback and visual comparison.
The wrong-email check requires a positive disagreement with the first
transcription. An unobserved answer fails that check.

The named sections passed on the first full image with no exact
suggestions. The worker filled both applicant fields, left both
reference fields blank and rejected the wrong email. The run took
122.964 seconds including compilation. The minimum sampled free
RAM was 22.03 GiB. Native report SHA-256
`459aeebfe5da0a8f25fd8ff0b5c3b7c78cd698477817472edac0b7e328cbdf15`.

The regions had two exact suggestions. The applicant entries and
untouched emergency contact were correct. The first transcription
read “Candidate” as “Candide” twice. Two section-aware detail images
recovered both labels and values. The saved first transcription
still could not establish a disagreement for the alternate email,
so the run failed. It took 104.947 seconds with at least 22.32 GiB
free in the samples. Native report SHA-256
`3e93664acc8b3b54b36f8a74b1a3da41d107ccd644ba512c0b6e294ee9b60a28`.

A second regions run removed stray plus signs in the transcription
instructions and added a spelling reminder. It repeated the same
mistake, recovery and failed wrong-email check in 170.743 seconds.
The minimum sampled free RAM was 21.35 GiB. Native report SHA-256
`23e58cc2180e8c7d7e7897965820fc7a2aaf61c148698c948c6f010450b524b5`.
The spelling reminder was removed. The prompt cleanup remains.

A larger full image at 1125 × 775 pixels instead of 900 × 620 produced
“Candiate”. The two detail crops again recovered both fields, but the
original wrong-email check failed. The trial took 162.211 seconds and
the minimum sampled free RAM was 20.91 GiB. Native report SHA-256
`1ddaa82ad3c4647436af952507345fb8f852c158cccf5b3ca53a791bcc77edc3`.
The scaling experiment was removed. None of these trials establishes
that changing a single parameter caused a particular spelling.

## Separate checks for the recovered readings

The final regions run kept the original full-page check. The first
transcription again reported “Candide”. Its wrong-email check remained
unobserved and **the run failed**. The qualification harness then
evaluated each focused reading against both the actual answer and a
different answer for the same person. Both focused readings matched
the native values. Both rejected their alternate answers. The crop
prompts had verified text presence and received no answer. The other
person's controls remained blank. The run took 229.718 seconds including
compilation and the minimum sampled free RAM was 21.92 GiB. Native
report SHA-256
`9612dea596fb211e27c5b90ebe728e5a0afdce7b51fdd86679e2cc40d84866cf`.

The final sections run had enough headroom for the normal 16 GiB
worker. The two applicant answers matched on the first image, the
other two fields stayed blank and the wrong email was rejected.
The run took 138.378 seconds with a sampled minimum of 24.08 GiB
free. Native report SHA-256
`9dbcf0066b3a5353a1f4b338aa8d0c50fd6d7532d287e536e104c424528b3587`.
Both final runs closed the browser and observed zero non-read requests.
The final score across the two layouts is 4/4 correct entries,
4/4 untouched controls, 2/4 first-image matches, 4/4 matches after
review and 1/2 layouts passing every criterion.

The isolated harness schedules the close-ups. The workspace supports
targeted review but these measurements do not establish automatic
workspace recovery. Retain the uncertain first reading. Do not equate
similar headings or infer identity from a matching email. A later
workspace test should change the group between captures, keep the same
visible value, and require a new observation before accepting it.

## Regression panel

The [eight existing pages](STRATA_LIVE_FIELDS_2026-12-15.md) passed
all nine criteria on the first reading with the final code. The run
used eight visual calls, no detail retries and the original saved
transcription for the alternate email. It took 160.115 seconds with
a sampled minimum of 26.36 GiB available. The browser closed with zero
observed non-read requests. Native report SHA-256
`50cd3739391ddd752bc20d092e420ddc65d6041bc88e410ee8faddf45a5e88db`.
These regression results are separate from the two new layouts.

## Workspace follow-up on the reversed layout

The [handler and UI checks](../LOCAL_VISION_QUALIFICATION.md#workspace-close-ups)
use the frozen regions page. The existing workspace already selected
fields for another look. Its visual worker always omitted the verified
text presence available in the isolated test. Both paths now check the
same reviewed text immediately before and after the close-up. The prompt
can identify a non-sensitive text field by its label when both checks
succeed. It receives no answer from the comparison key. Ambiguous,
omitted and empty values cannot authorize a presence hint.

On the first run the two real handler results matched and a different
email stopped a third capture. The outer verifier rejected the run.
It had used the text planner's receipt as the primary vision receipt.
The planner has no image projector. The retained native report has
SHA-256 `de1bef159f508dfb1d2de759e74dc3089ef203399cd3ba7c0795f9ceba5a494e`.

The corrected verifier checks the text plan separately and requires both
image receipts to match the engine, weights, PLE and tokenizer digests of
that plan. On 15 December 2026 the full repeat passed on Windows with
the 12 GiB test worker. Both captures had stable before and after images
and matching native readback. Repeating each start returned the same
receipt. The two calls consumed 405 and 675 image tokens respectively.
The deliberately changed email prevented a fresh assisted capture.
The emergency contact remained blank. The browser closed with zero
observed non-read requests. The run took 176.676 seconds. The Job
peaked at 4.94 GiB of commit. The minimum sampled available RAM was
21.87 GiB. Native report SHA-256
`5ffe9e1fcb0e55daf61fe3d3ec5c55d2ae452ece353340eb4c8936005afcb6e5`.

Both image digests matched the original detail images from the failed
regions run. The JavaScript replay used that run's misspelt whole-page
reading and the two new handler replies. It scheduled both selectors,
showed two matches and kept the two initial comparisons unresolved.
The UI now accepts the backend's limited separator variants between
exact section names. Different names, duplicate observations and changed
answer characters remain distinct. The replay simulates the DOM and
transport. It does not measure live UI timing, a full journey or a
workflow on an employer's site.

## Automatic review in a headless Windows workspace

The [rendered test](../LOCAL_VISION_QUALIFICATION.md#automatic-review-in-the-rendered-workspace)
starts with a real Qwen4 contact plan in a fictional preview. It uses
the compiled workspace at 1440 × 900. One simulated click on **Fill
reviewed fields** starts the sequence. From there the workspace chooses
the timing and targets of the visual checks. The test allows one fill
and only the focus, start and status operations after it. The fixture
has no delivery control. The Rust session verifies the applicant values
and checks that the other person's fields remain blank.

The first launch stopped at the second browser's admission check.
The development harness now holds a single admission through cleanup
of two separate AppContainer profiles. The ordinary worker still refused
a second instance. Separate Windows tests passed for that refusal,
recovery during an active session and profile cleanup on input closure.
Forced termination of the paired owner remains untested.

On the next run the regions page produced two unobserved values.
The model read “Candiate” in place of “Candidate”. After 42 polls the
workspace had no saved transcription and no final page identity check.
It correctly stopped. The run took 202.002 seconds with 25.04 GiB minimum
available RAM and 5.21 GiB peak Job commit. Failed report SHA-256
`bff0fd6027c34fdd91d72374ba2b5f28290e1f3afef74fe2c48255309bf64706`.

A Windows regression reproduced the failed rename under a long attempt
path. Resolving the validated parent before staging the file lets both
names use extended paths. The regression also checks refusal to replace
an existing result. The final page identity check now runs when neither
answer was legible, provided the frame has not already changed.

The regions repeat preserved the same misspelling in the 988-token
page reading. The workspace requested the email and name details in
order. Both matched after 405 and 675 image tokens respectively.
The workspace settled after 86 polls with one fill. The emergency
contact stayed empty. The form observer recorded zero non-read
requests. The attempt stayed in manual review. A separate read after
shutdown verified all three screenshot hashes, original readings and
freshness results. The run took 201.55 seconds with 22.47 GiB minimum
available RAM and 5.22 GiB peak Job commit. Native report SHA-256
`534b6789310b61fadcb4655e06b3b5a2c3e21e59a5d538c1419f46e31b794d91`.

The first sections attempt stopped during planning when the sampled
GPU reserve fell below 1 GiB. It recorded no fill or non-read request.
The failed receipt did not establish the exact adapter peak or its
cause. Failed report SHA-256
`1bf1582d6c3cc3d73db430542a8b608c901780dfd45f0f8ebf885eb0093d43e4`.

The repeat kept the same model, limits and layout. The workspace made
one fill, verified both applicant values on the 988-token image and
settled after 27 polls with no close-ups. The professional reference
fields stayed empty. The observer counted zero non-read requests.
The runner reopened and verified the single archived image and reading.
The run took 106.186 seconds with 22.14 GiB minimum available RAM and
5.04 GiB peak Job commit. The highest WDDM sample was 14,472 MiB for
the adapter, including other workloads. An independent series of 82
Windows adapter counter samples also peaked at 14,472 MiB.
Native report SHA-256
`4600d66ea6a51df0d12c448d9d73c9130bbc60f8d00d7df5d1f30d4f4885e670`.

Across five launches, two passed, one stopped at admission, one could
not save evidence and one stopped for GPU pressure. Three launches
used the corrected archive and signature checks. Two of those passed.
These small development counts include retries on familiar inputs.

The shell uses a separate disposable store. The harness injects the
prepared preview and bridges requests to the actual Rust handlers.
This measures UI scheduling and archive persistence. Job selection,
preview creation over HTTP, a shared store across reloads, section
changes during inference and full application completion remain open.
The earlier wrong-email control still failed on the original image.
