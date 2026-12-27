# Smart Jobseeker release review | 27 December 2026

**Decision — continue development.** The workspace is useful for tracking jobs, preparing
documents and rehearsing saved forms. It is too early to recommend a public release of
the requested automatic application product. A first useful milestone is an installed,
supervised workflow that finishes with a verified packet or a specific request for help.
It still needs an independent test and a clean installation. Delivery remains a separate
product requirement. No release or external application is authorized.

[Execution plan](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md) · [Active queue](ACTIVE_DEVELOPMENT_PLAN.json) · [Earlier review](RELEASE_READINESS_REVIEW_2026-11-20.md)

**Highest priority.** Follow up on the matched form experiment and unblock independent
evaluation. Hold the model settings steady. The clearest failure so far involved
an earlier answer being cleared by a later selection. More context or faster
generation alone cannot establish that the browser retained the answer.
Next, prove that a new search leads to the right open vacancy and a usable packet.
Avoid spending another development cycle polishing individual field scores while
these two end-to-end questions remain open.

## Distance to a decision

At the reviewed source all fourteen work packages have open acceptance criteria.
Counting files, tests or partially implemented packages as a percentage of product
completion would obscure the remaining work. There is no measured end-to-end success
rate from a new search to a correct application on an unfamiliar employer site.

For **one developer working sequentially**, budget **24–46 focused engineering days**
to reach the first supervised, no-send assessment if the independent test material is
available and the first pass does not reveal major regressions. Reserve **another
18–38 days** for delivery engineering, independent confirmation and integrated
qualification of a defined supported scope. That is roughly **5–9 working weeks**
to the first decision and **9–17 or more** for the full scope. These are planning
ranges, not a calendar forecast. The [work breakdown](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md#planning-assumptions)
excludes waits for new independent cases, permissions, changes to external services
and access to a clean test desktop. Re-estimate after the first blind evaluation.

Two things would most change this forecast. A high rate of missed dependencies on
unfamiliar forms would require another cycle of browser and planner work. A clean
first pass would move vacancy discovery, document quality and installation to the
front of the schedule. Neither outcome is established.

## What has actually worked

| Question | Strongest relevant evidence | What it leaves open |
| --- | --- | --- |
| Can Muse finish a form? | The [last complete default panel](g1/MUSE_COMPLETE_REVIEW_2026-12-27.md) at `350ee770` reached verified final review on **12/13 eligible forms**, gave the correct manual outcome on **7/7**, verified **27/30** answerable fields and entered **0/9** unknown answers. | All 20 were fictional development cases. One country selection cleared a city. Two entries became uncertain. Only 12 cases finished autonomously. |
| Did the fix generalize? | [Greek and Arabic address comparisons](g1/MUSE_ADDRESS_ORDER_2026-12-27.md) verified 2/4 in page order, 3/4 in model order and 4/4 with model order and grouped readback. The [matched trial](g1/MUSE_COMBINED_PANEL_2026-12-27.md#matched-default-comparison) recovered the one missed review and preserved 19 outcomes on the same build. | Only one case in that panel used grouped readback. No merged numerator, default change or conclusion about unseen employers. |
| Can I reopen a review? | [Saved evidence](g1/MUSE_REVIEW_EVIDENCE_2026-12-27.md) includes an independent check of 493 references across 28 records and 12 rendered scenarios at each of two widths. | A saved image and a complete reviewed application are different units of evidence. A valid review cannot certify delivery. |
| Can it find positions I can apply for? | In a [five-employer pilot](g1/LEVER_REGIONAL_DISCOVERY_2026-12-01.md#wider-read-only-route-sample), all 60 known board routes responded. Twelve web searches returned 120 results with zero exact target URLs. One third-party copy linked to the confirmed destination. | Known board access and finding the same positions independently are different tasks. Current verified vacancies per query, missed jobs and stale destinations are still unknown. |
| Will it rank and deduplicate them? | [Earlier CPU results](RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md) include a 120,000-job synthetic workspace and eight temporal cohorts covering 2,660 posting identities. 2,489 were reopened, with two reappearances and five metadata refreshes. | Throughput is measurable. Semantic fit calibration under Muse, true recycled vacancies and cross-provider false merges still need independent labels. |
| Does the Windows package work? | The [standard-user CPU package](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#final-exact-source-standard-user-cpu-qualification) passed at its own revision. The current [Strata runtime](RUNTIME_SETUP.md#strata-workspace-profile) can share an installed Muse profile. | Current package, first-run model setup, upgrade and restore, physical display behavior and teardown need to pass together on a clean host. |

### Why the evaluation is blocked

* The historical 18 development and 84 held-out inputs were previously verified at intake.
  The [original private transfer](g1/FORM_INTAKE_COMPARISON_2026-12-26.md) could not be located
  in the checked project storage and transfer records. Its whereabouts remain unknown.
  **0/84 independently scored with this candidate** means no measurement. It does not mean
  84 failures. The 20-case revision 7 is a different development set.
* Even with that archive, [the compiled launcher](../tools/qualify_preparation_ui.py)
  currently requires fictional **development** inputs for Strata. The
  [direct runner](../tools/qualify_private_rehearsal.py) and
  [regrader](../tools/summarize_form_panel.py) also distinguish development receipts.
  A command copied from a previous CPU run cannot qualify Muse. Preserve those checks and
  add a separately validated evaluation mode using the same execution and grading code.
* A replacement panel is possible. It needs independent authorship, a newly frozen
  manifest, disjoint template families, a blind answer key and its own baseline.
  No reconstruction can attest that it recovered the original bytes without the original
  digests matching. Do not spend the development panel twice.

## Repository-wide assessment

Reviewed `edee4a5bee750089f8f45e826a4d87f5530e6848` on local and remote `main`.
The tracked inventory at that commit contained 1,814 files, 16 Cargo workspace members,
226 files under the web app's Rust source directory, 14 web assets, 202 UI test scripts,
160 tool files and 650 documentation files. Counts overlap. This was an inventory,
a review of the principal workflows, current routing and acceptance criteria, and a
comparison with recorded results. It was not a new inspection of every line or a rerun
of every suite. Earlier outcomes below retain their original source and configuration.

| Area | What to keep | Main missing behavior or proof |
| --- | --- | --- |
| Runtime and control (R01) | Bounded local workers, saved task recovery, shared Strata checks and observed physical memory. | Cancel under contention, close a tab, restart the workspace and reopen the same job without a lost or double-applied result. Test rejection before generation separately from a model failure. |
| Evaluation and forms (R02–R04) | Native control identities, saved screenshots, repeated section paths, independent regrade and manual stops. | Dynamic option replacement, stale observations and changing dependencies across steps. Measure all final required values and documents, including earlier steps after rerender. |
| Authority and isolation (R05) | Reviewed fill, duplicate checks, grant and journal primitives, offline browser containment. | The [fill route](../apps/web_app/src/form_fill_routes.rs) records uncertain effects. A page may transmit on input or attachment selection. Prove prevention *before* each effect on actual routes. Unknown sites remain read-only. |
| Candidate and documents (R06) | Profile facts, source-linked drafts, [edit](../apps/web_app/src/document_edit_routes.rs), [ATS](../apps/web_app/src/ats_check_routes.rs) and [export](../apps/web_app/src/letter_export_routes.rs) routes. | Whole Muse packets from diverse PDF and DOCX templates, scans, long histories and right-to-left layouts. Prove factual edits, final text extraction, every page visually checked and the exact reviewed PDFs attached. |
| Search and identity (R07–R08) | [Web search](../apps/web_app/src/web_search_routes.rs), [source evidence](../apps/web_app/src/listing_evidence_routes.rs), persisted jobs and alias checks. | Free discovery beyond known boards must prove fresh, relevant openings and reachable application routes. Rank with explicit unknowns. Keep title variants of a role together without blocking a legitimate new opening. |
| Learning (R09) | [Experience review](../apps/web_app/src/form_experience_routes.rs) with scoped corrections. | Show improvement on changed layouts and no regressions on unrelated families. Keep unproven lessons out of automatic decisions. |
| Attempts and delivery (R10) | [Attempt archive](../apps/web_app/src/attempt_record.rs), packet and SMTP rehearsal, receipt and recovery types. | The [Gmail status](../apps/web_app/src/gmail_routes.rs) reports application sending unavailable. The [transport adapter](../apps/web_app/src/application_email.rs) has no application-send HTTP route. No qualified production browser delivery journey was found. Implement and verify the full authorization, effect, receipt and recovery lifecycle against owned test receivers. |
| Installation and data (R11) | Tool setup, encrypted storage, Windows key protection, prior backup and repair tests. | The [Muse profile resolver](../apps/web_app/src/strata_profile.rs) expects an existing installation. Provide an official first-run setup path, verify missing and moved dependencies and test upgrade, restore and recovery with a standard account. Document which exported files remain readable on disk. |
| Workspace and tray (R12) | Drag sizing, shared theme, status, history and installed CPU layout evidence. | Test settings persistence and failure recovery across the whole installed flow. Physical DPI, assistive technology and tray behavior need separate desktop evidence. |
| Maintenance and decision (R13–R14) | Strong regression coverage, scoped host controls, CI and historical receipts. | Make the active queue consistent with runtime policy. Bind installation, failures, issued reports and all required checks to the candidate actually being evaluated. |

## Architecture and cost

The strongest design is the link between candidate facts, observed state and the
saved attempt. Preserve the [current architecture](architecture/CURRENT_ARCHITECTURE_2026-11-21.md)
and [model-led workflow design](architecture/MODEL_LED_WORKFLOWS_2026-12-18.md) as dated
references. The diagram shows the paths relevant to this review. A dotted line marks
an unfinished product handoff.

```mermaid
flowchart TD
    W["Tray and local workspace"] --> A["Rust routes and bounded tasks"]
    A --> S["Public search and read-only route checks"]
    S --> J["Saved role, listing revisions and aliases"]
    A --> P["Candidate facts and instructions"]
    J --> F["Fit, selection and packet"]
    P --> F
    F --> D["Document edits, PDF export and review"]
    F --> B["Recorded browser rehearsal"]
    B --> V["Native state and visual checks"]
    V -->|changed| B
    V -->|unresolved| H["Manual review with evidence"]
    D --> R["Saved attempt and packet history"]
    V -->|verified| R
    F --> E["Unsent email and offline rehearsal"]
    E --> R
    M["Shared Strata Muse"] --> F
    M --> D
    M --> V
    R -.-> G["Bound approval, delivery and reconciliation"]
    G -.-> C["Independent receipt or uncertain outcome"]
```

The graph is a dependency map. A single unattended run through all branches has
yet to be demonstrated. Two structural problems increase the cost of proving it.

1. **Several owners can interpret the same state.** The application, browser,
   qualification scripts and workspace each interpret when a field or packet is
   current. A new validator in only one layer risks disagreement after restart.
   Extract a shared description of the observation and a single production
   invalidation path. Keep the independent grader separate so it can still find errors.
2. **The most expensive feedback comes late.** The complete development run used
   [5,470.830 seconds of UI time](g1/MUSE_COMPLETE_REVIEW_2026-12-27.md) for 20 cases.
   At that mix one 84-case pass would take about 6.4 UI hours before setup, failures
   or repeats. That is a capacity illustration, not a measured held-out duration.
   Test state transitions, stale choices and receipt corruption cheaply first.
   Reserve full GPU comparisons for candidates likely to change the decision.

Large modules combine policy, execution and tests. At the audited revision
`main.rs`, `fit_task.rs` and the browser's `lib.rs` occupied about 431, 379 and
370 KiB respectively, including tests. Size alone does not justify a rewrite.
Move one exercised responsibility at a time with before-and-after contract tests.
The live queue also mixed old runtime instructions, fixed memory reserves and
historical measurements. This review updates the next actions and evidence pointers
while retaining dated results. Old runbooks describe the revisions they tested.

## External checks that changed the plan

* [Simplify Copilot](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications)
  and [Formwright](https://github.com/KshitijBharambe/Formwright) distinguish filling from
  applicant review. [Teal](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications)
  treats tracking as a separate user task. Measure the state recovered from an attempt
  and how accurately unresolved questions are identified. These descriptions provide
  no comparative success rates.
* [Google's posting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
  describes expiry. [Greenhouse](https://developers.greenhouse.io/job-board.html)
  separates public reads from authorized posts. [Lever](https://github.com/lever/postings-api)
  exposes hosted application URLs. Verify vacancy identity, availability and authority
  independently. A public read supplies no submission credential.
* [Bitwarden's changing-options report](https://github.com/bitwarden/clients/issues/23905)
  and [WooCommerce's stale-selection report](https://github.com/woocommerce/woocommerce/issues/57940)
  motivate regression tests after a dependency changes. Compare against
  [HTML control semantics](https://html.spec.whatwg.org/multipage/form-elements.html)
  and observe the actual browser. Reports from other products cannot establish a defect here.
* [Gmail's send documentation](https://developers.google.com/workspace/gmail/api/guides/sending)
  distinguishes drafts from sending. Keep a prepared message, transport acceptance
  and employer acknowledgement distinct even when they refer to the same packet.

## Hosted checks and limits of this review

[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/52138828815) and
[coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/52138828582)
succeeded on the reviewed source. The read-only GitHub inventory on 27 December
reported **31 open Dependabot alerts, one open code-scanning alert and zero open
secret-scanning alerts**. Counts are time-specific and do not establish severity,
applicability or absence of risk. No finding state was changed. Verify fixes through
the responsible detector and retain unresolved results for the release decision.

Engineering can address the runner, adapters, evidence checks, setup and recovery.
It cannot guarantee every employer will remain reachable, accept automation or
expose a reliable confirmation. Login, CAPTCHA, missing facts, prohibited sources
and uncertain outcomes need an honest stop. Actual delivery cannot be certified
by this no-send exercise. Physical desktop acceptance also remains separate from
headless tests. A readiness recommendation must identify exactly which paths were
demonstrated and which still require the applicant.
