# Smart Jobseeker product reconciliation and execution plan

24 November 2026 · Windows x64 · Source baseline `49a475de`

## Product decision

Build the shortest dependable path from a verified vacancy to a reviewable
application. The workspace should show the relevant version of the vacancy,
the qualifications that support each decision, the final PDFs, the values
actually observed in the form and any step that needs the applicant. The
app needs to recover this record when the tab closes or the host restarts.
Successful review and confirmed delivery are separate product states.

Open-ended discovery, resume tailoring, self-hosting and auto-apply already
exist in the market. The differentiation to prove is the combination of
app-owned local inference, source-bound candidate evidence, verified
multistep completion, recoverable review and explicit delivery authority.
The claimed benefits must show up in independent completion, correction
and recovery tests across unfamiliar layouts. This describes a product
direction and a validation plan.

The [active queue](../ACTIVE_DEVELOPMENT_PLAN.json) remains the status
authority. This round reconciles the
[current architecture](CURRENT_ARCHITECTURE_2026-11-21.md),
[target design](TARGET_ARCHITECTURE_2026-11-21.md) and
[execution plan](IMPLEMENTATION_2026-11-21.md) with newer code and measured
results. It keeps R01–R14 and the existing acceptance criteria.

## Competitive evidence and design response

These are observations from public first-party material and project
repositories. No commercial account was used and no comparative completion
rate was measured. The sample covers the closest workflows and the main
alternatives at each step.

| Alternative | Publicly documented behavior | Design implication |
| --- | --- | --- |
| Simplify Copilot and Autopilot | Copilot supports continuous filling on supported multipage forms, reusable answers and a review before user submission. On supported postings, starting Autopilot authorizes preparation and submission without a separate completed-form review. [Copilot](https://feedback.simplify.jobs/en/help/articles/2415391-use-copilot-to-autofill-applications) · [Autopilot](https://help.simplify.jobs/help/articles/1787280-apply-to-a-job-with-autopilot) | Make multipage filling continuous where verified. Show what still needs review in the job workspace. Bind any delivery approval to the exact prepared packet. |
| Teal | A saved listing can be matched against a resume, with keyword presence and missing terms shown to guide tailoring. [Tailoring guide](https://help.tealhq.com/en/articles/14435726-how-to-tailor-your-resume-for-a-specific-job) | Explain fit through requirements, evidence and uncertainty. Show format and parsing checks separately from the candidate match. |
| JobCopilot | The service describes discovery across employer career pages and using saved favorites to refine subsequent matching. [Discovery workflow](https://jobcopilot.com/automate-job-search/) | Verify a current posting and its application route. Learn search preferences from reviewed actions and keep job validity checks explicit. Published reach is a vendor claim. |
| LoopCV | Automated application and outreach are configured per search. The documented workflow can also collect jobs for review. [Auto-apply workflow](https://www.loopcv.pro/autoapply/) | Keep discovery, preparation and delivery controls separate. Retain the actual route, documents and intended recipients with each attempt. |
| Stillopen | The self-hostable project advertises employer-page and board discovery, fact checking during CV tailoring and application tracking. [Project repository](https://github.com/Druvo/stillopen) | Treat self-hosting and factual tailoring as existing patterns. Prove provenance from source through final PDF and verified form values. |
| Job Ops | The project documents a self-hosted search, CV, fit and tracking workflow with manual applications. [Project repository](https://github.com/DaKheera47/job-ops) | Use the discovery and triage workflow as a baseline. Prioritize what happens after a job is selected, including recovery and evidence. |
| Skyvern | The project provides browser workflow automation using language models, computer vision and Playwright-compatible interfaces. [Project repository](https://github.com/Skyvern-AI/skyvern) | A generic browser agent is an established approach. Bind each observation, allowed action and observed outcome to the actual form state and candidate data revision. |

Playwright documents missing route events when service workers handle
requests. Treat route interception as one observation and control point.
Qualify candidate isolation at the executor and network boundary with
independent receivers. [Playwright network documentation](https://playwright.dev/docs/network#missing-network-events-and-service-workers)

Google documents separate handling of expired listings, expired structured
dates and job pages without an application path. Retain each signal and its
source instead of collapsing them into a single active flag.
[Job posting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)

Use WebArena's task-level evaluation approach to grade resulting state
independently from the browser agent's report. The application panel needs
its own held-out layouts and authorization checks.
[WebArena paper](https://arxiv.org/abs/2307.13854)

### 25 November design verification

- StillOpen documents discovery across company career pages and boards, an
  openness check, repost detection and local tailoring. These are baseline
  capabilities for discovery. Smart Jobseeker should expose listing freshness
  and verified application-route availability as separate observations with
  independent timestamps. [StillOpen](https://github.com/Druvo/stillopen)
- Simplify's Autopilot documentation describes automated delivery on supported
  jobs and a manual recovery flow after failure. The completion criterion here
  is an independently verified final review with correct answers, matched
  attachment bytes and a reason for every unresolved step. Record manual
  stops and uncertain delivery separately, including in the denominator.
  [Simplify Autopilot](https://help.simplify.jobs/en/help/articles/1784339-get-started-with-autopilot)
- Google's publisher guidance treats expired metadata, page removal and an
  expired application destination as distinct signals. The listing reader
  already extracts `validThrough`. Before changing ranking, freeze cases for
  a removed posting, a live posting with a dead or changed apply URL, and a
  live anonymous listing with an authentication wall at the destination.
  Keep the exact source response, resolved route, observation time and
  independent expected state for each. [Google JobPosting guidelines](https://developers.google.com/search/docs/appearance/structured-data/job-posting)

The next discovery evaluation should report unique qualified roles, verified
application routes and stale or ambiguous destinations by source family. The
next application evaluation should report complete verified previews, manual
stops and false-ready outcomes by held-out layout. These measures test the
combination of broad discovery and inspectable preparation on a local model.
The vendors' public documentation does not provide matched outcome rates.

The three pages returned HTTP 200 and passed extraction and content checks.
Captures are private under `target/native-retirement/`. JobAgent returned HTTP
404 through both the project page and repository API and was excluded.

## Reconciliation at the current source

| Area | Evidence now | Product gap |
| --- | --- | --- |
| Durable runs and responsiveness | The saved-form owner can publish a checked report without an open tab. The local UI can reopen a bound run and recover status. [Run recovery](../g1/SAVED_FORM_RUN_RECOVERY_2026-11-22.md) · [Responsive source runs](../g1/RESPONSIVE_SOURCE_RUNS_2026-11-22.md) | The remaining synchronous routes need an owner-latency audit. Application attempts still need one status and recovery contract through discovery, documents and form review. |
| Browser perception | Closed dialogs and remounting tab panels have scoped archive evidence. Current controls retain native labels, values and ownership and cross-check selected actions visually. [Closed dialogs](../g1/CLOSED_DIALOG_FORM_OWNERSHIP_2026-11-24.md) · [Tab panels](../g1/TABBED_FORM_OWNERSHIP_2026-11-24.md) | Qualify complete unseen journeys with mixed frames, repeated controls, navigation and review. Preserve failures separately from verified manual walls. |
| External effects | Offline replay and product approval checks have different coverage. A legacy diagnostic shows a generic click can trigger a scripted form submission. The live browser path remains an open gate. [Source audit](SOURCE_AUDIT_2026-11-21.md#findings-tied-to-current-source) · [Browser qualification](../../crates/waypoint_browser/tests/cdp_live.rs) | Prove isolation across every outbound channel used by candidate-bearing contexts. Keep development journeys at fictional review. |
| Job discovery and identity | Permission-gated search and employer capture are implemented. Archived evidence distinguishes postings, route hints and partial saved forms. [Employer capture](../g1/EMPLOYER_LAYOUT_CAPTURE_2026-11-21.md) · [Native search planning](../g1/LLAMA_CPP_QUALIFICATIONS_AND_SEARCH_2026-11-22.md) | The list needs visible revalidation, provenance-preserving duplicates and a denominator for verified employer application routes. Expand public discovery by yield and coverage. |
| Fit | The versioned rubric preserves unknowns and binds evidence to criteria. The revised native deadline passed the single paired case. In the subsequent five-case panel, two cases produced scores and both missed the oracle. The first independent qualification review downgraded the stock-reconciliation requirement. [Paired case](../g1/PAIRED_FIT_RUNTIMES_2026-11-24.md) · [Frozen oracle](../../tools/tests/fixtures/fit/assessment-oracle.json) | Improve grounded treatment of linked actions described in different words. Keep the positive case and irrelevant-evidence counterfactuals when tuning. Quantify repeatability on separately admitted cases. |
| Documents | Bundled conversion and PDF preview run through the installed app. One paired scanned-template case covers structured facts, a generated PDF and visual review. [Windows lifecycle](../g1/WINDOWS_FULL_BUNDLE_LIFECYCLE_2026-11-24.md) · [Scanned template](../g1/PAIRED_SCANNED_TEMPLATE_2026-11-23.md) | Qualify held-out PDF and DOCX editing fidelity, reading order, multi-page visual review and a source-bound final PDF as the actual attachment. |
| Attempt history | The existing reports store source and form evidence and expose plaintext record folders. Workspace data is sealed separately. [Source custody and reports](CURRENT_ARCHITECTURE_2026-11-21.md#data-and-custody) · [Attempt implementation](../../apps/web_app/src/attempt_record.rs) | Integrate the selected original posting, both reviewed PDFs, form answers and images into a recoverable attempt manifest. Add separately recorded email drafts and deliberate approval recovery. |
| Windows installation | Full install, upgrade, conversion, repair and uninstall passed as a standard user on the existing host. The encrypted workspace and legacy caches survived. [Installed lifecycle](../g1/WINDOWS_FULL_BUNDLE_LIFECYCLE_2026-11-24.md) | Qualify clean Windows, interrupted provisioning, alternate paths, local key recovery and the current native model with real headroom. |
| Interface | The shared CSS and drag layout have headless evidence across widths and zoom. The current product already exposes Profile, Documents, Applications, Settings and bounded license and preview dialogs. [Interaction contract](../design/2026-11-smart-jobseeker/README.md) | Add truthful run, blockage, current-evidence and resume states. Exercise real populated and degraded screens through the same published app. |

## The workspace to build

The jobs panel remains the persistent work queue. Its row shows the role,
employer, location, fit range, freshness and route or review state. The
checkbox selects a job for preparation. Opening the row selects the
reviewed job and keeps the filtered queue and row position.

The right panel has four views for the selected job. **Overview** shows the
original posting, source, route and requirements. **Materials** compares
the template, revisions and validated PDFs. **Application** shows the
current section, filled and verified fields, required review and the last
verified capture. **Record** opens the durable timeline and exported
folder. Profile and Settings continue to own candidate facts, document
templates, storage, model controls, mail and appearance. Use the present
theme, dialog and drag behavior for the new states.

The primary application action follows verified run state. **Prepare
application** stages the exact job and candidate snapshot. **Resume** uses
the durable run and checks whether the inputs changed. **Review item**
focuses the field, document or constraint that blocked a step. **Review
application** opens the verified final values, PDFs and destination.
During development, a run ends at this view. A future approved delivery
surface needs its own verified authority and confirmation path.

```mermaid
flowchart LR
  Discover["Find and revalidate listings"] --> Queue["Job queue"]
  Queue --> Overview["Overview and fit evidence"]
  Overview --> Prepare["Prepare application"]
  Prepare --> Materials["Verify and bind final PDFs"]
  Materials --> Form["Observe, complete and verify form states"]
  Form --> Review["Review verified application"]
  Form --> Manual["Needs review with saved checkpoint"]
  Manual --> Form
  Materials --> Record["Attempt record"]
  Review --> Record
  Manual --> Record
```

### State and data contracts

- The encrypted workspace binds the job identity, current source revision,
  candidate revision, accepted document hashes, policy revision and attempt
  ID. Source text and captures have digests and relative paths in the
  attempt record. The recorded originals and output files use the selected
  workspace directory. Show their plaintext status where the folder is
  selected and opened.
- Keep the existing application journal states and one-use grants. A
  preparation worker's active, paused, needs-review and ready-for-review
  states describe its own work. The delivery journal separately tracks
  approval and confirmation. A changed candidate fact, form structure,
  destination or attachment invalidates the dependent approval or review.
- Bind each form action to the active frame, state and control identity.
  Store the independent readback as a separate observation. A new section,
  modal or remount requires a fresh observation and proof of the transition.
  An ambiguous control, unknown required answer, sign-in, challenge or
  uncertain write becomes a specific review item with the last safe
  checkpoint.
- The attempt folder contains the original posting and route evidence, the
  exact reviewed PDFs, an answer and validation report, ordered captures
  and the current manifest. Stage and verify changes before publishing.
  Recovery reconciles the ledger with the file inventory, and finalized
  evidence remains immutable. Model prompts, hidden reasoning and
  credentials stay out of the exported record.

## Implementation order

The first three deliverables are a recoverable preparation run, an
independently checked action boundary, and a complete unfamiliar archived
journey. They establish the product path that later discovery, material
quality and interface work can use. Source research, candidate evidence
fixtures and the runtime cutover can proceed independently.

### 1. Finish the normal-entry-point run and review contract

**R01, R10, R12 and R13.** Build on the source run ledger and its existing
operation key. Keep capture, preview, preparation, status and Stop attached
to the same run when the user leaves the tab. Route through the normal app
and keep bounded worker ownership through cleanup and publication.

| Change | Start in | Verify |
| --- | --- | --- |
| Complete the selected-job preparation run projection | `crates/waypoint_store/src/source_runs.rs`, `crates/waypoint_workspace/src/source_runs.rs`, `apps/web_app/src/job_capture.rs`, `apps/web_app/src/attempt_record.rs` | Duplicate starts recover the same run, a reused key with different intent conflicts, and two jobs cannot race into an invalid attempt. |
| Defer remaining slow owner work | `apps/web_app/src/http_server.rs`, `apps/web_app/src/main.rs`, `apps/web_app/src/archive_read.rs` | Compare concurrent status and Stop while loading a large archived report, parsing a document or waiting on a slow client. Admission, saturation and shutdown get separate results. |
| Expose durable state in the selected job | `apps/web_app/web/source-copy.js`, existing `/api/job-source/start`, `/api/job-source/status`, `/api/job-source/pending` and `/api/job-source/cancel` routes | Close the tab during work, reopen the job and check run identity, inputs, result and evidence. Test a broken file, stale inputs and cancellation during publication. |

The pending route currently reports a workspace-wide active run or the
last run across all jobs. Extend the existing status projection with a
selected-job lookup that preserves the workspace-wide admission signal.
Return the latest committed status for that job separately from active
work. Use the current status helper to verify the selected report identity
and preserve the earlier-source and stale-candidate flags. Test job A
after job B has completed and while job B is running. Job A should retain
its own result and show that another run owns the worker.

Keep report writing and hashing on the worker. Commit only the verified
report identity and terminal state on the owner path. An interrupted
publication should keep the partial capture with its reason and let the
next admission reconcile it. Use the existing schema migration discipline
for any new durable fields. [Saved rehearsal cutover](SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

### 2. Make browser authority and the safe stopping point observable

**R03, R04 and R05.** Extend the existing separation of anonymous public
capture, offline candidate rehearsal and future approved delivery. Public
capture uses the permission registry for its source and operations.
Candidate values and files are available only after admitting that
candidate-bearing context. Development approvals use fictional receivers.

1. Inventory the outbound channels in
   `crates/waypoint_browser/src/cdp.rs`,
   `rehearsal_worker.py` and `rehearsal_replay.py`. Include forms, script
   requests, redirects, embedded frames, uploads, workers, WebSockets and
   ordinary navigations. Include a deceptively labeled ordinary control.
2. Exercise each denial against a counted independent loopback receiver.
   Check established connections and received bodies. Also test the
   permitted recorded navigation, because a silent browser failure must
   never masquerade as containment. Bind result, process and profile to
   the same test case. Require verified shutdown.
3. Use `crates/waypoint_applications/src/journal.rs`,
   `recovery.rs` and the existing domain approval grant for the separate
   delivery design. Bind job, destination, current form and payload,
   including approved PDFs and answers, before consuming the grant.
   Confirm delivery only from a verified receipt. An ambiguous result
   remains uncertain and requires review before another attempt.
4. Keep sign-in, challenges, ambiguous consent and unverified navigation
   at a manual checkpoint. If the native frame or active control changes,
   expire its action reference and observe the new state.

The gate for advancing beyond offline candidate rehearsal is a demonstrated
boundary against real script-triggered external writes for the proposed
mode. Preserve channel coverage and any unavailable checks. Use the
dedicated runner for unrestricted browser comparisons and use isolated
headless replay on a desktop. The current no-send development boundary
applies throughout.

### 3. Raise completion across unfamiliar forms

**R02, R03, R04 and R09.** Use the existing corpus and grounded control
stack in `tools/form_corpus.py`, `apps/web_app/src/form_task.rs`,
`recorded_preview.rs` and `crates/waypoint_browser/src/field_label_context.js`.
The agent proposes a typed intent from native observations and a screenshot
when visual interpretation adds information. The executor checks intent,
scope, value source and current identity, then records what the form shows.
The workflow reaches review only when the resulting summary matches the
accepted values and files.

- Start with one unseen archive containing a repeated history section,
  a conditional custom choice, an embedded or modal step, an attachment
  and a terminal review. Freeze independent labels, option values, evidence,
  expected blank fields and the final review before running the model.
- Exercise repeated labels across different parents, repositioned controls,
  tab remounts, iframe boundaries, uploads and displays that differ from
  the backing value. Check each action's outcome and complete review.
- Recover missing state through a permitted capture only when its request,
  document and transition can be attributed. Keep partial work saved and
  expose the precise unresolved item.
- Promote a manual correction in `experience_inference.rs` and
  `waypoint_workspace/src/form_experience.rs` only with an observed
  failure, a verified fix and a held-out control. Store scope, observation,
  expiry and revocation. Current page truth and user-approved evidence govern
  every future action.

### 4. Improve the jobs that reach preparation

**R07 and R08.** Extend the existing planner, connectors, public fetch
gateway and source registry. Derive diverse searches from verified profile
facts and instructions, including language, geography and title variants.
Use boards to discover leads and seek a current employer listing or other
authoritative application destination. Keep independent search terms,
source permission, redirects and observed route history.

- Model availability separately from route verification. Retain the
  original ad, posting and expiry dates, last check time, destination,
  source and the evidence behind closed, open or unknown. Show when
  employer reachability is unknown or the accessible form ends at a wall.
- Use source requisition ID and canonical route for strong identities.
  Compare normalized employer, role, location and requirement text for
  possible duplicates. Preserve aliases and source histories. A conflicting
  requisition, location or current application reservation needs explicit
  reconciliation. Prevent duplicate active attempts across linked sources.
- In `apps/web_app/src/fit_task.rs` and `crates/waypoint_search/src/lib.rs`,
  keep the versioned rubric and independently validated source spans. Repair
  scope and action-equivalence cases that downgrade a supported criterion
  because the applicant describes the same work differently. Grade the
  positive example, a paraphrase, missing evidence and unrelated adjacent
  experience. Keep fit, hard constraint outcomes and route validity separate.
- Measure verified unique openings and usable application routes per
  permitted search, false merges and duplicate escapes, and exact
  criterion accuracy. Optimize verified yield after collecting independent
  labels across employers and languages.

### 5. Bind editable materials and the attempt record

**R06 and R10.** Reuse `candidate_task.rs`, `draft_task.rs`,
`template_plan.rs`, `document_visual.rs` and `attempt_record.rs` for the
product flow. A prepared document carries the input template hash, accepted
candidate revision, listing version, supported edits, exported PDF hash
and final verification. Keep templates from PDF and DOCX and the user's
written instructions in the same flow.

1. Compare edit fidelity on held-out multi-page documents, scanned PDFs,
   multilingual content and long tables. Retain the user's source style
   and use natural, fact-bound language. Treat unknown claims as review.
2. Make the PDF the accepted attachment and review every page. Independently
   extract text, verify reading order and check clipping, overlaps, missing
   sections and extraction of required source facts. Record PDF findings as
   document quality evidence. Employer screening behavior remains outside
   that measurement.
3. The normal **Prepare application** route selects the accepted file hashes
   and carries them into form readback and the attempt record. A new draft,
   source or candidate revision invalidates dependent evidence.
4. Apply the same ledger to email drafts. Keep destination, subject, body
   and attachments together with review state. Use the existing no-send
   test path and a fictional receiver for any future approved delivery
   flow. Seal credentials with the existing workspace and Windows key
   strategy. Recover ambiguous delivery without automatic retry.

### 6. Complete runtime cutover and Windows serviceability

**R01 and R11.** Use native llama.cpp for routine work, at the verified
65,536-token default. Keep model capacity and actual admitted memory
visible. Owned child start, cancellation and teardown are product behavior.
Run longer context only when workflow and allocation evidence qualify it.
Use the default Windows bundle with verified native tool files.

| Current coupling | Transfer and removal step | Acceptance evidence |
| --- | --- | --- |
| Standard packages now include llama.cpp. Comparison packaging is explicit. | Preserve native first launch and repair while transferring the remaining user-facing operations. | Verify the ordinary ZIP and private fresh install. Exercise native-only repair and upgrade against the previous package. |
| Model preferences and install/start APIs still expose the legacy catalogue and execution | In `model_preferences.rs`, `model_install.rs`, `runtime_setup.rs` and `web/model-preferences.js`, converge product settings on reviewed downloads, explicit compatible GGUF selection and the native check. | First launch, interrupted download, custom selection and saved setting reopen work. The supported product routes have native media and context evidence. |
| The native runtime calls the shutdown guard in `runtime_start.rs` | Move the shared shutdown signal to the workspace lifecycle, then remove the old process and API branches. | Exercise cancellation and exit while native work is active. Verify the listener is released and the process tree drains. |
| The verified native import can still locate a saved legacy model store | Retain the read-only import of existing model artifacts with stable versioned workspace migration. Remove server-start, model-pull and inventory RPC dependencies when their supported functions have native equivalents. | The legacy directory, model files and source selection survive an upgrade. The native files open and pass the reviewed check with the prior service stopped. |

Keep the historical benchmark evidence and user-owned data. Verify the
remaining capability transfers and matched workflow evidence at removal.
Do product work on discovery, forms, documents and recovery in parallel.
The retirement decision does not control their order.

### 7. Prove the release scope with normal entry points

**R02 and R09–R14.** Keep the standing release plan and its exact-source
checks. Advance a fresh Windows candidate only after verifying clean-host
installation, private storage, migration and interrupted recovery, native
setup, the full local UI and the supported end-to-end workflows. The user
decides whether to publish.

- Check the actual loaded UI at narrow and wide widths and 80%, 100%,
  150%, 200% and 400% browser zoom where usable space permits. Inspect
  screenshots and verify pointer-drag grips, pane bounds, scrolling,
  dialogs, progress, cancellation and review. Use the same pressed,
  focused, disabled and reduced-motion behavior through
  `workspace-theme.css` and `layout.js`.
- Grade complete journeys per platform family. Report every planned
  journey, a manual wall, a resource or harness stop, a field-error or
  false-ready outcome, and independently verified review. Keep field
  accuracy and complete-journey rates separate. Count observed external
  effects, attachments, destination and duplicate application acceptance
  independently. Test only the channels and authority modes stated in
  the test receipt.
- Use focused fixtures for an edited mechanism. Run the relevant compiled
  product journey once after the change. Keep source, oracle, runtime,
  process and package identities on every measured result. Source or
  configuration drift requires a new result for the affected evidence.
- For release review, reconcile the supported scope against the actual
  [readiness review](../RELEASE_READINESS_REVIEW_2026-11-20.md),
  [known limitations](../../KNOWN_LIMITATIONS.md) and hosted checks.
  Preserve open findings and historical failures.

## Observed panel failure and the next fit test

The frozen native panel produced two assessments across five planned
cases before the host-memory guard stopped inference. Both scored cases
missed the independent rubric. [Panel method and measured results](../g1/NATIVE_RUNTIME_CHECKPOINT_2026-11-24.md#five-case-fit-panel)

Run each fit case under a separate runtime owner. Admit the next case
after verified teardown and sufficient headroom. Retain the aggregate
denominator, unattempted cases, exact input and model evidence and original
failure.
Localize the first qualification downgrade with the existing
`review_qualification_evidence` path before changing prompts or the
rubric. Then run the case, paraphrase and irrelevant-evidence control.
Full comparison follows measured improvement in the changed path.

## Default Windows package

The ordinary package passed standard-user headless first launch with
llama.cpp selected. Uninstall preserved the encrypted workspace. The
remaining runtime migration and clean-image serviceability checks are in
step 6. [Bundle and install results](../g1/NATIVE_RUNTIME_CHECKPOINT_2026-11-24.md#default-bundle-and-standard-user-install)

## Research and source binding

The reviewed isolated provider retained native public-page results
with URL, status, success, extracted text, error and SHA-256 under the
ignored research directory. The first Job Ops capture failed its
expected-content check and a corrected repeat succeeded on the same
official page. The original WebArena site failed in the crawler.
The authors' public paper supplied the evaluation-method evidence.
The exact authority and runtime searches ran against the current
bounded architecture scope and their candidates were checked in source.

| Private result | SHA-256 |
| --- | --- |
| Main research receipts | `b1338f032f2640cfad18bb685d9d300bac2accddfea347f2a1905c2f58585c95` |
| Research follow-up receipts | `7acaa051fd5d4edbe213fd85295fceffda1ddae98d8b02e6574d71cbf183fe22` |
| WebArena paper capture | `a730d973213905e52738ffe97ddb47c4d4a8239ce40181d0ba370839dfbbbb0e` |
