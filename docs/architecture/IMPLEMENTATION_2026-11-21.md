# Architecture implementation plan

The [current map](CURRENT_ARCHITECTURE_2026-11-21.md),
[source audit](SOURCE_AUDIT_2026-11-21.md) and
[target design](TARGET_ARCHITECTURE_2026-11-21.md) revise the implementation
sequence for the existing R01–R14 product acceptance packages. Keep the
[active queue](../ACTIVE_DEVELOPMENT_PLAN.json) as the status authority and
the [stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md) for
package acceptance. The audit, implementation and release evidence stay bound
to the source and executable they actually cover.

## Order and dependencies

| Phase | Work packages | Evidence that permits progression |
| --- | --- | --- |
| 1. Review and preserve current behavior | R01, R02, R05, R13 | Reviewed module contracts and frozen cases with current protections and known failures |
| 2. Build one durable application run | R01, R03, R05, R10, R13 | Saved rehearsal uses the normal API and recovers truthful state and evidence after faults |
| 3. Complete unfamiliar archived forms | R02, R03, R04, R05, R09 | Independent complete and manual outcomes across varied scopes, including repeated and embedded questions |
| 4. Connect research, ranking and materials | R06, R07, R08, R10 | Permitted vacancy-to-reviewed-PDF-to-replay journeys with exact source and candidate custody |
| 5. Qualify workspace, email and Windows install | R01, R10, R11, R12, R13 | Standard-user installation and interaction, owned resource recovery, verified local artifacts and fictional receiver outcomes |
| 6. Freeze and assess a release candidate | R14 | Exact-source builds and checks, held-out evidence, supported scope, rollback and remaining findings |

Independent fixture collection, clean-host infrastructure and source review
can proceed as soon as their inputs are fixed. Product cutovers require the
relevant exit evidence. Keep code work on `main`. Stop every development
journey at review and leave external delivery disabled. The user controls any
release decision.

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

#### Carry the remaining checks forward

The comparison overrides in the document and fit handlers have been removed.
The predecessor on `eb254838` retains the old launchers, request contracts and
checks. The current application opens the configured native model through the
ordinary document and fit handlers. Route new qualification through those
handlers and preserve the existing recorded failures.

| Order | Work | Evidence to retain |
| --- | --- | --- |
| 1 | Run the compiled fit workflow against the frozen district-heating listing. Compile within the controller, stage the reviewed model pair and exercise start, polling, save and reopen. | The [fixture bytes and independent truth](../../tools/tests/fixtures/fit/) have the same digest as the paired result. Record all four evidence judgments, score and range, effective model profile, and listener release after restart. The model-missing control must leave no saved score. |
| 2 | Move the two remaining owned comparison cases in `template_plan.rs` and `suggestions.rs` to the native session. Reuse the existing contained launchers. | For template editing retain the complete long job ad, literal DOCX passage, exact job excerpt, preserved PDF and blind page readback. For form mapping retain the two-selector grammar, lesson association, grounded candidate value, and third-party abstention. Verify the native request profile and runtime exit. |
| 3 | Replace test-only shared-server probes in `fit_control_tests.rs` and `inventory_read.rs` with held native readiness and controlled Settings observations. | Keep start and status responsive, reject unrelated cancellation, drain the owned request on cancellation and shutdown, and prevent external connections in the fixture. Continue to exercise the native transport's loopback and identity guards. |
| 4 | Remove the comparison worker and its internal server support first. Review remaining opt-in probes against native qualification and the deterministic application tests. Retire the adapter, feature and obsolete launcher with references to their historical revision. | Keep historical artifacts and useful case inputs. Preserve runtime-independent product assertions in native or typed fixtures. Preserve read-only import and prior-settings compatibility. Verify active code and package contents after removal. |
| 5 | Continue the held-out form panel and Windows serviceability gates independently of legacy cleanup. | Grade complete previews, manual stops and false-ready results. Save native source and profile receipts. Record failed and interrupted attempts and measure owned process teardown and host RAM. |

Existing native document and fit results establish coverage for the retained
cases. Use fresh native runs for changed behavior, remaining distinct checks
and the clean-install gate.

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

## 2. Implement one durable application run

The [saved-form cutover](SAVED_REHEARSAL_CUTOVER_2026-11-21.md) specifies the first migration, ownership and recovery rules, and normal-entry-point acceptance matrix.

1. Start with the saved application rehearsal in `job_capture` and
   `recorded_preview`. Route the existing start, status and cancel commands
   through typed inputs under the current HTTP surface. Keep one explicit
   `RunId`, current input snapshot, operation mode and terminal projection.
   Reuse the current browser, model and storage mechanisms. [Capture owner](../../apps/web_app/src/job_capture.rs) · [Recorded preview](../../apps/web_app/src/recorded_preview.rs)
2. Add a migration for durable run and step events. Keep existing released
   migrations immutable. In one transaction, reserve the run and record its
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
   [Current owner loop](../../apps/web_app/src/main.rs#L9841) · [Host ownership checks](../../tools/audit_development_host.ps1)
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

The next implementation slice is the saved-rehearsal run contract in phase
2, beginning with its source audit and fault-injection baseline in phase 1.
Freeze the expanded grouped-control cases alongside that work. Record the
run contract, tested code and first recovery outcomes in the active queue.
