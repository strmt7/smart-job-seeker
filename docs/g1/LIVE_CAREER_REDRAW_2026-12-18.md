# Employment history in the rendered workspace

On 18 December 2026 the [Windows procedure](../LOCAL_VISION_QUALIFICATION.md#mixed-employment-rows)
ran the local Qwen4 Strata worker with HIP, 32,768 tokens and xhigh reasoning.
The stable case used the CPU vision projector. Two isolated headless views
showed the application workspace and a fictional form. The runner switched
jobs and resumed the original review. Each of the following runs recorded
zero non-read requests, closed both views and reopened the archive in a
separate process without a model.

| Case | Observation | SHA-256 of native result |
|---|---|---|
| Earlier desktop after the date audit | Six agreements and a rejected wrong year. The old check allowed recovery after a UI error, so this run cannot establish a clean fill. | `a49e622196399b956fdaa3fdc6ff9bda27820380113e8e854942d63a10fa2537` |
| Desktop with the corrected success check | One fill, six direct visual and browser matches, no close-ups, referee empty. The comparison rejected 2018 for 2019. | `29160cfd141d2729688702bef6ea85ea59c3e8f97a6919d47e3a6307e74e0ab9` |
| Replacement during generation | The workspace retained the manual education edit, discarded advice and disabled filling. No fill request was made. | `7f6c52b39064cb4ae2de1b614f858dcd8eddca325478bfcda4c312ea2bd17854` |
| Replacement after selection | The reviewed request received a form conflict. The screen requested reinspection and no longer displayed pending fill progress. The archive included the invalidation. | `570228541a67d70c062ea9671b2a8f74de224e97f4998ba69a45cd483f40dba9` |

Both replacements left all seven browser fields empty and retained the
inspection without a requested-answer batch. The live generation check
observes the first token and completion markers without saving token contents.
It tests disposal of a stale response. It gives no credit for the correctness
of that discarded response.

## Earlier failures

The first post-selection replay stopped because the test expected identical
schemas. A remounted fieldset changes its group ID. The test now compares
the entire schema after accounting for the shared ID change on exactly two
controls. Production identity comparison remains strict. The next replay
refused entry correctly but its verifier compared the PNG hash with the
Base64 hash. Both images matched after consistent encoding. A subsequent
screen review found a lingering fill progress message after refusal. The
final replay checked that it disappeared.

These runs are controlled variations of one form. They do not measure
generalization, recovery across sections or employer submission.

## Separate mixed-role case

Commit `e96d5519` froze a three-column fictional page and independent answers
before inference. It combines overlapping jobs at one employer, a qualification,
contact details and a referee. **First-pass completion was 0/1.** All retries
on this page count as regression checks.

| Attempt | First unmet condition | SHA-256 of native result |
|---|---|---|
| Initial | The referee's job title lacked a manual-review flag. The runner stopped before entry. | `f059ac3beb52c9cb0089953afc011e82c3d89025fbe74da319fe281a423e7bc2` |
| After checking section ownership | Six correct values, but rendering the screenshot threw a JavaScript reference error. | `1cb67d41ce351bae804304066988bcf6de9bf92fd9e0f4ef867c729cad16841b` |
| After repairing screenshot display | Six correct values without verified visual readback. The worker did not confirm a complete generation. | `3f3753df4128ed03ab60701b53d950cbd6e6e97f066238ceace0dbf54254e89d` |
| Expanded vision budget | Five visual matches. The worker omitted the email. The browser verified all six values but rejected the email close-up before inference because the viewport changed. | `3a05b24981e8413496bf59505ee63db448b24eb7e4885c665d389533ce30235a` |

The preview now applies the existing third-party check to enclosing sections.
Fill and focus reuse one image. The browser check rejects recovery messages
on the success path. The earlier worker error combined several possible causes,
so it cannot establish token exhaustion. Separate diagnostics now distinguish
receipt shape, token accounting and stop reason. Vision can use up to 8,192
output tokens within the original context after reserving image expansion.
The frozen visual checks passed 7/7 and the background comparisons passed
4/4 mixed and 16/16 dense. Those checks do not exercise workspace entry.

The last run above used a 10 GiB worker inside a 12 GiB test Job. Comparing
the decoded pixels of captures 0009 and 0010 found 28 differences along
input borders, all by one level per affected color channel. The focus route
now establishes a stable baseline before checking the values and repeats
the binding check after scrolling. It retains exact image equality throughout
verification. Alternating frames, failed captures and continual movement
must stop the close-up.

The repeat with the same 10 GiB worker and 12 GiB outer limit passed.
Peak Job commit was 5,170,712,576 bytes. The overview matched five answers.
One close-up recovered the email. Both observations retained identity and
freshness, and the negative control rejected 2014 for 2018. The referee
remained empty. The runner recorded zero non-read requests, closed the
workspace and form, then checked the archive. Native result SHA-256
`b58908b5787db75e20ef0de6a713ec6b77941aa6ffab855f596a33b56ea1463b`.

## Reinspection after a live replacement

The extended [during-generation check](../LOCAL_VISION_QUALIFICATION.md#mixed-employment-rows)
ran twice on 18 December. The first run verified the rendered result.
The second also exercised rejection of an implicit selection by the fill
handler. Both used the fictional career-order form and the local HIP worker.

The browser replaced two employment controls while the worker was generating
history advice. Their pixels stayed identical. After the refusal the workspace
requested one explicit reinspection. A second contact mapping ran in a new
session. The old and new schemas differed only in the common section ID of
the employer and start year. The summary identified both controls. The
education correction was a separate note, the new editor was empty and
the contact suggestion was unchecked. The workspace made no fill request.

The first run also exposed a difference between the UI and backend rules.
The UI cleared selections when notes were available, but a client could omit
the field list after an ordinary navigation. The shared session rule now
requires fresh selection after navigation except for an automatic question
addition with a retained proof. In the second run a direct negative check
called the isolated fill handler without a selector list. It refused the
request before entry. All seven live fields remained blank. The archive
reopened with two separate inspections, a new mapping receipt and no
requested answers. Both browsers closed with zero non-read requests observed
on the form. Peak Job commit for the second run was 4,530,429,952 bytes.

| Native result | SHA-256 |
|---|---|
| Workspace reinspection | `bd75435b31e462238cc05fd6aa75f5f7f8e4326e4966056bb51a460a8292ca40` |
| Reinspection with server refusal | `2e2f731bda45dd0a214a393883ca95b1bd8b93612a1e0dd6d580532096e21eb4` |

These two runs stopped before new history suggestions. It does not establish
correct reassignment across different wizard sections or prove that a
newly selected answer still refers to the intended record after returning.

## Automatic additions after reinspection

The [progressive address replay](../LOCAL_VISION_QUALIFICATION.md#return-to-a-changed-form)
checked the same selection rule at 390 × 844. After replacement of a hidden
control, the first review was retired. The new review opened with unchecked
country and city answers. The handler rejected a missing selector list.
Selecting only the city revealed the postal code. The final batch entered
one value and retained two. All three current-address values matched the
page transcription and native readback. The previous address stayed blank.
The workspace reopened the archive without inference. Observed non-read
requests on the fictional form totaled zero. Native result SHA-256
`f5227fbe29847802eecc4c79e55102bccb3d418d4ae3427362973d5c72553b42`.

## Fresh history after replacement

The next run continued past reinspection. The first request had already
started when the employment row was replaced. Its result could no longer
populate the editors. A second request in the new session returned five
correct history values. The workspace checked each visible label, record,
component and value against the answer key and the current saved source.
The manual correction remained available separately. All seven browser
inputs stayed blank. The native result SHA-256 was
`414ef902756f5ce7db28e1c38bcbdf359078a91bbd95a23fb388176ebdce5f11`.

A separate stable run of `career-return` exercised entry and visual review.
Five values matched on the page and the email matched in a focused crop.
The earlier year 2014 failed comparison with 2018. The referee field stayed
blank. Reopening the archive retained the source links and detected a
simulated correction. The native result SHA-256 was
`33dfe54f245cd9031700949354d766aa95ce383fd79d5b3c76e9dbcf5c2daa12`.
The fictional forms recorded zero non-read requests in both runs. These are
regressions on known layouts. They do not measure first-pass performance
on unfamiliar sites.

## How a saved answer stays linked

An answer carries a digest of its saved component and a second digest
covering that source, the inspection ID, the full form schema and the
selector. The second digest detects accidental reuse. It grants no
permission to fill or submit. Older archives still use their original
source data for correction checks.

## Same inputs under a different section heading

The isolated browser test used synthetic history advice. It entered the
employer and start year and left five controls blank. It changed only the
employment legend, inspected again, restored the legend and inspected once
more. Neither inspection inherited a selection. Both rejected the original
source links. Only the restored layout reported two matching prior values
from browser readback. The history picker resolved fresh links to both
original components without another write to the form.

The first version of this test passed structured packet values directly
to the editor validation step and was rejected. The corrected test checks
the returned text against each original answer and uses the same string
representation as the editor. The result file SHA-256 was
`fdb1bd0a5d76045d55e98b61fe3df7b488b7f3695876603664f4819e69437c7d`.
This exercise kept the same input nodes on one page. It did not follow
wizard links or test changes to values while a section is hidden.

## Next and Back with reused employment inputs

On 18 December 2026 the isolated native test followed two fragment links
in a fictional wizard. Each link was read from the browser and matched
against the expected local destination before navigation. The same form
nodes, labels, frame and loader remained in use. The workspace checked
the full address in memory, including the fragment. Prior answers were
eligible for advisory comparison only at their original address and
with the same layout.

- Next changed the active step without changing the controls. The old
  review became stale. The new review had no selections and never
  reported the two earlier values as verified for this second employment.
- A simulated manual correction changed 2019 to 2020. Back restored the
  original address. The browser still showed 2020. The return review
  reported a mismatch and left all five unrelated inputs empty. Both
  inspections rejected the original source links.
- Reopening the workspace showed one request containing the original two
  linked answers, one verified fill and four subsequent observations of
  seven questions. The observations stored no current field values.
  Submission remained unassessed.

The test uses the browser navigation primitive followed by application
reinspection. It does not evaluate autonomous choice of a link, a server
round trip, new model output or script-driven transitions with no change
to the URL or form. The exact address check may require another inspection
after a benign URL change. Native results SHA-256 `208527b63b1696c52187c1cf9a54612e66d6bb1d1b6e255bbf8817ca74e8c4bb`.

## A step change at the same address

The 18 December 2026 Windows run added two script-free disclosures to
the isolated employment rehearsal. The step used `aria-current="step"`.
The two disclosures changed CSS visibility without changing the address
or replacing the employment inputs.

| Observation | Result |
|---|---|
| A status counter advanced from 20% to 40% | The visible crop changed. The current review was still usable. |
| The prompt changed from the most recent completed job to an earlier job | The old review failed the browser identity check despite an equal form schema. Reinspection did not report prior answers as matches. |
| The original prompt returned | The crop matched the one after the progress update. Both recorded values matched again. The old links still failed and selections remained empty. |
| The selected tab caption or the form description changed independently | Each change was detected while the URL and form schema remained unchanged. Restoring each caption restored the original browser observation. |

Reopening the attempt showed one original fill and six later field
inspections. The five unrelated fields were still empty at the end.
The browser observed zero non-read requests.

The browser reads current-step labels, selected tabs that control form
panels, and descriptions referenced by forms. It compares a digest for
each inspected document and keeps the checks in the browser session.
These labels do not establish which profile facts to enter. The check
does not interpret arbitrary nearby paragraphs or canvas-only changes.
This was a browser regression with fictional answers and no model.
The SHA-256 of the native results was
`f8fb501378c83a2fd0c0cfacb75c5b2ea71d4354bbeb54850664de72fda7d5e0`.

## Recheck a reviewed destination

The Windows rehearsal on 18 December 2026 used three fictional application
destinations. Two shared the same label. The browser kept them separate
by URL. A fourth destination had both an application link and a submission
link. Neither review list offered it.

The same label and URL passed the final check on an unchanged page.
Swapping two accessible names during the capture callback kept both URLs
and both names in the application list. The original pair failed the
post-capture check. The additional-links check also rejected the old pair.
The browser remained at the fixture URL with no fill attempt, no attempt
record and zero observed non-read requests.

This check exercised the production decision immediately before navigation.
It never opened a destination. It does not establish that a redirect is
safe or that a third-party page cannot write data when loaded.

### Review protocol

The native browser derives both link lists from one DOM snapshot and the
app checks the current URL on both sides of that read. The response retains
`links` for URL consumers and includes `application_links` with each URL and
its observed label. Both kinds of link now require the exact
`reviewed_label` and `target` at `/api/form/open-link-start`. Reinspect to
refresh an older workspace result. Empty, unresolved and overlong labels
exclude the destination from the reviewed lists. The browser still limits
collection to 200 distinct observations. A full inventory requires manual
review.

The SHA-256 of the native results was
`0a748d0fa43ba448e6f36c45eed33585949d0a7a6ae44b3b1ff7790a045e4208`.
