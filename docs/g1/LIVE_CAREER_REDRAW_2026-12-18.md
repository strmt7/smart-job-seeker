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

This case stops before new history suggestions. It does not establish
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
