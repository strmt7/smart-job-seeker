# Smart Jobseeker implementation plan · 29 December 2026

**Decision — continue development.** A configured Windows workspace can
search, prepare materials and rehearse applications. We have no measured
rate for an unfamiliar job progressing from discovery to a complete,
verified packet. The browser and email delivery paths still need integration.
The maintainer decides whether to release. No live applications or emails
are authorized during development.

This plan updates the [deployment review](DEPLOYMENT_PLAN_2026-12-28.md)
and [execution order](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md).
Keep the [active queue](ACTIVE_DEVELOPMENT_PLAN.json), its 47 acceptance
criteria and all prerequisite gates. See the [current and proposed
architecture](architecture/APPLICATION_RUNS_2026-12-29.md) for the runtime
boundaries, persistence contract and recovery loop.

## What we have and what we lack

The review baseline is `ca79f4706e2f6f055ae21c53f65ecc4d976c5386`.
The change from `ce63996d` spans 114 files. A read-only Git tree and blob
inventory covered 1,889 tracked files. There are 627 under apps, 347 under
crates, 168 under tools, 695 under docs and 52 elsewhere. The Cargo workspace
has 15 libraries and the web app. Rust, JavaScript, CommonJS, Python,
PowerShell, CSS and HTML under apps, crates and tools span 374,342 lines,
including fixtures and tests. The scan read each blob and classified
1,803 as UTF-8 text. It did not semantically audit every line or execute
every branch. The path review followed job selection, discovery, browser
review, packet preparation, inference, persistence and delivery boundaries.

| What the user needs | Current evidence | Gap that matters |
|---|---|---|
| Find a relevant vacancy outside a single board | [6,567 distinct postings](g6/POSTING_REPLAY_2026-12-28.md) survived encrypted replay. [171 listing destinations](g6/APPLICATION_DESTINATIONS_2026-12-28.md) were reopened. | Imported data and matching titles cannot establish current availability, independent search recall or access to the correct application. |
| Trust match scores and avoid duplicates | [Cross-source comparison](g6/COMPARING_LISTINGS_2026-12-29.md) recovered 27 linked copies in each order. [Title variants](g6/TITLE_ORDER_2026-12-29.md) exposed misses and tradeoffs. | False merges, different roles with similar text, reused forms and repeatability on unseen jobs need labels. |
| Check several jobs and leave the tab | The [review list](g6/REVIEW_LIST_2026-12-29.md) and [draft batches](g6/DOCUMENT_PREPARATION_2026-12-29.md) have workspace storage. Drafts advance while the workspace stays open. | Inspection, PDF export, form work and the attempt archive still need one recoverable job identity. |
| Handle complex forms | [Matched development run](g1/MUSE_COMBINED_PANEL_2026-12-27.md) completed 12/13 eligible cases by default and 13/13 experimentally. Each correctly stopped on seven other cases. [Dependent changes](g1/COMPILED_ENTRY_PAIRS_2026-12-28.md) still stopped two journeys. | We need an adaptive next action with retained-value checks across pages and an independent completion estimate. |
| Produce the right PDFs and archive | [Template edits](../apps/web_app/src/document_edit_routes.rs), [visual review](../apps/web_app/src/document_visual.rs), [packet preparation](../apps/web_app/src/draft_routes.rs) and [attempt records](../apps/web_app/src/attempt_record.rs) exist. | Prove every selected job uses the correct source, supported claims, question answers, final reviewed PDF bytes and recoverable record. |
| Apply via the right channel | Lower-level approval, submission and mail code exists. The web app offers mail approval and rehearsal. | The installed app has no qualified end-to-end delivery channel. Prove exact authorization, duplicate exclusion, receipt matching and uncertain recovery with owned receivers. |
| Work on a clean Windows PC | [Installed Muse](RUNTIME_SETUP.md#strata-workspace-profile) and bounded local work are supported on the development host. | Provision and repair dependencies on a fresh user account. Prove tab closure, contention, reboot recovery in an isolated test environment, restore, DPI and tray behavior on the same package. |

## What to take from other products

These are documented product behaviors. They establish no comparative
success rates. No source was imported and no new service is required.

| Public source | User benefit | Decision for this app |
|---|---|---|
| [Simplify Copilot and Autopilot](https://help.simplify.jobs/help/articles/1784339-get-started-with-autopilot) | A choice between assisted entry and a run on supported jobs, with required information checked up front. | Make **Prepare selected** one operation. Show missing facts before work and a per-job outcome afterward. Reserve sending for a separate, exact approval. |
| [LoopCV](https://www.loopcv.pro/autoapply/) and [AIApply](https://support.aiapply.co/en/articles/14216708-how-auto-apply-works) | Persistent searches, a place for unanswered questions and clear review choices. | Resume available jobs independently. Ask once about a verified reusable fact. Do not infer consent from a high match score. |
| [Huntr](https://help.huntr.co/en/articles/9859408-the-huntr-chrome-extension), [Careerflow](https://help.careerflow.ai/en/articles/10008754-using-the-autofill-feature) and [Teal](https://www.tealhq.com/tools/job-tracker) | Quick capture, editable details and a visible next step. | Keep one job record, disclose the source of each answer and show one next action per blocked job. |
| [Jobright](https://jobright.ai/blog/what-is-the-jobright-agent-automate-your-job-search/) and [Indeed's pilot update](https://www.indeed.com/news/releases/indeed-tests-apply-for-me-job-search?co=US) | Automation spans several stages. Indeed also documents a pause in automatic mode after feedback. | Measure correct outcomes and user corrections alongside completion. Preserve the final review boundary. |
| [Job Ops](https://github.com/DaKheera47/job-ops), [Formwright](https://github.com/KshitijBharambe/Formwright) and [Job Application Copilot](https://github.com/NgoBenny/job-application-copilot-public) | Self-hosted tracking, stored answers and field-level verification. | Reuse the existing local store and browser driver. Measure whether one correction improves unseen forms without damaging earlier results. |

## Implementation sequence

One worker. Advance the most consequential unfinished dependency. Preserve
every failure, compare the changed mechanism on a matched set and then
evaluate unseen families. A new menu, another provider or a model upgrade
alone cannot close a journey.

### 1. Make one selection survive interruption · R01, R07, R13

**Progress on 29 December.** The [saved review list](g6/REVIEW_LIST_2026-12-29.md)
now survives a new browser session and checks the opening revision at
inspection start. [Document preparation](g6/DOCUMENT_PREPARATION_2026-12-29.md)
now survives a disconnected client. The store distinguishes two linked
listings from a separate same-title job. A merge invalidates pending work.
The [shared Muse run](g1/STRATA_CONTEXT_2026-12-29.md#workspace-checks-with-the-saved-muse-settings)
saved both drafts once and skipped the mirror. Schema 84 links each
batch draft to its latest reviewed PDF. Form and email preparation now
check the selected file against its job and evidence. The conversion,
tab-loss and attachment checks used separate cases. Next, carry both
drafts through real conversion, an isolated offline form and the same
unsent attempt record, then repeat across interruption and recovery.

1. Retain the [two development cases](g6/MULTI_EMPLOYER_RANKING_2026-12-29.md).
   Muse found the correct link after ownership filtering, including a
   target beyond the previous shortlist. Test reordered choices and
   unknown employers. Keep the existing five ownership pages and the three
   single-job controls. Check the actual destination separately from the
   suggestion.
2. Freeze a thin end-to-end example using a public job already permitted
   for read-only collection, its alternate link and a different job with
   the same title. Use a fictional applicant and isolated offline form.
   Record current product results before replacing the controller.
3. Inventory the store's existing durable work, listing revision, approval,
   attempt and journal tables. Extend the smallest compatible work record.
   Add a migration, request ID uniqueness and revision checks for active
   job aliases. Ensure one intent owns each job across tabs and restarts.
4. Add enqueue, read, pause, cancel and resume to the existing Rust
   command and read dispatchers. Enqueue only confirmed selected IDs at
   current revisions. Persist a reason for each rejected or deferred job.
   An older review list in session storage is a selection, never authority.
5. Connect **Prepare selected** to a durable run. Prove two tabs, a lost
   response, changed job, cancellation, closed tab and reopened database
   produce one attempt, no stale write and no skipped work. A blocked job
   must leave its neighbors runnable. Test the page with no active tab.

### 2. Make Muse choose the next action · R02, R03, R04, R05

1. Reuse the [existing intake and grader](FORM_EVALUATION.md#independent-muse-evaluation).
   Verify independently authored, disjoint cases and freeze hashes and
   expected states before tuning. If the original transfer remains missing,
   start a separately dated replacement corpus. Keep all examples exposed
   to developers or models outside the independent score.
2. Replace speculative multi-step execution in the experiment with a
   read-only comparison. At each recorded state obtain the eligible
   actions, full-page overview, current view, field owners and unresolved
   facts. Ask Muse for one next action, its evidence IDs and expected
   observation. Compare with the recorded controller without acting twice.
3. In isolated rehearsals, execute a single approved type of action through
   the existing browser driver. Re-observe the frame and dependent values.
   Exercise dynamic sections, a cleared city after a country change, option
   lists, repeated employment rows, attachment replacement, scrolling,
   nested frames and a page returning to an earlier step.
4. Compare whole-page only, overview plus targeted detail and existing
   behavior on identical cases in alternating order. Score exact native
   values, rendered evidence, retained earlier values, deliberate stops,
   wrong-owner actions, elapsed time, memory and complete final review.
   Stop on stale state, unsupported facts, repeated non-progress or a
   consequential action without authority. No global pointer control.
5. Run isolated receivers for autosave, background writes and ambiguous
   navigation. Require zero unauthorized effects independent of labels
   and model confidence. Keep real sites read-only. Move beyond the
   experiment only after matched and independent checks pass.

### 3. Complete the same job's packet · R06, R08, R09, R10

1. Trace the saved job and candidate revisions into the match evidence.
   Grade semantic relevance, explicit constraints and unsupported claims
   separately. Freeze thresholds on calibration data. Repeat identical
   and paraphrased inputs. Check cross-provider aliases in both orders,
   reused requisitions and same-title different-city controls.
2. Feed the exact approved facts to CV and letter editing. Cover PDF and
   DOCX, scanned and long pages, Greek, other scripts and right-to-left
   text. Verify every output PDF's reading order, extracted facts, layout,
   overflow and page count. Compare visual repairs with the original and
   stop after the existing repair budget. Never invent experience.
3. Finalize a folder per attempt with the original ad, source revision,
   PDFs, questions, answers, page captures, contact or destination, status
   and a manifest of hashes. Reopen offline and verify every reference.
   Change a fact during work, invalidate dependent drafts and grants and
   verify that completed packets remain immutable.
4. Compare no learning, selected guidance and automatic retrieval on
   matched, unseen and misleading examples. Check correction, expiry,
   conflict and revocation. Allow transfer only when it increases complete
   journeys without any critical regression. Preserve private data locally.

### 4. Turn the workspace into a run monitor · R11, R12, R13

* Keep job selection and fit at left. The right pane should show what
  happened, what needs a decision and which evidence supports the answer.
  Use **Preparing**, **Needs your input**, **Ready for review** and
  **Outcome unknown** only when backed by stored state. Never treat a link
  check as proof of availability or a draft as a submitted application.
* Build a reusable row and details view for all run states. Test empty,
  active, partial, busy, cancellation and recovery states, mouse dragging,
  narrow widths, zoom, Windows scaling, contrast, reduced motion and keyboard
  focus after asynchronous updates. Keep preference scope explicit.
* Split queue rendering and its storage adapter out of the 17,642-line
  client while changing this path. Split backend boundaries only with a
  regression test and a stable caller contract. Avoid another scheduler
  or inference service. The application work list is distinct from Strata's
  single generating slot and two waiting reservations across projects.
* Verify an ordinary Windows account with missing tools, a custom drive,
  offline or interrupted provisioning, repair and rollback. Validate
  encrypted migrations, backup and restore, private storage, secrets,
  tray shutdown, restart and resource accounting. No host power actions.

### 5. Prove delivery semantics without sending · R05, R10, R14

1. Bind exact packet bytes, destination, answers and current schema to
   a fresh one-use approval. Exercise browser and email handoff separately
   with owned receivers and fictional data. Hold all real external writes.
2. Interrupt before dispatch, after dispatch and before receipt persistence.
   Test duplicate clicks, duplicate aliases, changed files, delayed or
   conflicting receipts and reopening. Require at most one external effect.
   An ambiguous outcome cannot be retried automatically.
3. Run the same installed build through the full matrix and collect all
   versions, input hashes, receipts, failed cases, unscored cases and open
   detector reports. Report simulated delivery separately from any future
   explicitly authorized live qualification. Do not publish a release.

## How to measure distance

Retain the [batch targets](DEPLOYMENT_PLAN_2026-12-28.md#batch-testing).
The vacancy count passed 5,000. Still target 2,000 distinct real listing
destinations across at least 50 employers and 1,000 permitted real form
observations. Interactions use isolated fictional reproductions. Freeze
at least 60 independent eligible journeys in ten disjoint families plus
24 deliberate stops, with all previous locale and family minima. Require
at least 90% overall, 75% per family, all required stops correct, zero
critical errors and no omitted cases. Report uncertainty. The minimum
panel is a gate, not evidence of universal coverage.

For each cohort report **verified packets without intervention / all
eligible starts**. Also report all selected jobs, unresolved eligibility,
manual stops, false readiness, time to intervention, corrections, lost
work and duplicate effects. Grade real retrieval, isolated completion
and simulated receipt separately. Group failures by the earliest incorrect
state transition and number of distinct affected journeys. Fix the
highest-impact shared cause with a failing case, counterexample and
unaffected neighbor. Retest against fresh families.

The [previous scenarios](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md#planning-assumptions)
allowed 24–46 focused developer-days to first supervised assessment and
42–84 cumulatively for full scope. Treat them as conditional planning
ranges, not time remaining on a clock. Re-estimate after the first
restartable, installed run, a measured independent pilot and a receiver
recovery trial. Missing corpus, reviewer or clean-host access can extend
the schedule. No deployment date or percentage is defensible yet.
