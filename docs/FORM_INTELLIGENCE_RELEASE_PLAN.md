# Form intelligence release plan

20 November 2026 · [Product execution plan](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md) · [Readiness assessment](RELEASE_READINESS_REVIEW_2026-11-20.md) · [Research and observed outcomes](g1/FORM_PERCEPTION_AND_SKILLS_2026-11-20.md)

This plan specifies the form, model and skill qualification work in R01–R05
and R09. The full execution plan covers the product dependencies and acceptance
in R06–R08 and R10–R14. Record completion in the existing active queue.

The [architecture migration](architecture/IMPLEMENTATION_2026-11-21.md)
places the production evaluator behind the saved-rehearsal run contract and
the explicit isolated execution mode. Keep case and grading identity fixed
while that contract changes. Extend the embedded and clipped caption panel
independently. Record recovery, manual and verified review as distinct
terminal outcomes. [Current grouped-control evidence](g1/ARIA_GROUP_CAPTION_EVIDENCE_2026-11-21.md)

## 1. Establish the benchmark before tuning

**Owners in code** · `tools/form_corpus.py`, `tools/qualify_private_rehearsal.py`,
`tools/qualify_rehearsal.py` and the production browser and local-model workers.

1. Inventory the archived and authored cases. Assign families by shared form
   implementation or template lineage. Record locale, required types, review
   structure, evidence quality, expected restrictions, source permissions and
   fixture and oracle SHA-256. Revisions that informed a repair are development
   cases. Reserve other template lineages for confirmation.
2. Author independent structure and outcome truth first. For each step record
   the document and control path, ordered sections, role, label, explicit
   requiredness, allowed values and candidate fact identity. Include allowed
   alternate paths, unknown answers, which controls must stay empty, expected
   error recovery and a fully specified terminal review. Bind expected
   attachments by content digest and intended purpose.
3. Route real observations through permission-checked, read-only capture.
   Inventory captured script and response gaps. Use independently authored or
   permitted controlled copies for interaction with fictional inputs. Record
   restrictions as distinct expected manual outcomes. Keep raw examples
   and oracles out of the worktree's public files and model context.
4. Build the 18-journey development slice across at least six families. Include
   grouped/repeated fields, custom or dependent lists, split dates, attachments,
   collapsed or framed content, review rows and honest manual outcomes. Freeze
   the release panel of 60 eligible journeys across at least ten families and
   two locales, plus at least 24 deliberate failure or manual cases.
5. Give the grader one witnessed success and mutations for swapped identical
   labels, wrong values, wrong file bytes with the same name, stale screenshot
   or DOM, skipped states, extra rows or substeps and empty evidence. Require
   exact expected denominators from native output and acceptance of documented
   alternatives. Verify that timeout or actor termination leaves a failure
   receipt and closes the job, browser profile and model.

**Exit evidence.** The same harness accepts native truth and rejects each
mutation for the expected reason. Reconcile planned, attempted, ran, scored,
failed and excluded case lists. A failed control blocks using its run to certify
quality. Keep earlier reports and their original grading versions.

## 2. Ground the visible control and value

**Owners in code** · `captured_frame.rs`, `field_label_context.js`,
`recorded_summary.js`, `frame_identity.rs` and `visual_review.rs`.

1. Freeze baseline observations on the same pages before each repair. Report
   the first failure among missing control, stale observation, misread text,
   wrong caption, wrong kind, wrong fact, failed execution, changed value and
   incomplete review. Save the index of the first mismatch and subsequent
   consequences independently.
2. Treat current native structure and screenshot evidence as joint inputs.
   Bind control identities, label relationships, choice options and scope to
   the active current document and frame. Retain opaque control identifiers
   and digests in typed actions. Compare geometry immediately before and
   after capture and discard stale observations after redraw, scroll or
   navigation. Expose missing and inaccessible regions explicitly.
3. Use an overview for visible context. For crowded, clipped or repeated
   controls, ask for a localized read of the native control and its associated
   label and ordered groups. Keep the output typed and the expected wording,
   values and selectors out of the optical instruction. When native scope and
   pixels disagree, capture the smallest independent resolving evidence.
   Preserve the original observation and stop for a review if identity remains
   uncertain.
4. Extend the same structure to explicit ARIA groups, repeated histories,
   radio/checkbox questions, generated choices and frame-specific scopes.
   Verify that alternative names, translations, unusual CSS ordering and
   long or clipped captions stay associated with the right instance. For
   weakly marked custom controls, benchmark accessible-tree and screen-region
   proposals before introducing a new perception component.
5. After an edit, compare current native value and rendered value, including
   selected display text, dates, active option, consent/question semantics and
   the intended upload bytes. Observe validity, busy state, new requirements
   and preserved earlier answers. At review rerun the full native inventory
   and compare its scoped rows and attachments with separately read pixels
   and the answer ledger. Verify identity again before calling the review
   complete.

**Exit evidence.** Include pairs with the same visible label in separate
groups, hidden or stale scopes, identical filenames with different bytes
and real variations in geometry. Count correct target identity, OCR and value
agreement, abstention, wrong scope and complete journeys. Keep independent
source and effect evidence for every claim of completion.

### Native form ownership · 2 December 2026

An HTML radio button can belong to a different form from its nearest ancestor.
Chromium exposes that association through the input's `form` property. A
fieldset's visible legend still supplies context, but can describe controls
with different owners. [HTML Living Standard](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#association-of-controls-and-forms) · [MDN form attribute](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/form) · [WAI grouping guidance](https://www.w3.org/WAI/tutorials/forms/grouping/)

On a fictional loopback application the previous reader combined four choices
from two forms and split a third question into individual options. The reader
now collects each radio's native owner during the existing visibility read.
The same fixture yields three questions with separate option lists and correct
requiredness. Readback returns “Application call” for the application and
“Weekly digest” for updates. The detached interview question remains available
for manual review. The test verified zero form submissions.

Pinned Linux Chromium passed 11 radio cases and a broader set of 53 form
cases. The suites overlap. They check native control observation and readback.
The separate benchmark still needs model-driven, held-out application journeys.

On 3 December a second fictional fixture put two options in separate
fieldsets and a third outside its form. Each option has the same native
form owner and name. The previous reader reported three questions.
The new reader reports one required question with three options and flags
it for manual review because the visual grouping disagrees with the
browser's single-choice grouping. All 12 radio cases passed in pinned
Chromium. The fixture generated zero submissions.
[HTML radio button groups](https://html.spec.whatwg.org/multipage/input.html#radio-button-state-(type=radio))

A third fictional fixture put two same-name choices without a form owner
in separate fieldsets and reused the name inside a form. The previous
reader reported three questions. The native document group now appears
as one required question marked for manual review. The form keeps its own
two-option question and the checked “Video” answer. The fixture generated
zero submissions. All 13 radio cases passed in pinned Chromium.

## 3. Improve planning and completion on unfamiliar forms

**Owners in code** · `recorded_preview.rs`, `form_mapping.rs`, the section
planner, answer provenance, browser execution and replay receiver.

Completed inspections now recover their selected job and review context
independently of workspace ranking. A fictional native Chromium form
verified that a different session or job is refused. Changing the saved
profile returned an informational view without a profile or attachment
choices. The same test kept its existing phone-field review and retry.
Separate browser checks used a simulated completion to exercise rendering
at 1,280 and 412 pixels with 120,000 saved jobs. They did not score a
model-driven held-out application.
[Completed review workload](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-a-completed-form-review--3-december-2026)

1. Give the actor a typed set of current controls, allowed effects and relevant
   known fact roles. Require explicit abstention for unavailable facts and
   sensitive or unsupported questions. Compare current assignment with the
   licensed small-solver candidate from R04 using collisions, repeated
   instances, requiredness, legitimate confirmation reuse and unknowns before
   running an expensive model comparison.
2. Test repeated rows, new required questions, delayed option availability,
   document and frame transitions and review controls using the same
   planner. Each operation needs its own verified progress signal. Include
   sequences that return to a superficially identical page with changed scope
   and sequences with no actual progress. Measure exact stopping and recovery
   under the existing shared deadline.
3. Exercise current local-model vision, text and tools on each changed
   primitive. Verify model and projector identities, server/renderer/parser,
   actual reasoning setting and context, screenshot hashes, observed output,
   completion reason and refusal. Use the highest level the selected runtime
   advertises on each request. Keep resource admission, cancellation and
   cleanup under observation throughout.
4. Qualify typed internet-assisted repair in the public research context.
   Give it an anonymized symptom or public source identity. Returned guidance
   may suggest a fresh observation or repair within current capabilities.
   Verify concrete page identity, facts, permitted action and effect locally.
   Include account, consent, verification and missing-response cases that
   must return an actionable manual review.
5. Qualify the effect boundary on isolated fixtures and receiver observations,
   independent of what the model calls a button. Exercise script-induced writes
   and other transports from the R05 plan. Hold networked exercise until the
   applicable containment evidence is complete. Application delivery always
   requires its own exact approval and receipt.

### Browser tooling review · 25 November 2026

The upstream Playwright MCP form helper resolves an element target and
dispatches through typed fill, check and option selection operations. The
Stagehand SDK exposes separate observation, action and extraction methods.
These interfaces support the current use of discrete tools over a freshly
inspected form. Keep the native control identity and observed result tied
to each action, particularly after crossing documents or changing options.
[Playwright form tools](https://github.com/microsoft/playwright/blob/836f09fcd2cc33c8ccba6a1ca8e12ab0ed645086/packages/playwright-core/src/tools/backend/form.ts) ·
[Stagehand SDK operations](https://github.com/browserbase/stagehand/blob/16e6c3a39f09a74b9ee8de005542cdb16e85ba94/packages/sdk-ts/src/stagehand.ts#L190-L423)

Browser Use has a separate completion judge over the recorded trace and
screenshots. Apply that separation through Smart Jobseeker's independent
frozen answer key and deterministic checks of saved native values, scope,
attachments and final rows. Preserve the complete application record when
condensing model context, and use concise evidence-linked review reasons
when the actor cannot continue. This source review supports the interface
and evidence design. Comparative completion and resource use require
matched runs. [Browser Use completion judge](https://github.com/browser-use/browser-use/blob/94784c1f7ecb6b0a5f565b7f9fba59e395b7e048/browser_use/agent/judge.py)

### Custom comboboxes

Observe the control's accessible name, expanded state and popup identity in
the current frame. A popup can sit outside the form subtree. Resolve the
association from the control and inspect the owned popup, then distinguish
the highlighted option from the committed value. The W3C pattern describes
select-only and editable controls with different popup and focus behavior.
Use that distinction to choose a supported operation. [W3C combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/)

For a select-only listbox, bind the option's visible label and native identity
to a fresh scoped screenshot. Confirm the chosen value on the closed control
and check the selected option wherever native evidence remains available.
Carry the bound result through subsequent field changes and final review.
An editable suggestion control needs its own bounded query and option-refresh
contract. Include detached, duplicate and replaced options in the development
tests, then grade untouched layouts and a deliberate manual handoff through
the compiled workflow.

**Exit evidence.** A complete result meets all per-step observations and the
final-state oracle on the same bound run. Unknown authority, unresolved
required facts, failed review and unavailable transitions produce a durable
manual state. Retain every attempt including pauses and incomplete recovery.

## 4. Separate skill effectiveness from model changes

1. First benchmark the new developer skill with the same diagnostic tickets
   and a clean tree per experiment. Record skill routing and what instructions
   reached the agent. Grade actual patches, negative checks, reproduction,
   accurate failure explanations and clean teardown from the resulting native
   artifacts. Keep baseline developer guidance and constraints identical.
2. For candidate runtime procedures, use paired arms with no optional guidance,
   selected curated guidance and automatic retrieval. Add an equal-length
   unrelated guidance control for promising changes. Freeze each version,
   catalog, selection rule and maximum context. Keep model, thinking effort,
   corpus, permissions, tool surface and resource budgets identical. Log
   procedure ID, digest and version, eligibility decision and whether retrieval
   was used. Keep end answers and hidden test details outside all arms.
3. Use paired full-journey results as the main effect, with first-disagreement
   counts for diagnosis. Compare changed and unfamiliar layouts, selection
   precision and recall, facts left unfilled, critical regressions, runtime
   failures, latency and memory. Show counts of wins, ties and losses and
   per-family outcomes. Repeat a stratified subset at least three times, as in
   R02, with alternating order and a recorded model-cache state.
4. Promote scoped procedures when matched held-out evidence improves complete
   outcomes without critical regressions. Keep expiry, revision and disable
   controls. Preserve negative cases for stale selectors, changed providers,
   conflict, poisoned advice and expired scope. Repeat one confirmation slice
   from unrelated template lineages after promotion.

**Exit evidence.** Runner validity, skill selection and model efficacy have
separate receipts. Later runs can reproduce which procedures changed behavior
and disable a regression without changing user facts or completed records.

## 5. Integrate and decide readiness

1. Run the exact installed candidate from current vacancy retrieval through
   route validation, duplicate handling, truthful reviewed PDF generation,
   selected application, form or email preparation and complete attempt
   archives. Exercise partial evidence, manual walls, interruption and restart.
   Verify that the interface displays the same state and reason as the packet.
2. Use the thresholds frozen with the product panel. The proposed starting gate
   is at least 54 of 60 eligible complete journeys, at least 75% in every
   represented family and zero false-ready results, critical wrong answers,
   duplicate handoffs or unintended external writes. Each deliberate wall
   must terminate with the correct review reason. Report complete over eligible
   and all attempted journeys and include the sample uncertainty.
3. Run R11–R14 on the installed build and exact commit. Capture standard-user
   clean install/repair and rollback, credential and settings persistence,
   visual settings and tray operation, dependency state, model and browser
   teardown, RAM headroom and current hosted checks. Carry any incomplete
   workflow class into the supported scope and readiness decision.

**Next work.** Freeze new control and review layouts before using this
round's cases to tune again. Prioritize repeated history and section families
that have already stopped at review. Capture their first disagreements,
including whether the problem comes from the model, browser observation,
required facts or workflow evidence. Complete the unchanged holdout panel and
the installed candidate evidence before requesting a release decision.
