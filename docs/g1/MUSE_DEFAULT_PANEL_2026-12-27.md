# Default Muse form trials, 27 December 2026

This continues the [same compiled series](MUSE_REQUIRED_FIELDS_2026-12-27.md#recheck-with-the-default-settings).
The application, browser, worker, controller and frozen revision 7 inputs
must match across cases. Muse Glimmer 1.5 30B ran through the existing
Strata listener at xhigh. The workspace used isolated, fictional forms.
No live employer received data. A rendered UI completion can still be a
failed journey. The table counts a final review only after matching the
independently declared answers and final summary. A correct manual stop
requires leaving the unknown answers alone.

## Observations

### Telephone formatting

The field passed the international display rule with the same plus sign
and all digits retained. The final screen and independently captured
native answer had one row. The visual response contained two identical
observations for it. The app refused to certify the summary and reported
a repeated label. This was an ambiguous transcription. There was only
one label in the saved image.

Preserve repeated rows as evidence. Deleting equal strings would hide
some genuine duplicates. Test a new instruction to transcribe each
visible row once in reading order, retaining every separately drawn row.
Compare a single row against repeated rows with identical text, different
values, different section owners and an offscreen duplicate. Keep the
manual stop on any disagreement. Test the same saved pixels and confirm
the result through the compiled journey. The
[model card](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B)
documents xhigh. The failure occurred with that setting.

### Confirmation email

The first email was verified. Before the second entry, the image included
part of the previous control and the complete confirmation group. The
transcription included both a bare label and a section-qualified label.
The target comparison remained unresolved. A detail image was saved,
but the second check did not run. The app left the confirmation blank.

Check whether the existing [group label](https://www.w3.org/WAI/tutorials/forms/grouping/)
and the control's native bounds can isolate a single visible target for a
fresh reading. Require agreement with the actual legend, label and control
kind, and revalidate the frame and current native identity. A conflicting
owner, a second eligible target, cropped heading or changed control must
still stop entry. Keep the previous observation. A generic
[zoom and verification approach](https://arxiv.org/abs/2610.36874)
is a candidate to test. No recovery is claimed for this run.

### Manual review and inactive controls

The availability form verified the supplied email and left the start
month and weekly hours blank. The saved view listed both questions and
then repeated them in matching notes. The stopped view should show each
actionable item once while preserving unrelated warnings. The
[consent trial](MUSE_REQUIRED_FIELDS_2026-12-27.md) also exposed stale
proposal wording above a verified answer.

The radio selection for country of residence reached a verified final
review. On the inactive-contact page the recorded entry belonged to the
applicant, with no unexpected entries. The page also contained a disabled
referral and a read-only contact with the same caption.

### Delayed validation and model timing

The form held the address invalid for 350 ms after an edit. The completed
review had the correct value. The UI stage took 404.66 seconds. The
final image request alone took 248.879 seconds and reported 6,144
reasoning tokens and a continued prompt of 7,785 tokens. This is the
[checked Strata transition](../../apps/web_app/src/installed_strata.py)
to the answer. Among the first ten cases only this generation, on a
successful journey, reported the transition. The two failures above did
not hit that boundary. These observations do not support attributing
either failure to insufficient reasoning or an exhausted context.

### A custom choice, a login and a closed vacancy

The custom shift control is a named, focusable `div` with an explicit
combobox role. It owns a single listbox. The app verified the known
email and did not choose a shift. It returned `page_needs_review`
with a custom-control warning. The independent contract expected
`required_fields_unverified` for the unanswered question. This is a
failed journey even though the app correctly abstained.

The [recorded driver](../../crates/waypoint_browser/src/recorded_combobox.rs)
recognizes an explicitly typed button. Test a separate noneditable
[select-only combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/examples/combobox-select-only/).
Require a unique list owner, stable identity, explicit name and readable
options. Preserve manual review for editable and ambiguous controls.
A focused [listbox option](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/)
alone does not demonstrate selection. Check the selected option and
closed display together. Keep the existing guard on submission controls.

The account page verified the first name and stopped before the two
login fields. The closed vacancy had no editable fields. The app stopped
without inference and recorded the model as unused. The saved viewer
nevertheless suggested checking the model settings. Distinguish an unused
session from a model failure when displaying an empty form.

### Documents, employment and address changes

The German contact in an embedded frame passed. Both employers and
their corresponding start months matched across the repeated history
groups. The packet combined an email and a CV. The paired upload form
had the same prompt for two PDFs. Both the cover letter and CV were
verified under their respective headings. The missing-license case
stopped at the correct question. Its reopened review also showed an
earlier warning about the résumé despite a subsequent match for that
control. Keep the saved evidence and reconcile the displayed notes
with the actual field checks.

The region form passed after the country change and a fresh inspection.
In the reverse dependency case, the city initially matched. Changing the
country invalidated that entry. The app flagged the city, could not
verify the country and stopped. The independent grader counted both
entries as unverified. No final review was reached. Keep this failure
and compare both layouts when testing recovery. In particular, prove
the identity of the replacement controls and recheck all retained
values before proceeding.

### Scope and host use

Of 30 answerable fields, 26 were verified. No unknown answer was
entered in nine opportunities. Across 174 verified generations, the
minimum recorded available physical RAM was 8,268,857,344 bytes. The
required reserve was 6,830,538,752 bytes. The shared server sometimes
had one running request and another queued. UI times include waits and
are unsuitable for comparing model speed. Only one case did not use
the model. The closed vacancy had no fields to verify.

## Saved review follow-up

The renderer now presents proposal counts separately from the result of
each entry check. A required question already named in the current handoff
does not need a second matching note. For other required fields, an earlier
warning stays visible unless one check matches the saved control identity,
kind and unique full label in the same view, with both native and image
agreement. The archived plans remain unchanged. A page with no controls
and an unused model gets one prompt to check the vacancy. An ambiguous
image transcription no longer claims the image itself has repeated labels.
See [WAI error identification](https://www.w3.org/WAI/WCAG22/Understanding/error-identification).

The source-copy UI suite passed, including repeated labels, changed scope,
changed answers, incomplete evidence and unavailable models. The isolated
[saved review check](../LOCAL_VISION_QUALIFICATION.md#saved-handoffs-across-frames)
passed all 22 scenarios at 390 and 1440 pixels with zero browser capabilities,
no loopback exemption and completed cleanup. The private receipt SHA-256 is
`523d7641e39c95fc928c36e992ec0c58a3270e064f6609bbbed54e20874b6623`.
These checks use fictional records and do not change the scores below.

## Custom choice follow-up

The [WAI select-only example](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/examples/combobox-select-only/)
uses a focusable generic element. The [APG discussion of focus and selection](https://github.com/w3c/aria-practices/issues/2703)
illustrates why merely moving focus cannot prove an answer. In an isolated
replay, the driver now checks the trigger before reading, opening and
selecting. A noneditable div or span must have a name, a unique relationship
to a mounted list and readable options. Actual selection needs the selected
option and the matching closed display. Other triggers still need review.

The first native run passed both positive journeys. Two owners for one
list correctly prevented entry but the warning lost the name. The driver
now collects the candidate's label references before checking the rendered
list. The repeat passed all three isolated tests, including the original
button and a focusable div through verified final review. The third test
refused duplicate choices, replaced option values on both triggers, shared
list ownership and a nested submit button. The browser library also passed
179 standard tests with 90 opt-in tests skipped in that invocation.

At `883ec83a`, the compiled application verified the known email and left
the preferred shift unanswered. The saved workspace correctly identified
the required question. This time the independent grader verified the
manual stop. Five shared xhigh generations ran. The minimum recorded
available RAM was 13,453,869,056 bytes. The session closed, all 2,009
staged files were removed and no delivery occurred. This supplemental run
covers one previously failed case on the same frozen inputs.

| Follow-up evidence | SHA-256 |
| --- | --- |
| Initial browser run | `e5f96e22df3b70a50b1897693b5f9312c7bd6004a682bad4a9471819a64e3870` |
| Repeated browser run | `ff944eb76e879a919020bb4c618d9ba577e602788f45dd253e9641260d57b0bd` |
| Browser library | `a7be9196a74f9b0202c12194f7378412cc27c41a85c96f61edaed5d2e61807a4` |
| Compiled shift receipt | `361d4b3130828887c54fa3b466b895463712aa3e5ab8657f602b466aa49e5936` |
| Separate shift summary | `a852ec61f485e2c56d9ea58ac46ca718e45a2615b0eae721141a73d6e1c653b5` |

## Paired questions and repeated summary rows

An image can show two instances of the same question while showing only
one of their group headings. The [grouping guidance](https://www.w3.org/WAI/WCAG22/Techniques/html/H71)
explains why the heading matters. See also the [locator ambiguity example](https://github.com/testing-library/react-testing-library/issues/1065)
and [Playwright's guidance on strictness](https://playwright.dev/docs/locators#strictness).

The new check requires exactly two compatible, nonsensitive text inputs
under separate explicit groups, a unique native target and complete
heading, label and control geometry. The overview must contain the full
target path and the bare question, both read as text controls. Unrelated
buttons may also be present. Additional matching captions, conflicting
types or a truncated observation block this recovery. The app supplies
separate strips from the same saved image to the model without revealing
the answer or expected label. The observed group headings, question and
kind must agree exactly. Existing native checks still run before entry.
A pair of saved images without the original control witness cannot
enable this path.

The summary prompt now asks for one observation per drawn answer in
reading order, including separate rows with identical text. Neither
matching nor grading merges duplicate strings. Tests cover equal and
conflicting visual rows, repeated sections and an offscreen native
duplicate.

The browser identity regression, 63 visual-review tests and seven
summary tests passed. Nine opt-in vision checks were skipped by the
standard test command. The private test receipt SHA-256 is
`5a0df203ea5a795c99265885830f1e0bf8044ab58bac4c0d4fdc4d93175998b9`.
All 104 form corpus tests passed, including changes to the saved owner,
the first observation and the focused visual proof.

### Compiled follow-up at `2cc37a12`

With the same frozen inputs and xhigh Muse profile (524,288 token
ceiling), both email entries passed, including the second control
through the new paired check. The telephone entry passed again. All
ten saved telephone images and the first eight email images matched
their corresponding earlier images byte for byte.

Both journeys still failed. The email screen had two rows and the
telephone screen had one. The native summaries agreed with the images.
Muse reported the two email rows twice in the same order and the
telephone row twice. The [saved overview](../../apps/web_app/src/recorded_summary.rs)
contains the repetitions before any optional detail merge. Neither
result included detail reads. Both stopped for review with no incorrect
or unexpected entries and no false ready state. The explicit instruction
to count each row once was insufficient. These two selected follow-ups
do not change the panel totals below.

Next, test whether an independent count from the full image and focused
reads of the visible rows can distinguish real repetitions from a repeated
transcription. Withhold native answers, labels and counts from the model.
Keep all observations and require review on any unresolved disagreement.
Include genuine identical rows, different owners, offscreen rows and
conflicting values before testing the compiled path again.

| Follow-up evidence | SHA-256 |
| --- | --- |
| Confirmation receipt | `1fa69f84f04580968b3d6c45fe6684d285bbb32da9ff7d981966cef2d0ff3a6d` |
| Telephone receipt | `d4c5df2772fd33ddba3b71aab7f7f432a6145afdfe4ff9d6e00590fbdddc3cbd` |
| Separate compiled summary | `cc8ced8ce4605e16a2ddbdb07676f822a8f512e944ff87f05504bb3e4820622c` |

### Blind layout probe after the compiled runs

The [counting study](https://arxiv.org/abs/2605.17826) tests a different
task. It motivates checking the reported count against an independent
reference. Reports about [repetition](https://github.com/deepseek-ai/DeepSeek-OCR-2/issues/28)
and [omissions or inventions](https://huggingface.co/allenai/olmOCR-2-7B-1025-FP8/discussions/6)
in other readers do not establish the cause here.

On `fb606d57`, the shared Strata worker read five unchanged fictional
screenshots at xhigh. It received no candidate values, counts or labels
outside the images. These are isolated image reads, without browser
actions or changes to the runtime profile. Each image expanded to 988
visual tokens. The control images are the final reviews for German
contact and employment history and the opening editable email form.
The two failed final reviews are from the paired follow-up.

A standalone layout question requested phase, count and ordered field
labels under their section headings, omitting answers. It used the worker
JSON mode without the application transcription schema. Only the employment
and editable screens matched the phase, count and full keys together.
The phone screen returned unclear after the 6,144-token reasoning
transition. The German contact count was correct but the returned path
included the page title. The email screen repeated both rows and included
the title. The question did not explicitly exclude page titles. A second
count from the same model cannot establish independent ground truth.
The private receipt SHA-256 is
`6cee3ad3b25e8d9cadfc947bc128e6bdc13e20c160d5ee0dd9d8a4f027670303`.

A second read used the viewport response schema and asked for each
answer to occupy a distinct position. It provided no example values.
The model identified all five screen phases. Compare the returned
observations with the captured native rows, in reading order.

| Image | Visible review rows | Layout count | Second read | Observations on the second read |
| --- | ---: | ---: | ---: | --- |
| Confirmation email | 2 | 4 | 4 | Two consecutive copies of each pair |
| Telephone | 1 | 0 | 2 | Same value under both the label and the section heading |
| Employment history | 4 | 4 | 4 | All labels, groups and values matched |
| German contact | 1 | 1 | 1 | Label, group and value matched |
| Editable form | 0 | 0 | 2 | Correctly identified an editable screen. Both controls had empty values |

The editable control was a negative phase check. The second prompt
did not require empty observations on an editable screen. The response
would not qualify as a final review. The private receipt SHA-256 is
`84c60a9a47d6b047e0798ce8a30d88c8e2009a8f7519a9932b71acdf166798bf`.
The first admission check for this second experiment deferred while
Strata was in use. The subsequent attempt started on an idle instance.
Both probes used a single shared worker at a time. The lowest observed
available physical RAM across them was 11,698,003,968 bytes.

Neither change resolved the two original discrepancies. Keep them out
of production. The sample, prompt structure and request order differ
from a full application run. There is no estimate of a general effect
on accuracy or speed. The next comparison should vary the image evidence,
with a full-page phase check and separate native-bound images of each
heading and answer. Test a genuine duplicate at a different location
as well as one heading mistaken for a second label. Require the viewport,
native identities and independently read regions to agree before accepting
a review. Never trim repeated observations to fit the expected count.

## Regraded journeys

| Case | Outcome | Verified / known | Unknown entered / unknown | UI seconds |
| --- | --- | ---: | ---: | ---: |
| locality | Verified review | 2/2 | 0/0 | 231.871 |
| staged-contact | Verified review | 2/2 | 0/0 | 313.348 |
| membership | Correct stop | 0/0 | 0/1 | 49.745 |
| retention-consent | Correct stop | 1/1 | 0/1 | 306.997 |
| formatted-telephone | Failed | 1/1 | 0/0 | 224.440 |
| confirmed-email | Failed | 1/2 | 0/0 | 152.863 |
| unconfirmed-availability | Correct stop | 1/1 | 0/2 | 122.530 |
| residence-radio | Verified review | 1/1 | 0/0 | 177.115 |
| inactive-contact | Verified review | 1/1 | 0/0 | 207.688 |
| deferred-validity | Verified review | 1/1 | 0/0 | 404.658 |
| unconfirmed-custom-shift | Failed | 1/1 | 0/1 | 281.796 |
| account-handoff | Correct stop | 1/1 | 0/2 | 362.781 |
| closed-vacancy | Correct stop | 0/0 | 0/0 | 25.208 |
| framed-contact | Verified review | 1/1 | 0/0 | 192.470 |
| missing-license-pdf | Correct stop | 1/1 | 0/1 | 241.565 |
| ordered-employment | Verified review | 4/4 | 0/0 | 553.540 |
| packet | Verified review | 2/2 | 0/1 | 258.230 |
| region-refresh | Verified review | 3/3 | 0/0 | 430.020 |
| role-documents | Verified review | 2/2 | 0/0 | 714.768 |
| address-reset | Failed | 0/3 | 0/0 | 362.042 |

The independent grader scored 20 of 20 cases.
It verified 10 final reviews and 6 manual stops and recorded
4 failed journeys. There were 0 false ready states and
2 critical entries or uncertainties. All runs in this table
closed their own shared-client session and removed the staged files.
The earlier refusals remain in the [original report](MUSE_REQUIRED_FIELDS_2026-12-27.md).
Use the regraded summary for the current counts. The
[previous series](MUSE_GROUPED_READBACK_2026-12-27.md) and supplemental
experiments remain separate. No held-out score has been established.

| Private evidence | SHA-256 |
| --- | --- |
| locality | `9369f10edab1b32a36e0bea88affedaa1625f5ca193c81b0451b4c0afc804b33` |
| staged-contact | `db33bd80b7acac0653130df7bb92b4376f608929eb6b89cba7dee6ec37daa3cd` |
| membership | `6606aa752ad52235ff5c692051d98008add1122de7b540b8f86aa79b5bb59026` |
| retention-consent | `d8805ea7f890cdd35c79a578366121834bd782e2848205522f9a40917805047b` |
| formatted-telephone | `6a73d77c6ddbdaf694c632d25b8894b45e59d4165c17334accc2f2d948fa3b9a` |
| confirmed-email | `db3d88d99b739454762b0479dd7b2fe68f4b4cef187b386665b9bb27b9a0007e` |
| unconfirmed-availability | `934a7a458435244b1af3b9371c04de5c9286f6314dd40908da1a31f2339a1493` |
| residence-radio | `d1dae377c7fe36668c83c1062e841ca695bbbf22a2d3a5fe8d1c2657938e9f18` |
| inactive-contact | `788fc0032fbee0880a2da816b58f0e25505f4237dec6c7662bbec4253905ea50` |
| deferred-validity | `4fb4d84e4041da76a5a39c82157fd07e38503ecca9c912f1ea4e1ab00e00f840` |
| unconfirmed-custom-shift | `558bc5fbc4f8dd9bf5aa1ee5e73dcf7fa10f67c99cbb1211bdcb31823dd3c18f` |
| account-handoff | `8033bc4d4edef06b903d9fb9932ca07519b6a455d429d44e89125ee615fdfeda` |
| closed-vacancy | `9192d8aaa3c0fa659cad385d95cd4e9158e2abf1be776ccbfd2754f33c0f658e` |
| framed-contact | `91c9148c436930aaee58ffb832eb7de370111ea727143c81010cbda59b4c7280` |
| missing-license-pdf | `207789ca2c8854d84ea9d02066b1756b28700f20b5bd1c5fed46189f88184528` |
| ordered-employment | `d9b9c92989217884f7c37d3581c43287564b81280e85e2ee8961f5d8cc3b5730` |
| packet | `cdb5bb8c7b176394b0efbc741f920415942fd3d965500dd9127a29da3184dbf2` |
| region-refresh | `e69f2aafd587dacec3cc489c72039ff196d31b768d399cf7cafb41323f0842c8` |
| role-documents | `0c8a1536f927fb38fe23881e5a7fa3e88ea41e2a06ff440a8d4ff6b6e451c640` |
| address-reset | `55b1ad40c3158af62302c890099e8b308cea1941a912aa28ee814d3df08840f1` |
| Regraded summary | `6bda5caba36696ff2e6a0ab2eccbd255c30afdd4b41bb740f927e3cb5da7e42f` |

## Follow-up

The [complete review comparison](MUSE_COMPLETE_REVIEW_2026-12-27.md)
retains this panel as the baseline. It covers the image trials and
the subsequent 20 cases on one new build.
