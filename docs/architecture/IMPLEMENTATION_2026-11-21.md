# Architecture implementation plan

The [current map](CURRENT_ARCHITECTURE_2026-11-21.md),
[source audit](SOURCE_AUDIT_2026-11-21.md) and
[target design](TARGET_ARCHITECTURE_2026-11-21.md) revise the implementation
sequence for the existing R01–R14 product acceptance packages. Keep the
[active queue](../ACTIVE_DEVELOPMENT_PLAN.json) as the status authority and
the [stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md) for
package acceptance. The audit, implementation and release evidence stay bound
to the source and executable they actually cover.

## Model and discovery revision, 15 December 2026

The [Strata experiment](../g1/STRATA_SEARCH_2026-12-15.md) changes the runtime
decision for search development. Select by demonstrated task capability.
Preserve the application lease, saved profile binding and output checks across
engines. The current text worker owns no navigation or write authority.

1. **R02 remains first.** Freeze disjoint search families, paraphrases, multiple
   languages, prohibited roles, sensitive input and long profiles before tuning.
   Keep expected results outside requests. Separate failures to start, refusal,
   truncation, inaccurate expansion and unsafe disclosure. Repeat each case on
   identical assets and record drift. Extend the existing independent form panel
   separately. Report field correctness and completed journeys with all failures.
2. **R07 measures actual discovery.** Compare manually specified, generated and
   reordered phrases on the same permitted source snapshots and request budget.
   Grade unique relevant active openings with a verified application route per
   request, constraint violations, misses, stale listings and unresolved duplicates.
   Repeat against free public providers without transmitting candidate details.
   Keep the learned ranking offline until it improves held-out relevance without
   reducing coverage or hiding constraints.
3. **R03–R06 and R08 require evidence per capability.** Search and fit now use
   the same owned Strata worker. Extend the [paired fit test](../g1/STRATA_FIT_2026-12-15.md)
   to varied roles, negated qualifications, ambiguous dates, multilingual evidence
   and profiles requiring batch selection. Compare each changed judgment and
   its evidence independently. Distinguish changes caused by new facts from
   unrelated regressions. For drafting, retain per-sentence claim bindings
   and preserve approved text when an unrelated claim changes.
   Gate visual inspection on actual current-frame and rendered-PDF input, independent
   expected values and accurate abstention. Preserve review on ambiguity. A text
   response alone can never certify a form or PDF. Disable any migration that
   loses the saved selection, cancellation, visual checks or approval binding.
4. **R10–R13 cover installation and recovery.** Offer verified engine and pack
   selection in Settings with disk and memory preflight, progress, repair and
   removal limited to owned files. Verify a clean standard-user install, offline
   reuse, interrupted setup, cancellation and repeated teardown under load. Measure
   hashing, load, prefill and decode before optimizing reuse. Never reuse a grant
   or a profile across tasks to save startup time.

### Changed forms and interrupted reviews

The [conditional form trials](../g1/STRATA_CONDITIONAL_2026-12-15.md) exercise
the application handlers. The workspace follows this protocol. The browser
that displays the workspace is separate from the isolated form browser.

```mermaid
sequenceDiagram
    participant UI as Workspace
    participant App as Web application
    participant Worker as Review worker
    participant Model as Strata job
    participant Store as Workspace and attempt files
    UI->>App: Prefill with one reviewed grant
    App->>Store: Record verified field and changed layout
    App-->>UI: Stop the batch and request review
    UI->>App: Recapture, then request rescan
    App->>Store: Mark review pending
    App->>Worker: Transfer browser session
    App-->>UI: Return task ID
    Worker->>Model: Map observed controls
    alt Stop reaches a running task
        UI->>App: Request stop for this task ID
        App->>Worker: Signal cancellation
        App-->>UI: Stopping
        Worker->>Model: Terminate owned process tree and wait
        Worker->>Worker: Release runtime handles and remove owned scratch
        Worker->>Store: Record browser closure outcome and partial progress
        UI->>App: Poll for settlement
        App->>Store: Replace pending reason with review outcome
        App-->>UI: Return retained failure after worker exits
    else New preview collected first
        Worker-->>App: Return session and fresh preview
        App-->>UI: Require separate review before more entry
    end
```

For the next evaluation, repeat both paths through the rendered workspace
with a second form. Lose a stop response, retry the same task and reload
the tab. Verify the saved outcomes from a new process. Fail the trial if a
replacement task stops, an unapproved edit appears, a consumed grant works
again or a missing cleanup result is displayed as success.

## Impact-ranked execution

Reconciled on 26 November 2026 against the source audit and currently observed
workflows. The stable plan defines each R01–R14 acceptance gate. This sequence
orders the work within and across those packages. The first three changes
address incorrect readiness, lost work and the failure rate on unfamiliar
forms. Higher throughput earns priority when it restores a blocked workflow
or prevents resource starvation.

| Order | Change | Demonstration that advances toward release |
| --- | --- | --- |
| 1 | Qualify the native document/rehearsal path and seal the authority boundary (R01–R06, R10) | Same GGUF through real local app routes, independently reviewed PDF and form artifacts, accurate manual states and an isolated receiver with no outbound candidate traffic |
| 2 | Close the durable attempt and approval transaction gaps (R01, R05, R08, R10) | Fault injection at each storage boundary, deterministic reopen, one accepted reservation across competing callers, durable receipts and no automatic retry after an ambiguous effect |
| 3 | Raise complete journeys on unfamiliar controls (R02–R04, R06, R09) | Frozen normal-entry-point cohort and independent grade across families, with zero false ready results and manual walls preserved |
| 4 | Improve verified discovery, fit and materials as one workflow (R06–R08, R10) | A selected current vacancy has a verified route, grounded rank and duplicate decision, reviewed PDF, exact original posting and recoverable attempt |
| 5 | Qualify installed Windows software, private storage, mail and the workspace (R01, R10–R13) | Standard-user clean install, repair, upgrade and rollback, headless owned teardown, saved work and usable UI in each documented configuration |
| 6 | Freeze and assess the exact release candidate (R14) | Exact build and native inventories, reviewed source and dependencies, independent panel, packaged operations, hosted checks and limitations for the user's release decision |

Start the clean-host test setup, read-only source acquisition, corpus freezing
and line audit alongside the first implementation slices. Continue on
`main`. Development journeys stop at review, with external application
delivery disabled. Move a gate when its required evidence exists. Leave a
dependency visible when an input, host profile or workflow remains
unqualified.

### 1. Native parity and the authority boundary

1. Use the completed corrected styled DOCX scenario as the Vulkan baseline.
   It verifies final rendering, matched PDF bytes, unchanged DOCX formatting
   and stale-plan refusal together. Under the same 64K Q8 context, GGUF,
   projector and maximum effort, reproduce on the reviewed ROCm candidate and
   qualify the installed app's saved-form route with the selected backend.
   Bind each producing step and the exported artifacts. The candidate profile
   switch is test-only in the document harness. Promote it after full package
   and workflow parity.
   [Retained document evidence](../g1/LLAMA_CPP_DOCUMENT_DEADLINE_2026-11-26.md)
2. Run the frozen conditional-locality case through the compiled workspace.
   Its independent truth binds applicant and reference email scopes, Country
   and City in a detached chooser, and an unsupported required certification
   identifier on the next archived document. Pass requires correct conditional
   entries, preserved blanks and the expected terminal manual stop. Record
   prior successful text, visual and attachment cases as separate controls.
3. Keep one bounded native lease within a workflow, with an absolute deadline
   propagated through HTTP, rendering and process control. Enable the highest
   effort demonstrated by rendering and a separate native reasoning result.
   Keep fact/crop context distinct from output and keep exact native usage,
   expiry, cancellation and cleanup evidence. Where request envelopes exceed
   the practical deadline, change remaining-time handling and typed refusal
   before changing model configuration.
4. Verify each route's actual capability in the Rust dispatcher and its
   browser/worker boundary. Close gaps in reviewed prefill, attachments,
   dynamic navigation, frames, unmanaged contexts and service-worker and
   persistent connections. Verify reachability and candidate traffic at an
   independently instrumented fictional receiver while exercising
   candidate actions. Preserve source-copy gaps and server-dependent steps
   as manual statuses. Acceptance requires zero external effects, read-only
   public listings and operating-system isolation for candidate-bearing replay.
5. Repeat the native performance comparison at a naturally different
   dedicated-memory load. Alternate pinned stock Vulkan, device-local
   Vulkan and reviewed ROCm with the same artifact, effective 64K context,
   cache, batch/workload shape, maximum effort and comparable driver state.
   Capture host RAM, Job commit, same-window dedicated/shared GPU counters,
   native placement, prefill, decode, time to first answer and full workflow
   duration. Compare with the published RX 9070 XT measurements using their
   exact available conditions. Report unmatched conditions and retain the
   20+ tok/s target as open until reproduced on this configuration. Do not
   trade document or form quality for benchmark speed.
   [Measured starting point](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md)
6. Evaluate embedded MTP first on the existing llama.cpp runtimes. The
   current GGUF carries the prediction head and the initial ROCm probes
   measure increased decode with the same weights, context and Q8 cache.
   Compare full factual, visual and frozen form/document outcomes, including
   long cold prefill and reasoning after an image. Retain answer differences
   and draft acceptance. Investigate the same-card Windows port of adaptive
   KV streaming as a separately pinned runner. Isolate its kernel, placement
   and draft changes from cache precision or vocabulary changes. Verify
   supported Windows toolchain and redistributables, single-slot admission,
   pinned host RAM and WDDM residency and recovery before any profile is
   offered. [Native acceleration evidence](../g1/LLAMA_CPP_ADAPTIVE_KV_2026-11-26.md)

### 2. One durable attempt across the relevant feature paths

1. Preserve the existing `SourceRun` reservation and publication mechanism.
   Test a closed workspace tab, killed child, disk pressure during staged
   evidence, duplicate command, late result with changed input and reboot-free
   reopen. Add other features to this lifecycle only after measuring their
   blocking work and demonstrating they need the same run contract. Keep
   durable command/run identity, worker exit, cleanup and terminal outcome
   separately observable.
2. Extend the tested reference reservation into the durable attempt contract.
   The library now commits a current pending grant, intent and job projection
   atomically and shares known-alias history checks with email. Add exact
   accepted attachment bytes, canonical role and route identity, job and
   policy revision, expected destination and reviewed answer/schema bindings.
   Under one transaction, check those current revisions and readiness,
   reserve the canonical operation, require one affected grant row, append
   the intent and advance the projection. Return no write capability on
   mismatch or database error. Keep external work outside the transaction.
   Preserve prior history and add a new migration for persisted contracts.
3. Make a replayed request return the existing attempt. Hold uncertain role
   aliases and existing confirmed or uncertain delivery attempts for user
   review. After an ambiguous effect, accept only bound independent receipt
   evidence or explicit user reconciliation. Write a new reconciled event.
   Test rollback on after-reserve and before-finish interruption. The legacy
   library path stays unavailable to the web app throughout this work.
4. Extend the existing artifact manifest to all completed, failed and
   interrupted journeys and local email drafts. Include the original listing,
   chosen route and permission evidence, profile/document revisions, PDFs,
   requested/observed answers and their screenshot hashes, and delivery state
   if any. Recover an exact complete manifest or report the specific missing
   or changed artifact. Grade reopen after a staged-but-unpublished write,
   a published file before row commit and tampered evidence.
   [Current source findings](SOURCE_AUDIT_2026-11-21.md#november-26-release-reconciliation)

### 3. Complete unfamiliar workflows before broadening automation claims

1. Extend the generic actor by the first independently verified failure.
   Follow frame/document/root identity, label and nearest group, requiredness,
   role and state; resolve detached controls using current popup ownership.
   Let the model propose a typed action on current IDs. Validate actionable
   layout and ownership, then reread native state and obtain blind visual
   observation before marking the value verified. Rebuild the current field
   and group snapshot after each material transition.
2. Treat the agent's input context as an evidence projection. Retain current
   questions, relevant claim IDs and excerpts, current active document,
   candidate/document/policy revisions, verified prior answers and missing
   facts. Prune old frame detail only when the agent can still reference its
   evidence.
   Count tokens against native context. Fail back to review if an input loses
   provenance or the remaining context cannot hold a required observation.
3. Freeze and score the existing development and held-out panels under R02.
   Cover repeated and conditional groups, disconnected popups, varying tab
   structures, iframes, attachments, multi-locale dates and numeric options,
   login, consent, missing facts and unavailable resources. Run blind
   post-action and terminal comparisons. Preserve per-family denominators,
   false ready, unknown filled incorrectly, unsupported claims and teardown
   failures. Follow the threshold and zero-critical-error rules in the stable
   plan, including the separate manual/failure set.
4. Advance learned guidance only when its structural predicate and corrective
   action reproduce with matching current evidence. Bind evidence, feature
   version, scope, expiry and revocation. Evaluate with guidance on and off
   against development cases and untouched families. Ship guidance that
   improves verified workflow outcomes without changing permissions or letting
   historic values override the present DOM, candidate revisions or rubric.
   [Evaluation contract](../FORM_EVALUATION.md) · [Research for this pass](SOURCE_AUDIT_2026-11-21.md#november-26-research-recheck)

### 4. Connect discovery, documents and the normal workspace

1. Route anonymous query variants through search results, permitted employer
   and board adapters, and verified public fetches. Classify observations as
   listing, current application, mail instructions, expired, challenged or
   unverified. Keep prior versions and retry only safe transient failures
   within the source budget. Score retrieval, freshness, role binding and
   route verification independently on already labelled listings.
2. Reuse candidate generation in the duplicate index. Compare overlapping
   employer/requisition identifiers, hosting aliases, scope, location,
   chronology and substantive similarity. Preserve an ambiguous match without
   merging it. Record precision and recall with same-title distinct positions
   and differently worded copies. Apply hard user constraints before fit.
   Retain the existing `criteria-v2` score, range and sensitivity as the
   arithmetic baseline. Compare requirement coverage and judgement against
   independent labels separately from the final score. Test paraphrases,
   synonymous roles, unsupported qualifications, conflicting evidence and
   requirements omitted during extraction. Store scored criteria, evidence
   and unknowns so a repeated run can explain any change in rank.
3. Exercise source types, style fidelity and PDF acceptance as part of the
   regular workspace journey. Review CV and cover-letter edits against named
   claim evidence, template regions and original pages. Grade extraction and
   reading order independently of keyword overlap. Retain repair iterations,
   parsed/visual evidence, and the exact final PDF hash. Bind only the accepted
   artifact into the rehearsal or reviewed email draft.
4. Present supported route and feature status in one review surface. Keep
   existing menu control patterns and mouse resize behavior, verify at the
   supported responsive widths and zoom levels, and show the actual next
   action for missing dependencies, unknown facts and incomplete work.
   Trace masked credentials, same-account connectivity and fictional receiver
   outcomes separately. Use the Windows installer and backup/restore checks in
   phase 5 for normal installed entry points.

### Whole-repository line review

- Start from the hashed inventory and retain one ledger entry per file and
  reviewed range. Map production calls, errors, timeouts, ownership and
  re-entry; verify the named test contract with its actual assertions.
  A file read and a verified assumption have distinct evidence. Invalidate
  changed bytes and check callers whose contract has changed. Preserve ranges
  that match a prior byte-bound review.
- Review in dependency order. Start with authority, network and process
  entry points and durable state. Follow the real browser, candidate and
  inference paths. Then cover public discovery and ranking, document
  operations, the full UI and installer/CI. Review all reusable libraries,
  tests, fixtures, schemas, configuration and docs against their callers or
  observable contracts. Use bounded source slices and only the targeted
  regression or feature checks needed to verify each finding before the
  integrated gate.
- Map every vendored file to its immutable upstream origin and local patch
  surface. Review changed lines and consumer boundaries first. Continue the
  remaining line scope in upstream module order, carrying forward exact
  reviewed bytes where there is evidence and recording pending ranges. For
  binary assets verify purpose, provenance, contents where applicable, hash
  and the observable use in the package. Count binary artifacts and textual
  ranges separately.
- Report gaps per component, remaining lines, known findings and verified
  fixes at each coherent commit. Complete this review against the exact
  candidate source before the release assessment. An inventory, semantic
  query, passing test or upstream version alone supplies no line coverage.
  [Inventory and evidence ledger](SOURCE_AUDIT_2026-11-21.md#november-26-release-reconciliation)

## Required local inference runtime

Ship native llama.cpp for every supported local model, with 65,536 tokens as
the default target. Keep Qwen's verified reasoning controls and allow explicit
artifact and profile selections for compatible models. An alternate context
requires its own allocation and workflow evidence.

1. Windows packaging and private setup use the same pinned server catalogue.
   The 64K check in Settings exercises artifact verification, native device
   selection, an authenticated loopback listener and shutdown under the app's
   Windows Job. It imports the existing reviewed Qwen files read-only.
2. The default native weights and projector support resumable download and
   local copy with verified atomic activation. The native cache takes precedence
   over the saved source directory for the reviewed default pair. Qualify a
   complete download on clean Windows and qualify resource admission for
   additional hardware profiles. Settings can activate a compatible local GGUF
   pair after verifying its files, native context and text and vision output.
   The activated pair and the retained comparison choice have independently
   sealed workspace revisions.
   [Installation evidence](../g1/LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)
   · [Cache migration evidence](../g1/LLAMA_CPP_CACHE_MIGRATION_2026-11-23.md)
3. The selected model and owned native session are wired into qualification
   review, search planning, job-fit assessment, duplicate review, listing
   extraction and contact advice, page assessment and link ranking, initial and
   post-navigation form mapping, targeted control review, choice advice,
   whole-form visual readback, saved-history field advice, answer drafting, CV
   and cover-letter drafting, PDF transcription and visual review, and template
   recommendations. Saved-form rehearsals reuse one bounded native session for
   text planning and screenshot checks. Its attempt owns the model's temporary
   files, and the saved-form recovery path verifies its process identity before
   cleaning up after interruption. Preserve the earlier source and behavior
   for paired qualification.
   [Qualification and search evidence](../g1/LLAMA_CPP_QUALIFICATIONS_AND_SEARCH_2026-11-22.md) · [Job-fit evidence](../g1/LLAMA_CPP_JOB_FIT_2026-11-22.md) · [Job review evidence](../g1/LLAMA_CPP_JOB_REVIEW_2026-11-22.md) · [Document evidence](../g1/LLAMA_CPP_DOCUMENTS_2026-11-22.md)
   [Form mapping evidence](../g1/LLAMA_CPP_FORM_INSPECTION_2026-11-22.md)
   · [Page assessment evidence](../g1/LLAMA_CPP_APPLICATION_PAGE_ADVICE_2026-11-22.md)
   · [Control review evidence](../g1/LLAMA_CPP_CONTROL_REVIEW_2026-11-22.md)
   · [Form readback evidence](../g1/LLAMA_CPP_WHOLE_FORM_READBACK_2026-11-22.md)
   · [Saved-history advice evidence](../g1/LLAMA_CPP_HISTORY_ADVICE_2026-11-22.md)
   · [Listing extraction evidence](../g1/LLAMA_CPP_LISTING_EXTRACTION_2026-11-22.md)
   · [Post-navigation mapping evidence](../g1/LLAMA_CPP_NAVIGATION_MAPPING_2026-11-22.md)
   · [Saved-form rehearsal evidence](../g1/LLAMA_CPP_SAVED_REHEARSAL_2026-11-22.md)
   · [Paired form-panel evidence](../g1/LLAMA_CPP_FORM_PANEL_2026-11-22.md)
4. Admit each profile using native context, rendering, typed reasoning,
   structured output, vision and tool checks. Test cold starts, long inputs,
   interrupted requests and restart behavior. Separate disk admission from
   the actual RAM and GPU budget when selecting higher-precision weights.
5. Bind the measured profile to representative and held-out application
   journeys. Cover installation and all app inference entry points before
   claiming the runtime migration complete.

[Native runtime research](../g1/LLAMA_CPP_RUNTIME_REVIEW_2026-11-22.md)
· [Verified reasoning controls](../g1/LLAMA_CPP_REASONING_CONTROLS_2026-11-23.md)

<a id="ollama-retirement-gate"></a>

### Native runtime cutover

The [24 November Settings cutover](../g1/NATIVE_SETTINGS_CUTOVER_2026-11-24.md)
removed legacy execution, inventory and setup from the compiled app and the new
Windows bundle. Treat three things independently during the remaining cutover.
The application and its installation need one supported runtime. The original
packages and reviewed model files need read-only compatibility for upgrade and
rollback. The development probes need their inputs, expected results and native
execution coverage preserved before removing their old adapters.

Prioritize the native paths exercised by the user. Compare new results with
frozen older evidence on the same inputs where available. A development probe
that still needs migration does not require rebuilding or installing its
historical runtime. Keep its exact source revision and failed results available.

| Coverage | Verification work |
| --- | --- |
| Setup and model selection | A clean Windows installation can provision, verify, repair and start the native runtime and selected model. Existing model selections, custom paths and cached artifacts have verified migration behavior. |
| Inference and resource ownership | The native engine provides the required structured, advisory, vision and validated tool-proposal paths. Capabilities describe the actual model. Test context limits, host headroom, cancellation, owner loss, restart and process and socket cleanup. |
| Production workflows | Check search planning and scoring, duplicate resolution, document preparation and visual review, answer drafting, form perception and saved-application rehearsals through their normal entry points. Record correct results, abstentions, manual walls, erroneous output and failures with the exact runtime and case input. |
| Comparable outcomes | Use the same frozen documents, ads, form states and separate answer oracles. Repeat model-sensitive conditions, retain unsuccessful trials and verify the held-out workflows. Investigate regressions in correctness, completion, data preservation and authorization. Compare host load and latency only under matched conditions. |
| Retirement | Remove the unused package and repair implementation. Move the primary qualification tools to the owned native runtime. Compare the remaining development probes with native coverage, migrate unique useful cases and retire duplicated adapter code. Keep historical receipts and user data available. |

#### Transfer the remaining entry points

| Area | Current path and transfer check |
| --- | --- |
| Saved model choices and files | Workspace preferences retain the original model name, digest and storage path alongside the revisioned native selection. The reviewed Qwen pair already supports a resumable verified copy. Test a saved custom pair, missing projector, changed weights, source unavailability and interrupted copy on an upgraded workspace. Retain the original files and choice until the native selection is verified. Require an explicit compatible replacement for unsupported choices. [Settings migration](../g1/LLAMA_CPP_NATIVE_SELECTION_2026-11-23.md) · [Reviewed cache migration](../g1/LLAMA_CPP_CACHE_MIGRATION_2026-11-23.md) |
| Settings and status | `/api/model-status` exposes the last verified native model check for the current selection. The compiled current-host test verified 65,536 tokens, reasoning, text, vision, RAM and process Job counters, the GPU sample and shutdown. Repeat after a clean installation and after an upgrade with saved choices. [Routes](../../apps/web_app/src/main.rs) · [Native Settings cutover](../g1/NATIVE_SETTINGS_CUTOVER_2026-11-24.md) |
| Installation and repair | Qualify a clean Windows installation of the native-only bundle with a fresh model cache. Exercise repair, pause and resume, corrupt download refusal, first launch after relocation, and upgrade from the previous bundle with workspace and model files retained. [Package builder](../../apps/web_app/scripts/package-windows.py) · [Owned runtime setup](../g1/LLAMA_CPP_WINDOWS_SETUP_2026-11-22.md) |
| Workflow comparison | Use `tools/qualify_private_rehearsal.py` with the managed native profile and the same frozen `--fixture`, `--corpus`, `--case-id` and candidate bytes as the retained result. Bind the model pair and native completion profile. Use the same production entry points for document, search, matching and duplicate-review comparisons. Keep complete-workflow scores and failures by case. [Native rehearsal runner](../../tools/qualify_private_rehearsal.py) · [First paired result](../g1/LLAMA_CPP_SAVED_REHEARSAL_2026-11-22.md) |
| Runtime ownership | The mixed workload passed with a completed and a stopped native rehearsal. In a forced exit with the model and browser active, the app verified their native exit, retained the first verified field and admitted a new preview after reopen. Exercise the same checks on the held-out cases, with different deadlines and clean installations. [Mixed and interrupted workflows](../g1/MIXED_NATIVE_REHEARSAL_2026-11-23.md) |

Freeze inputs and independent answers before comparative runs. Include conditional
controls, custom widgets, repeated history, revised form states, documents and
cases that require manual review. Include clean and interrupted runs. For every
required field, compare the value, provenance and visual readback. For every
workflow, record completion, correct abstention, error or manual review. Resolve
each regression in legitimate completion or correctness before removal, including
any new authorization or recovery failure. Bind the retained baseline to a Git
commit and reviewed artifacts so it remains reproducible after the cutover.

#### Remove the comparison adapter in verified batches

1. Keep the current Windows bundle and the model file worker on llama.cpp.
   Retain the read-only import of the reviewed GGUF files. Test direct install,
   verified reuse and refusal of changed files through the native installer.
2. Transfer the remaining distinct fixtures to the same owned model session
   the app uses. The late-listing template check requires a literal DOCX
   passage, complete listing coverage and verified model teardown. The rendered
   form check keeps its independent expected values and separate scores before
   and after DOM verification and focused visual review. Keep the original
   sources and all unsuccessful runs referenced in the dated qualification notes.
3. For each remaining use of the comparison feature, distinguish an ignored
   backend experiment from an application contract test. Preserve the contract
   tests with a native-protocol fixture when they exercise inference transport,
   or the existing typed test inference when they exercise domain behavior.
   Require a corresponding native workflow receipt before dropping a distinct
   live case. Retain each unresolved quality or resource failure.
4. Remove the old launcher, adapter feature and test-only worker once all
   their callers have transferred. Verify normal app and test builds, native
   model selection and upgrade, and the stopped-runtime and listener-release
   checks. References to the historical runs should resolve to their original
   Git revisions.

#### Final comparison retirement order

The [25 November cutover evidence](../g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md)
includes the ten exact native readbacks and the embedded refusal checks.
New runs use the owned native launchers. Keep one source revision for the
retired launchers and their original criteria.

1. The remaining saved-form tests now use ordinary native admission and
   archived review. The missing-file test retains an untouched read-only
   view. The original two-row review verifies both employer captions through
   the native actor. The old test-only render and rehearsal runtime paths
   have been removed. [Saved-form cutover evidence](../g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md#native-admission-refusal-and-terminal-review)
2. Route remaining document and fit qualification through the compiled
   endpoint and private native installation. Preserve the fit input digest,
   repeatability result, interrupted run, checked facts and expected rubric
   scores. The frozen 64K fit repeat verified all four criteria with the
   revised deadline. Keep the earlier deadline failure and the held-out
   panel requirement. Preserve document source-correction and exact PDF evidence. Remove
   runtime overrides from request handling when both suites use the normal
   handlers. [Paired fit evidence](../g1/PAIRED_FIT_RUNTIMES_2026-11-24.md)
3. Migrate deterministic application-contract tests to the existing typed
   test inference or a native HTTP fixture for transport behavior. Record the
   mapping from any retired opt-in experimental case to its native case or
   historical Git revision. Then remove the adapter, comparison worker,
   managed-server startup and inventory test hooks, Cargo feature and their
   old launch commands. Keep the read-only import of reviewed model files
   and verified upgrade handling for older settings and package metadata.
4. Exercise the normal Windows build and package, workspace test and lint,
   upgrade with retained user files, strict native identity and deterministic
   cleanup. Run the frozen native cases affected by the removal and report their
   complete workflows and abstentions. Independent form coverage and clean-host
   qualification remain separate release gates.

#### Current native qualification

The comparison adapter, feature and old launchers have been removed. The
cutover record links the historical source and the native replacement checks.
App and qualification runs use the same owned runtime. [Runtime cutover
record](../g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md)

| Workstream | Next evidence |
| --- | --- |
| Documents | The corrected styled-cover-letter UI run passed export, independent PDF inspection and stale-plan refusal on device-local Vulkan. Preserve its artifacts and earlier failures. Repeat on the admitted ROCm runner and expand the held-out document panel. [Corrected document journey](../g1/LLAMA_CPP_DOCUMENT_DEADLINE_2026-11-26.md) |
| Fit | Use the [compiled workflow runner](../../tools/qualify_fit_workflow.py) and [independent rubric](../../tools/tests/fixtures/fit/) for the retained four-criterion case. Grade the separate held-out panel before interpreting repeatability or coverage as a product metric. |
| Forms | The portal regression retained manual review for its filename-only row. The frozen repeated-upload case verified all three supported fields and both final PDF hashes with stock and device-local Vulkan. Extend the held-out panel with selection-triggered fields, different navigation sequences, withheld data and manual stops. Retain every false-ready outcome and blind visual readback. [Portal regression](../g1/RECORDED_SELECT_ONLY_2026-11-25.md#compiled-replay-and-visual-readback) · [Repeated-upload replay](../g1/SCROLLED_TEXT_READBACK_2026-11-25.md#full-compiled-replay) |
| Inference throughput | Preserve the managed GGUF, 64K, Q8 and xhigh. Both profiles passed the same-source factual-answer comparison. The receipt covers allocator variables even when the loader uses short-path staging. Use the document and saved-form panel for the next quality comparison. Keep the fixed-length 64K runs and the short b11457 replay as separate baselines. Repeat native decode under a materially different natural GPU load before assigning the remaining gap to one cause. Verify alternate package setup and teardown before promotion. [Radeon comparison and promotion criteria](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md#next-comparisons-and-adoption-criteria) |
| Windows serviceability | Qualify an ordinary clean installation and upgrade, including native artifact reuse, selected-model verification, interruption and listener release. Preserve workspace data and keep a private lifecycle and RAM receipt. |

Compare changed behavior using the current native runner. Keep the old trials
and their failure counts tied to the revisions that produced them.

## 1. Review contracts and freeze the baseline

1. Review every tracked first-party source and configuration file against the
   inventory in bounded module slices. For each range, record source hash,
   entry points, callers, ownership, side effects, failure and cancellation
   paths, dependencies and tests. Begin with HTTP and the workspace owner,
   move to browser and permission boundaries, then storage, inference,
   materials, search, UI, release scripts and the remaining libraries and
   fixtures. Preserve evidence of changes and ranges still pending.
2. Catalogue the app's actual route contracts from `main.rs` and its web
   callers. For each route, identify its method, request and response,
   authority, input revision, DB use, worker or process, cancellation,
   completion, recovery and evidence. Declare duplicate aliases explicitly.
   Use this to select small boundaries for extracting handlers while retaining
   public API behavior. Inventory all direct network clients and the mode each
   is permitted to serve. [Current dispatcher](../../apps/web_app/src/main.rs) · [Web client](../../apps/web_app/web/app.js)
3. Freeze the currently qualified replays and controls, including earlier
   failures, as regression anchors. Add embedded and clipped group captions,
   working and blocked transitions, blank optional answers and archived
   resources that are missing or stale. Keep expected values and expected
   final rows outside the model. Bind each case to its actual inputs, native
   runtime, profile and artifacts. [Latest grouped replay](../g1/ARIA_GROUP_CAPTION_EVIDENCE_2026-11-21.md) · [Corpus contract](../FORM_EVALUATION.md)
4. Record current capacity, cold and warm runtime outcomes, owner response and
   cancellation behavior before changing the scheduler or model settings.
   Capture known launch and cleanup limitations. Preserve exact old evidence.

**Exit.** Each path changed in the next slice has a source-bound review,
known invariants, tests and a defined cutover check. Maintain the full
repository audit until all file ranges and assumptions have their own
evidence. A completed slice leaves the rest of the inventory pending.

## 2. Extend the durable application run

The [saved-form cutover](SAVED_REHEARSAL_CUTOVER_2026-11-21.md) specifies the
first migration and its acceptance matrix. The normal saved form route now
uses a reservation, worker-owned evidence publication and background
collection. Extend from that mechanism and requalify its remaining failure
and restart cases. [Current durable path](CURRENT_ARCHITECTURE_2026-11-21.md#durable-saved-form-run)

1. Use the saved application rehearsal in `job_capture` and
   `recorded_preview` as the reference for typed start, status and cancel
   commands under the current HTTP surface. Keep one explicit
   `RunId`, current input snapshot, operation mode and terminal projection.
   Reuse the current browser, model and storage mechanisms. [Capture owner](../../apps/web_app/src/job_capture.rs) · [Recorded preview](../../apps/web_app/src/recorded_preview.rs)
2. Evolve durable run and step events only where another workflow needs the
   contract. Keep existing released migrations immutable. Reserve each run and record its
   exact source, job, candidate, documents, mode and effective resource
   requests. Each worker lease has a generation. Ignore results for an old
   or cancelled generation unless recording its independent cleanup status.
   Define how changes to facts, selected documents or permissions invalidate
   the attached run, approval and evidence projections.
3. Stage attempt artifacts in the selected workspace. Verify hashes and
   sizes before publishing a manifest. Mark verified progress only after
   the manifest and its database projection agree. On restart, distinguish
   an interrupted lease, orphaned staged evidence, committed evidence and
   a damaged artifact. Preserve readable exports and the earlier verified
   evidence when a later stage fails.
4. Place resource acquisition and exit under one lifecycle contract. Keep
   control routes responsive while the browser, model or converter runs.
   Verify process tree exit, port release, temporary profile cleanup and
   handling of a borrowed runtime before freeing its admission slot. Record
   cancellation requested, teardown in progress and teardown unproved
   distinctly. Collect and commit the terminal result even when the local
   browser tab closes. Make the status route report that durable state. Use
   the same app-owned interfaces on the normal entry point and in tests.
   [Current owner loop](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/main.rs#L9294) · [Host ownership checks](../../tools/audit_development_host.ps1)
5. Qualify the first cutover with repeated commands, double starts, changed
   inputs, a blocked worker, cancellation before and after entry, closing the
   workspace tab before completion, simulated process loss during each
   durable write and a resumed isolated run.
   Confirm that the old read and export paths still work on an older workspace.
   Apply the proven contract to public capture and wider-web search before
   moving additional feature tasks onto it.

**Exit.** The browser UI and storage show the same durable truth. Stale work
cannot be published as current. Recovery reuses only verified local evidence.
There are exact source, application and host lifecycle receipts for the
changed paths.

## 3. Qualify isolation and complete unfamiliar workflows

1. Introduce explicit executor modes for public acquisition, isolated replay,
   manual export and fixed connectivity test. Make the candidate-bearing
   replay worker incapable of external delivery. Give the public browser only
   its admitted broker and public archive inputs. At each native boundary
   verify process, document and allowed observation identity. Keep manual
   stops for login, challenges, consent, unsupported controls and unverifiable
   state. Review every current prefill and attachment caller before any
   migration changes its behavior.
2. Characterize request and response visibility, embedded origins, document
   replacement, missing resources, browser transports and teardown against
   an independently instrumented fictional receiver. It must receive no
   candidate data from rehearsal. Keep proof for refused and manual states.
   Verify operation and schema guards before insertion and readback.
3. Complete the development panel specified in R02, with at least 18 whole
   journeys across six independent families. Include current ARIA and
   fieldset captions, nested and cross-frame controls, conditional and
   repeated items, list refreshes, clipped labels, dates, uploads and proof
   of final summary state. Inspect permitted real pages read-only to inform
   separate, independently controlled replay layouts. Record actual public
   capture coverage separately from offline completion.
4. Freeze the release-candidate panel specified in R02 before tuning. Its
   existing floor is 60 eligible journeys across at least ten families and
   two locales, with at least four eligible cases per family and 24 deliberate
   manual or failure cases. Grade the exact action path, asked and withheld
   answers, native value, visual readback, association, final review, false
   ready claims and resource lifecycle. Report attempted, scored, incomplete
   and missing receipts with their denominators.
5. Improve the generic actor from the first verified failure in each case.
   Use typed structure and blind vision consistently. Compare an improvement
   on the same frozen inputs and on untouched families. Qualify proposed
   reusable guidance separately from a model change. Keep scope, expiry,
   provenance and revocation. Preserve quality gates at maximum advertised
   reasoning. Record context, cache and actual runtime before attributing a
   result to an inference setting.

**Exit.** A matched case can show a regression repair. Only a varied,
independently graded panel can qualify an advertised scope. Freeze the
thresholds and invalidating errors before score review. Retain the known
unqualified scopes and every unsupported route as user-visible manual work.

## 4. Integrate discovery, matching and preparation

1. Use the public acquisition interface for board connectors, employer
   careers pages and general search. Bind query variations to reviewed
   non-personal intent. Retain provider coverage, retries that are safe to
   repeat, pauses, refusals and freshness. Separate the vacancy source from
   the observed application form or published email destination. Verify
   ambiguous routes before any candidate-bearing stage. [Current search](../../apps/web_app/src/web_search.rs) · [Source permissions](../../crates/waypoint_policy/data/source_permissions.json)
2. Build a labelled set of duplicated and distinct requisitions with
   near-identical titles, locations and employers. Test the indexed
   candidate retrieval and final comparison independently. Preserve
   reversible merges and keep a possible duplicate on hold. Block two runs
   from reserving delivery for the same verified role concurrently.
3. Version a repeatable match rubric. Check hard constraints first. Score
   job requirements, candidate evidence and user preferences with visible
   components. Use local intelligence to map meaning and evidence. Retain
   the deterministic score calculation, uncertainty, model and source
   versions. Compare repeated scores and ranking against a frozen human
   reference panel.
4. Qualify document intake across PDF, DOCX and supporting documents with
   reviewed facts and user instructions. Show style and content changes with
   their sources. Convert candidate materials to PDF before attachment and
   validate parsing, ATS structure, layout and legibility. Iterate any
   justified edit and retain the original and revised inspection. Treat
   unsupported scans, document protection, broken conversion and missing
   facts as reviewable results.
5. Run representative permitted job discovery through duplicate resolution,
   selected candidate inputs, reviewed PDF packet and archived form or local
   email preparation. Preserve the original job text, source copy, selected
   materials, requested and observed answers, screenshots and final outcome
   in an independently recoverable attempt folder.

**Exit.** A user can start at the chosen vacancy in the normal UI and open a
checked, correctly bound attempt. Missing route, missing facts and incomplete
documents remain distinguishable. Each fit and duplicate decision has
independent evidence. No real submission is needed for this qualification.

## 5. Qualify the installed workspace and recovery

1. Standardize UI feature commands, task status and review projections before
   splitting rendered modules. Reuse the current shared interaction styles
   and mouse-drag resize contract. Compare behavior at supported viewport and
   zoom combinations and across every affected menu. Exercise settings under
   missing tools, stale inputs, active work and manual review. [Current design contract](../design/2026-11-smart-jobseeker/README.md)
2. Qualify the Windows package on the declared architecture as a standard
   user. Exercise clean install, supported existing tools, automatic private
   setup, unavailable network, interrupted repair, rollback, workspace
   selection, native launch and clean uninstall. Validate actual executable
   imports, pinned package identities and licenses. Keep the host's existing
   applications and configuration intact. [Runtime setup](../RUNTIME_SETUP.md)
3. Test database and artifact backup, restore and migration with actual key
   custody. Distinguish same-user recovery from portable encrypted export.
   Detect retained plaintext workspace files and preserve user choice around
   their disposition. Verify interrupted writes, corrupt manifests and
   immutable external records if present.
4. Bind Gmail connection and inbox operations to documented account scopes.
   Keep the fixed connectivity self-test separate. Qualify application
   message construction, recipient validation, attachments, review,
   approval, reservation and reconciliation with fictional receivers and
   local SMTP simulation. No application or application-email delivery in
   development. The future delivery adapter remains gated by authorization
   and independently verified results.
5. Revisit execution limits by observed correctness, lifecycle and resource
   need. Prove responsiveness under mixed app use, drain and cleanup,
   installed-runtime compatibility and repeated cold/warm operation. Stop
   only owned work. Keep detector findings visible and rerun detectors on
   their underlying fixes.
6. Reconcile the separately tested lifecycle and original prototype libraries
   with the installed feature list. Keep the active encrypted store and fit
   rubric as the authorities. If an installed feature uses lifecycle helpers,
   connect it to existing attempt identity, scoped consent and verified
   artifacts. Test cross-employer requisition collisions, expired access,
   overlapping events and incomparable offers through that feature's normal
   entry point. Verify that a share contains the approved redacted bytes. Grade
   only reachable features in the release assessment.
   [Lifecycle review](SOURCE_AUDIT_2026-11-21.md#lifecycle-library-line-review) ·
   [Original core review](SOURCE_AUDIT_2026-11-21.md#original-scoring-and-storage-line-review)

**Exit.** A standard user can install, configure, use and recover the
supported workspace. Verified operation includes resource headroom on the
supported hardware and stale-process checks after failures. Document any
open host, compatibility or supported-scope restriction.

## 6. Freeze and decide release readiness

Reconcile the original product scope with current acceptance evidence. Bind
the exact commit, executable, package contents, runtime identity, license
inventory, clean-host results and complete-workflow scores. Verify that every
advertised feature is reachable and usable in the shipped application.
Retain manual and uncertain states in scoring and in the product. Record
current hosted results, scope limits, open findings and rollback evidence.
Present readiness to the user. Release publication requires their decision.

The next slices are native acceleration parity, the frozen conditional-form
case and recovery around the durable attempt reservation. The active queue
records exact sources, current dependencies and failed checks. The
highest-impact open gate determines the next change.
