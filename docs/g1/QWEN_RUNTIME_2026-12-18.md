# Qwen4 runtime and release audit, 18 December 2026

## What the heading failure establishes

One offline form had two people with the same two field labels. The
local model copied the answers but misspelled the first section heading.
A name or an email under the wrong person is consequential. Matching by
spelling similarity would hide this distinction. Keep the comparison
exact and the unresolved overview visible. The current [browser
evidence](EMBEDDED_REVIEW_2026-12-18.md) separates verified native values,
blind transcription, close-up recovery and wrong-answer rejection.

## Runtime checked against upstream

- The [model card](https://huggingface.co/Qwen/Qwen4-35B-A3B) and
  [Strata's Qwen4 dialect](https://github.com/Niko1221/Strata/blob/v0.2.33/terminal/serve/qwen4_dialect.py)
  both list xhigh as the highest supported effort. The app supplies the
  system header and opens the thinking block. The quantized
  [Compact pack](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata/tree/f8dbaf25e718a8d18cd386de8bc4e103eba79b3e)
  and [upstream compatibility template](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/tokenizer-compat/chat_template.jinja)
  had identical bytes, SHA-256
  `33d8fe1cbc49b3320af4afe54b00b9cb14dbf26745e2284fa601bbf46eb958e0`.
  The root template URL returned 404. The model inventory identified the
  compatibility path. A sandboxed Jinja 3.1.6 render with a generation
  block handler matched the worker on three synthetic prompts with and
  without an image, six exact matches. The test covered single turns.
- The [generation configuration](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/generation_config.json)
  specifies sampling. The app's deterministic baseline uses temperature
  zero. The [native protocol](https://github.com/Niko1221/Strata/blob/v0.2.30/engine/src/q4lite/q4_serve.hpp)
  accepts sampling parameters and a seed. Test both profiles before
  switching. A seed fixes a sampling input but cannot guarantee identical
  GPU results across hosts.
- The [image processor](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/preprocessor_config.json)
  uses 16-pixel patches and a merge factor of two. The
  [Lite image reader](https://github.com/Niko1221/Strata/blob/v0.2.33/engine/src/q4lite/q4_vision.hpp)
  uses up to 1,024 visual tokens. The local worker explicitly selects CPU
  vision projection and HIP language generation. Larger context alone
  does not add detail to a projected image.
- [Strata 0.2.33](https://github.com/Niko1221/Strata/releases/tag/v0.2.33)
  introduced the main engine for RX 9000 cards and new 0.1.83 components.
  The baseline used the verified 0.1.79 Lite executable. Changing engines
  requires checking the conversion footprint, engine protocol, vision
  support, sampling, stop tokens, process cleanup and answer quality.
  Do not convert a shared pack in place or infer improved recognition
  from upstream prompt speed.

The three public pages returned HTTP 200 on 18 December. Private capture
receipts retain the native extracts and digests. Exact template, config,
release and source captures were retrieved by revision or API. No model
files were downloaded for this comparison.

## Context and output evidence

The original failed frame consumed 532 image tokens within 1,087 input
tokens plus 2,936 generated tokens. The stop was accepted under a 32,768
context and an 8,192 output ceiling. A read-only inventory of the retained
rendered-form results found 94 Strata frames in receipts with token use.
The maximum combined use was 6,460, maximum generated 4,917 and maximum
image size 988 tokens. These maxima need not come from the same frame.
This is a convenience sample of recorded generations, including repeated
workloads. It cannot characterize missing receipts, failed admissions,
long documents, planning, or a full multi-turn career workflow.

The worker now counts native token IDs preceding the closing think token
248069, verified against the pinned tokenizer. A frame must contain one
boundary, nonempty reasoning, a final response and a natural stop.
Receipts store counts and decoding settings without retaining reasoning
text. Counts measure budget consumption and cannot certify sound reasoning.

## Controlled image checks

The retained fictional PNGs were identified by SHA-256 before readback.

| Layout | SHA-256 |
| --- | --- |
| Regions | `096ccee255e3deb80bd9886c2fa384126e81408f6b5c76b8eb339a5a4fdf3e8c` |
| Sections | `972ce48c76de5099e5fb443977670d9894deee36a2495132cc97dfb5881ebd30` |

A first diagnostic stopped on a system-wide commit increase above 16 GiB.
The monitor cannot assign that entire increase to one process. A subsequent
run kept the same safeguards. Both placements on a 928 by 640 canvas
preserved all source pixels and used 580 image tokens. The regions heading
failed in both placements and sections passed in both. Padding was removed.

On the original screenshots, temperature 1, top-p 0.95 and top-k 20
with seed 42 yielded the following blind overview results. The prompt digest
matched the baseline. This diagnostic checked transcription only.

| Layout | Input including image | Generated | Reasoning | Result |
| --- | ---: | ---: | ---: | --- |
| Regions | 1,087 | 1,889 | 1,847 | Misspelled heading |
| Sections | 1,087 | 3,215 | 3,175 | Both answers matched |

The [cross-site rehearsal](../LOCAL_VISION_QUALIFICATION.md#cross-origin-frame-classification-and-recorded-entry)
used seed 137 on regions. All three PNG hashes and all three rendered
prompt hashes matched the original greedy run. The browser verified both
child values, withheld both reference answers and found all parent fields
empty. The final image was unchanged. No non-read requests were observed.
The native browser closed. The separate planner stayed greedy.

| Frame | Input | Generated | Reasoning | Visual comparison |
| --- | ---: | ---: | ---: | --- |
| Overview | 1,087 | 2,893 | 2,827 | Both unobserved |
| Email detail | 1,054 | 265 | 239 | Unobserved |
| Name detail | 1,324 | 738 | 696 | Unobserved |

Both detail readings missed the heading and could not distinguish the
deliberately wrong answers. The greedy baseline had recovered both details.
The seeded trial failed. The result digest was
`bce2c93b9bab0f239e1c540a2a526eef58c3518a5042bb2739e1de9a9af34f9c`.
Keep the current default. Two seeds on one difficult layout cannot
establish which sampling policy is best for other work.

## Tool coverage and next decisions

[Qwen Cloud](https://docs.qwencloud.com/models/qwen4-35b-a3b) offers search
and function calling as service capabilities. [Qwen-Agent](https://github.com/QwenLM/Qwen-Agent)
illustrates how a host provides tools to a locally served model. Both
sources returned HTTP 200. Neither makes a local weight file capable of
calling a browser by itself. This worker uses structured single turns with
host-managed inspections, field readback and close-ups. It has no general
interactive tool loop. No paid endpoint was enabled.

## Whole form and heading experiments

The Windows RX 9070 Lite 0.1.83 archive matched the release digest
`25ae68848d7094797143963ef72a229cb675daf1acb54344fb260cf3ece37743`.
The original Compact pack ran without conversion. Using the same regions
overview and rendered prompt, 65,536 tokens of context and xhigh effort
produced the same misspelling of Candidate. All four fields were visible.
The single image used 532 tokens. Of 2,936 generated tokens, 2,870 preceded
the end of reasoning. Neither the correct answer nor the deliberately
incorrect email passed the overview criteria (0/2). Both child entries
passed native readback and the parent stayed blank. The browser closed
with zero non-read requests. The minimum free RAM and commit were
21,539,192,832 and 41,386,442,752 bytes. Native result SHA-256
`61fc8ee7e079a4c653d7c1862f9d28fb99628a1b2911c1b98bdf547e322c1a65`.

With 0.1.79 and 32,768 context, separate isolated images recovered both
headings on regions. The overview still classified the wrong email as
unobserved, leaving 1/2 criteria passed. Native result SHA-256
`7a4d5a884e2f5b41a421331e83814cdcdf4144a5ca4d3a21597a5fa9cca9ba73`.
Two reversed-layout attempts stopped before grading, one with a runtime
failure and one on the system commit delta. These experiments changed
multiple factors. They establish neither a general accuracy gain nor
equivalence across engines. No live application was involved.

The reversed sections run using 0.1.83 at 65,536 and xhigh passed 2/2
criteria and 2/2 independent heading checks. The two applicant values
matched native readback and the reference and parent fields stayed blank.
The browser closed with zero non-read requests. Sampled minimum free RAM
and commit were 16,065,454,080 and 36,405,338,112 bytes. Native result
SHA-256 `2626311effa34c476e917ca0e10c973264d2b6f914db17fc7fad00403db4c116`.
The admission check deferred the follow-up regions probe for low free RAM.
After recovery, three further regions checks ran with Lite 0.1.83, the same
Compact weights, 65,536 context, xhigh and greedy decoding.

| Experiment | Overview image tokens | First heading | Overall criteria |
| --- | ---: | --- | ---: |
| Heading probe with both field close-ups | 532 | Candide | 1/2 |
| Separate headings and field labels in JSON | 532 | Candiate | 0/2 |
| Chromium rasterized at 125%, standard prompt | 840 | Candiate | 0/2 |

Both field close-ups read the correct values and rejected the wrong ones.
The isolated heading reads passed 2/2. All three overviews left the wrong
email unobserved, which fails the required mismatch check. The structured
response got the two blank emergency contact controls right. The other
two rows failed the exact section check. The larger PNG measured 1125 by
775 pixels and retained the original prompt digest. Each run verified
both native entries and a blank parent, closed the browser and recorded
zero non-read requests. These are repeated measurements on one fictional
layout. Keep both new modes experimental.

Native result SHA-256 digests in table order

- `cbca40ae688f82ab01430e435508a2bfa2ca6bd44121dcb3b60ca442958fd9bc`
- `5387ab7a02b7eac6e02a4bd432d8f9e3ac98f885392ce56b0546cbf3b2745fb5`
- `0e84e1d5ecfd31528420c3ced2e885e1d9fcfaf41b36096e4cc7f81e1f134ad8`

## Automatic field recovery in the workspace

The compiled 1440 × 900 workspace exercised the fictional contact regions
case through the HTTP handlers, with two saved jobs and separate isolated
headless browsers. Both attempts to use a missing or incorrect job binding
were rejected. Switching away and back preserved the selection. Only the
two applicant controls were filled. Both emergency contact controls stayed
blank. The browser reported zero non-read requests and closed successfully.

The page read transcribed Candidate as Candiate and matched 0/2. Automatic
focus recovered 2/2 fields with exact live readback. The page and both
close-ups retained the same session, job and page signature, with fresh
captures and saved results. The three vision calls used Lite 0.1.83 on HIP,
65,536 tokens and xhigh. A separate process reopened the pending review.
Minimum sampled free physical RAM was 19,356,164,096 bytes. Four temporary
firewall block rules had matching removal events. Native result SHA-256
`23058e385709984d40ca7c364205ce1f6495f75f8da28cae5481101652213256`.

The UI simulation previously credited three matches after the follow-up
page signature changed. The new comparison stopped after the first changed
capture and credited zero. Separate changed-label and changed-answer cases
also stopped. A reused selector prevented scheduling. All 202 workspace
UI test files passed. These mutation checks used simulated replies. The
compiled case established recovery on a stable page only. The original
overview failure and the outstanding manual review remain visible.

## Sequential review and cancellation

Paired offline contact-region workspace runs used identical fixture, browser,
UI, model and projector inputs. The overview missed both labels in both runs.
The common page and first close-up screenshots were byte-identical.
Stopping during the first close-up preserved its result and prevented the
second. The uninterrupted run matched both focused readings. Both retained
the overview failure for manual review, reopened the encrypted store in a
fresh process and recorded zero non-read browser requests.

Native result SHA-256 digests, stopped then uninterrupted

- `f4fdcf172b649b6ded2c1fdda73abeaea9113b236640a60c41a530fe27e1e8f2`
- `84582ef9314bc6c16e06036cf12138d4d781832192edb8aa6ffef92450c8e030`

All 202 workspace UI test scripts passed. More than three sequential checks,
preview eviction and deadline expiry were exercised in simulation. The paired
model runs covered two fields only. Browser zoom for the revised four-field
fixture remains unverified.

## Similar headings in a separate frame

The new contact-similar fixture puts the reference before the applicant,
switches field order and uses two headings beginning with Applicant.
With Lite 0.1.83, HIP, 65,536 context and xhigh, both child values verified
and the reference and parent fields stayed blank. The full image passed
both criteria without field close-ups. The incorrect email comparison
reused that transcription. Independent heading reads matched 2/2. Each
saved section image matched its native digest and each isolated crop
matched the corresponding inference frame. These reads did not change
the overview grade or resolve the earlier contact-regions failure.

The browser closed with zero non-read requests. Minimum sampled available
RAM was 20,379,918,336 bytes. The host audit found no remaining project
processes, services, tasks or startup entries. All 44 focused Python tests
passed, including rejection of a substituted section digest.

- Fixture SHA-256 `36d00fdaf0e8d6fa1e7af8abba6341b233ae9d35704005d463d7c87f368961f0`
- Native result SHA-256 `9ab0060e24450f62e7da1ce7d40afa0552f31452985026fdcffebd781ec92746`

## Native verification on a long form

The original review loop stopped after 128 controls even when time remained.
Removing the count limit allowed 130 in a simulated driver. In the isolated
Windows browser, the eight-second budget initially allowed 68/130. Reading
only the document root and first level for ordinary selector lookup also
produced 68/130. Frame and shadow lookups still fetch the complete tree.

The rehearsal relay now polls at 1 ms during a command burst and returns
to 5 ms after 50 ms without a host command. The first run with this change
verified all 130 and detected the altered expectation at position 129, but
the test omitted the unverified-label warning from its expected text.
After correcting that assertion, the isolated run passed with 130/130,
then 128 verified, one mismatch and one unchecked. It recorded zero
non-read requests and released its scratch directory. Receipt SHA-256
`40ff93724302d8f47d939616fb0002fad4ed02f911c2952627d937037a3da626`.

This is a readback check on prefilled text controls. It does not establish
entry, model accuracy on 130 questions or performance on an employer site.
The relay change applies to isolated rehearsals only. Live review still
stops on the first failure or expiry of the eight-second budget.

The separate-frame contact-similar regression retained the same browser
and fixture digests. The overview, both section sources and both crops
matched the earlier PNG bytes. Both child values verified, the parent
remained blank, both criteria and both heading checks passed, and the
browser closed with zero non-read requests. Native result SHA-256
`89545646792f9bf7dbb5a6ef56f396c0828ab44630138c3346b3fec79733983a`.

## Reviewed entry on a mixed 130-field form

The next version of the [long-form check](../LOCAL_VISION_QUALIFICATION.md#checking-long-forms-after-scrolling)
started with blank first name, last name and email address at positions 1,
66 and 130. The other 127 inputs contained fictional text. The initial run
proposed one of three answers. Inspection had stopped checking native label
associations after 64 attempts. The exact mapper also required an email
input for the longer email-address label without an autocomplete hint.

The browser now counts time spent on live label checks against eight seconds
per inspection. Expired or inconclusive reads retain the unverified warning.
The mapper recognizes explicit applicant email labels on plain text inputs.
Tests withheld suggestions for reference, employer, update preference,
sign-in and conflicting family-name hints.

The isolated Windows rerun matched all three targets, verified that they
started empty, consumed one fictional prefill grant and recorded three
verified writes. Readback matched 130/130 independent expectations.
Changing only the expected value at position 129 yielded 128 verified,
one failure and one unchecked field. The browser closed with zero non-read
requests. Scratch was removed. The host audit found no remaining project
processes, services, tasks or startup entries. Receipt SHA-256
`a2ba1c8e6f09725ae3c22b5fbd1de9db945c59dc4282a4a864bd34b1a3fd4604`.

The two Rust filters passed 66 and 32 tests respectively, with 5 and 32
opt-in tests excluded. The isolated browser case ran separately. All 15
rehearsal controller tests passed. This covers exact offline mapping and
native entry. It does not measure Qwen reasoning or approval for submission.

## French contact ownership in a child frame

The supplemental development case `contact-fr` places the emergency contact
first and reverses the order of identical field labels in the applicant
section. The parent contains competing controls. This case was designed
alongside the ownership fix and provides no held-out accuracy estimate.
Fixture SHA-256 `2aa9801b530bf5284a01f5ad78522f6599c9351f29095e83809e79f22f3dd2ec`.

Run `--grouped-contacts contact-fr --cross-site --heading-probe` with
Qwen4-35B-A3B-Unbound-Compact, Strata Lite 0.1.83, xhigh and 65,536 tokens.
There were zero exact candidates. Model mapping passed, both child values
verified, emergency contacts stayed on hold and the parent stayed blank.
Both raw value checks passed. Exact heading transcription failed **0/2 correct**.
The model replaced the curly apostrophe in “Contact d’urgence” with a straight
one and read “Vos coordonnées” as “Vos coorddonnées”. The combined run failed.
Keep this result when comparing alternate image processing or OCR.
The browser closed with zero non-read requests and the worker stopped.
Native receipt SHA-256 `59c7233dca5d9eff9364f574fbd427fd5a5d1fcbb47ed1cbde2f2cee3cdc46f3`.

## Visual ownership regression

The comparison now withholds credit for a bare name observed only under
a recognized third-party heading. It also checks for competing nested
paths and apostrophe variants among visible observations and untouched
native fields. A collision never corrects the expected spelling or value.
The third-party vocabulary is incomplete. Unknown headings still need
evaluation, especially across languages.

The visual review filter passed 54 tests with four opt-in exclusions.
The separate headless `contact-similar --cross-site --heading-probe`
rehearsal passed both raw criteria and both exact heading reads at
xhigh and 65,536 tokens. Reference inputs and the parent stayed blank.
The browser closed with zero non-read requests, the worker stopped and
the host audit reported no remaining project processes. This English
regression does not resolve the French transcription failure.
Native receipt SHA-256 `446c54e4598726dfd99f7960a329f97ab699659b670e224fe3e08d3f02cae57a`.

## Independent final review regrade

The grader now checks saved visual observations independently of the
application's comparison statuses. A targeted replay of archived summary
reports from the nested-frame and terminal-attachment development runs
found six previously verified summaries. Five passed raw answer, heading
and screenshot checks. The sixth, a below-viewport attachment case, used
the earlier single combined crop format. It lacks current separate heading
evidence. The original reports remain unchanged.

Appending one character to the first visual answer in memory, leaving
the native rows and successful statuses intact, caused all five compatible
reports to fail. The corpus, preparation panel and development panel suites
passed 90 tests. This measures the grader on historical outputs only.
It supplies no new model completion or held-out accuracy measurements.

## Mixed saved-form session

The [development override](../RUNTIME_SETUP.md#experimental-strata-rehearsal)
connects the recorded form planner and image reader to one Strata worker.
The standalone mixed test uses two fictional contact classification
requests around one frozen screenshot. The 16 GiB allocation stopped at
the 24 GiB free RAM check. The test-only 12 GiB allocation subsequently
stopped at the 20 GiB check. Both retained the 8 GiB reserve. Neither
produced a model answer. A host audit found no project processes after
the attempts.

The simulated pipe test verified one launch, text/image/text framing,
per-turn context accounting and shutdown. The three Windows filters
passed 72 tests with 11 opt-in exclusions. The Python controller suite
passed 46 tests. These results establish neither GPU compatibility for
alternating requests nor application completion. Retain the current
default until the mixed GPU test, offline saved browser journey, stop
recovery and independent panel grading all pass. The compiled panel
currently accepts only its original model and projector identities.

### Follow-up with available host memory

After physical headroom recovered, the opt-in Windows test
`strata_rehearsal_alternates_planning_and_blind_readback` passed on
`a2bd8471` with the 12 GiB test budget and 8 GiB reserve. Strata Lite
0.1.83 with the Compact pack classified the applicant, transcribed both
fictional values from the frozen baseline PNG and classified the
reference in the same worker. The three generations used 1,331 prompt
tokens including 532 image tokens and produced 644 tokens including
599 reasoning tokens. Minimum sampled free physical RAM was 17.74 GiB.
The host audit found zero project processes, startup entries, services
or tasks afterwards.

The independent Python check reproduced the runtime profile digest from
source, reconciled all three frames and verified both the PNG and its
base64 digest against the fixture. The adapter test does not emit the
saved preview's private-mode and session-closure fields. Only synthetic
journeys exercised those checks. The grader rejects inconsistent receipts
and requires separate generations for repeated reads, except for validated
heading reuse. Digest matches establish consistency, not authenticity.
The next evidence needed is a saved browser journey through the application
with its own retained images and a negative case on the same build.

The [Windows RX 9070 XT tuning report](https://www.reddit.com/r/LocalLLM/comments/1yeydfd/for_people_who_using_strata_remember_to_tune_your/)
measures prefill and reports instability at larger ring sizes. Compare
on the same engine and workload before adopting settings. Neither that
report nor the upstream AMD speed measurements establish better field
recognition. Keep the existing baseline for matched quality comparisons.

### Isolated saved browser journey

The Windows [private launcher](../RUNTIME_SETUP.md#experimental-strata-rehearsal)
now accepts an explicit Strata selection. It requires a frozen journey,
isolates application settings, and verifies the owned worker's creation
identity and exit. It leaves the original package qualification separate.

The first attempt stopped before inference because the schema 6 candidate
snapshot differed bytewise. The archived and newly staged JSON matched
after parsing and sorting keys. Preserve the original case. Revision 2
bound the current serialization before retrying, with no change to the
fictional input facts, expected fields, sections or terminal rows.
Corpus digest
`806eddba7360dce9330517375a3df72c446d79f36889f4614e5bee86779cca94`.

The tabbed employment case reached the declared final review in both
sections' prescribed order. All five answerable fields matched the frozen
truth and the one unknown field remained empty. The private worker
completed 31 generations, including 23 screenshot reads. The browser
reported zero blocked requests, zero unreplayed transports and no
external delivery. The host sampler recorded 1,188 observations with
17.39 GiB minimum available RAM. The post-run audit found no project
processes, services, tasks or startup entries. The firewall event check
found no matching project or headless shell records during the run.

The initial grader missed follow-up reads without a separate focused
image. After correction, the unchanged native archive still passed.
Changing one encoded-image digest at a time in memory caused all five
altered field rechecks to fail, including the focused selection.
The targeted launcher, corpus and panel suites passed 96 Python tests.
The recorded preview suite passed 11 ordinary Rust tests and skipped
five opt-in tests, one of which ran separately for this journey.

This is one development replay of a previously used fictional case.
It cannot establish generalization, live employer safety or release
readiness. Still needed are independent negative browser journeys,
interrupted-session recovery and broader panel qualification.

### Conditional manual review and deferred model loading

The private launcher now accepts contact-only snapshots from a frozen
fictional case. The expected job-bound snapshot is derived before
inference. Rust stages the contacts independently and checks the exact
bytes. The retained original binding and derived binding agreed on
every case field except the job-bound snapshot digest.

An alternate browser directory had all 288 expected files plus a
`debug.log`. The browser refused it, but a worker shutdown error hid the
reason and model loading continued for several minutes. Strata now waits
for an inference request before opening model assets. Repeating the same
invalid setup returned `source_inventory_mismatch` in under four seconds
including the launcher. No inventory rule changed. A separate native
test preserved both a deliberate manual stop without model credit and
the original setup error, and verified scratch cleanup.

With the exact original browser inventory, the conditional locality
and registration case passed. The application reinspected after a
conditional change, advanced to section two and stopped for
`required_fields_unverified`. All three known values were verified.
Both unknowns stayed blank. No final review was claimed. The worker
used 17 generations including 13 image reads. The host sampler reported
690 observations with a minimum 18,693,832,704 bytes free. The run
recorded zero blocked requests, zero unreplayed transports and no
external delivery. Five in-memory changes were rejected separately
(wrong stop, false final review, unknown answer, changed delivery status
and failed detail verification).

The updated worker has a different profile digest from the earlier
employment trial. Keep those observations separate. The combined Python
run passed 144 tests after replacing environment-clearing test mocks
that lost an empty Git configuration value on Windows. The Strata and
recorded preview Rust groups passed 18 tests with seven opt-in exclusions.

### Matched navigation comparison

On a fictional German contact form the first run verified both
answerable fields and left the unknown one blank. It stopped before
review because the planner interpreted a request to check entered
details as an unknown effect. That was a false stop. The second run
used the same fixture bytes, original frozen binding and Strata profile
`f46dda4b83cd1c1edd6637cdd383fdad735d9852f9d58de1693fb29146fbde32`.
The source inventory differed only in `section_planning.rs`.

The planner now separates inspecting answers from certifying, sending
or requesting a verification code. The new review intent goes through
the same guarded continuation, button verification and destination
checks. It cannot itself mark a review complete. No label, locale,
selector or employer exception was added.

The second run proposed review and reached the independently verified
final summary. It retained both correct entries, left the unknown blank,
and used 12 generations including 10 image reads. The browser reported
no external delivery, blocked requests or unreplayed transports. The
final host check found zero project processes or registrations and no
matching browser or project firewall events in the observation interval.

Count this comparison as development evidence because the failure
informed the change. The conditional manual stop used the same worker
but preceded the navigation change. Repeat both outcome classes on
unseen inputs at one revision before making a broader claim.

## Interrupting a rehearsal after a verified answer

On Windows the ignored test `strata_interruption_recovers_first_edit`
ran the isolated German development fixture with the opt-in Strata worker.
It stopped the contained child group after the first native and visual
match, then reopened the workspace and reconciled the interrupted run.
The checkpoint bytes survived unchanged. Answer history reported the
match, the attempt remained interrupted with no final result and the
second recovery sweep found no pending work. Browser and model scratch
were absent. The worker receipt retained its pre-interruption state.

This exercises a real browser and model under a test capture parent.
It covers one forced interruption, with no employer connection. User
cancellation through the workspace and interruption during recapture
still need separate evidence. Subsequent receipt validation rejects
incomplete process identities before removing scratch.

## Cancellation in the web workspace

The source-copy UI regression reproduced a delayed status poll re-enabling
Stop preparation while the cancellation request was in flight. The monitor
now keeps the request pending until it settles and preserves server
acknowledgement through stale polls and a lost response. The test observes
one cancel request, one completion refresh and a stopped inventory after
reopening the panel. All 202 Node UI test files passed. These tests use
simulated server replies.

### Compiled cancellation through the loopback API

The [Strata cancellation check](../RUNTIME_SETUP.md#experimental-strata-rehearsal)
used the encrypted Windows workspace, fictional contact and PDF, saved
three-page fixture, isolated form browser and private Strata worker.
The first attempt stopped before inference because the compiled worker
required 24 GiB free physical RAM. A second attempt reached the build
but the outer supervisor refused launch under its fixed budget. The
2,009 duplicate runtime files retained on refusal were matched against
the source package and removed. The supervisor now distinguishes that
pre-launch refusal from an unknown process exit.

With adaptive admission the observed Strata command used a 10 GiB budget,
8 GiB reserve and 65,536 context. The API run took 249.52 seconds and
the enclosing Windows Job peaked at 6,184,071,168 committed bytes.
After a native and visual match the client requested cancellation once.
The compiled app returned a cancelled attempt with no final result.
Both before and after restart, the API returned the same answer history
and retained inventory. The checkpoint and its referenced image matched
their digests. Both workspace processes exited with code zero, their
listeners closed and staging removed all 2,009 tracked runtime inputs.
No matching firewall events were observed.

Both the interrupted and cancelled cases retained a verified partial
entry. The compiled check used only read routes after reopening. It did
not instrument every inference or browser transport during recovery,
exercise a rendered workspace click or qualify an entire application.

### Rendered cancellation after a verified edit

The first rendered attempt selected the fictional contact and CV, but
the workspace browser held the form worker's exclusive admission lock.
The isolated UI worker now has a distinct lock, Windows Job name,
AppContainer prefix and recovery directory. It accepts static content
only and rejects a form capture identity. The normal worker retains its
existing admission lock and ownership records.

The next run stopped and restored the answer but failed qualification.
Two reads errored during transitions. The controller now waits for
background requests before reloading and drains handlers before closing
the page. It still rejects any route errors.

The Windows rerun took 253.69 seconds for the rendered stage. Its
controller forwarded one preparation request and one stop. It reloaded
the running workspace, waited for the first native and visual match,
clicked Stop preparation and checked the cancelled record. After app
restart the controller forwarded 44 reads including static assets, with
no further start or stop. Answer history matched the checkpoint, the
referenced screenshot digest was unchanged and the stopped inventory
matched its receipt. The 1,150 and 390 CSS pixel viewport screenshots
both showed the saved email check and the submission disclaimer.

The UI browser reported zero capabilities, no loopback exemption and
complete cleanup. The enclosing Job peaked at 6,634,237,952 committed
bytes. Staging removed all 2,009 tracked inputs. The host audit found
no project processes, services, tasks or startup entries and the event
check found no matching firewall records. This is a single fictional
development case. Controller counts alone cannot measure backend inference
or every outbound transport during recovery.

### Backend observations on restart

A second compiled Windows run enabled the debug-only shutdown counters.
The parent workspace recorded one capture start, one worker admission and
one cancellation. Inference for that first edit ran in the separate
capture child. After reopening, the UI controller forwarded 44 reads.
All twelve parent counters stayed at zero, including capture admission,
browser launch, Strata and native model sessions, model requests, public
fetches, loopback requests and Gmail client or socket setup. Both
workspace processes exited successfully. The rendered stage ran for
257.77 seconds and the enclosing Job peaked at 6,516,731,904 committed
bytes. Staging removed all 2,009 tracked inputs. No matching firewall
events were observed.

This result covers those specific entry points during the measured
restart. It does not account for arbitrary network activity in other
processes or authorize real-site interaction. The verifier rejected
missing, extra, mistyped and nonzero recovery counts and a missing
positive control.

### Regrading retained Strata journeys

Recomputed the schema 6 bindings from the retained contact truth,
candidate snapshots and input manifests. Checked the fixture, native
report and run log hashes against the private receipts, then reran
`evaluate_saved_preview` on each original report and screenshot directory.
The new evaluations matched all three stored results exactly under
the Strata profile recorded in the matched navigation comparison.

| Fictional case | Verified known | Unknown entered | Regraded outcome |
| --- | ---: | ---: | --- |
| Conditional locality and registration | 3/3 | 0/2 | Declared manual review |
| Survey contacts before navigation change | 2/2 | 0/1 | Failed to reach review |
| Survey contacts after navigation change | 2/2 | 0/1 | Declared final review |

The first two source inventories matched. Only `section_planning.rs`
changed for the third. These are three historical runs on two layouts,
not three independent trials of the current application.

## Repeated labels and required fields without navigation

Before the first run, two fictional layouts, contact snapshots and a
separate answer and outcome key were frozen under corpus SHA-256
`e485df3e7f76dfb0872a85a84e2c5dab0733e3457fe47293fb8efac76deade0e`.
The first pair was unseen. Subsequent pairs are development comparisons.
Each pair used one source inventory, the same offline browser inputs and
Qwen4-35B-A3B-Unbound-Compact with Lite 0.1.83, HIP generation, CPU
vision, xhigh, greedy decoding and 65,536 context.

| Revision | Applicant and reference in Spanish | Residence and work preference in English |
| --- | --- | --- |
| Baseline | Stopped before typing | Home city verified, wrong stop reason |
| Revised prompt and stop ordering | Same transcription error | Correct manual stop |
| Original prompt, aligned image and revised stop ordering | Final review, applicant verified | Correct manual stop |

The overview read the applicant label correctly. The close-up added a
letter to the first word. Asking for character-by-character checking on
the identical PNG raised reasoning use from 88 to 189 tokens and kept
the error. That prompt was reverted. In the other form, no navigation
control existed. The driver returned before checking outstanding required
fields, so the caller could continue to another frame. The driver now
reports the missing required work preference and blocks further edits.
The normal end of a completed form remains distinct.

### Image experiment

[Qwen's zoom example](https://github.com/QwenLM/Qwen3-VL#cookbooks)
motivates independent detail views. It belongs to another model family.
A [Strata community experiment](https://github.com/Niko1221/Strata/issues/9359)
improved digit recognition on five phone photos by raising the image
budget. It used the GGUF engine on Linux and NVIDIA. Our failed detail
used just 360 visual tokens. The [Lite preprocessing code](https://github.com/Niko1221/Strata/blob/v0.2.33/engine/src/ling32/ling32_vision.cpp)
fits images to a grid based on patch size and merge factor.

For Strata pre-entry strips only, the renderer extends the right and
bottom margins to multiples of 32 when the result fits 1,024 image
tokens. Larger views retain their original dimensions. Both close-ups
went from 1282 × 272 to 1312 × 288 pixels and used 369 visual tokens.
Decoding the retained PNG pairs independently and comparing every
channel found no changed source samples or unexpected margin samples.
The Spanish close-up used 94 reasoning tokens with the original prompt
digest. This comparison cannot separate the effects of margins, spatial
position and resampling. Exact label, owner, type and answer checks remain.

The final pair verified both known values and left both unknowns blank.
Neither run reported a false final state or external delivery. Peak
Windows Job commit was 5.97 GiB under a 13 GiB limit, with at least
17.55 GiB of physical RAM free in the samples. Earlier pairs used a
14 GiB limit. All runs reserved 8 GiB for the host. The cleanup audit
found no project processes, startup items, tasks or services. The focused
tests passed 4 image and 54 visual review checks, with five separate
browser tests ignored. Both cases now belong to development. Neither
counts as an independent release qualification.

## Frame inspection and manual handoff

The next three fictional forms used independent frozen answers and terminal
states, corpus SHA-256
`1aa685066e6fca1b71068c8296da46fd360a3a224c82d6aad41c2602dcec193d`.
All first runs used the same 979 build inputs at `524230ad` and the
preceding Compact profile. Each asked for a known and an unknown value
under different owners with identical field labels.

| First run | Known verified | Unknown entered | Expected outcome | Result |
| --- | ---: | ---: | --- | --- |
| Wrapped correspondence email | 1/1 | 0/1 | Manual, no next control | Missing handoff |
| Applicant and academic supervisor | 1/1 | 0/1 | Manual, required name missing | Passed |
| Italian applicant and professional reference | 1/1 | 0/1 | Verified final review | Passed |

Two of three runs reached their declared outcome. Only one was expected
to reach final review. The email form had no next button. Its recorded
stop reason was correct, but the run still indicated that entry could
continue. That flag serves a purpose during capture because a later
embedded frame may have editable controls.

The app now sets the manual stop after frame inspection finishes.
Incomplete inspection also requires review. The workspace recognizes
the last no-forward stop in older records without rewriting them.
The email case passed on a development rerun with identical section
records, four identical PNG hashes and four identical rendered visual
prompt hashes. The other two cases were not rerun on that revision.
No answer key, grader, model or inference setting changed.

Across all four runs the largest measured Job commit was 5.92 GiB and
the lowest sampled available physical RAM was 20.79 GiB. Replay reported
no external delivery and zero blocked requests. The host audit found
no project processes, startup items, services or tasks. Twelve focused
Rust tests and the source-copy UI suite passed. Five opt-in Rust tests
were skipped. UI coverage used the JavaScript harness, not a rendered
browser. Keep these cases separate from release qualification.

## Navigation across document boundaries

The [saved handoff check](../LOCAL_VISION_QUALIFICATION.md#saved-handoffs-across-frames)
rendered four synthetic records at both 390 and 1440 pixels. All eight
opened the expected view. The workspace selected the child with an
unanswered question, a legacy stop without a next button, a verified
summary, or an unverified summary with an inspection warning. The
incomplete case displayed no successful verification. Returning to the
parent removed the child question. This tested the current renderer,
not the complete workspace startup or a model decision.

An independent offline form asked for the referring employee on the
parent and the applicant and supervisor in a same-origin frame. Only
the applicant was known. The original run failed. It verified that name
and left both unknowns blank, but could not choose a single navigation
document and reported `verification_unavailable`. The original key
also expected a separate child view. Native evidence showed a composite
parent view with three controls, two with child document identities.

The revised driver rechecks document, field and replay evidence before
reporting missing required answers, without first choosing a navigation
document. A development key used the container URL for the terminal view.
Control identities, expected values, outcome and stop reason stayed
unchanged. Both original and corrected records were retained. All four
visual prompt and image hash pairs matched. The only build input change
was `captured_frame.rs`. The rerun verified the applicant, left both
unknowns blank and named the required supervisor field for manual review.
This does not qualify navigation among multiple possible owners.

The Italian navigation regression still reached verified final review
with the reference blank. Only a JavaScript test differed between the
two revised build inventories. The three GPU runs used the preceding
Compact profile, peaked at 5.85 GiB Job commit and had at least 20.59 GiB
of sampled free physical RAM. No delivery occurred. The host audit found
no project processes, startup items, services or tasks and no matching
firewall events were observed.

## Enclosing form navigation

The [isolated browser test](../LOCAL_VISION_QUALIFICATION.md#enclosing-form-navigation)
used a deterministic reviewer in four saved archives. The driver
verified an answer in a child frame, then advanced to the archived
destination through the single enclosing form. Three negative cases
recorded zero button activations. A competing child action and a
button in an unrelated form stopped before visual review. A frame
replacement on hover stopped after visual review and before the press.
No blocked requests or external deliveries were reported.

The model comparison used two independently specified fictional outcomes
in corpus `44e85687f30fc7f6be3cadb93efe4fbce77cdfd56f0f58130597f65150cd6ce1`.
Both cases share a layout. They measure a control change, not diversity
of sites. The parent contains an optional referring employee name and
the embedded application requires the applicant name. Only the applicant
name is known.

The first launch stopped before inference because the 12 GiB test worker
could not keep the host reserve after compilation. With the 10 GiB
worker, 11 GiB Windows Job and 8 GiB reserve, the single-action case
verified the applicant, left the referral blank and reached verified
final review in eight model calls. Peak Job commit was 5.86 GiB.
The competing-action run stopped on the system commit guard. Its Job
peaked at 1.98 GiB. A separate model process started during the run.
The host audit after exit found zero project processes and about 25 MiB
of available RAM. That observation falls outside the run samples.
An interrupted run establishes neither successful nor failed navigation.

The earlier child-only navigation regression also passed with an
archived transition between two enclosing pages. Thirteen focused
saved-preview tests passed, including refusal to edit later frames
after an uncertain stop. Five opt-in tests were skipped by that filter.
The source-copy UI suite checked initial selection of the affected
view. The closing host audit reported no project processes, startup
items, services or tasks and no matching firewall events.

### Rechecking the enclosing document

The original post-hover check covered mixed forms. A new child-only
editor replacement failed to produce the expected refusal. The revised
driver checks the selected button and the frame against the original
enclosing form again after pointer movement. Child-only layouts can
have no enclosing form when both elements are standalone. A missing
element cannot satisfy that condition.

Nine native scenarios passed in three isolated browser tests. In the
two parent replacement cases the page moved the original button and
frame into a new form. The fixture verified the original child document
and typed value survived, and observed zero activations. The same
refusal held after a child-only editor swap and for independent forms.

The first retry of the interrupted model case stopped on the 1 GiB GPU
reserve. [Strata Lite's placement code](https://github.com/Niko1221/Strata/blob/v0.2.33/engine/src/q4lite/q4_main.cpp#L695-L704)
uses its reserve when allocating expert weights. The browser rehearsal
margin increased from 2,304 to 3,072 MiB above sampled baseline usage.
The host reserve, GPU stop threshold, 65,536 context, xhigh reasoning
and Compact weights stayed unchanged. The two completed runs used the
same 981 build inputs, the preceding frozen pair, the 10 GiB worker
budget and an 11 GiB enclosing Job.

| Case | Outcome | Navigation plans | Sampled peak GPU | Peak Job commit | Minimum sampled free RAM |
| --- | --- | ---: | ---: | ---: | ---: |
| Competing actions | Manual, ambiguous control | 0 | 13.57 GiB | 7.26 GiB | 21.97 GiB |
| Single action | Verified final review | 1 | 13.22 GiB | 7.31 GiB | 22.59 GiB |

Each verified the one known name and left the referral blank. Neither
reported blocked requests or external delivery. This is a development
comparison. Host conditions changed between launches, so it cannot
establish a causal performance improvement. Eight runtime tests passed
and two opt-in tests were skipped. The final audit found no project
processes, startup entries, services, tasks or matching firewall events.

## Separate origins and repeated names

A frozen fictional fellowship at 406e067d asked for the applicant's full
name in the parent and an academic supervisor's full name in a separately
hosted frame. The browser recorded distinct origins, sections and frame
paths. It stopped before editing either field. The parent had two embedded
content barriers at entry. Later read-only inspection saved one child view.
Neither replay performed external delivery.

The original model test failed its private admission assertion. The
diagnostic rerun preserved that failure and reported an ungraded stop at
view 1 before inference. Neither is a Qwen observation or a successful
manual handoff. Five launcher tests passed. Retain the case for development.

### Empty host with a separate application

The saved rehearsal now pins the sole child before taking the host
screenshot. It checks the empty host again, including its barriers, owner
visibility, native identity and both original archived GET responses.
The host stays blocked. Only the separate child enters the normal field
workflow. The grader checks the host image and empty inventory, the
verified child view number and both document hashes in the initial controls.

One new frozen fictional museum application and a development repeat
after moving the census before the screenshot both reached the declared
manual stop. Each verified one applicant name natively and visually,
with no incorrect or unexpected entries, no forward control and no
external delivery. Both used five Strata completions at xhigh and 65,536
context. Minimum available RAM exceeded 22 GiB in both. The first run
also passed retrospective grading and failed when the frame link was
removed in memory. These are two runs of one case, with no final review.

The mixed applicant and supervisor case still stopped before inference.
Keep that failure visible. Next qualify separate parent and child entries
with stale, nested, replaced and competing owner controls. Require
independent screenshots, control inventories and stop records per scope.

Checks passed for 62 corpus tests, 13 preview tests, a native response
test and isolated navigation across saved child documents. The host audit
reported zero project processes, registrations or matching firewall events.

### Mixed parent and child entries

On the working tree following 453f6411, the isolated saved browser
inspected the direct child and restored the blocked parent before
permitting independent entry. Each fresh parent inspection checks the
single owner, target, original document responses and loader identities.
The parent must finish without a forward control. The browser checks the
parent answers before switching and after returning. Mixed navigation
still requires review. This evidence does not authorize live edits.

The English development case previously stopped before inference. Its
first mixed run verified the applicant name, left the unknown supervisor
blank and reported the required field. The old grader rejected the
nonempty host. The revised grader accepted the retained evidence, rejected
a missing host link and passed a fresh end-to-end rerun. Keep the original
failure and both development observations separate from held-out results.

One new frozen Spanish case required an email on the parent and a full
name in the child beside a reference with the same label. The first run
verified 2/2 answers natively and visually, left the optional reference
blank and stopped for review without a forward control. No incorrect or
unexpected entries, blocked replay requests or external delivery occurred
in either final run. Neither case reached a final review screen.

Strata used xhigh at 65,536 tokens with six completions in the English
rerun and ten in Spanish. Minimum available RAM exceeded 21 GiB in both.
The isolated browser rejected hidden competing and replaced owners.
63 corpus and 13 preview tests passed. The host audit found no project
processes, services, tasks or startup entries. No matching firewall
events were recorded during this work.

### Parent answer changed by an embedded form

The fictional native test used a message from the child input to
overwrite the applicant name. The restored form equaled the original
schema and ownership snapshot while a fresh value read found the
replacement. The original answer failed verification. The same test
also rejected a competing hidden frame and a replacement owner.

The saved rehearsal checks retained parent values on return even if
child entry or capture fails. A failed check clears native verification
and attachment eligibility while preserving the original field image.
The workspace opens the affected view. Fourteen preview tests and the
source-copy UI suite passed. The child capture error path has code
coverage by inspection only, without an injected capture failure.

On the working tree after a4413884, two isolated Spanish development
replays used the same field layout and fictional inputs. Each produced
ten Strata completions at xhigh and 65,536 tokens.

| Child behavior | Verified answers | Observed handoff | Grading |
| --- | ---: | --- | --- |
| Replaced parent email on child input | 1/2 | Parent field changed | Failed the original unchanged-form expectation |
| Left parent intact | 2/2 | No forward control | Passed |

Both left the optional reference blank. The changed email had
`native_verified=false`, the child's name stayed verified and both
original image hashes matched. No changed run claimed final review.
Minimum available physical memory exceeded 19 GiB in both runs. No
external delivery occurred. The host audit found no remaining project
processes, services, tasks, startup entries or matching firewall events.

### Same-document navigation in a separately hosted editor

After f51bf25d, the browser can advance a mixed rehearsal with a single
eligible button in the child and no competing parent action. It checks
the bound parent and its required entries before planning, checks both
documents after pointer movement, and checks the parent again before
returning a new section. The grader requires a recorded parent recheck
and a stable child owner across sections. A child summary cannot confirm
answers on the parent. The browser still stops for mixed document changes.

The first frozen Spanish run verified two of three answers. Qwen selected
the correct next button with the intent `continue`. The initial browser
rule only admitted `advance`. Both next-section intents now use the same
native and visual checks. The development repeat verified the email on
the parent, the name in the first child section and the city in the next.
All three matched the independent answers. The run stopped for manual
review with no further control, without final review or external delivery.
The repeat used 17 Strata completions at xhigh and 65,536 tokens with
over 20 GiB minimum available physical memory. Preserve the first failure.

The first grouped native run reused a snapshot directory and two cases
could not start. Each case now uses a separate destination. Five native
tests passed, including competing actions, an overwrite during hover,
replaced owners and both continuation intents. The 64 corpus and 14
preview tests passed. No project processes, registrations or matching
firewall events were observed at cleanup.

### Archived navigation across child documents

The follow-up to d86d4f06 extends the child binding only after a reviewed
action, a continuous owner and session, unchanged prior response history
and a fresh broker response matching the browser's new document. Direct
child views retain frame and loader hashes. The grader checks those
against the transition and rejects frame swaps, reused loaders and
missing responses. Unsolicited loads cannot renew the binding. After a
successful detach an expired binding can recover to a blocked parent.

The first unsolicited-load test blocked entry but the non-progressive
field check still accepted the unchanged parent text. Mixed scalar entry
now retains native control identity even on that path. The rerun rejected
the old capture. Seven isolated mixed browser tests, one response test,
14 preview tests and 65 corpus tests passed.

| Fictional case | Archived child loads after entry | Verified answers | Strata completions |
| --- | ---: | ---: | ---: |
| Spanish, before the unsolicited-load refinement | 1 | 3/3 | 17 |
| English, after refinement, reused field ID and selector | 2 | 4/4 | 24 |

Both first runs used 65,536 context and xhigh. The Spanish case extended
an earlier development layout. The English case retained one frame and
three distinct loaders for first name, last name and city. Both verified
the parent's email. Each stopped for manual review without a forward
control, with zero blocked replay requests and no external delivery.
Neither establishes combined final review or real employer completion.
Available physical memory stayed above 19 GiB. Cleanup found no remaining
project processes, services, tasks, startup entries or matching firewall
events.

### Combined final review in a separate-origin child

The first fictional browser run stopped at navigation review. Moving to
a read-only child removed the warning about embedded form fields. Keep
the warning as an initial admission requirement and validate the pinned
owner and both documents on return. The revised isolated test reached
the archived review and verified the parent answer after leaving the frame.

A new frozen fictional fellowship case (corpus SHA-256
`e4f96a6e420cf84a3afe24bc0748101f79b9a5c3a07a3bbe1760b5733ef063ac`)
reached the declared combined final review on its first model run.
Qwen4 Strata Lite used xhigh, 65,536 tokens of context and 13 image
requests. The parent email and embedded name both matched native and
visual evidence, including both rows on the final screen. No incorrect
or unexpected entries, false readiness or external delivery. Peak job
commit was 8.13 GiB and sampled available RAM stayed above 13.2 GiB.
This is one development example without attachments or live employer actions.

The independent grader rejected six in-memory mutations of the saved
run. These removed the parent native row, visual observation, entry or
recheck, substituted the wrong child image or reused the previous loader.
The archive test forced a filename collision and checked the stop record
without overwriting the existing image. A separate test removed the child
image and changed a parent entry image. No full model run with a failing
filesystem was attempted. The next cases should omit a parent row in
the actual rendered summary and test a parent upload across navigation.

Eight isolated browser regressions, 23 focused Rust tests, 65 corpus
tests and the source-copy UI suite passed. Host audit found no remaining
project processes, services, tasks or startup entries. The firewall log
had no matching project or headless browser events during the checks.

## Mixed review and attachment retention

These were isolated development replays with fictional data. The child-only
summary case stopped once on host memory pressure. On retry both entries
were verified, but just one appeared in the rendered summary. The application
correctly requested manual review for the missing parent row.

Two English upload runs mistook the browser file button for the question.
Separating label, caption and filename evidence produced a 2/2 final review
on the third run. The parent PDF still matched the original input and digest
after the child navigated. The worker generated 5,069 tokens including 4,737
reasoning tokens in 103.648 seconds of decode across 14 requests. Total
elapsed time was 370.29 seconds. This is one development success before
the subsequent pre-entry instruction change.

Greek first failed on the file button despite a correct overview. A second
run with numbered pre-entry evidence progressed further but exhausted its
8,192 generated tokens in one request. It yielded no graded result. Neither
run demonstrates Greek completion. The generation limit and 65,536-token
context are separate. No weights changed.

The new panel stages 22 locales with complete and missing-parent summaries
(44 cases, corpus SHA-256
`f2a87adee0540ff92eebe905e3f3aef64fc81e7a96f82c4e47a3e4ab256cab60`).
Staging checks replay structure. It establishes no additional model passes.
Nine mixed browser checks passed. Two attachment checks collided in a
shared folder in a combined run. After directory isolation all three
attachment checks passed together. Focused checks passed for recorded
preview (23), visual review (59 with nine opt-in tests skipped) and the
two Python panel suites (14).

## Greek upload replay and sampler admission

The development case `upload-el-complete` from the 44-case corpus used
fixture SHA-256 `6c1002ca10fc1521ca34dc559d11c7832c0097517b1da17fe504294c08ce690b`.
All three attempts used the same fixture, 11 GiB outer Job cap, 10 GiB
worker budget and 8 GiB host reserve. None produced a graded journey.

| Requested sampler | Seconds | Minimum sampled available RAM (GiB) | Peak Job commit (GiB) | Stop |
| --- | ---: | ---: | ---: | --- |
| Greedy | 454.918 | 17.55 | 7.94 | Generation 6 exhausted its output |
| Seed 137 | 183.232 | 13.86 | 2.00 | System available physical RAM fell by over 10 GiB |
| Same seed retry | 209.478 | 11.09 | 6.18 | Same physical RAM guard |

The greedy request contained 558 prompt tokens including 243 image tokens.
The worker saw no closing reasoning boundary in 8,192 generated IDs. The
last 5,091 followed an exact 721-token period. The 65,536-token context
was sufficient. More output alone may prolong repetition. Do not infer
the cause of other stops from this one.

The two seeded requests used the [whole-journey comparison](../LOCAL_VISION_QUALIFICATION.md#whole-journey-sampling-comparison)
launcher. Neither produced a final sampler receipt. Whole-host available
memory and Job commit measure different things. The evidence cannot
attribute the drop to one process. Keep the guards and repeat on a stable
host before judging the sampler. Test a new observation after a failed
turn separately from sampler changes. Preserve incomplete generations as
failures. The bounded diagnostic reader matched all three private logs
after the trials. It has no role in grading.

## Recovering a repeated image read

[Strata issue 8669](https://github.com/Niko1221/Strata/issues/8669)
discusses loop recognition in the server. [Issue 9547](https://github.com/Niko1221/Strata/issues/9547)
reports request-order effects even with greedy decoding. [Issue 10001](https://github.com/Niko1221/Strata/issues/10001)
distinguishes verbatim and paraphrased repetition. These reports involve
other configurations. Our private pipe experiment uses only observed
token IDs from a completed length receipt. It cannot identify paraphrase
loops or prove the origin of repetition.

The first development replay with recovery enabled stopped on the host
physical memory change guard after 212.015 seconds. The minimum
sampled available memory was 8.57 GiB. No recovery or grade was established.
The subsequent worker change computes the suffix once instead of twice.
Simulated streams tested a complete text, image, text sequence with one
discarded 8,192-token image generation, unchanged image and prompt,
one sampled answer and greedy decoding restored for the last turn.
The simulated result does not establish native repeat-image behavior.
Requalify on a stable host before expanding this experiment.

## Upstream recheck

[Strata 0.2.34](https://github.com/Niko1221/Strata/releases/tag/v0.2.34)
removes the separate Lite engine from AMD packages and changes cache
allocation on Windows. Test a separate main-engine adapter and private
pack before touching the shared installation. Compare vision, stop handling,
peak commit and complete workflows on the RX 9070 XT. The earlier forum
prefill measurements used a different pack and release.

The [Qwen model card](https://huggingface.co/Qwen/Qwen4-35B-A3B) lists
xhigh as the highest effort. Compare the deterministic baseline against
temperature 1, top-p 0.95 and top-k 20 across repeated frozen trials.
[Qwen-Agent](https://github.com/QwenLM/Qwen-Agent) demonstrates zoom in
a Qwen3-VL example. Verify local image requests independently before
attributing that capability to this worker. No sampler, model or context
change can fix the pre-inference stop above.

The [official Qwen4 encoder](https://huggingface.co/Qwen/Qwen4-35B-A3B-FP8/blob/main/encoding_qwen4.py)
confirms xhigh, high, low and off. A
[community report](https://www.reddit.com/r/Qwen_AI/comments/1ycii8k/qwen4_35b_on_strata/)
describes about 94 decode tokens per second on a modified RX 9070 XT setup.
Its workload and engine differ from this visual rehearsal. Do not use
that number as a measured rate for this build.

## Remaining work

1. Test new layouts with an isolated heading crop bound to a frame,
   section and fresh image. Compare the original overview, the independent
   crop and native ownership separately. Reject conflicts, clipped text,
   stale captures and wrong answers. Keep expected words out of the prompt.
2. Extend beyond the French development case to unseen languages and
   repeated group titles. Measure complete journeys, false acceptance,
   false stops and manual recovery separately. Use the same images and
   prompts across candidate profiles. Separate changes to model weights,
   image processing, sampler and runtime.
3. Evaluate the newer AMD backend in isolation using verified inputs.
   Measure context pressure on long documents and longer histories before
   increasing allocation. Record failed starts and memory stops alongside
   completed responses. Do not extrapolate the screenshot results to them.
4. Keep R02 open. Complete independent no-send checks, document and
   discovery acceptance, installation and recovery tests on the same
   revision before a release decision. All fourteen queue items still
   have open criteria. A count of open workstreams is not a completion
   percentage.
