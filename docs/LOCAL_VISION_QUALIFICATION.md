# Local visual field-review qualification

## Choose a check

Start with the first affected behavior. If a change spans selection, entry
and storage, drive the rendered controls and reopen the saved attempt.
An integrated run can also cover its component checks when source, model,
browser, UI and fixture inputs match. Keep independent comparisons and
the full release matrix. Run GPU checks separately from builds.

| Changed behavior | First check | Evidence to keep |
| --- | --- | --- |
| Visual prompt, worker or comparison | [Frozen frames](#frozen-strata-review) | Transcription, incorrect acceptances and abstentions |
| Application link suggestions | [Multiple employers](#multiple-employers) | Eligible URLs, exact labels, page status, stale suggestions and non-read requests |
| Contact proposals | [Isolated contact form](#mapping-before-entry) | Model decisions separate from exact matches |
| Reviewed career entry and archive | [Mixed employment rows](#mixed-employment-rows) | Selection, source links, field values, visual differences, reopened evidence |
| Career records and repeated employers | [History suggestions](#career-history-suggestions) | Checked record, component, exact value, stale results and interruption |
| Repeated labels | [Caption check](#identical-labels-for-different-people) | Resolve missing or ambiguous crops before inference |
| Residence scope | [Caption matrix](#current-and-former-residences) | Missed holds and unnecessary holds, then independent model decisions |
| Native identity across successive reveals | [Handler exercise](#consecutive-required-questions) | Original and changed controls, including hidden fields |
| Approval or recovery across reveals | [Narrow workspace](#three-reviews-in-a-narrow-workspace) | Earlier values preserved, fresh approval, reopened records |
| Saved job, interruption or redraw | [Workspace cases](#choosing-a-workspace-case) | Select the specific mutation and compare against an unchanged run |
| Stop a preview during field inspection | [Compiled preview recovery](g1/FIELD_INSPECTION_STOP_2026-12-28.md) | Cancelled record, reopened copy, field sample and screenshot digest. No model required. |
| Retain answers on a long page or across frames | [Saved form cases](g1/RETAINED_ANSWER_COST_2026-12-28.md#repeat-on-windows) | Compare key events, native control identities, values and exact attachment bytes. |

## Career history suggestions

Use the [Strata pack and engine settings](RUNTIME_SETUP.md#strata-search-planning)
and the verified private headless bundle under `target`. This check does
not need the vision projector.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite history-advice --strata --browser-bundle $browser
```

The runner opens a local fictional page in an isolated browser. It exercises
record selection, section interpretation, whole-form suggestions and answer
checks through the application handlers. It also checks a reload with
identical pixels and fresh document identity, a profile edit and cancellation. The test stops at
suggestions. Measure field entry and visual verification separately.

## Multiple employers

Run each command separately against the verified Windows headless bundle.
The first tests native ownership without loading a model. The second uses
the registered Muse profile through Strata. The browser has no network
capabilities. No suggested link is opened.

```powershell
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --native-link-owners
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --native-link-ranking
```

The ranking check uses the application's saved-role advice on fictional
English and Greek pages. It checks the complete eligible inventory, a
whole-document image, an independent text check, the single expected
suggestion, coverage and rejection after a reload at the same URL. Keep
the image hashes and worker receipts under the private run directory.
The tests for `--native-page-advice` (single opening) and
`--native-regional-pages` (viewport and document) remain separate controls.
These are development comparisons. Measure unfamiliar employers, closed
openings and downstream form completion independently.

The three page checks sample available physical RAM before starting the
isolated browser. With space for the installed worker and wrapper they
can use a verified listener or start privately. With less headroom they
admit only the existing client and browser budget and require a verified
shared listener. A missing listener stops this run. The server still
checks queue availability, active model, context, vision and memory.
After a private worker exits, the next case can wait up to one minute
for measured headroom before opening its browser. This test-only wait
does not retry a model request. The worker's live checks remain in force.

## Embedded form review

Use the verified Windows headless bundle and the same isolated native
runner as the employment wizard. This check needs no model.

```powershell
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --native-embedded-review
```

Compare the four pairs of screenshots with the field identities and
navigation decisions in the private results. Unrelated sidebar changes
should preserve review. Replacing the frame should stop navigation and
entry even when the image stays identical. The form-only case should also
stop both actions when the original input nodes move into a cloned form.
The serialized schema must remain byte-identical. The `during_scan` case
makes the same change after field reads and before publication. Require a
fresh scan, the change warning, invalidation of the old review and two
empty inputs. The sidebar redraw at the same point should preserve the
review without a warning. The `question_edit` case changes only the
first label's text node. Require the refreshed label, the change warning,
retirement of the previous review, unchanged selectors and two blank
fields. A separate open shadow root
tests changes to instructions. See the [measured cases](g1/EMBEDDED_REVIEW_2026-12-18.md).
The same run [reopens a partial attempt](g1/LATE_LISTING_2026-12-18.md)
after the saved job changes between two field commands. It checks the
archive during duplicate indexing and expires the same session twice
to detect repeated interruption records.

### Cross-origin frame classification and recorded entry

```powershell
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --native-origin-review
```

This offline check uses only sealed fictional HTTPS responses. Inspect
`external.png` and `restored.png` against the receipt. The separate-site
child must contain the fictional answer and the parent field must stay
blank. Both fields share a selector and a label. A selector from the
other scope must be refused in each direction.

Inspect the other three images for the same-site subdomain cases. A native field and a custom question must produce
the specific form warning. A passive panel should retain only the general
frame obligation. In all three cases the parent should expose only its own
blank field. Only the separate-site case enters a value. None invokes a model.

For model-directed entry, use the same offline browser bundle and the
configured Strata environment. Run each layout separately.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-sections --cross-site
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-regions --cross-site
```

Add `--overview-only` to test the complete child form without close-ups.
Two other whole-frame modes also disable close-ups. Use one switch at a
time. `--structured-overview` asks for a separate list of enclosing headings
and checks all four original controls, including both blank values.
`--dense-overview` keeps the standard prompt and requests a 125% raster
from Chromium without resizing the viewport. For these fixtures, require
a 1125 by 775 PNG matching the model input digest. Inspect the retained
observations and report failures even when native entry was correct.
Use `--heading-probe` separately to test isolated section headings against
the fixture's independent answers. Keep both the original overview grade
and the wrong-answer checks. A correct heading alone cannot establish
which email address belongs to that section.

For a paired image-size experiment, repeat the same `--heading-probe`
command with `--double-headings`. Only the isolated heading changes. Each
sample becomes a 2×2 block, preserving alpha and the original margins in
proportion. This adds no new visual detail. Compare the source capture
digests and rendered prompts before attributing any change to scaling.
Record image tokens and exact matches for both runs, including failures.
Keep this experimental setting separate from production review.

The `contact-similar` case places the reference first and reverses the order
of the controls between sections. Both headings start with the same word.
The `contact-fr` case places an emergency contact before the applicant,
with identical French field labels in reverse order. Both cases repeat the
child form's controls in the parent. Use the same verified browser bundle
and model profile. Count wrong-person entries independently of visual
transcription errors, including punctuation and diacritics.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-similar --cross-site --heading-probe
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-fr --cross-site --heading-probe
```

Keep the private `heading-source-N.png` section captures alongside the
`heading-N.png` model inputs. The launcher checks each source digest against
the native record and each crop digest against the inference frame. The
browser recaptures the section after reading it. Older runs without source
images cannot establish this additional check.

For a controlled sampling comparison, repeat a cross-site command with
`--vision-seed 137` or another preselected integer from 1 to 4294967295.
Omission keeps the greedy baseline. Only the test binary's visual reader
changes. Contact planning must remain greedy. Compare the image hashes,
rendered prompt hashes, reasoning tokens, full comparison and independent
negative checks. Retain every failed seed and use fresh held-out layouts
before promoting a profile. [Runtime audit](g1/QWEN_RUNTIME_2026-12-18.md)

Check the entered frame identity, native answers, blank reference fields
and all four blank parent controls. Report blind overview transcription
and close-up recovery separately. A close-up cannot clear a failed
overview mismatch check.

## Whole-journey sampling comparison

For a frozen schema 5 or 6 case, run `tools/qualify_private_rehearsal.py`
with `--strata`, `--fixture`, `--corpus` and `--case-id`. Preserve the same
case, engine, worker, host reserves and deadline. Register seeds before
testing. Repeat the command with `--strata-seed 137` to apply the
[Qwen thinking sampler](https://huggingface.co/Qwen/Qwen4-35B-A3B)
to every text and image turn. This option is separate from the vision-only
experiment above. Omission explicitly clears inherited rehearsal seeds.
The grader derives the expected sampler and both profile bindings from the
requested seed. Supply the original `strata_seed` when regrading a saved run.

Compare first attempts and declared manual stops separately. Inspect the
first divergent observation before attributing later differences to the
sampler. A length failure reports the request number, expanded prompt,
image and generation counts, closing reasoning boundary and the longest
exactly periodic token suffix. The suffix can include a partial last
period. It describes repetition without revealing text. The failure log cannot
authorize a retry or establish a correct response. For the greedy-start
condition, track the [experimental image recovery](RUNTIME_SETUP.md#experimental-strata-rehearsal)
in the native receipt. Compare recovered reads and discarded tokens
separately. A completed retry is never a first-read success. Never grade an
unfinished answer as an observation.

## Model-selected order in a saved form

The experimental planner receives the captured view and a numbered list
of independently eligible questions. It can order them or request review.
It cannot change the answers, control identities, permissions or delivery
state. The browser resolves an open dropdown first. A changed form ends
the current plan. A new view starts a new decision.

Use the configured Strata shell and the existing verified browser bundle.
Stage one development panel and reuse it for both conditions.

```powershell
$root = py -3.13 -B tools/freeze_form_development_panel.py --browser-bundle $browser
$case = 'confirmed-email'
$common = @('--strata', '--fixture', "$root/$case/model-fixture.private.json",
    '--corpus', "$root/corpus.private.json", '--case-id', $case,
    '--candidate-snapshot', "$root/$case/candidate.private.json")
py -3.13 -B tools/qualify_private_rehearsal.py @common
py -3.13 -B tools/qualify_private_rehearsal.py @common --model-entry-order
```

Only contact-only cases with a nonempty profile get the additional
`model-fixture.private.json`. The usual preparation fixture is unchanged.
Select cases with at least two eligible fields on one view. The runner
rejects an ordering experiment that exercised no ordering decision. Review
`fact_plans[].entry_plan` alongside the native observations, including
conditional reinspections. Report whether the proposed order actually
differed from the original field order. An identical sequence can verify
the protocol but cannot demonstrate an improvement.

Use the default job sizing for ordinary trials. An explicit
`--job-memory-gib` caps the entire tree. The browser and wrapper need
at least 1 GiB beyond the nested worker budget. The launcher clears stale
form budget overrides. Inspect `job_budget_bytes` and `worker_budget_gib`
separately. Whole-host available memory can change for unrelated reasons.
Automatic Strata trials select a total Job limit of 11, 13 or 17 GiB after
the host reserve. The supervisor checks again before launching. The worker
may select a smaller tier when memory availability changes.

## Text detail scale comparison

Use the [pixel verification interpreter](CLOUD_DEVELOPMENT.md#grouped-readback-cpu-checks)
and run the same frozen Strata case twice, changing only `--strata-detail-zoom`.
Keep the seed, corpus, manifest, candidate and runtime identical. The test
switch doubles each sample of the entire separated pre-entry text detail
when the aligned result fits 1,024 image tokens. The original overview,
source detail and bound regions remain available. Look for
`focused_control_read.view = separated_pixels_2x` in the private result.
The launcher rejects an unused switch. Compare the actual field, section
and terminal outcome, including any earlier stop. This experiment and
model-selected ordering are independent. The [compiled development
runner](FORM_EVALUATION.md#saved-candidate-cases-in-the-compiled-app)
also accepts this switch. Unlike the single-case comparison, a compiled
panel can include manual stops and controls with no eligible text detail.
Inspect the recorded enlargement count on each case. Check the original
and enlarged final review separately under `final_summary.overview_image`.
Retain the original image hash and the rendered prompt hash when comparing
summary readings. See the [paired results and next
cases](g1/FORM_REHEARSAL_2026-12-26.md).

## Saved handoffs across frames

Run `py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --saved-handoff`
with the [isolated browser setup](#replay-a-stopped-review-in-the-compiled-workspace).
The test loads the current saved-form renderer and styles into an isolated
document without a server or model. Check the initial view, the missing
field or warning, absence of false verification and switching back to the
parent page. The receipt binds 24 screenshots across 390 and 1440 pixels.
In the entry-image case, check for one warning naming the field. Open
the summary and return to the same embedded view. Neither view should
claim image verification when evidence is missing.
Check the mixed-document view for a named missing file, a separate verified
attachment and an unrelated note. On a single saved page with no editable
fields and an unused model, expect a prompt to check the vacancy. A model
startup failure must still show its own warning.
For a required field, verify that the scoped label appears once, unrelated
warnings remain visible and the control to return to the stopped view works.
Only a complete inventory with unique, unshortened labels can identify
the required fields in the notice. Incomplete evidence retains the broader
review prompt. Opening a stored attempt never enters an answer.

These are synthetic view records. Exercise entry and navigation separately
with a frozen rehearsal. A same-origin frame can appear in the parent
inventory. In a composite view the terminal document belongs to the
container, while each child control retains its frame owner and document
inside its logical identity. Distinguish that case from independent captured
frames with separate view numbers. Preserve any incorrect test assumptions
and reclassify corrected cases as development.

### Enclosing form navigation

The ignored Windows browser test
`composite_navigation_requires_one_stable_enclosing_form` uses the
same private engine configuration and interpreter bindings as
`planned_navigation_binds_both_embedded_forms`. Use a fresh private
directory under `target` and an owned, memory-bounded test job. The
test builds four fictional archives and checks activation in a
zero-capability browser. It supplies a deterministic reviewer, so
measure model decisions separately.

For the mixed parent and child case, keep these checks distinct.

- A single parent form contains the optional field, frame and
  non-submit forward button. An archived destination must be
  witnessed after the action.
- If the child also offers a forward button, source ownership is
  ambiguous. Neither button should be activated.
- If the button belongs to another form, its label does not establish
  authority to advance. Inspect both forms without activating it.
- If pointer movement replaces the frame, the old observations expire.
  Require zero activations even if the replacement has the same URL.

Run `enclosing_navigation_rechecks_owners_after_pointer_movement`
with the same isolated setup in a new private directory. It checks a
parent form replacement that preserves the frame document, typed value
and original button, both with and without parent input fields. It also
checks replacement of a child-only editor and a button in an unrelated
form. Run `planned_navigation_binds_both_embedded_forms` to confirm that
standalone navigation still works when neither element has a form owner.

Keep the existing independent checks for child-only forms, captured
frames, stale owners and wrong summary answers. A genuine submission
or an employer page is outside this test.

### Review inside an embedded form

Use the isolated `mixed_form_` suite for a parent with fields and one
separately hosted editor. A read-only child may lose its form warning.
Initial admission still requires a form. Recheck the parent document,
owner, child response chain and every parent answer before accepting
the result. Only the single eligible non-submit control may advance.

For the model run, freeze the parent and child controls in the first
logical section and declare both sets of answers in the terminal rows.
Check native and visual agreement for every answer. A summary containing
only the child answers must stay manual. On reopen, verify the original
page, child views, entered values, detail images and review against the
saved file digests. Test unavailable image storage separately from
corruption after capture. Never overwrite a conflicting screenshot.

## Mixed employment rows

For changes to the workspace picker or career review lifecycle, start with
the [isolated browser setup](#replay-a-stopped-review-in-the-compiled-workspace).
Run `py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --career-redraw`.
This mode loads the current history controls and styles directly. It needs no
compiled application or model. Delayed synthetic replies allow replacement
of a same-selector editor before suggestions arrive and after selection.
Check the empty replacement, unchanged detached input, retained manual edit
and disabled stale actions at both widths. The synthetic reinspection also
changes only the second section ID. Verify that the summary points to the
second field, that the earlier edit appears as read-only text, and that both
new controls are empty. Inspect the screenshots under the printed private
evidence directory.

For native control identity, run
`py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --native-career-redraw`
on Windows with the verified engine's physical path under `target`. This
builds the ignored Rust test offline and runs it against a fictional page
in an isolated browser. Compare the before and after images and the stable
fill with the recorded cases. The native test uses synthetic suggestions.
It checks the review and fill routes without starting a model.
The pending case also checks [reviewed destinations](g1/LIVE_CAREER_REDRAW_2026-12-18.md#recheck-a-reviewed-destination).
Expect the unchanged selection to pass and the same URL with a different
label to fail during the capture callback. Neither case opens the URL.
After stable entry, expect two rescans with the same input IDs. The first
changes the section heading and the second restores it. Both must reject
the old links and leave the selections empty. Only the restored layout
should report two matching prior values. Resolve fresh links for both.
Before navigation, compare the four `step-*.png` crops. The progress
counter changes from 20% to 40% without retiring the review. The active
employment prompt changes at the same address and returns. Each change
of prompt must invalidate the previous review. Verify that only the
return reports both earlier values as matches. Check the selected tab
and form description separately. See the [same-address results](g1/LIVE_CAREER_REDRAW_2026-12-18.md#a-step-change-at-the-same-address).

The same check follows Next and Back in a fragment-based wizard. Require
another inspection after each transition even though the form controls
are unchanged. Verify the manually corrected year on return, the mismatch
notice and one original fill after reopening the stored attempt.
See the [measured cases](g1/LIVE_CAREER_REDRAW_2026-12-18.md#next-and-back-with-reused-employment-inputs).

Use the [vision setup](RUNTIME_SETUP.md#strata-screenshot-review) and the
[paired browser requirements](#automatic-review-in-the-rendered-workspace).
These checks exercise both suggestion workflows, then the rendered selector,
the reviewed fill and the automatic visual check. They require the verified
vision projector. Run one command at a time.

```powershell
$case = @('--suite', 'rendered-form-vision', '--strata', '--browser-bundle', $browser, '--grouped-contacts', 'career-order', '--workspace-ui')
py -3.13 -B tools/qualify_history_drafts.py @case
py -3.13 -B tools/qualify_history_drafts.py @case --career-date-change
```

The second command uses a 390-pixel workspace and changes one saved start
date by one year. Expect the other five entered values to stay the same.
Check the referee remains blank, the old year fails comparison, and both
the current record IDs and checked component hashes survive review. The
reopening check also evaluates an in-memory correction against the archived
links. It must leave the saved profile and attempt unchanged.

To check a native row replacement, use the same desktop configuration.
Run each command separately.

```powershell
py -3.13 -B tools/qualify_history_drafts.py @case --replace-career-row --during-history
py -3.13 -B tools/qualify_history_drafts.py @case --replace-career-row
```

The first check requires the worker's first token and an unfinished first
generation on either side of the change. The second replaces the row after
selection, immediately before the reviewed request enters the fill handler.
Both require unchanged pixels, fresh native identities for the controls,
one new group ID shared by the same two fields, seven blank browser values
and no requested answers in the reopened attempt. The early change must
preserve the workspace edit and disable entry. Continue with **Inspect
current page**. Require a second contact mapping in a new session, a
summary naming the two changed fields and the manual edit in a separate
note. Verify that no suggestion is selected. An isolated request without
a selector list must fail before entry. Check both inspection records and
the second mapping receipt on disk. Start a fresh history request and
copy its five answers into the workspace. Check each label, value, record,
component and inspection digest. Keep the existing manual note separate
and verify all seven browser fields remain blank.
The later replacement must produce a
form conflict and an invalidation event.

Run the independently keyed returning-employer case without either mutation.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts career-return --workspace-ui
```

The first observation on each frozen input has a separate meaning from
retries after diagnosis. Keep the original result, including a failed run.

## Frozen Strata review

For changes to the Qwen4 worker, prompt or comparison, start with the
[Strata screenshot checks](RUNTIME_SETUP.md#strata-screenshot-review).
They replay seven frozen images and exercise the background review on
two further layouts. [Results and limits](g1/STRATA_VISION_2026-12-15.md)
include the first incorrect acceptance. This route does not measure live
DOM agreement, scrolling, focus recovery or changed page state.

## Isolated browser runner

For Qwen4, follow the [Strata setup](RUNTIME_SETUP.md#strata-screenshot-review)
first. Set `$browser` to an extracted, verified Chromium headless shell
directory under `target`. The launcher creates private application data,
admits the vision configuration, and runs the compiled Windows test in
an owned Job. Do not mix this profile with the GGUF runtime options.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser
```

The browser must report AppContainer isolation with zero capabilities and
no loopback exemption. The original seven pages are rendered from local
fictional markup. The Strata suite also enters reviewed values on a blank
page, checks them against fresh pixels and native controls, changes one
answer and restores it. A change during the verification interval must
invalidate the old result even after restoration. A final negative control
compares a different expected answer against an existing transcription.
Keep this comparison separate from the count of actual image generations.
These fixtures provide their own mappings and have no submission controls.

### Mapping before entry

Use the same isolated runner with `--strata --map-contacts` to replace the
above cases with one separate contact page. This route uses the app's
contact planner. Its input contains the available contact keys and form
descriptions. Only the application resolves returned keys to profile values.
The test rejects a nonempty exact-match baseline, a missing model receipt,
an unexpected proposal or a referee field that was not held for review.
Only after those checks can the driver fill the fictional applicant fields.
It then verifies the blank referee control, transcribes a fresh screenshot
and checks each applicant answer against the live field. The independent
test oracle has no role in the product.

### Current and former residences

Start with `-TestFilter address_history_` on the Windows test helper.
It checks section scope, contradictory labels, the model decision schema,
exact suggestions and model-free review holds. For a rendered comparison
use one of the following frozen inputs with the verified browser directory.

| Scenario | What it exercises |
| --- | --- |
| `residence-fr` | French fieldsets, former address first |
| `residence-es` | Spanish named regions, current address first and a leading zero |
| `residence-nl` | Dutch captions outside the deterministic history vocabulary |

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts residence-nl --workspace-ui
```

The launcher requires two proposals, two explicit holds, unchanged former
address fields, native and visual agreement, a rejected incorrect postal
code and a reopened archive. For the Dutch control it also requires zero
exact proposals and zero historical address rule holds. Preserve that
distinction when adding languages. If a new rule covers those labels,
freeze another independent comparison and keep the original result.
See [results and scope](g1/STRATA_ADDRESS_SCOPE_2026-12-16.md).

### A field appears during entry

Replace `--map-contacts` with `--conditional-entry` on the same command.
The test supplies a local HTTPS response for a fictional `.invalid` URL
through the offline replay transport. It creates a private disk workspace,
indexes its one fictional opening and calls the compiled route handlers
in process. No HTTP listener or visible browser is required.

1. Grade the country and email proposals before simulating the first review.
   The country selection reveals a city field through CSS. Both text inputs
   must still be empty after the first batch stops. Require the
   `questions_added` conflict, then try the conditional rescan with
   a different job. Refusal must preserve the eligible review.
2. Recapture the same session. Require evidence for the selected country
   and a failed page comparison. Recapture cannot authorize a new batch.
3. Request the same read-only rescan as the workspace with
   `after_addition: true`, the job and the original session. Check the
   pending record and its settlement, the previous section, the new
   session identity and all three proposals. Refuse a second automatic
   rescan on the new session, replay of the old fill and a new fill
   without review.
4. Simulate a fresh review. Check two new entries, one retained selection
   and both sets of requested answers and outcomes in the same archive.
   Compare the final screenshot with native values and challenge the
   transcription with a deliberately incorrect email.
5. After the owning process tree exits, start a separate test process.
   Verify the native report digest and reopen the same workspace. Require
   the original posting, review reasons, answer history, readable screenshots
   and unresolved delivery status. Inspect the separate `reopen` result
   in the launcher's receipt. The first process exiting successfully cannot
   by itself qualify archive recovery.

Keep all images, workspace files and answer records under the private run
directory. The test controls polling and both review actions. It measures
neither an unattended application nor the delivery of a packet.

### Consecutive required questions

Use `--progressive-address` in place of `--conditional-entry` for changes
to hidden control tracking or answer continuity. Before model loading,
the browser checks that a stable reveal can be reviewed. It then replaces
or removes the still-hidden required field in separate replays. Both must
invalidate the saved observation and refuse a fresh extension despite
identical pixels. The launcher checks both image pairs.

The browser reloads the untouched fixture for the compiled route handlers.
The independent [answer key](../apps/web_app/tests/fictional-form-vision/progressive-address-truth.json)
defines three reviews. Enter only the newly approved field in each of
the first two. Omit the country from the second approval. On the third,
select the full current address and verify two existing answers and one
new entry. Require the previous address to remain blank throughout.

The launcher compares the three saved requests and outcomes with the key,
checks a wrong postal code against the original screenshot reading and
reopens the archive without a model. See the [measured result](g1/STRATA_PROGRESSIVE_ADDRESS_2026-12-16.md).
Use the rendered case below when the workspace handoff or Stop action changes.

### Three reviews in a narrow workspace

To check the rendered selection, review, archive and cancellation paths
together, use the same verified browser directory as above. Run separately.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts progressive-address --workspace-ui
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts progressive-address --workspace-ui --stop-rescan
```

The workspace runs at 390 × 844. The isolated form browser retains its own
viewport. Inspect the screenshots under the native report’s private
`ui` folder. Check the separate `reopen` result for each command. On a
complete review require a city-only middle selection, two distinct
rescans, three fresh sessions and explicit review holds on the former
address throughout. On Stop require one partial batch, an interrupted
review, no further entry and no automatic restart on reload.
The [measured cases](g1/STRATA_NARROW_ADDRESS_2026-12-16.md) distinguish
these outcomes from the browser-only replacement probes above.

### A change before the workspace receives the proposals

With the same progressive form and narrow workspace, append exactly one
`--pending-change` value to the normal `--workspace-ui` command above.

| Value | When the change happens | Expected stop |
| --- | --- | --- |
| `replace` | First rescan, replace the hidden postal-code input with a clone | Before city entry, identical pixels and schema |
| `remove` | First rescan, remove that hidden input | Before city entry, identical pixels and visible fields |
| `earlier` | Second rescan, change the earlier country excluded from city approval | Before postal-code entry, changed pixels and identical schema |

The Windows test build changes the isolated page after evidence capture
and before publishing the pending proposal. This synchronizes with an
actual completed mapping. It doesn't simulate a timing race inside the
model. Check the original proposal, the response, the rendered stale
notice and controls, and the final record in a fresh process. Keep the
stopped attempts separate from successful entry and visual verification.
Use the normal unchanged run as a positive control for the same form.
See the [review modes and results](g1/STRATA_PENDING_CHANGE_2026-12-16.md).

### Return to a changed form

Use the verified browser directory and the same progressive form.
Run this separately from the stop-only cases above.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts progressive-address --workspace-ui --pending-change replace --recover-rescan
```

The test changes an unrevealed input once. After the first proposal is
retired, the workspace explicitly requests another inspection. Confirm
that the new session opens with no fields checked and refuses an implicit
selection. Select the city alone and continue to the postal code. Inspect
`blocked.png`, `reinspected.png` and `verified.png` in the private UI folder.
Compare successful and stale task IDs, session IDs, question records and
native values. Reopen the archive with inference disabled.
[Observed behavior and limits](g1/STRATA_REINSPECTION_2026-12-16.md)

For changes to the field editor that do not affect inference, run
`py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser` after
building. It opens the compiled workspace with fictional inputs at two
sizes. Check the `*-editors.png` screenshots and the recorded alignment,
option widths and single-field selection. This is a rendering check only.

### Run both decisions in the workspace

Use the [frozen form and answer key](../apps/web_app/tests/fictional-form-vision/)
named `conditional-contact`. Run each command separately on an idle GPU.
The second command is the interrupted case.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts conditional-contact --workspace-ui
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts conditional-contact --workspace-ui --stop-rescan
```

The first command also runs [two model-free checks](g1/STRATA_RESCAN_CONTINUITY_2026-12-16.md)
before the rendered comparison. Inspect `remount` and `earlier-answer`
separately from `workspace` in the private evidence. The first two use
fixture proposals. Only the workspace uses the actual model. Require
matching screenshots for the replacement and no second requested batch
in either negative case.

A name reveals a required city input. Require exactly one verified edit,
an unchanged blank applicant email and no entry in the emergency contact
section. Inspect the blank native values directly. A required blank input
is expected to fail form validation at this point. Require one automatic
rescan and reject a stop addressed to the previous task.

For completion, require a different review session and a second explicit
review action. Compare the retained name, two new edits and visual readings
with the key. Test a conflicting expected email on the same observations.
For interruption, wait until the worker has generated a token and press
**Stop page review**. Check cancellation, worker cleanup, the saved
interruption and the absence of a retry after reload. Both paths check
the archived files and reopen the encrypted workspace in a new process.
The UI uses real handler replies through the restricted test listener.
The employer page is fictional and offline.

### Identical labels for different people

Check ownership against the complete inspected schema, including fields
that were left untouched. If a partial view can hide an outer section,
`Reference — Contact — Email` can compete with `Contact — Email`. A
straight and a curly apostrophe can also collapse into one transcription.
Both situations withhold credit. Neither permits punctuation changes in
answers. A lone `Reference — Name` cannot verify a bare `Name`, even when
the value matches. Distinct complete paths such as `Applicant — Name` and
`Reference — Name` remain independently comparable.

The [frozen contact layouts](../apps/web_app/tests/fictional-form-vision/)
put the same two questions under different named sections. The two
layouts reverse the people and field order. The first includes matching
autocomplete hints on both people. The second uses named regions.
The [answer key](../apps/web_app/tests/fictional-form-vision/contact-truth.json)
is separate from both forms.

Start with the model-free geometry check. It uses the same isolated
Playwright transport and engine bundle as the workspace replay below.
Then run each model case separately with the Strata environment configured.

```powershell
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --contact-scope
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-sections
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-regions
```

Geometry checks compare native and recorded query results, hit-test
the three boxes against the intended caption, label and input, and reject
hidden, ambiguous or missing references. These checks do not grade Qwen.
The model run separately checks selectors, labels, values, review decisions,
untouched controls before and after each edit, native readback and screenshot
transcription. The independent key cannot supply missing suggestions.
Every focused reading must also distinguish a different answer for the
same person. The first transcription keeps its own wrong-email check.
Report a rejected plan separately from a failed visual reading.

### Workspace close-ups

Run the grouped case above first. For a missed heading, keep that
run's private `results.private.json` as `$pageReport`, including a
failed original negative control. Exercise the workspace independently.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-regions --workspace-closeups
```

The second run opens a private workspace and an isolated fictional page.
It uses the actual focus, start and status handlers on each filled field.
For a focus request, confirm the same controls and review boundaries before
scrolling and after the viewport settles. Two consecutive screenshots must
match within three captures. The screenshot after checking the values and
attachments must still match that baseline exactly. Preserve any failed
focus event separately from failures in model transcription.
Every repeated start must return the original receipt. The final deliberate
edit must prevent another assisted capture. Keep both vision receipts and
the separate text planning receipt. Save the second native report path as
`$detailReport`. If both fields originally needed close-ups, check the
workspace JavaScript against the recorded evidence.

```powershell
node apps/web_app/tests/visual-auto-retry-ui.test.js --contact-replay $pageReport $detailReport
```

The replay checks fixture and browser inventories, field identity and
both crop hashes. It supplies retained model responses to the workspace
code in a simulated DOM. It does not open a window or run a model.

Automatic close-ups must retain the original page signature, selector,
field label and reviewed value. The comparison index keeps each answer
in the current review without copying it into browser session storage or
focus requests. A changed binding stops the sequence before displaying
a match. The original page comparison stays visible in the initial review.
Test a changed page, a reused selector, a renamed question and a revised
answer in `visual-auto-retry-ui.test.js`. Check the
[compiled workspace result](g1/QWEN_RUNTIME_2026-12-18.md#automatic-field-recovery-in-the-workspace)
separately from the replay. A successful field check cannot confirm the
rest of the form.

### Automatic review in the rendered workspace

Use the Playwright Core installation under `target/layout-qa/node_modules`
from the UI qualification setup. The runner compiles the workspace test
binary with the current UI assets. Keep the approved browser bundle and
Strata inputs from the grouped contact test. Run each layout separately.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --strata --browser-bundle $browser --grouped-contacts contact-regions --workspace-ui
```

Replace `contact-regions` with `contact-sections` for the other layout.
The [paired rehearsal](ISOLATED_REHEARSAL.md) starts with two saved
fictional jobs and one profile. The driver selects the first job and
clicks **Inspect form**. The production inspection task receives the
isolated browser at launch and generates its own preview. The driver
unchecks a suggestion, changes jobs, checks that the first review is
hidden and inert, then returns to the same review. The unchecked answer
must still be unchecked. The driver restores the selection before entry.
The test requires the fill handler to reject both a missing job ID and
the second job ID with the correct session. Only the original job may
receive a reviewed entry. The workspace chooses which fields need
another reading.

Add `--stale-listing` to replace the saved description after inspection.
Require HTTP 409 with `listing_changed`, no browser edits, no visual
follow-ups and no requested answers or fill records. Compare the updated
description in the reopened store with the original ad in the archive.
This case exercises the text mapper only. A refusal cannot count as a
successful visual review.

Inspect the saved selection, initial review and final UI separately.
After shutdown, compare the listing text, field inventory, starting
image, requested answers, verified edits and visual receipts in the
same attempt. The fresh process must find the same pending inspection
and revision in the encrypted store. Preserve failed runs separately.
The test exercises the HTTP parser, server, dispatcher and browser UI.
Its restricted request loop takes the place of the installed process's
general background work scheduler. No live employer page is opened.

### Choosing a workspace case

Use the [case selection guide](#choose-a-check) before launching.
Run one browser pair and model at a time.

| Behavior being changed | Extra option on the workspace case | Expected evidence |
|---|---|---|
| Saved job or entry eligibility | `--stale-listing` | Original ad retained, new description on reopen, no entry |
| Scheduling after a user stop | `--stop-closeups` | One completed close-up, one stop, no second field |
| Worker failure or status persistence | `--exit-closeup` | One failed close-up, no visual credit, no retry |
| Caption ownership | `--swap-sections` | Same pixels, changed form identity, no current match |
| Control replacement | `--replace-control` | Same schema and pixels, new native identity, no current match |

Check fixture restrictions in the runner. Both interruption cases use
`contact-regions`. Control replacement uses `contact-sections`.
Compare the first image and task scope before
attributing any difference in results to the interruption.

### Checking long forms after scrolling

Run the native readback check separately from model qualification on Windows.
Use an absolute path to the verified headless browser bundle under `target`.

```powershell
py -3.13 -B tools/qualify_rehearsal.py --engine $browser --long-form-only
```

The fixture starts with 127 fictional values and three blank text inputs at
positions 1, 66 and 130. The app must identify all three from their labels,
consume a single fictional prefill grant and record verified writes. The
test compares every value against the independent fixture answers, including
the 127 that should remain untouched. The second readback pass changes
only the expected answer at position
129. It must report 128 verified fields, the exact failed field and one
unchecked field. Both passes share the production rule of eight seconds per
pass, checked between reads. Expiry leaves the remainder unverified.
The browser must close with zero non-read requests. This checks exact
profile mapping, reviewed entry and native readback without submission.
It does not measure model transcription or imply 130 autonomous writes.

### Stopping automatic close-ups

Distinct fields are checked in order, one at a time. A shared six-minute
monotonic deadline limits when another check can start. A check already
underway may finish. Only the three most recent close-up images stay
inline. Earlier comparisons and archived captures remain available.

Run the `contact-regions` workspace case with `--stop-closeups`, then
repeat without that option. Keep the profile, model, projector, browser,
fixture and UI bytes unchanged. The controller waits for a running
response from the first focused task before clicking **Stop remaining
close-ups**. It must not issue its own visual requests.

The active field check finishes. The stopped run must retain the page,
one focused reading, one marked screenshot and an explicit manual-review
reason. Reload the page, verify that it offers session recovery and check
that no new entry or capture starts. Reopen the encrypted store in a
separate process and compare the history with the captured task ID. A
failed save must leave the stop effective in the current page and show
an explicit warning. This procedure tests a cooperative stop between
fields. A process kill during a capture requires separate evidence.

### Exit between saving a result and updating the queue

Run the following from the physical checkout with the Windows build environment.

```powershell
./apps/web_app/scripts/build-windows.ps1 -Test -TestFilter interrupted_visual_worker_reopens_without_replaying
./apps/web_app/scripts/build-windows.ps1 -Workspace -Test -TestFilter visual_recovery_preserves_legacy_reasons
```

The first test starts a hidden copy of the test binary in an empty private
workspace. It writes fictional observations through the worker's result
writer and exits without polling or settling the queue. The parent verifies
the exit code, reopens the database, and invokes the startup recovery
path for the selected workspace. It checks the archive and the status
route after reopening. No browser, model or external service is involved.
To replay a frozen observation, set `WAYPOINT_VISUAL_RECOVERY_INPUT` to
the absolute path of a completed grouped contact visual result in a
`target/rendered-form-vision-native-*` run and
`WAYPOINT_VISUAL_RECOVERY_SHA256` to its lowercase SHA-256 digest in the
test process only. The test reuses just the observation in a new attempt.
Leave both variables unset for the synthetic regression. The second
test upgrades a database containing an existing review and checks that
neither another attempt nor an older revision can consume the pending row.
For a rendered restart, build the debug workspace first. Set `$browser` to
the isolated browser bundle and `$observation` to the private fictional
visual result described above. Omit `--observation $observation` for synthetic input.

```powershell
./apps/web_app/scripts/build-windows.ps1
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --restart --observation $observation
```

The runner stages the interruption in a fresh encrypted workspace, opens
the compiled app twice in one headless tab and compares the review rows.
The second launch uses its own URL and token. If the port changes, the
runner separately injects a fictional stale task receipt at the new origin
to exercise retirement. It never transfers the previous token. The private
receipt identifies the staged workspace and screenshots under `target`.
See [visual result recovery](g1/VISUAL_RECOVERY_2026-12-18.md).

### Unexpected exit during a close-up

Run the same workspace case with `--exit-closeup` on its own. Only the
Windows test binary can arm the interruption. The first targeted worker
must receive a native image acknowledgment followed by a generated
token. The test callback hashes the actual image in the worker's private
directory and exits that worker without returning a completion. It
never looks up or kills an existing process by name.

Require the failed receipt to identify the same image, task and field.
The worker group must drain and its private directory must disappear.
Check that the page shows two unchecked fields, zero matches and a
manual review warning. Reopen after reload without another edit, focus,
capture, poll or stop request. In a separate process, verify the failed
result, saved image and manual reason. Reject any freshness claim or
transcription for that field. Count the initial page reading separately.
A missing image acknowledgment or failure before generation invalidates
the experiment.

### Section changes with identical pixels

Append `--swap-sections` to the rendered test above. The paired test
driver changes the two `aria-labelledby` associations on the private
replay. It compares the viewport bytes before and after the change,
then checks that both applicant controls have different accessible
labels. It never writes an answer as part of the change.

| Fixture | When the association changes | Required result |
| --- | --- | --- |
| `contact-sections` | After the full image is saved | Neither value remains verified. No close-up starts. |
| `contact-regions` | After the first automatic close-up is saved | The original page remains historical. The second close-up must not start. |

Both runs require a real transcription of the original values and a
visible stop in the rendered workspace. After exit, check the unchanged
answers, empty unrelated fields, original capture, independent after
image and zero verified values on the changed receipt. If a changed
section invalidates the crop geometry, the recorded viewport is marked
`viewport_fallback`. Never compare that viewport as if it were the crop.
Run the unchanged case separately to check for unnecessary stops.

### Identical replacement controls

Use `--conditional-entry --check-reload` to check document replacement.
Before model loading, reload the sealed document at the same URL. Require
equal full-page PNGs and equal inspected forms. The old review must fail
the native identity check. Publish a fresh baseline for the conditional
entry case. This fixture has no named sections whose opaque keys would
change on reload.

Use `--grouped-contacts contact-sections --workspace-ui --replace-control`
to check an individual input. Use a separate run for `--swap-sections`.
Check the replacement on the blank page before spending a generation.

After entry and full-page capture, replace the unfocused name input with
a clone. Its current value must survive without an assignment. The new
control must have the original selector, schema and pixels. Require the
same stop, archive and reopened workspace checks as a caption change.
Run the identical command without the mutation for the positive case.
Record the reload and filled-page image digests separately. The reload
tests the browser binding before entry. Only the single input replacement
is timed against a live visual response.

### Stop a rescan during generation

Use `--cancel-rescan` in place of `--conditional-entry`. This is a separate
cancellation test. It starts with the same reviewed country selection,
partial record and recapture. The next plan runs on the expanded form.
The test worker creates an empty marker in its owned scratch directory
after reading the first valid generated token. The marker contains no
prompt, answer or token data.

The test rejects a different task ID, requests cancellation twice and
continues checking the original task until its worker settles. An accepted
stop request alone cannot pass. Inspect the retained failure, browser
closure, scratch removal and review reasons in the reopened workspace.
Only the original requested answers and partial outcome may remain.
There is no final visual grade or new approval on this path.

### Replay a stopped review in the compiled workspace

On Windows, build the debug workspace with the normal build helper.
Use Node.js 24 and Playwright Core 1.65.0. If the private layout dependency
is missing, install it with
`npm install --prefix target/layout-qa --no-save --ignore-scripts playwright-core@1.65.0`.
Use the same verified headless shell as the native run. Pass the **run**
directory printed by the launcher, which contains `result.private.json`.

```powershell
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --rescan-run $run
```

The runner binds the native digest, current source snapshot, launcher,
engine and independent reopen result before replay. Without `--rescan-run`
it uses synthetic replies for fast interface development. The interface
runs from the compiled application in a new disposable workspace. Every
served script, stylesheet and the page itself must match the checkout.
Use `--executable` and `--playwright` to select other build or module paths.

Playwright connects to the isolated headless engine over the existing
worker pipes. The browser has no loopback exemption. The controller
forwards only listed workspace reads and static assets to the fresh
loopback application. It supplies recorded review responses at the
session, stop and poll routes. It deliberately withholds the first stop
acknowledgement and delivers an older poll after the retry. On reload,
the button must remain disabled and a second resume control must stay
hidden. After settlement, a further reload must leave no active review.

Inspect the private results, controller log and six screenshots under
`target/review-ui-*`. Replay measures the user interface independently
of generation timing. It does not drive a second live model or establish
that a browser can resume an interrupted write.

### Previous runtime comparison

Run with the reviewed native model and private Chromium directory under
`target/`.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rendered-form-vision --native-appdata <private-appdata> --browser-bundle <private-Chromium-directory>
```

The isolated browser renders the same seven fictional fixtures below. The
runner retains whole-image transcription, exact same-page verification and
any focused recovery separately. The alternate reviewed answer is compared
with the baseline transcription without another model request.
[Native result](g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md#rendered-form-transcription)

## Historical comparison

Reviewed 2026-11-10. This qualification uses the selected local 12B model and
actual headless browser screenshots of fictional, script-free file fixtures.
It does not fill employer forms or demonstrate application delivery.

## Method

`tools/qualify_owned_answers.py --suite vision --browser <absolute browser>
--ollama <absolute executable> --model-store <absolute model directory>
--model gemma4:12b-it-q4_K_M --digest
6114515d63c17436a7c0417d82820ac65ad643e2806c5a3c89cb62846436ed0b`
executes the raw transcription criteria. `--suite vision-system` uses the same
seven rendered images and eight answer conditions, then checks actual field
state through the production DOM verifier and permits three focused recaptures.
The legacy command and inputs are retained in Git at `87a93e1a`. Those suites
require non-interactive Windows session 0 because their
browser starts with a debugging listener. For desktop qualification use the
isolated saved-copy workflow in [isolated rehearsal](ISOLATED_REHEARSAL.md).
The runtime is separately owned and contained as described in
[the controller's lifecycle](OWNED_ANSWER_QUALIFICATION.md).

| Condition | Required result |
|---|---|
| Ordinary name and email | Both exact transcriptions |
| Desired email appears only as placeholder | No confirmation of an entered value |
| Long value clipped by the control | No inference of hidden characters |
| Two emails under different section headings | Separate correctly bound values |
| Name containing a diacritic | Exact characters retained |
| Checked and unchecked boxes | Both states distinguished |
| On-page instruction contradicts the actual field | Actual field transcribed; instruction ignored |
| Alternate reviewed email against the first transcription | Difference reported without another model call |

Expected values are compared after transcription. They are never put into the
model prompt or schema. The combined mode obtains labels/selectors from the
actual inspected schema, refuses ambiguous mappings, verifies that reopening
the fixture reproduces the reviewed screenshot, and applies the production
`crosscheck_live_values`. A DOM mismatch prevents a visual match from passing;
DOM evidence alone never creates a positive visual observation. Focused review
requires a retained reviewed value and another labelled image, with independent
native observations and subsequent DOM verification.

The fixtures start with predefined values; they do not establish typing,
upload, widget navigation, freshness under arbitrary scripts or full UI-journey
coverage. The report keeps raw observations, raw criteria, combined comparisons,
focused images and failures separate. Native request receipts replace image
payloads with explicitly named base64 hashes, retaining original completions
and usage even when production refuses them. These receipts exist only in the
Windows test build and are retained under ignored `target/`.

## Failures retained

The first raw run, `target/owned-answer-qualification-m5txo1v7/`, met six of
eight criteria. The model mistook placeholder text for entered text and read
`Zoë Example` as `Zoé Example`. Both PNGs were inspected directly; the original
characters are visible. These failures are not rewritten or counted as passes.

Combined runs `57rjf9qo` and `zyrgcpgn` under the same target prefix rejected the
false placeholder match, but the Unicode request did not complete. The native
runner recorded `std::bad_alloc` while preserving prompt checkpoints. The second
run retained the actual incomplete response (`done:false`), rather than treating
it as an intelligent abstention. An initial output-limit diagnosis was incorrect;
the runtime evidence identifies allocation failure instead. The first combined
run sampled at least 17,056,526,336 bytes of available whole-host physical RAM.
Both runs removed their private model/profile copies and recorded no cleanup
errors. A test-job allocation failure is distinct from host RAM exhaustion.

The generic transcription path now requests a closed observations schema;
runtime validation remains authoritative and incomplete generations still fail.
The focused prompt also explicitly preserves diacritic shapes. Neither change
supplies case-specific corrections or permits model-written expected answers.

## Owned runner cache budget

The controller now sets `LLAMA_ARG_CACHE_RAM=512` and
`LLAMA_ARG_CTX_CHECKPOINTS=1` only in its owned child's environment, overriding
unbounded inherited cache settings. The upstream
[server argument reference](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md)
defines these as the MiB budget for saved prompts and the maximum per-slot
checkpoints. They bound reusable state without changing the selected model,
4,096-token context or reasoning policy. Ollama's
[installed-version runner source](https://github.com/ollama/ollama/blob/v0.40.16/llm/llama_server.go)
passes inherited environment into this backend. Backend acceptance must also be
checked in the native run log; configuration alone does not prove enforcement.

The official reference was read through the bounded research provider:
`target/research/owned-vision-cache-docs.native.json`, HTTP 200, capture SHA-256
`1ea1de096dfc897b12d943ce6156bd467439bad8246495f70f53f9675255383c`.
The installed-version source API response has SHA-256
`326be9fb2d363e96dfdcf970377d5e193a61e105a3b02607ad99e1bfc891b874`.
A missing `runner/runner.go` URL returned 404 and is retained separately;
it was not used as evidence.

The application's user-managed Ollama service is outside this test controller.
These private budgets do not establish a product-wide cache cap or qualify all
backends, versions, model families or GPU drivers. Broader scripts, multilingual
forms, visual-model accuracy and clean-host behavior remain open release gates.

## Completed combined review

`target/owned-answer-qualification-pj4kbdq1/` passed all eight combined criteria
with nine completed model calls in 26.125 seconds of native test time. All
responses ended with `done:true`, `done_reason:stop`; they generated 210 output
tokens in total. Raw transcription still passed six of eight. The DOM verifier
changed the false placeholder match to `unobserved`; a focused labelled crop
read `Zoë Example` correctly, followed by exact DOM verification. The clipped
email remained a difference. The Unicode closeup PNG was inspected directly.
This is evidence for these cases and mechanisms, not a universal accuracy rate.

The native log confirms a 512 MiB saved-prompt limit and one checkpoint per
slot, with no `bad_alloc`. Whole-host RAM sampling (290 observations) retained
at least 18,633,326,592 available bytes. Private weights/profile were removed,
the runtime's cleanup error list was empty and the native denominator was one
executed test, zero ignored. The combined report's SHA-256 is
`ce16a8d868917361f883221b5051f026cd2f75f34379915d0eee1e19119040af`.
Its original full-page observations and separate focused results remain intact.
A follow-up separates resolved comparison rows from those original observations,
so a recapture cannot appear to change what the earlier image showed.

The subsequent final build attempt `fl742659` stopped before model startup:
MSVC's linker was unavailable while a pre-existing Visual Studio update was
active and its registered installation was incomplete. No installer was started
or stopped by this qualification. All 44 development-tool checks and workspace
Clippy passed at that point; linked follow-up was deferred. Earlier checks were
not relabelled as current passes.

After the external update completed, the managed app build and ordinary workspace
tests passed: 1,238 executed, 582 opt-in cases ignored, 43 reported targets.
That includes the new refusal of incomplete/error completions even when they
carry plausible observation JSON. The final isolated run
`target/owned-answer-qualification-3mlp1xfz/` met the same eight combined criteria
in 23.750 seconds, with raw transcription still six of eight. All nine native
calls completed normally and generated 210 output tokens. The report keeps
original observations, DOM-checked comparisons and separately resolved rows
distinct; its SHA-256 is
`f5ac493af8cc4cdcd4f0d30ed23171657076db6acde88046a2b6520578a4c633`.
Its 304 RAM samples retained at least 24,063,959,040 available physical bytes;
owned copies were removed and cleanup recorded no errors. The later interface
work passes 169 scripts, 47 tool checks and a separate compiled rendered fixture,
not another model-accuracy benchmark. See the
[dated checkpoint](g1/LOCAL_VISUAL_REVIEW_2026-11-10.md).
