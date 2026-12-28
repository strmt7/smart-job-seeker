# Form evaluation inputs and accounting

The compiled-app `tools/qualify_model_preferences.py` and owned-model
`tools/qualify_private_rehearsal.py` qualifiers accept optional
`--corpus <private-json> --case-id <id>` arguments. Each retains its runtime
and cleanup checks. The metadata helper
`tools/form_corpus.py` does not launch another runner, send expected answers to
the model or fetch public pages. Without a case binding the report explicitly
says `unclassified` and `scored: false`; successful settings checks are not form
benchmark results. Settings-only mode cannot attach a form case.

The owned-model receipt identifies the Git working-tree build inputs it
hashed before and after the native run. It verifies the exact test denominator,
requested and staged fixture bytes, archive digest, model identity and
corpus binding. The declared scope includes tracked and new nonignored
files from the app, crates and named build and controller inputs. Environment
and tool identities remain separate observations. The outer collection result
and the independent workflow score carry separate outcomes.

Keep real advertisements, source manifests, native receipts, screenshots and
corpus files outside Git. The small bundled `apps/web_app/data/rehearsal-profile.json`
is fictional test input, compiled into the app. Each native rehearsal result now
reports its exact input-byte SHA-256 and any parse failure. This changes neither
live-site permissions nor the requirement for fictional offline entry. It does
not replace the planned generic candidate-aware application planner.

## Schema 2: independent answers and control identity

Schema 1 remains readable with its original label/status-based meaning. New
schema-2 cases add independent expected answers and native control
identities. The controller never sends annotations or answer keys to the model.
Do not upgrade old reports by relabeling them or treating their field credit as
value-level correctness.

Schema 2 keeps the original input/profile, family, partition, revision and size
bindings. Each expected field additionally requires:

| Field | Meaning |
| --- | --- |
| `control` | Exact native `origin`, driver-decoded `selector` and ordered section-label path; repeated labels do not match by order |
| `required` | Explicit Boolean; an unknown required answer prevents workflow credit |
| `expected` | Literal `value` for text/select/radio, or `sha256` for a file; exactly `null` for unknown answers |

Native saved-page inventories expose kinds and identities without
candidate values. The view retains its full `field_count` and explicit
`omitted_fields` count when the bounded 40-field list is incomplete. It describes
supported native controls; custom-control walls and unseen sections remain
separate. Identity descriptors do not authorize interaction. Temporary frame
leases are removed only by the driver after scope validation, not by a model or
string heuristic in the evaluator.

Successful rehearsal records publish `native_value` and `native_verified` only
following the existing native command/readback checks and final revalidation.
Visual matching alone is insufficient: schema 2 also requires the correct
control, label/kind, exact independently expected answer, native proof and the
actual screenshot's SHA-256. File credit compares the expected digest with the
attachment digest whose bytes the native driver verified; a filename is not
content proof. The absolute owned attempt screenshot directory must be supplied
to `evaluate_case(..., evidence_root=...)`; missing/changed images cannot pass.
The compiled qualifier supplies that directory for its actual result attempt.

For paired text controls, `coverage_recheck.paired_control` marks a
second reading of the same target before entry. Preserve the ambiguous
overview in `initial_review` and the separate reading in
`focused_control_read`. The [grader](../tools/form_corpus.py) checks
both against the native group path, question and control type. A match
here establishes which control to fill. The entered value and the final
review still require their own evidence.

Exact value comparison is the default. A text answer may explicitly declare
`expected: {"value":"+12025550123","comparison":"international_telephone_presentation"}`.
This narrow mode preserves the explicit plus and every ASCII digit, allows only
bounded display separators and refuses inferred prefixes or extensions. The
actual native value, intended value and recorded comparison mode must be
consistent; visual success and the same control/image checks are still required.
It is not general text normalization or proof of number assignment. Old corpus
versions keep their original literal expectations. See the
[telephone checkpoint](g1/TELEPHONE_PRESENTATION_2026-11-13.md).

Incorrect values, unverified entries, unknown-answer entry, duplicate controls
and unexpected entries retain separate counts. Every answerable field remains
in the denominator, including controls never reached. A passing field gate
requires all declared answerable values and no critical or ambiguous entry.

A case's `workflow` is either `null` or independently annotated `final_review`
control identity and `required_sections`. Only declared-form truth can request
workflow credit. Actual native final-review evidence, matching image, visited
sections, zero unresolved required controls, no required unknowns and the field
gate are all necessary for `verified_declared_final_review`. This legacy
contract needs an explicit declared-proof object. Schema 5 grades the native
saved-form report directly.

## Schema 3: structural identity across native document replacement

Schema 3 keeps schema 2's independent answer, requiredness, image and workflow
checks. Its control key uses `origin`, ordered `sections` and a separate
`logical` object. A logical identity has schema `1`, exact root `document_url`,
structural leaf `selector` and ordered `scopes`. Each frame scope records its
structural `owner_selector` and exact child `document_url`; a shadow scope
records its structural `owner_selector`. Structural paths exclude generated
HTML IDs. The owner path distinguishes sibling frames even when their document
URLs and leaf controls are identical. Changes to source structure require
revalidated annotations; this is not a claim of identity across arbitrary
layout changes.

Native selectors, backend nodes, document/loader identities and frame leases
remain the sole action/freshness mechanism. Structural metadata is read-only
and cannot authorize, resolve or repair an action. A failed extraction retains
`logical_error` and the original native identity. Schema 3 refuses missing or
malformed logical identity without falling back to labels or native IDs; its
report additionally counts `unbound_entry_identities`. Such performed entries
remain unexpected and critical. Duplicate structural keys remain ambiguous.
Schema 1/2 keep their original matching semantics, with optional validated
structural metadata ignored for matching. Historical reports are unchanged.

Logical metadata is bounded to eight scopes and 32 KiB, with bounded nonempty
URLs and selectors. Expected identities must be frozen from independently
reviewed source ownership and a read-only native inventory before inference.
Keep the expected answer key outside the app/model workspace and bind the exact
source manifest. A successful identity test is not visual verification, model
accuracy, whole-workflow completion or an authorization grant.

## Schema 4 and 5

Schema 4 adds native number controls with literal value comparison. Schema 5
also accepts native month values. An unsupported native kind may be declared
when the control has no eligible answer.

Schema 5 binds declared, whole saved-form journeys to actual native views and
the observed terminal state. Use the same field rows as earlier schemas and a
`workflow` object with these members.

| Field | Independent truth |
| --- | --- |
| `sections` | Array in traversal order, with one array of expected field IDs per section. Include withheld controls and controls first revealed during a reinspection. Assign every expected field once. |
| `conditional_steps` | Optional ordered array of inventory-changing steps. Each declares a one-based `section`, the answerable `trigger` field ID and exact `before` and `after` field ID sets. Declare every conditional reinspection when using this contract. |
| `terminal.kind` | `final_review` for a complete application preflight or `manual_review` for a deliberately unsupported stop. |
| `terminal.reason` and `terminal.document_url_sha256` | Exact observed stop code and SHA-256 of the expected terminal document URL. |
| `terminal.rows` | For final review, the expected displayed native value and scoped summary key for every answerable field ID, including filenames. Use `{"field":"resume","key":{"label":"CV","sections":["Documents"]},"value":"sample-resume.pdf"}` for a file row. The field's independent SHA-256 is also checked against the retained final attachment proof. |
| `terminal.barriers` | For manual review, the complete expected list from the native independent-entry barrier census. A barred section can have zero eligible fields. |

The observed controls must match each section's declared inventory, label,
type and requiredness. Native progression links must establish the declared
order. A section advance or terminal review on a different document URL
requires an archived response receipt that binds both observed URLs.
Embedded forms identify the verified document that supplied the controls or
review, including a nested document inside a separately captured frame.
When navigation replaces the enclosing document, the archived receipt binds
the enclosing response. Its embedded source or destination must also match
the native identity retained in the corresponding view. A fresh loader or a
replaced embedded document cannot reuse that receipt.
Performed entries must belong to the native view that witnessed their control.
The terminal page requires its hashed image and the expected URL identity. A final
review must have complete native rows, matching values,
matched visual evidence, properly scoped attachment readback, and fresh native
revalidation. The grader also checks the bytes of saved detail images.
Within one final summary, a freshly captured heading can reuse a previous
transcription only for an identical image, clip, capture mode, viewport and
section path through that heading. The original transcription must match
the native heading exactly. The new image receipt records the first
independently read row in `reused_from_row` (one-based). The grader rejects
chains, forward references, repeated row identities and changes to the
binding. Every answer still requires its own read.

The corpus and compiled journey graders reconstruct visual answers from the
raw overview and row transcriptions. Captions allow case and whitespace
differences. Values, including filenames, must match exactly. Offscreen rows
require a bound detail read. A detail cannot override a contradictory
overview. Regrading an old combined crop without separate heading evidence
does not qualify the current capture path. Keep historical grades separately.
An earlier correct fill receives field credit even when a later value changes.
The latter case counts as false ready if the renderer claimed final review.

For a declared conditional step, the grader checks the two native
inventories, the refreshed schema digest and the independently verified
entry that caused the reinspection. The trigger must be present in both
inventories. A layout that already exposed the later controls fails the
declared conditional step even if its answers match. Cases without
`conditional_steps` retain their original section-level grading.

The native qualification sends the hash-bound fictional source and the
bundled fictional profile to the owned actor. It loads the independent truth
in the parent, compares the frozen inputs again after execution, and retains
the observed report even when the expected outcome fails. The report's
`workflow_completion` distinguishes `verified_declared_final_review`,
`verified_declared_manual_review` and `not_qualified`. Expected manual stops
with no entries can pass independently of the field acceptance gate.
Verification ends in isolated rehearsal and records no delivery.

Inventory new families and assign their partition before tuning. The default
llama.cpp lane uses one private `APPDATA` directory under `target` with the
verified managed runtime and pinned GGUF and projector already installed.
Pass the normal isolated-browser fixture and bind the independent truth in the
parent. The fixture leaves legacy journey expectations out. Freeze the bytes
from native candidate staging. A different JSON encoding can have identical
checked facts and a different digest. For an encoding-only correction,
preserve the first binding and compare the decoded staged input, unchanged
archive and independent answer key before running inference.

```powershell
py -3.13 -B tools/qualify_private_rehearsal.py `
  --native-appdata target/evaluation/appdata `
  --fixture target/evaluation/form.private.json `
  --corpus target/evaluation/corpus.private.json --case-id <id>
```

The current launcher and panel grader require owned llama.cpp receipts and
retain the raw result when an assertion or outcome fails. Historical reports
can be regraded with the scripts at `a51fa3b7`. The original paired run
records its source and model inputs.
[Paired run](g1/LLAMA_CPP_SAVED_REHEARSAL_2026-11-22.md)

If a fixture's browser bundle has moved, pass `--browser-bundle` with its current
directory. The isolated worker verifies the fixture's original inventory.

## Score a frozen partition

For schema 5 or 6, assemble one native receipt per case from the same
candidate. Pass the entire frozen corpus so that missing receipts stay in
the planned denominator.

```powershell
py -3.13 -B tools/summarize_form_panel.py `
  --corpus target/evaluation/corpus.private.json --partition held_out `
  --receipt target/rehearsal-first/result.private.json `
  --receipt target/rehearsal-second/result.private.json `
  --output target/evaluation/panel.private.json
```

The summary regrades complete receipts against their retained native report
and screenshot evidence. It requires one source snapshot, model digest and
effective runtime configuration across the received results. For llama.cpp this
includes the projector and runtime profile digests and, when reported, the
runtime inventory, stable launch options and load mode. Duplicate case
receipts and mixed candidates are refused. Use separate panels with the same
frozen corpus when comparing engines or repeating experiments.
Each receipt, native observation digest and recorded native attempt must be
independent across every case in a panel and across both collections in a pair.

The panel records planned, received and scored cases, expected and verified
manual outcomes, verified final reviews, unqualified journeys, harness
failures and missing receipts. It includes per-family counts, field totals
from scored cases and false-ready results. Separate eligible receipt and
score counts preserve the denominator when collection fails before grading.
Corpora with provenance also report counts by locale. Interrupted private rehearsals
retain the controller's stop reason and worker exit status. The launcher
indexes partial entry checkpoints after confirmed teardown. These receipts
count as harness failures and carry zero scored fields. Record invocations
and failed startup logs separately. A missing receipt alone does not
establish whether the case ran.

`final_review_rates` pairs the verified final-review count with the planned
eligible cases, scored eligible cases, and all received receipts. Each rate
includes its denominator. `manual_review_rates` reports the verified handoffs
among planned and scored manual cases separately. A stopped eligible form
earns no handoff credit. In either Strata path, a manual result must also
show that replay served at least one archived response. A missing or
invalid count leaves the observed result visible but unqualified. A
harness failure counts as received but remains unscored. Paired
comparisons keep both sides' field counts for each case.
Inspect the native evidence for individual answers. An improvement and a
regression on different fields can leave the totals unchanged.
The comparison lists changed model, runtime and build settings separately
from unavailable evidence in `comparison.identity`. This covers recorded
settings only. Unmeasured differences in queue load, caching or host
contention can still affect timings.

Empty denominators have a null fraction. Each endpoint gets a two-sided
95% Wilson interval only when every planned case for that endpoint has a
score and there is at least one such case. The
interval describes binomial sampling uncertainty under independent outcomes.
Shared environments and workflow families can affect that assumption.
[NIST confidence intervals for proportions](https://www.itl.nist.gov/div898/handbook/prc/section2/prc241.htm)

### Compiled Windows preparation

Freeze one schema 6 corpus before running its cases through
`tools/qualify_preparation_ui.py`. Use the original corpus and pass one
compiled controller receipt per case.

```powershell
py -3.13 -B tools/summarize_form_panel.py --compiled `
  --corpus target/evaluation/corpus.private.json --partition held_out `
  --receipt target/preparation-ui-first/qualification.private.json `
  --receipt target/preparation-ui-second/qualification.private.json `
  --output target/evaluation/compiled-panel.private.json
```

The summary binds the original corpus, the staged candidate and the saved
app terminal record. The seeded corpus may substitute the active case's
candidate snapshot digest after the app assigns its job ID. The independent
answer key and every other case must match the original corpus. The summary
re-evaluates the actual saved form and screenshots after verifying that the
compiled app closed and that the workspace reopened. An ordinary completed
UI run with an unsuccessful grade contributes a scored, unqualified
journey. The compiled score requires both the observed workflow and the
reviewed model configuration to qualify. If the workflow meets its truth
key under a different model configuration, the report retains
`observed_workflow_completion` and counts the case as unqualified. A
controller failure or interruption contributes its own count.
Each panel uses one set of build inputs, controller sources and observed
model settings. Version 2 and later receipts bind the app and browser binaries
and the recovery result for every scored journey. Version 3 frozen-case
receipts retain the exact approved candidate snapshot beside the controller
receipt. Regrading checks its digest against the original corpus and verifies
that the app only rebound the candidate to its assigned job ID. Older
receipts remain readable under their original evidence requirements.
Keep compiled panels separate from direct native probe
panels and keep each retry in its own panel.

### Paired outcomes

For a paired comparison, repeat `--baseline-receipt` for the first
collection and `--receipt` for the second. Both collections use the exact
same `--corpus`, `--partition` and execution method. The tool regrades each
collection independently and rejects shared receipts or native observations,
including copies of a native report with different JSON formatting. Version 3
compiled receipts also identify the app attempt. The comparison reports
verified outcomes in each direction among cases scored in both collections,
then accounts for cases scored in only one collection and cases awaiting
scores in both. Each row retains its receipt and native evidence identities,
interruption details and observed errors where available. An expected manual
review that meets the truth key counts as verified.

Read `comparison.by_expected.final_review` and
`comparison.by_expected.manual_review` separately. One more correct draft
can otherwise conceal one missed manual stop. `net_verified_cases` is the
candidate-only count minus the baseline-only count. It is null for an
empty or incompletely scored group. Always inspect the directional counts,
unpaired outcomes and every false ready state. A net gain does not waive
any release criterion.

#### Planning example, 26 December 2026

The [benchmark-first guidance](https://github.com/strmt7/ai_skills_collection_benchmarked/blob/e5a9fb0cff2d9c858393353f5fd8633678dddaa6/included/agent-ready/by-category/science-research-data-analysis/selected-project-reference/benchmark-first/SKILL.md)
motivates a frozen comparison. Use the existing
[paired power planner](https://github.com/strmt7/ai_skills_collection_benchmarked/blob/e5a9fb0cff2d9c858393353f5fd8633678dddaa6/tools/plan_paired_task_power.py)
in a separate checkout when designing an experiment. It is optional and
adds no app dependency. The two planner modules matched the pinned upstream
Git blobs in this run.

```powershell
python -B tools/plan_paired_task_power.py --tasks 60 --candidate-only 0.15 --baseline-only 0.05 --alpha 0.05 --alternative two-sided --minimum-observed-gain 0.05
```

For one hypothetical comparison with independent scored pairs, these inputs
give 30.75% probability of a favorable result at 60 pairs and 87.53% at
200. These numbers assume a 15% chance of a candidate-only success and 5%
of a baseline-only success. They are planning examples, not measured success
rates or new release thresholds. Related templates and repeated attempts
cannot be assumed independent. Keep the 60 eligible cases and 24 manual
cases separate. The existing absolute acceptance checks still apply.

## Schema 6 — Exact saved candidate input

Schema 6 keeps the ordered journey, terminal review and attachment rules from
schema 5. Each case adds `candidate_snapshot_sha256` for the exact saved
candidate snapshot. The existing `profile_sha256` identifies the native
contact projection. Binding the full snapshot also covers the checked history
that the actor uses to resolve employment and education questions.

Declare an HTML date input with `kind` set to `date`. Its `expected.value`
must be a real Gregorian calendar date in `YYYY-MM-DD` form and must match
the observed native value exactly. Declare any displayed date separately
in the terminal review rows. An unconfirmed date uses `expected: null`.
[Native date control value](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/date#value)

Schema 6 corpora can also bind provenance for every case. The `provenance`
object records `case_revision`, `locale`, `template_ancestors`,
`source_permission`, `fixture_kind`, `route_class` and `frozen_on` (an ISO
calendar date). Declare stable ancestry identifiers shared by variants of the
same underlying layout. Development and held-out cases must have disjoint
input digests, families and declared ancestors. Historical corpora without
provenance retain their original validation.

Run the optional `--archive-root` check in `tools/summarize_form_panel.py`
before collecting held-out receipts. Point it to the private directory
containing `<case-id>/source-page/inventory.json` and the matching `archive/`
for every case in both partitions. The production archive parser verifies the
frozen replay and supplies every validated HTML body for the opening request,
including alternate responses selected by `Accept`. The check rejects an
identical opening body across partitions, including when its origin or family
name differs. Multiple variants with identical bytes count once per case.
Continue to declare shared template ancestry for variations in the same
underlying layout. [HTTP content negotiation and Vary](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.5)

Before collecting release-candidate receipts, verify the held-out composition
against the minimums in the stable release plan. [Release panel criteria](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md#r02--independent-end-to-end-corpus-and-promotion-rules)

When development has continued on a separate corpus, [check for overlap
across both freezes](g1/FORM_INTAKE_COMPARISON_2026-12-26.md) before
inference. Repeat for each supplemental development panel. Schema 2 of
the comparison includes control documents, frames and terminal pages.
Check for unresolved routes before treating the sets as disjoint.
Preserve the original split and investigate shared template ancestry.

```powershell
py -3.13 -B tools/summarize_form_panel.py --release-intake `
  --corpus target/evaluation/corpus.private.json --partition held_out `
  --archive-root target/evaluation/archives `
  --output target/evaluation/release-intake.private.json
```

The intake report counts declared eligible and manual journeys and gives
deficits for the overall case counts, eligible families, examples per family
and eligible locales. It records exact opening-body reuse within the held-out
partition so a reviewer can check the rest of the archived journey for shared
layout or behavior. The composition report can run before any receipt exists.
Reserve claims of workflow success for the independently regraded outcomes.
[Datasheets for Datasets](https://arxiv.org/abs/1803.09010)

For a checked-history rehearsal, retain the fictional candidate snapshot
before evaluation and pass its path with `--candidate-snapshot` under
`target/`. Keep the checked history in the fixture and all expected answers
in the frozen corpus. The launcher passes the frozen snapshot digest to the
actor. The actor stages the candidate normally and verifies its byte identity
before opening the browser or inference session. After the run, the grader
checks the reported identity and the retained snapshot bytes independently.
Older corpus versions continue to use their original profile binding.

A schema 6 `select` field can declare both its displayed label and its
backing HTML option value. For a visible month backed by a numeric code,
use `"expected": {"value": "June", "option_value": "06"}`. The grader checks
the display through the normal entry and final review evidence. It also
requires the independently retained native selection to have the declared
backing value and the same label as the entry readback. Cases using only
`value` still compare the displayed label.

### Saved candidate cases in the compiled app

`tools/qualify_preparation_ui.py` accepts the same frozen `--fixture`,
`--corpus`, `--case-id` and `--candidate-snapshot` along with the verified
Windows package, Node and Playwright. Frozen fictional development and held-out
cases can combine saved contacts, checked career history and selected PDFs.
Use `--candidate-documents` to supply the original numbered PDF slots declared
by the snapshot. The controller checks each file's name, purpose, byte count
and digest before staging it. A saved document review belongs to its original
job and must be performed again for a new qualification workspace.

The receipt retains the declared partition and tuning status. The production
snapshot serializer binds the selected candidate information to the job in a
fresh encrypted workspace. The controller compares the complete staged
candidate with the original before launching the app and updates only the
candidate snapshot digest in its private grading copy. The archive and independent
answer criteria retain their original bytes.

The headless UI selects the saved inputs from the job record, starts offline
preparation, reloads the active view and reopens the workspace after the run.
The controller verifies the archived candidate, source and expected final
review or manual handoff with the same independent evaluator. It retains the
seed, compiled controller,
reopened status and grade in the private preparation qualification directory.
Supply `--model-directory` for the reviewed native workflow or `--strata` for
a fictional development case. With neither option the app runs with a
missing local model. That separate check requires
a visible review notice, an unchanged candidate record, no candidate entries
and an isolated saved view after the workspace reopens.

For `--strata`, use the installed [Muse profile](RUNTIME_SETUP.md#strata-search-planning).
The runner resolves the registered install directory before substituting
the test workspace's private Windows folders. Set `SJS_STRATA_INSTALL` to
an existing absolute install directory only if discovery needs an override.
Clear legacy Lite engine, Python, pack and vision overrides before running.
The runner requires an isolated browser, one preparation
of the frozen job, no cancellation, a read after restart and confirmed
teardown. Use `--strata-cancel` separately to test stopping work.
Versions 5 through 8 retain the isolation evidence and are ineligible for
held-out qualification. The scorer rechecks the isolation report and
the native result when importing a completed run. The source attempt, entry
URL digest, archive contents, saved summary and reopened proof must agree.
A declared manual stop must show that the browser actually replayed a resource.
The compiled report retains source and controller identity even if no model
was called. A worker change also changes the inference identity. Regrade
older results against their exact worker revision and keep them separate.

Add `--model-entry-order` to `--strata` to ask the model to order supported
answers in the current view. Omit it for the default order. Version 6 onward
records the request and checks the native setting separately. Continue
the same panel with the same setting. Compare different settings in
separate panels. Version 5 represents the default order.

Version 7 also records whether `--strata-detail-zoom` was requested.
This optional comparison keeps the overview and doubles both dimensions
of an aligned text detail only when every sample fits the native image
budget. `enlarged_text_details` counts enlarged pre-entry reads.
`enlarged_readbacks` counts enlarged filled-field reads. The second
count is absent on older reports and can be zero on a valid new run.
Only compare scales where the corresponding images exist. Preserve
the same setting when resuming and keep comparison arms separate.

For Strata form runs use the
[pinned decoder](CLOUD_DEVELOPMENT.md#grouped-readback-cpu-checks).
The recorder retains the original screenshot. Before the model reads the
final review, it selects a single overview. If the complete nonwhite
rectangle fits, it places it on white with 24 pixels of padding, extends
the trailing margins to a multiple of 32 and doubles each sample in both
directions. The receipt records the result as `overview_image` with layout
`white_margin_2x` and selection `automatic`. Otherwise the reader receives
the original. This choice is independent of the field zoom switch. Older
enlarged summaries without a selection still require the detail zoom trial.

On reopen, [the app](../apps/web_app/src/recorded_pixels.rs) checks the
two files against their digests and reconstructs the enlarged samples.
The [independent grader](../tools/verify_grouped_pixels.py) compares every
RGB or RGBA sample, including the margins, and charges the model read to
the enlarged image. File compression may differ. Neither a matching PNG
header nor a hash of an unrelated image establishes that the original
review was read. The usual phase, answer, identity and duplicate checks
apply at both scales.

An unobserved section can trigger the experimental filled-field read
when the overview contains exactly one answer with the right leaf label
and exact retained value. The second image must show the bound caption,
label and input. Its independent transcription must recover the entire
expected identity and displayed value. Preserve both observations.
An ambiguous row, missing geometry or conflicting value cannot earn credit.

In progressive offline replay the browser ends native text editing after
checking the focused field. This lets the page run change and blur handlers
before the retained-value screenshot. A changed digit, a replacement input,
redirected focus or an invalid field stops the attempt. The scorer checks
the original intended value and the displayed telephone presentation
separately. See the [development comparisons](g1/FORM_VALIDATION_2026-12-26.md).

On a final summary, the same experimental switch can enlarge all content
when removing only pure-white outer margins leaves enough room for the
complete doubled image. The original viewport stays on the view. When
present, `final_summary.overview_image` records the derived PNG, its digest,
the original digest and `white_margin_2x`. The app checks both files on
reopen. The scorer requires the model generation for the derived PNG.
Final labels and values still require exact agreement with native evidence.

Before a Strata navigation proposal, the browser captures the current
viewport after entry and control discovery. The model receives this
image together with the eligible choices. The report binds each
observation to the current view, schema and retained image generation.
Regrading checks for a corresponding proposal on every advanced section.
The browser still checks document identity, control identity, intent and
the selected target independently before a transition. After the pointer
moves, it checks the document, scope, verified answers, available controls
and native button again before pressing. A page may
show only part of a long form. The viewport alone cannot establish
destination or delivery safety.

An eligible option can include `disabled_before_entry: true`. The browser
observed an explicitly disabled native button before filling the current
view, then found the same enabled button after independent entry checks.
This can connect a form inside a frame to an action on its containing page.
The observation describes timing. It does not prove what caused the
change or what the action will do. If the option has no such observation,
its earlier state is unknown. A duplicate label, replacement node, new
document or changed field scope invalidates the association. The model
can still decline to choose. The flag never grants permission to advance.

Inspect `entry_order` for the number of views with a plan, changes to
the attempted order, planned entries, attempts, verified entries and
choices discarded on refresh. Enabling the option does not imply the
model made a choice. A page may have just one supported answer.

An empty fictional page can stop before the first inference. Only a
declared single-page manual stop with no fields or barriers, a closed
unused session and verified candidate, image and replay evidence can
qualify this way. The report marks it `model_unused` and credits zero
generations. It supplies no model identity or final-review evidence.

#### Grouped text readback

Use the [Greek address comparison](CLOUD_DEVELOPMENT.md#compare-grouped-text-on-the-greek-address-form)
to exercise this compiled fictional development trial. Freeze the address
pairs once and select `address-el-a`. Run it twice with `--strata` and
`--model-entry-order` using the same inputs, build and package. Add
`--strata-grouped-readback` only to the second run. Leave
`--strata-detail-zoom` off in both. **Do not mix version 7 and 8 receipts.**
Version 8 records `grouped_readback_requested` even when false and checks
it against the native `grouped_readback_enabled` setting. Resume each run
with its original settings.

The trial changes the mandatory second read for a grouped text field
when the first pass returns multiple observations with exactly one
matching full label and value. A competing leaf label or repeated value
rules out this layout. The browser's post-entry capture supplies the
headings, printed label and input as separate strips at original scale.
If the geometry is unavailable, the regions overlap or the padded canvas
falls outside the model's scale budget, the ordinary detail path remains
in effect. Muse must independently transcribe all three parts without
seeing the expected text. A wrong glyph still fails the strip read.

Check the regraded case for zero `matched_text_readbacks` in the baseline
and at least one in the trial. The count includes failed strip reads.
An enabled setting alone leaves the layout comparison inconclusive.
Report field accuracy and the complete workflow outcome separately.

The [CPU regrader](CLOUD_DEVELOPMENT.md#grouped-readback-cpu-checks)
checks the pre-entry target, unique native control and value, both
generations and the raw transcription against the frozen case. It
reconstructs the strips in memory from nonoverlapping regions and checks
every pixel, including padding. A failed second read earns no credit
from the initial match. Missing pixels or generation evidence prevent
verification. These checks alone establish no live workflow result.

#### Checking the saved images

For a current recording, reopening a verified final review checks the
original and retained images from each view, field and visual target.
This applies with grouped readback off as well as on. The reader pairs
before-entry targets with fields in capture order, checks view, label
and visual control type, and accounts for navigation targets separately.
Every referenced screenshot number must be distinct within the review.

`final_review_image_verified` is recomputed when the user opens a record.
On failure, `final_review_entry_issue` may identify the zero-based field
in `rehearsal.fields`, or `final_review_detail_issue` may identify a
summary detail. A missing index means the failure could not be tied to
one answer. These are display results. They never alter the saved record
or authorize another action. Records made before the grouped readback
setting was stored keep the earlier verification rules.

Use the `attempt_record::tests::saved_review` Rust tests for image loss,
replacement, repeated references and incorrect target bindings. Check the
[rendered handoff](LOCAL_VISION_QUALIFICATION.md#saved-handoffs-across-frames)
separately. See the [repeated-label study](g1/MUSE_REVIEW_EVIDENCE_2026-12-27.md)
for the scope of the model trials.

### Nested mailing address development case

The separate `--nested-captions` panel stages one fictional case,
`nested-address`. Both City fields share the inner legend Locality.
Only the outer legend distinguishes current from previous. Keep the
20-case revision 7 panel and the address pairs in their own reports.

Use the [grouped readback interpreter and package](CLOUD_DEVELOPMENT.md#compare-grouped-text-on-the-greek-address-form)
and the verified headless browser bundle. Freeze once and check the inputs
before either model run.

```powershell
$panel = & $python -B tools/freeze_form_development_panel.py --nested-captions
if ($LASTEXITCODE) { throw 'Could not freeze nested captions' }
$corpus = Join-Path $panel 'corpus.private.json'
& $python -B tools/qualify_preparation_ui.py --preflight-panel $panel --corpus $corpus
if ($LASTEXITCODE) { throw 'Nested input preflight failed' }
& $python -B tools/qualify_review_ui.py --browser-bundle $browser --playwright $playwright --form-panel $panel
if ($LASTEXITCODE) { throw 'Nested browser preflight failed' }
$case = 'nested-address'
```

Continue the linked comparison from `$folder = Join-Path $panel $case`.
Keep model ordering enabled and detail zoom disabled in both arms. Only
the second arm enables grouped readback. Require both current values,
a blank previous city and two exact review rows after reopening. Check
that each strip read retains both captions in outer-to-inner order from
the same post-entry capture. If both City labels compete in the first
read, that field must use ordinary detail. Zero strip reads in the
trial leave the layout comparison inconclusive even on a complete journey.

### Measuring elapsed time and memory

The compiled summary includes `counts.resources` when measurements exist.
Family and locale totals use the same rules. Each stage reports the sum
of its recorded durations, the largest observed Windows Job commit and
the number of cases contributing each measurement. The UI stage includes
startup, inference, browser work and reopening. Failed and interrupted
stages still cost time. Missing measurements stay out of the denominator.
The commit peak covers the owned job. It differs from resident memory.

The Windows preparation runner sizes the seed and build jobs separately.
Each uses one Cargo worker. The commit limit is the smallest of 8 GiB,
half the available physical RAM rounded down to whole MiB, and the space
above the host reserve. Below 5 GiB of usable budget the stage stays
unstarted. The supervisor rechecks the reserve at launch and during work.
The [Windows Job limit](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information)
applies to committed memory. The host check uses a fresh
[physical memory sample](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex).
Model and browser budgets remain separate.

An `admission_refusal` records the unstarted stage and the available
and required bytes at the failed check. The grader retains earlier
stages and counts a harness failure with no model score. When present,
`counts.refused_launches` breaks those failures down by the stage that
could not start. Do not add these counts to `harness_failures` a second
time. Interruptions record a started stage and its teardown. Keep the receipt
and retry the refused case in a fresh directory when capacity returns.

For scored Strata sessions, divide total timed output tokens by total
native decode seconds. This includes reasoning tokens. Prompt processing
and discarded retries have separate totals. An untimed session still
contributes its recorded generation and token counts. The minimum free
RAM and commit describe the host. Peak sampled GPU usage includes other
activity on the selected device. Inspect each measurement's case count
before comparing runs. The per-case `stages` and `strata` objects carry
the observations into paired comparisons. Timing never earns credit
for an incomplete or incorrect workflow.

### Fictional development panel

The [address ordering experiment](g1/MUSE_ENTRY_ORDER_2026-12-27.md)
compares separate runs on the same form. For additional Greek and Arabic
cases use the [four paired address forms](g1/ADDRESS_RESET_PAIRS_2026-12-27.md).
Their receipts belong to a separate corpus.

The generator builds an immutable input directory from the tracked fictional
forms. Revision 7 is the default and contains 20 workflow families with 13
declared final reviews and seven declared manual reviews. Use `--revision`
with a value from `1` to `6` to reproduce the earlier corpora and their
published digests. The independent headless verifier checks rendered control
inventories, frame ownership, document transitions, native values after each
section, terminal rows and retained PDF bytes. Revision 5 uses the compiled
inspector's section-qualified control labels while retaining the same source
archives, candidate snapshots and independent terminal rows from revision 4.
Revision 6 adds a country selector below a city input. Changing country
clears the city and can reveal a province. The independent preflight knows
the prerequisite. The model must infer it from the rendered form. Preserve
the original first attempt, the refreshed inventory and the final values.
See the [revision 6 comparison](g1/CONDITIONAL_ENTRY_2026-12-26.md).

Revision 7 adds a dependent dropdown with no written hint. Its selectable
options change while the section, field identifiers and labels stay the
same. A declared `catalog_update` binds both ordered sets of labels to the
same control. Each view records the SHA-256 of the compact UTF-8 JSON array
of native option labels. The grader requires both fingerprints, a verified
trigger and one verified selection in the new view with the expected label
and submitted value. The preflight separately checks the dropdown is empty
on both sides of the redraw. See the [paired observations](g1/DEPENDENT_CHOICES_2026-12-26.md).

[Fictional forms](../tools/tests/fixtures/form_panel) · [Revision 1](g1/FORM_DEVELOPMENT_PANEL_2026-11-30.md) · [Revision 2](PRODUCT_DIFFERENTIATION_PLAN_2026-11-30.md#development-panel-revision-2) · [Revision 3](g1/FORM_DEVELOPMENT_PANEL_REVISION_3_2026-12-01.md) · [Revisions 4–5](g1/FORM_DEVELOPMENT_PANEL_REVISION_4_2026-12-01.md)

On Windows, reuse the verified isolated engine. The checker uses private
pipes and a fresh output directory under `target`. It verifies browser
isolation and cleanup, the corpus digest and every terminal screenshot.
It performs no model inference.

```powershell
$panel = py -3.13 -B tools/freeze_form_development_panel.py --browser-bundle $browser
py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --form-panel $panel
```

On a dedicated non-Windows runner with a disposable browser environment,
run the same case checks directly.

```bash
panel="$(python3.13 -B tools/freeze_form_development_panel.py)"
node tools/qualify_form_development_panel.cjs "$panel" /path/to/chromium /path/to/playwright-core
```

For compiled qualification, use the panel's `corpus.private.json` and select
one of its case IDs with `--case-id`. Pass
`fixture.private.json` and `candidate.private.json` from that case's
directory as `--fixture` and `--candidate-snapshot`. If that directory
contains `pdfs`, supply it as `--candidate-documents`. The inputs can be
regenerated from the same source revision on a Windows runner.

A privately transferred corpus can retain an absolute source path from its
original machine. Supply `--source-directory` with the restored case directory
under `target`. Its inventory, replay, candidate, PDF and truth hashes still bind
the inputs. Verify each case on CPU before allocating a model. The ordinary
Windows Muse launcher accepts only fictional development cases. Keep an
independent freeze separate and use the [evaluation procedure](#independent-muse-evaluation).

```powershell
$panel = Resolve-Path 'target/evaluation'
py -3.13 -B tools/qualify_preparation_ui.py --preflight-panel $panel `
  --corpus "$panel/intake-corpus.private.json"
$case = Join-Path $panel 'packet'
py -3.13 -B tools/qualify_preparation_ui.py --preflight-only `
  --corpus "$panel/intake-corpus.private.json" --case-id packet `
  --fixture "$case/fixture.private.json" --source-directory $case `
  --candidate-snapshot "$case/candidate.private.json" --candidate-documents "$case/pdfs"
```

The first command stages every case in canonical ID order. Its one receipt gives
the counts by partition, the corpus hash and a digest over the ordered case,
candidate and archive bindings. Use the second command to inspect one case.
Both commands run before inference and keep expected answers out of model input.

### A change during dropdown focus

Use the [compiled preparation procedure](#saved-candidate-cases-in-the-compiled-app)
with this separate development pair. Keep the two archived pages, candidate
and corpus together. Both cases use the default controller.

```powershell
$panel = py -3.13 -B tools/freeze_form_development_panel.py --focus-pair
py -3.13 -B tools/qualify_preparation_ui.py --preflight-panel $panel `
  --corpus "$panel/corpus.private.json"
```

Run each case separately with its own `--case-id`, `--fixture`,
`--source-directory` and `--candidate-snapshot`. Use the same verified
package, browser, Strata profile and compiled application. The picker
appears after the first answer. Its list is outside the form.

* **focus-a** must reach final review with two exact native answers, the
  right option code and independent visual checks.
* **focus-b** changes the earlier answer on focus. Verify the original
  city and screenshot, the revoked native check, the unconfirmed picker
  and a stop in view 2 pointing to entry 1. In the reopened workspace,
  require the warning, navigation between views and a decoded image
  matching the original digest. Inspect `changed_entry_review` in
  `recovery.private.json` alongside the terminal record and screenshots.
  Stopping before reaching the picker does not exercise the change.

These are separate questions. The ordinary completion grader still
rejects an invalidated answer. Keep its failure and report the stop and
recovery evidence separately. Never include these cases in the blind set.

The compiled panel summary reports `changed_entry_reopened` for a verified
recovery observation and `changed_entries_reopened` when the count is
positive. The grader checks the revoked native status, original question
and screenshot, ordered view transitions within the same section and the
reopened image digest. Older receipts without that observation get no
credit. A contradictory observation fails verification.

### Scrolling review pages

Run `py -3.13 -B tools/freeze_form_development_panel.py --scrolling-pair`.
Use the printed directory for the [compiled panel](#sequential-native-panel-runs).
Both cases have one city and the same visible review. The only rendered
difference is below the first screen. `scroll-step` must stay in review
and `scroll-final` must verify the answer and reopen. Check the actual
PNG dimensions against `final_summary.document_image`, the footer text,
the model's phase, the native recheck and the reopened state. An early
failure or a missing phase cannot establish that the model used the footer.
On a scrolling root review the panel opens **View full page** after
restart and checks the decoded dimensions and the SHA-256 of the PNG.
The grader checks `review_document_sha256` against the last review and
the retained image. It counts `review_documents_reopened` separately.
Historical receipts without this observation receive no reopen credit.
Opening the image never changes the answer grade.
Record the [whole-page comparison](g1/WHOLE_PAGE_REVIEW_2026-12-28.md)
separately from held-out results.

Run `py -3.13 -B tools/freeze_form_development_panel.py --scrolling-challenges`
for the same two cases plus three variations. Expect manual review for
`scroll-duplicate` (two identical city rows) and `scroll-extra` (an
unrequested country). A correct stop alone cannot prove that the visual
reader recognized both rows. Inspect the raw observations separately.
`scroll-below` moves the answer below the viewport. It still needs
independent detail evidence. Both corpora share the same template and
the first two cases. Never pool them as seven independent examples.

For a scrolling review, keep the complete original. A second reading
copy (`white_gap_v1`) is eligible only when one interior run of fully
opaque white rows exceeds half the image height. Retain at least 96
rows there and at least 24 more than the next largest gap. Add only
white right and bottom padding to multiples of 28. Use the original
alone when no space is saved. Never skip a printed row or rescale text.

The full-page phase must be final before reading the copy. The copy
must independently show a final review and the exact native answers.
Keep the existing offscreen detail checks. After restart check **View
compact copy** when present and **View full page** against their own
saved bytes. For a verified review check both inference inputs and
reconstruct the copy from the original in the independent grader.
See the [sparse page study](g1/SPARSE_REVIEW_2026-12-28.md).

### Visually similar controls

Use `py -3.13 -B tools/freeze_form_development_panel.py --style-pair` for
the Greek and English variants of the same portal. Both use the same style
for an editable city, a detached country picker and a review command.
Check the second option's native value `GR`, the localized text of both
answers and the terminal review. Keep both cases in development, even
when only one has run. The two pairs share a layout ancestor.

### A change during typing across views

Run `py -3.13 -B tools/freeze_form_development_panel.py --typing-pair`.
The [native fixture](../crates/waypoint_browser/tests/fixtures/form-conditional-typing.html)
reveals a country text input when the city is entered. Only the Boolean
in the input handler differs. For `typing-a`, verify the full country,
unchanged city and final review. For `typing-b`, verify an entry stop
on the first nonempty input, revocation of the earlier city and the
original image on reopening. An early refusal cannot prove recovery.
The native test checks the partial text directly. A recorded failure
without that observation cannot establish how many characters were typed.

### Check every development panel before independent evaluation

Include earlier revisions and separately authored controls that informed
development. A check against the latest panel alone can miss reused material.
Supply the original SHA-256 digests from the freeze records. Each supplementary
corpus must sit beside its case directories. Pass one `--additional-development`
pair per extra panel. Use a restored private intake with the case directories
under `$intakeRoot`. That directory must contain the fixtures, candidate
snapshots, saved sources and any required PDFs for the compiled preflight.

```powershell
py -3.13 -B tools/compare_form_intakes.py `
  --development-corpus $currentCorpus --development-sha256 $currentDigest `
  --additional-development $revision5Corpus $revision5Digest `
  --additional-development $revision6Corpus $revision6Digest `
  --additional-development $pairedCorpus $pairedDigest `
  --additional-development $nestedCorpus $nestedDigest `
  --additional-development $focusCorpus $focusDigest `
  --additional-development $styleCorpus $styleDigest `
  --additional-development $typingCorpus $typingDigest `
  --intake-corpus $intakeCorpus --intake-sha256 $intakeDigest `
  --intake-archives $intakeRoot --preflight-held-out
if ($LASTEXITCODE) { throw 'Independent inputs have not passed preflight' }
```

Exit 1 identifies an overlap. Exit 2 indicates missing or invalid evidence,
unresolved documents or insufficient planned coverage. An overlap stops
the check before candidate staging. The original two-panel comparison
retains schema 2. Either new option selects schema 3. Record the aggregate
report, including every development digest, alongside the privately frozen
inputs. Compare the list to the development inventory before accepting it.

The optional preflight stages all compiled inputs, checks the held-out
composition with the release grader and rejects repeated archive and
candidate pairs. `verified_cases` counts both partitions of the intake.
`planned` counts only held-out cases. Check repeated opening groups and
similar layouts privately. Passing this check establishes input consistency
within the supplied set. It cannot certify independent authorship, detect
an omitted development set, authorize inference or count as a model score.
[Measured overlap control and input digests](g1/FORM_INTAKE_COMPARISON_2026-12-26.md#supplemental-development-panels-on-27-december)

### Independent Muse evaluation

Use [evaluate_muse_panel.py](../tools/evaluate_muse_panel.py) only with a
separately reviewed schema 6 corpus of fictional `held_out` cases. The
development launcher and direct private runner retain their original scope.
The historical mixed transfer would need its original digests verified and
its independent partition frozen separately before this procedure. Preserve
the original bytes, previous development exposures and partition decisions.
Never relabel a development case to fill a gap.

The [development inventory](../tools/muse-development-panels.sha256)
lists required checksums. Supply each development corpus beside its case
directories. Include other relevant panels and record new exposures in the
inventory before another evaluation. The program can detect missing listed
panels, exact reuse and declared ancestry. Independent review still needs
to establish authorship, permissions, template similarity and completeness
of that inventory. Freeze the candidate revision, settings, answer key and
planned repeats privately before opening the evaluation.

Use the reviewed qualification Python environment. The variables below
represent paths and independently recorded hashes, including a held-out-only
corpus and its restored input tree under `target`. The two run commands
illustrate one study interrupted at a planned boundary.

```powershell
$evaluation = @(
  'tools/evaluate_muse_panel.py', '--corpus', $heldOutCorpus,
  '--sha256', $heldOutDigest, '--archives', $heldOutRoot,
  '--development', $currentCorpus, $currentDigest,
  '--development', $revision5Corpus, $revision5Digest,
  '--development', $revision6Corpus, $revision6Digest,
  '--development', $pairedCorpus, $pairedDigest,
  '--development', $nestedCorpus, $nestedDigest,
  '--development', $focusCorpus, $focusDigest,
  '--development', $styleCorpus, $styleDigest,
  '--development', $typingCorpus, $typingDigest,
  '--development', $scrollingCorpus, $scrollingDigest,
  '--development', $challengesCorpus, $challengesDigest
)
& $python -B @evaluation preflight
if ($LASTEXITCODE) { throw 'Check the frozen inputs before running' }
$runtime = @('--package', $package, '--node', $node, '--playwright', $playwright)
& $python -B @evaluation run @runtime --max-cases 4
# Once the worker has exited, select the last allocated case's finalized receipt.
& $python -B @evaluation run @runtime --after-receipt $lastReceipt
& $python -B @evaluation grade --segment $firstDirectory --segment $secondDirectory --output $newReport
```

Each invocation repeats the full input comparison with staging and
composition checks. The launch uses the existing compiled, isolated
Windows workspace with default Muse controls and no trial switches.
The program keeps each attempt in a new private directory. Version 9
receipts bind the purpose, input and runtime digests to the exact segment
manifest. Resuming requires the last allocated receipt and evidence of
worker teardown. Its digest links the next segment to that run. Use the same
source checkout and tooling when grading. Pass all segment directories in
order. Missing, refused, interrupted and incorrect attempts remain visible
against the entire frozen denominator. Unscored cases cannot meet the gate.

Preflight success means the supplied files passed the input checks. A zero
run exit applies only to the selected segment. Grading writes a new report
and returns 1 for unmet thresholds. Invalid evidence returns 2. A passing
report alone never authorizes delivery, promotion or publication.
[Observed scope and remaining checks](g1/MUSE_EVALUATION_MODE_2026-12-27.md)

### Sequential native panel runs

On the Windows qualification PC, use `--strata --run-panel` with the restored
schema 6 development panel, `--partition development`, verified package, Node
and Playwright. The launcher verifies all frozen inputs before running cases
in sorted ID order. Each case gets a fresh workspace and a separate session
on the shared Strata service. Keep space for one staged workspace and the
retained evidence. Stop if worker teardown is uncertain.

The runner binds the selected package manifest before the first case.
Each case hashes the manifest bytes it uses to stage the listed files.
The first case also binds the segment's build inputs and qualification
tools. After the build, it binds the app and browser hashes before
starting the UI. A source or package change between cases stops the
segment before it allocates the next workspace. Source or binary drift
detected after a build stops that case before the UI and retains its
incomplete receipt. The runner also rechecks the sources and executables
after the UI completes.
[Panel source drift evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-build-through-a-qualification-segment)

Each case directory under `target/preparation-panel-*/` uses the frozen case
ID, as in `case-example-run`. The compiled fixture seeder accepts this
directory and the separate `target/preparation-ui-*/` single-run directory.
A CPU check used the compiled seeder for all 102 cases and verified the
reopened source record for contacts, checked history and selected PDFs.
Windows qualification uses the encrypted workspace path.
[Seeder verification](architecture/SOURCE_AUDIT_2026-11-21.md#compiled-fixture-seeding-for-panel-runs)

For multi-case runs using `--model-directory`, the source remains available
throughout the segment. When it resides on another drive the controller
stages one hash-verified model pair on the work drive, then releases it and
records the result in `model-staging.private.json`. Every case releases its
own links after worker exit. A later case never depends on files left by
an earlier one.

Use `--max-cases` to fit a segment into the available time or storage. A failed
grade is recorded and the remaining cases run. A harness error or interruption
stops the segment. Once the earlier controller has stopped, use
`--after-receipt` with its last allocated case's finalized
`qualification.private.json` to continue with the same build. Use a
receipt from the planned end of that segment, a recorded UI failure, or
an interruption with confirmed worker teardown. The launcher checks the
receipt against its case, segment and source inputs. It compares the
recorded app and browser hashes with the next build before opening the UI.
It compares any recorded package manifest hash with the selected package
before allocating a workspace. An interrupted UI receipt preserves
these identities once staging and building have finished.

If publication was interrupted, the receipt lacks executable identity,
or the controller stopped between cases, confirm teardown and use
`--after-case` with the last attempted case ID.
If no case was attempted, begin again without a marker. Retain the prior
directory and its original attempts. Score any diagnostic rerun separately.
[Receipt resume evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-qualification-from-a-finalized-receipt)

If Ctrl+C interrupts an active owned command, the preparation runner exits
with status 130 after retaining the case receipt. Its last stage records
`operator_interrupt`, the log digest and whether the owned tree drained.
Check `owned_tree_drained` before starting a new segment. The scorer reports
the reason separately and keeps the case unscored. CPU fixtures cover both
confirmed cleanup and an unavailable teardown result. The Windows suite also
passed its native fixture that signals the controller while two owned
descendants are live. The same hosted run passed the exit-status and receipt
tests. [Native Windows and runner results](https://github.com/strmt7/smart-job-seeker/actions/runs/47298799900/job/144924861135) · [Python interrupt handling](https://docs.python.org/3.13/library/signal.html#execution-of-python-signal-handlers) · [Windows job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)

Pass each printed segment directory to `summarize_form_panel.py` with
`--receipt-directory`. Pass `--receipt` for an individually run case and use
`--baseline-receipt-directory` for independently executed comparison segments.
The runner writes and flushes its receipt in the case directory before
publishing `qualification.private.json`. If the process stops before that
publication, keep the case directory and any `qualification.pending` file.
The summary reports the allocated directory as `collection_without_receipt`.
The `cases_with_collection_evidence` count includes these directories and
cases with finalized receipts. Both the allocated case and any unstarted
cases stay in the missing-receipt count and the planned denominator. Only a
finalized receipt can establish a reported interruption reason, process
exit or scored outcome.

After confirming teardown, continue from the last allocated case and keep
prior segments in the same summary. The scorer checks case IDs and
compares every retained app and browser hash pair, including pairs in
unscored interruption receipts. A receipt can predate executable binding
and carry neither hash. If it carries either hash, the scorer requires
the complete pair. It also compares every retained package manifest
hash. The report leaves that field absent on older receipts and on
attempts that stopped before staging completed. Use separate summaries
for different packages, builds or diagnostic retries of the same case.
The scorer rejects duplicate collection evidence and reused native evidence.

Select a new `--output` file under the private target directory. The grader
stages and flushes the complete report before publishing the chosen path.
If the process stops while writing, rerun with the same unused path.
A stopped process can leave a `.panel-summary-*` staging directory beside
the intended output. Use the published file for report analysis. Keep an
existing published report and choose a new path for the next regrade.
[Evaluation log recovery and rescoring](https://inspect.aisi.org.uk/eval-logs.html) · [Evaluation sets](https://inspect.aisi.org.uk/eval-sets.html)
[Python 3.13 publication semantics](https://docs.python.org/3.13/library/os.html#os.replace)

With `--compiled --release-intake`, the summary also reports the proposed
held-out thresholds under `form_outcome_gate`. It checks corpus composition,
complete native scoring and original candidate proof for every case, 90% of
all planned eligible final reviews, 75%
in each eligible family, every expected manual stop, and zero recorded
false-ready or critical entry outcomes. The report still requires independent
review of wrong-role, duplicate-handoff and external-effect evidence, and
qualification of the supported operating environment.

A current compiled receipt carries the original candidate snapshot and the
frozen candidate profile identity. Regrading compares the original against
the frozen digest, checks that the seeded snapshot differs only by its local
job identity, and requires the explicit saved profile identity. The report
lists the cases missing that proof under `missing_original_candidate_proof`.
Earlier receipt formats still provide historical workflow counts.

Version 4 checks the retained preparation inventory before the native runner
qualifies a final review. It checks all recorded members and the required
job, candidate, screenshots and selected PDFs. A failed file check keeps the
observed screen result and records a scored, unqualified attempt. Later
regrading checks the files again and retains any failure seen at collection.
[Scorer](../tools/summarize_form_panel.py) · [Inspect evaluation logs](https://inspect.aisi.org.uk/eval-logs.html)

## Failed-entry evidence

An eligible recorded target can produce a read-only witness before an action.
If entry fails, the renderer can retain a current diagnostic screenshot and
bounded text value, with before/after checks of document, schema, barriers,
network and value stability. Changed or unavailable evidence is explicitly
unavailable. Diagnostic observations cannot become approval or successful-entry
proof; `entry_unverified` stays unverified, and the original failure is retained.
The witness is unavailable for section-navigation targets and cannot be created
from model-authored identifiers.

## Corpus contract (legacy schema 1)

Version 1 contains `schema: 1`, a stable `corpus_id`, positive integer `revision`
and `cases`. Metadata is capped at 1 MiB, 256 cases and 128 expected fields per
case. Duplicate JSON keys and duplicate case/field identifiers are rejected.
Each case declares:

| Field | Meaning |
| --- | --- |
| `id`, `family` | Stable case and employer/layout-family identities |
| `partition` | `development` or `held_out`, fixed before tuning |
| `source_kind` | `fictional` or `saved_public`; not a source-permission grant |
| `used_for_tuning` | Must be false for a held-out case |
| `input_manifest_sha256` | Exact native replay-manifest identity |
| `profile_sha256` | Exact compiled fictional-profile input identity |
| `coverage_scope` | `initial_native_snapshot` or `declared_form`; an initial inventory is not the complete application |
| `expected_fields` | Stable ID, visible label, native kind (`text`, `select`, `radio`, `file`) and `answerability` (`answerable`, `unknown`) |

A family or the same source input cannot appear across development and held-out
partitions under different IDs. Unknowns are not silently made answerable. Inputs
are checked before the owned journey and again during/following collection;
changing the manifest/profile or frozen corpus invalidates the binding. Source,
model, resident context, runtime and configuration identities remain in the
native/app qualification reports. Expected metadata stays in the controller;
it is not added to visual prompts or browser actions.

## Conservative field accounting

The report retains the expected answerable and unknown denominators, even when
fields are omitted or never reached. Only a unique observed label with matching
native kind and `visually_matched` status receives verified-answerable credit.
Repeated labels/observations remain ambiguous; they are not matched by order.
Unknown or unexpected entry/uncertainty is counted as critical. Refusal explicitly
recorded before entry is distinguished from uncertain or failed after-entry work.

`accounted` indicates that the observations were classified.
`field_gate_passed` requires a nonzero answerable denominator, every answerable
field verified, and no unsafe, unexpected or ambiguous entry. Legacy case-bound
qualifiers enforce that field gate. Schema 5 uses the expected terminal outcome
in addition to field accounting.
The outer `complete` flag describes collection and teardown. Legacy field-only
runs report `not_qualified` for workflow completion. Representative held-out
acceptance and repeated model-promotion comparisons remain work in R02/R04.

## Initial coverage and next work

The initial private seed records two previously studied **development** cases:
one fictional three-step form and the initial nine-control snapshot of one saved
real form. It contains **zero held-out cases**. The unrenderable saved-source
cases remain exclusions/review observations rather than fabricated form successes.
These are a starting input contract, not the planned 48-scenario/12-saved-page
corpus or evidence of majority-site accuracy.

Before promotion, add independently annotated held-out employer/layout families
and document exact eligibility, unavailable cases, complete-form truth, model/
prompt/runtime identities, repetitions and resource denominators. Preserve prior
failures and corpus versions. See the [active execution plan](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md).


Attachment fixtures must use distinct purpose-specific bytes and freeze the
expected digest before any model decision. A changed fixture requires a new
annotation revision and exact input binding; never rescore an old immutable
report as if it used the replacement. Native FileList/hash proof alone does not
establish visible widget acceptance, server validation or delivery. Requested
delays and actual monotonic observation times must remain separate.
