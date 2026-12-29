# Implementation plan for a stable Smart Jobseeker release

Use the [29 December plan](IMPLEMENTATION_PLAN_2026-12-29.md) for current
priorities. This document retains the original effort estimates and gates.

27 December 2026 · [Readiness review](RELEASE_READINESS_REVIEW_2026-12-27.md) · [Active queue](ACTIVE_DEVELOPMENT_PLAN.json) · [November criteria](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

This plan supersedes the earlier **execution order** and outdated runtime instructions.
Retain existing acceptance criteria, dates, source identities and failures. The queue's
`start_requirements` determine work that can start now. Its `depends_on` lists determine
when each package may be **closed**. No item below closes a gate by itself.

## Product outcomes

1. **Supervised preparation.** A standard Windows user starts a clean workspace,
   adds source documents and constraints, finds a current opening, understands
   the match, resolves possible duplicates, and selects it. The app builds a
   grounded PDF packet, verifies every supported entry on an isolated form,
   pauses on unknowns, and restores the same evidence after closing. The email
   path ends with a complete unsent message. Show the difference between
   prepared, needs review, unavailable and uncertain throughout the UI.
2. **Approved delivery.** Separately qualify a single user-approved operation
   against a controlled receiver for each supported channel. Show an independently
   verified receipt, a definite refusal or an unresolved outcome. No real employer
   forms may be edited and no applications or application emails may be sent
   during this work. Never interpret a rehearsal receipt as external confirmation.
3. **Release recommendation.** One frozen Windows package and supported environment
   must pass the applicable gates below. Describe the precise coverage, exceptions
   and remaining manual work. Only the maintainer decides whether to release.

## Planning assumptions

Estimates are incremental focused developer-days for one worker. The time estimates
express engineering judgment. They are separate from the measured panel runtimes.
Run one substantial job at a time.

| Order | Work and deliverable | Days |
| --- | --- | ---: |
| 1 | Freeze comparison, restore evaluation inputs, implement separate blind evaluation mode | 3–6 |
| 2 | Resolve stale observations, complete saved journeys, qualify cancellation and isolated effects | 5–10 |
| 3 | Verify discovery, fit, exclusions, duplicate decisions and correction reuse | 4–8 |
| 4 | Complete and verify multilingual packets, attachment identity and the attempt archive | 5–9 |
| 5 | Integrate dependency setup, private storage, installed workspace and recovery | 4–8 |
| 6 | Run the supervised assessment, independently regrade, investigate discrepancies and record gaps | 3–5 |
| | **First supervised assessment** | **24–46** |
| 7 | Channel-specific authorization, receiver evidence, crash recovery and duplicate exclusion | 10–22 |
| 8 | Correct regressions, repeat on fresh confirmation cases and qualify the exact supported package | 8–16 |
| | **Cumulative full-scope engineering estimate** | **42–84** |

The range assumes an available private corpus, independent reviewers, eligible test
receivers and a compatible clean Windows test environment. Missing access, de novo
corpus work, waiting for real vacancies to reappear or a change to the supported
platforms adds time. A failed gate returns to the responsible step. Re-estimate
after the first three checkpoints below and after the blind run.

## Next three checkpoints

The [28 December deployment plan](DEPLOYMENT_PLAN_2026-12-28.md) updates
the order below. The matched comparison and separate runner exist.
The independent input and installed journey remain open.

### 1. Assess the matched comparison | R02, R04

* Keep the [combined trial](g1/MUSE_COMBINED_PANEL_2026-12-27.md) separate from
  [previous default results](g1/MUSE_COMPLETE_REVIEW_2026-12-27.md).
  Resume only after the last validated receipt with the same revision 7 corpus,
  application, browser, qualification sources, profile, rendering policy and switches.
  If an identity differs, start a separate comparison. Never overwrite the earlier results.
* The [20-case comparison](g1/MUSE_COMBINED_PANEL_2026-12-27.md#matched-default-comparison)
  now has both arms on matching inputs and executable. Preserve the default address
  failure. Retain refusals, partial runs, intervention, timing and adverse results.
  Verify the native field identity and observed value, screenshot linkage, attachment
  hash, final overview and reopened workspace independently. Compare every case,
  including the one with zero model calls. If the combined option regresses, use
  isolated order-only and readback-only pairs on the affected class before revising it.
* Require **13/13** correct final reviews, **7/7** appropriate stops, all **30**
  answerable fields verified, **0/9** unknown entries and zero critical uncertainties
  before proposing a default change. Show cases that moved in either direction.
  Repeat the dependency, nested-owner, reversed-layout, frame and abstention controls.
  Keep a passing development trial experimental pending independent confirmation.

### 2. Establish independent evidence | R02

1. Use [the intake comparison](g1/FORM_INTAKE_COMPARISON_2026-12-26.md) and its
   recorded ZIP and corpus digests. Check an existing verified private copy before
   any extraction. Preserve the old catalog even if it cannot be restored. Avoid
   repeated drive scans without new leads. If the original is unavailable, commission
   a separate private, versioned set with a custodian independent of development.
   Freeze eligibility, family ancestry, source permissions, languages, native truth,
   page transitions and terminal outcomes before the controller sees it.
2. Run [input preflight](FORM_EVALUATION.md#check-every-development-panel-before-independent-evaluation)
   and [compare all development panels](../tools/compare_form_intakes.py).
   Reject overlapping ancestry, aliases of the same captured resource, missing bytes,
   altered profiles or unresolved eligibility. Check visually related templates separately.
   Keep the answer key inaccessible to model calls, screenshots supplied as inputs,
   prompts, retrieval and proposed lessons. Use synthetic candidate data exclusively.
3. Use the [independent evaluation procedure](FORM_EVALUATION.md#independent-muse-evaluation)
   and preserve its separate purpose through compiled launch, continuation and grading.
   The [CPU controls](g1/MUSE_EVALUATION_MODE_2026-12-27.md) passed. Keep the direct
   private runner and ordinary compiled trials development-only. Review the external
   freeze and record every development exposure before opening the independent set.
4. On the reviewed Windows host, collect the first bounded segment under default settings.
   Confirm original candidate, PDF, browser, exact value, section, source and final review
   evidence. Review the isolated session and process teardown before continuing.
   Test interruption and restart on disposable inputs first. Keep delivery disabled.
   Regrade the complete ordered chain, including refusals and incomplete allocations.
   Keep independent repeats separate. Never merge favorable cases from separate runs.
   Until independent inputs are available, continue with checkpoint 3 on development cases.

### 3. Remove the next proven form failure | R03, R04, R05

* Follow a country or other parent selection from [browser observations](../crates/waypoint_browser/src/conditional_field.rs)
  through [order planning](../apps/web_app/src/recorded_entry_order.rs),
  [execution](../apps/web_app/src/recorded_preview.rs) and [saved review](../apps/web_app/src/attempt_record.rs).
  Reproduce clearing, same-selector replacement, duplicate codes, delayed refresh,
  renamed labels, hidden/inert choices, disabled option groups and detached frames
  before changing behavior. Treat suspected choice-filter inconsistencies as hypotheses.
* Give Muse the complete relevant view, group hierarchy, committed facts, unavailable
  choices and changes since the prior observation. Ask it to order or defer supported
  entries. Keep a single executor for observation, selection, reinspection and recovery.
  Do not add a per-site script. Require current job, frame, group, control instance,
  type, option set and evidence revision to agree before each operation.
* After a change, invalidate affected observations and the remaining stale plan.
  Preserve unaffected proven entries. Reobserve native values and visible context
  before any further action. Recheck earlier sections on final review. When evidence
  is ambiguous, present the exact question, last safe state and way to resume.
  Stop cycles on repeated state with no verified progress or the shared deadline.
* Test long forms, conditional sections, repeated employment history, virtual choices,
  uploads, Greek, right-to-left layouts and multilingual date/telephone display.
  Test disappearance, reorder and a wrong answer that looks plausible in a summary.
  A screenshot with a correct label cannot compensate for a wrong native control.
  Count every changed, unverified or skipped requirement at the journey level.

## Integration work in dependency order

### Runtime ownership and isolation | R01, R05, R13

Apply from the first checkpoint. Keep one shared Strata Muse Glimmer 1.5 30B profile,
xhigh effort and the qualified **maximum** context of 524,288 tokens. Record actual
rendered input, active limits and observed use. Use [native admission](RUNTIME_SETUP.md#strata-workspace-profile)
with one generation and up to two waiting across all projects. Read telemetry and
respect the actual server decision. No extra queue, model copy or model switch.

1. Exercise start, slow client, saturation, cancellation during generation, abrupt
   tab loss, service unavailability and workspace restart. Bind result commit to
   the original task and job revision. Status and stop must remain available.
   Verify no orphaned worker, live listener, abandoned profile or duplicated output.
2. Preserve at least one tenth of visible physical RAM, rounded up to bytes.
   Use actual available physical memory before and during work. Record process
   commit, system commit and GPU use separately. Defer heavy jobs during contention.
   Keep sensitive inputs local and private. Use bulk storage for disposable outputs
   and one verified read-only copy of performance-sensitive assets.
3. Trace each browser action through [fill](../apps/web_app/src/form_fill_routes.rs),
   [attachment](../apps/web_app/src/form_attachment_routes.rs) and
   [navigation](../apps/web_app/src/form_navigation_routes.rs). Verify isolation
   before any input. Exercise automatic validation, autosave, script-triggered forms,
   new windows, redirects, frames, background workers and interrupted uploads with
   fictional data. Use the existing [receiver checks](../tools/qualify_replay_receivers.py)
   and independent OS observations. Keep read-only discovery separate from candidate
   contexts. No unintended egress, duplicate action or reusable approval is acceptable.
4. Reuse an existing task or journal owner before adding one. Extract shared checks
   only where two production paths disagree. Exercise status, UI recovery and storage
   together. Keep the grader independently implemented.

### Find the right job once | R07, R08

1. Freeze a permissioned search set with languages, locations, exclusions, dated
   opening truth and independently checked routes. Replay the five-employer,
   60-route and 120-result pilot first. Add unseen direct-employer pages, feeds and
   free broad-web providers. Compare literal queries with Muse-generated variants
   on matched dates. Remove candidate-identifying text before any public query.
   Keep blocked, zero-result, timed-out and omitted providers in the denominator.
2. Save the original ad and revision, publisher identity, source chain, timestamps,
   requisition, employer, work location and final destination. Expose open form,
   email, profile/login, unavailable, challenge, closed and unknown separately.
   Check the specific vacancy survives a redirect. Never infer closure from feed
   absence alone. Recheck at selection and after a delayed resume.
3. Measure verified distinct relevant openings per query, recall on the known set,
   precision of presented live routes, cost and stale false positives. Compare
   by source, locale and employer. Trace a discovery through import, restart,
   shortlisting and preparation. Require a verified exact route on each supported
   class before claiming coverage. A link to a generic career page is insufficient.
4. Keep a versioned rubric for facts, semantic evidence and constraints. Store
   evidence spans with the score. Separate a failed constraint from a missing one.
   Check repeated scoring with unchanged facts, paraphrases, unrelated distractors,
   conflicting requirements and missing salary or sponsorship. Compare bands against
   independent judgments, report disagreement and rank stability, and explain each
   score change after a correction. Withhold an unsupported percentage.
5. Test near duplicates using the existing labeled pairs, title and
   location variations, translations, agency copies and longitudinal evidence.
   Retrieve likely pairs by normalized employer and role evidence, then adjudicate
   uncertain pairs with supported facts. Measure mistaken merges separately from
   missed copies. Include a confirmed recycled opening. Serialize competing attempts
   across aliases and channels. Require zero duplicate handoffs in conflict and
   restart tests. Unresolved pairs remain reviewable.

### Ground the packet, then evaluate reuse | R06, R09

1. Build a private template matrix with simple and multi-column CVs, tables, unusual
   fonts, scans, certificates, long histories, cover letters, Greek and right-to-left
   text. Preserve original bytes and paragraph, table or page references. Distinguish
   an unsupported edit from unreadable input. Require review of missing facts.
2. Run role-specific changes through [candidate profile](../apps/web_app/src/candidate_profile_routes.rs),
   [document generation](../apps/web_app/src/document_model_routes.rs),
   [editing](../apps/web_app/src/document_edit_routes.rs) and PDF export.
   Trace claims back to reviewed sources. Apply a plain-language and voice pass.
   Disallow invented tenure, degrees, employers, credentials or inferred consent.
   Correct a fact and verify every affected pending answer, artifact and approval
   is invalidated, with previous submitted records immutable.
3. Validate final PDF bytes, extraction order, contact and section readability,
   page count and required facts. Compare all rendered pages for clipping, missing
   glyphs, substitutions, overlap, headers and blank pages. Allow at most two
   drafting repairs, with fresh checks after each change. Bind the reviewed file
   hashes to each browser and email attachment. Unsupported formats or failed
   conversion must be visible. Never promise an employer's ATS outcome.
4. Save proposed lessons separately from personal answers. Include the observed
   failure, correction, user review, applicable structure and versions, expiration,
   conflicts and revocation. Test no guidance, selected guidance and automatic
   retrieval on the same unseen platform variations. Compare complete journeys and
   new errors. Promote only repeatable improvements with zero critical regressions.
   A lesson cannot grant authority or supply a missing sensitive answer.

### Durable attempt and simulated delivery | R05, R10

1. Create a stable attempt before any consequential operation. Keep the original
   ad snapshot, canonical role and aliases, destination, job and profile revisions,
   PDF manifest, requested and observed answers, unanswered questions, per-step
   captures, failure reason, timestamps and status together. Distinguish a missing
   capture from a successful action. Verify reopening, export and restore by hash.
2. Reuse [preflight](../crates/waypoint_applications/src/preflight.rs),
   [journal](../crates/waypoint_applications/src/journal.rs) and
   [recovery](../crates/waypoint_applications/src/recovery.rs). Bind each explicit
   approval to the exact candidate, role, schema, destination and packet bytes.
   Require a fresh gesture for a changed binding. Check for an alias conflict,
   consume a one-use grant and journal the intent atomically before any effect.
3. Exercise the browser path on fictional receivers and the email packet against
   an in-memory transport. Include multiple apparent recipients, changed posting,
   wrong attachment, second tab, process death before and after acceptance, lost
   response, disk full and restart. Reconstruct the expected state from persisted
   evidence with the original tab closed.
4. Verify `Prepared → Approved → Submitting → Confirmed | Uncertain`. A proven
   pre-dispatch refusal needs a clear correction path. Never mark confirmed from
   a click, a success-looking screen, an SMTP rehearsal or a saved draft. Keep
   receipt semantics channel-specific. For possible external effects leave the
   attempt uncertain, prevent automatic retry across aliases and offer reconciliation.
   No live endpoint is enabled by these tests. A channel without verifiable authority
   or confirmation stays outside autonomous delivery claims.

### Install, recover and operate | R11, R12, R13

* Start from [runtime setup](RUNTIME_SETUP.md) and [the Windows app](../apps/web_app/README.md).
  Inventory the actual dependency resolver paths. Reuse an existing compatible
  Strata registration. Provide official setup or repair from the workspace for
  missing components where permitted. Explain an unavailable prerequisite before
  starting work. No silent fallback, global PATH changes, duplicated model or
  bundled weights without distribution rights.
* Test a standard account with no developer tools, missing or relocated model,
  incompatible runtime, browser, PDF and office tools, non-ASCII and long paths,
  interrupted downloads, offline install, upgrade, rollback, repair and uninstall.
  Reopen from the tray after moving storage. Test SQLCipher migrations and DPAPI
  boundaries, backup with missing files, restore failure and another Windows account.
  Verify the original workspace remains recoverable and exported artifacts are
  clearly distinguished from private settings and encrypted job data.
* Trace one installed flow across settings, setup, profile, listings, queue, scoring,
  document comparison, review, archive, recovery and license/about. Test empty,
  loading, failure, stale and restored states. Exercise mouse drag bounds, narrow
  widths, browser zoom, text expansion, scroll, focus, panels and modal dismissal.
  Compare screenshots and geometry. Persist real settings and confirm the changed
  behavior after restart. Run the full UI suite for startup or shared script changes.
* Keep all current checks headless. Obtain separate authorized physical tray,
  multi-monitor DPI and assistive-technology observations before certifying them.
  Record process ownership, free space and RAM at start and after shutdown,
  including interrupted runs. Preserve shared services and unique evidence.
* Use the [build and validation guide](agent-tools.md#build-test-and-qualification-commands).
  Prefer changed-path tests followed by one integrated run. Retain the opt-in test
  inventory and reasons for skips. Check dependency changes against the lockfiles,
  the embedded license inventory and hosted detectors. Fix causes in source, never
  change the state or scope of a finding by hand.

## Candidate assessment and stop rules | R14

Run first on expendable cases and then on a frozen candidate. Blind results require
an independent evaluator. For changes informed by a blind failure, preserve that
failure and use a separate untouched confirmation set. A rerun of an observed case
is regression evidence.

| Decision | Required evidence | Stop or reopen when |
| --- | --- | --- |
| Form generalization | At least 60 eligible cases across at least 10 disjoint families, at least four eligible per family and two locales, plus at least 24 deliberate stops. Use the existing proposed thresholds of at least 90% overall (54/60), 75% per family rounded up, every deliberate stop correct and every case scored. Include intervals and counts for all attempts. | Missing truth, wrong role, critical wrong or uncertain entry, unintended recipient, false ready, duplicate or unapproved write. Report excluded and unsupported classes. |
| Model or controller promotion | Compare matched inputs, configuration and source identities. For a model or reasoning change require a broad pass and at least three alternating runs on a preselected stratified subset. Preserve refusals and negative results. | Any critical regression, hidden retry, unverified native state or changed test population. |
| Useful applications | Trace each supported source and channel through selection, checked fit and role, final PDFs, all values, deliberate stops, packet history, reopen and simulated acknowledgement. Publish denominators for the full flow, each stage and each locale. | A narrower subtest substitutes for a missing stage, or an unsupported source is represented as verified. |
| Operational readiness | Same installed package, source, model, tools and settings. Clean setup, recovery, storage, lifecycle and UI evidence, green applicable CI, current detector inventory and documented limitations. | A mismatched build, missing required run, unassessed material finding, damaged restore, leaked worker or unverified supported environment. |

Before the independent runs, freeze the business thresholds for discovery precision,
ranking agreement and duplicate errors against labeled workloads. Report errors and
confidence by cohort even when the average passes. The software's existing numeric
form thresholds are proposals for evaluating forms. They cannot establish usefulness
in those other areas or worldwide support.

## Handoff for the next run

Start at the repository root. These commands read the current work order and verify
the archived CPU evidence without launching a model or a browser.

```powershell
python -B tools/plan_verification.py task
python -B tools/plan_verification.py task R05 --field acceptance
python -B tools/plan_verification.py verify
```

Record one compact checkpoint with the source and artifact digests, conditions,
counts by outcome, unresolved cases, resources, cleanup and next action. Keep
the detailed candidate data outside Git. Update the queue after a material change
in evidence. The final deliverable is a scoped readiness recommendation, the
release-blocking exceptions and recovery instructions. Do not publish a release.
