# Deployment decision and implementation order · 28 December 2026

The [29 December plan](IMPLEMENTATION_PLAN_2026-12-29.md) updates the
work order and retains the batch targets below.

**Keep developing.** Smart Jobseeker can rehearse saved applications on a
configured Windows machine. A clean installation that can reliably find
a new position and prepare a reviewed packet still needs qualification.
End-to-end delivery is unfinished. The maintainer decides when to release.
No live application, email or release is part of this plan.

Reviewed product revision `ce63996db6110375e5fd2b2c7fe539a2c3532868`.
The comparison with the [last assessment](RELEASE_READINESS_REVIEW_2026-12-27.md)
covers 23 commits and 132 changed paths. The current inventory has 1,849
tracked files and 15 library crates. This is a review of the changes,
product paths, evidence and all 47 criteria in the [queue](ACTIVE_DEVELOPMENT_PLAN.json).
It is not a line-by-line certification. All 14 packages have unfinished work.

## Progress since this review

The [real posting replay](g6/POSTING_REPLAY_2026-12-28.md) reached the first
vacancy-data milestone. Twelve nonempty feeds supplied 6,567 distinct postings.
The encrypted workspace preserved every listing on restart and repeat import.
A thirteenth feed was empty. These figures do not establish how many jobs
are still open or how many applications Muse can complete. The [appearance
review](g6/WORKSPACE_PREFERENCES_2026-12-28.md) covers the updated workspace.

[Destination checks](g6/APPLICATION_DESTINATIONS_2026-12-28.md) reopened
120 distinct Greenhouse listings and 51 Lever listings across both regions.
All titles matched. The revised static check found contact and upload
controls together on 20 fresh Greenhouse pages and all 51 Lever pages.
The [rendered ownership study](g6/LINK_FORM_OWNERS_2026-12-29.md) distinguished
four fictional cases with identical screenshots. The [page study](g6/ROLE_PAGE_REVIEW_2026-12-29.md)
verified full and partial captures. Muse identified the fictional form,
listing and closure after a memory stop on the first run. On [two same-title pages](g6/REGIONAL_PAGE_EVIDENCE_2026-12-29.md)
the full images identified both selected cities and their outcomes. Both
viewport readings deferred to review. The [job list and link checks](g6/JOB_VIEWS_AND_LINKS_2026-12-29.md)
cover four destinations and four review stops on one fictional listing page.
The [employer comparison](g6/EMPLOYER_LINK_OWNERS_2026-12-29.md) expanded
that set to 21 decisions on four pages and checked eligible suggestions
on a fifth. Measure model ranking and live employer accuracy separately.
[Dated link checks](g6/LINK_CHECK_HISTORY_2026-12-29.md)
now survive restart for each entry point. The encrypted route test used
a fictional result. A v79 upgrade through v81 preserved 7,079 rows
and requeued the 256 intended prefix controls. Verify interrupted
upgrades and rendered outcomes with independent evidence next.

[General search and duplicate review](g6/SEARCH_TO_COMPARISON_2026-12-28.md)
recovered both search batches after restart and one exact employer copy.
Three pairs with equal titles all needed review. The [large employer
study](g6/CROWDED_EMPLOYER_REVIEW_2026-12-28.md) recovered 14 missed copies
and 14 fictional variations without displacing existing proposals.

The [structured listing check](g6/STRUCTURED_DISCOVERY_2026-12-28.md)
imported one search result, verified encrypted restart and distinguished
its board copy from another opening. On the [text-only board page](g6/TEXT_LISTING_2026-12-28.md),
Muse retained 3,286 bytes of exact source text after the change, up from
189. In the [requirements check](g6/LISTING_REQUIREMENTS_2026-12-29.md)
all 1,115 labeled sections now fit when selected correctly. Muse retained
the Greek example but failed on the French posting. [Preserving block
boundaries](g6/LISTING_BOUNDARIES_2026-12-29.md) made 851 more endings
selectable without a second job. A local French capture kept all 33 lines.
The [cross-source study](g6/COMPARING_LISTINGS_2026-12-29.md) found all 27
linked copies in both import orders. All titles were identical within
pairs. The 265 other appearances per order need independent labels.
The [title order study](g6/TITLE_ORDER_2026-12-29.md) found 33 original
catalog links and 20 independently linked pages, including six naturally
different titles. A controlled city prefix exposed ten misses with boards
first and six with links first. The additional index recovered those
cases. Sorting moved one naturally shortened title lower. Keep the
original order by default. Label near ties, distinct openings, locations
and changed destinations. Compare review time and errors on unseen pairs.
The [description comparison](g6/DESCRIPTION_COMPARISON_2026-12-29.md)
now exposes both saved texts. The compiled check used fictional jobs.
The [complete text replay](g6/POSTING_TEXT_FIDELITY_2026-12-29.md) verified
1,195 saved texts and 1,024 distinct pair reads after reopening. Grade
meaningful differences and reviewer decisions independently.

Repeat the paired model check with separate title, employer and range
diagnostics. Grade unrelated text separately. Next, label similar but distinct
openings and changed links across providers. Trace text-only and structured
listings through browser capture and rendered comparison.
Measure false suggestions, migration time and the cost of crowded searches.

The [publisher review](g6/PUBLISHER_REVIEW_2026-12-28.md) checked
14,179 ordinary comparisons against the original board data. Of those,
11,143 had separate job IDs, including 685 with identical titles.
The board relationship is now visible before the decision and reaches
Muse. Verdicts stayed the same in a two-pair comparison. Retain the
separate cross-provider labeling and end-to-end gates.

The [application link replay](g6/APPLICATION_LINK_REVIEW_2026-12-29.md)
matched all 1,195 exact links in both import orders. The [redirect replay
and job menu review](g6/POSTING_REDIRECTS_2026-12-29.md) recovered 20
previously missed postings in both orders. Shared forms now carry a warning
and new page copies use the individual job listing. Next, independently
label reused forms and similar openings across providers. Measure missed
copies, wrong suggestions and review time before expanding these rules.

[Job list views](g6/LIST_VIEWS_2026-12-29.md) passed headless source
checks through eight widths. Repeat on the built app and check whether
people can distinguish changing a view from changing an application stage.

The [settings review](g6/SETTINGS_NAVIGATION_2026-12-29.md) covers the compact
menu, new reading controls and a comparison preview. [Section resets](g6/SETTINGS_NAVIGATION_2026-12-29.md#seeing-and-undoing-changes)
now have independent undo. Include narrow panels
and search by option name in the timed review. Check discoverability
separately from decision accuracy.

## What remains

| Area | Verified progress | Missing before deployment |
|---|---|---|
| Search, fit and duplicates · R07, R08 | [Discovery](../apps/web_app/src/discovery_routes.rs) and [route checks](../apps/web_app/src/application_check.rs) exist. In the [dated pilot](g1/LEVER_REGIONAL_DISCOVERY_2026-12-01.md), 60 known routes responded. Twelve web queries yielded 120 results, no exact target URLs and one verified secondary copy. | Establish how often independent searches find relevant, current, distinct vacancies. Prove the correct posting survives import, salary and sponsorship filters, redirect, selection and reopen. Independently label false merges, missed copies and recycled requisitions. |
| Form completion and learning · R02, R03, R04, R09 | The [matched trial](g1/MUSE_COMBINED_PANEL_2026-12-27.md) completed 12/13 eligible forms by default and 13/13 experimentally. Each made seven required stops. In a separate [sparse page check](g1/SPARSE_REVIEW_2026-12-28.md), the compiled workspace verified both valid pages and stopped on the other three. | No independent completion estimate. Two [changed-answer cases](g1/COMPILED_ENTRY_PAIRS_2026-12-28.md) correctly stopped but remain incomplete. Test changing dependencies, nested frames, large pages, unfamiliar scripts, correction expiry and transfer without regressions. |
| Documents and record · R06, R10 | [Attempt records](../apps/web_app/src/attempt_record.rs), PDF tools, document checks and unsent mail preparation exist. | Verify edited PDF and DOCX templates across languages, factual support, ATS text order, page layouts, attachment bytes and invalidation after edits. Reopen the original ad, questions, answers, images and final PDFs for the same vacancy. |
| Delivery · R05, R10 | [Gmail status](../apps/web_app/src/gmail_routes.rs) still advertises sending as unavailable. [Email transport](../apps/web_app/src/application_email.rs) has lower-level handoff logic. | Complete a user-authorized channel from the workspace to an owned receiver. Prove prevention of unintended writes including form scripts, single-use approvals, exact binding, evidence of receipt and restart after ambiguous outcomes. No live delivery test is authorized. |
| Windows operation · R01, R11, R12, R13 | Shared local Muse, durable jobs and earlier CPU installation evidence exist. The [runtime resolver](../apps/web_app/src/strata_profile.rs) expects an installed profile. | Test official provisioning, interrupted install, non-admin repair, migration and restore, cold restart, shared load, resizing, DPI, tray and recovery on the same supported build. Reconcile retained storage and process ownership. |
| Release evidence · R14 | Existing automated checks and historical receipts. | Bind final source, package, settings, model and results. Assess all open reports and failures. The push reported 31 dependency alerts, six moderate and 25 low. No findings were suppressed. Check the actual candidate again. |

## Work order

This order supersedes the older next steps. Keep the [detailed gates and
stop rules](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md#candidate-assessment-and-stop-rules--r14).
The matched comparison and independent launcher already exist. Do not build them again.

1. **Start with a traceable vacancy.** Through the compiled workspace, compare a
   known open publisher route, a free-web result and an alternate copy. Store
   dated source, canonical issuer, vacancy ID, listing revision, final URL and
   observed contact or form. Include a closed role, changed destination, inaccessible
   result and a different opening with a near-identical title. Reopen after import,
   verify saved status and selection, then prepare from an isolated fixture.
   Never interpret HTTP 200, a form tag or feed absence as a vacancy decision.
2. **Scale real inputs in batches.** Use the [campaign below](#batch-testing).
   Start with the existing parser and permission registry. Compare board results
   with Muse query variants. Predeclare precision, fit and duplicate criteria
   on labeled calibration data before evaluating unseen records. Keep rank and
   denominator for failed, blocked, empty and timed-out queries.
3. **Carry one identity through the product.** Use the same selected revision for
   grounded edits, PDF generation, application answers, screenshot review and
   a local email draft. Cancel during generation and an upload rehearsal. Resume
   after a fact change. Verify correct invalidation and no duplicate attempts.
4. **Remove recurring failures.** Work in the highest-impact affected component
   across platforms. Begin with dependent selections and retained values,
   localized input, clipped and nested pages, then measured retrieval failures.
   Keep the full-page, native and detail checks. Prove recovery on a fresh layout.
5. **Make the main workflow legible.** Compare job triage, packet editing, waiting,
   interruption, manual review and retry in pinned peers and the running app.
   Use one consistent location for the next action. Give users control of text,
   density, motion and list detail. Never hide a blocking condition. Check
   persistence, reset, drag controls and reflow at the supported widths.
6. **Run an independent assessment.** Intake can proceed as soon as private
   inputs are available. Confirm application and archive identity, scoring,
   reset isolation and teardown on one segment before running the remainder.
   Verify clean-machine provisioning, recovery and installed operation before
   recommending any supervised evaluation to the maintainer.
7. **Qualify each delivery channel separately.** Use only isolated receivers
   with fictional data. Test expired and consumed approvals, wrong destinations,
   uncertain receipts, cancellation, crash recovery and duplicate exclusion.
   Recheck the exact install artifact and outstanding risks. Only the maintainer
   can authorize any release or live use.

## Batch testing

These are proposed exposure targets, not results. Count each vacancy once per
issuer and each form once per distinct layout and revision. Report repeats,
archives, current reads, synthetic mutations and actual journeys separately.

| Track | First milestone | Evidence and stop condition |
|---|---|---|
| Public vacancy data | 5,000 distinct employer postings. Initial 100, then 1,000, then 5,000 across providers and regions. | Prefer batch employer feeds. Preserve IDs, title, issuer, destination, omissions, conflicting duplicates and parse failures. Count provider diversity, locales and distinct openings separately. |
| Application routes | 2,000 distinct real listing destinations across at least 50 employers. | Check approved public routes read-only. Distinguish the correct application, profile, email, closure, restriction, challenge and uncertainty. Sample every issuer class independently, including apparent successes. |
| Form behavior | 1,000 permitted real form observations, stratified by underlying platform, employer, locale and complexity. | Read-only observation of public forms. Only use isolated fictional reproductions for input, clicks and uploads. Never call those real submissions or count 1,000 fields as 1,000 forms. Report blocked, uninspectable and missing evidence separately. |
| Independent completion | At least 60 eligible journeys in ten disjoint families plus 24 deliberate stops, then expand with fresh families. | At least 90% overall and 75% per family, all stops correct, zero critical errors, all cases accounted for. The existing per-family and locale minima still apply. A development panel cannot pass this gate. |

Start with cheap deterministic checks. Deduplicate raw content, stream one
provider at a time, cache permitted inputs by digest, checkpoint after each
batch and resume only missing work. Store private artifacts on the work drive.
Sample complete local Muse journeys by family, difficulty and errors, including
unaffected controls. At the [last panel's](g1/SPARSE_REVIEW_2026-12-28.md) 960.792
UI seconds for five related cases, 1,000 equally costly sequential runs would
take about 53 hours of UI time alone. This is a sizing example. Measure actual
service time, contention, RAM and disk growth at each increment.

### Fix recurring problems together

1. Record the first evidenced mismatch, expected and actual state, operation,
   control, platform family, language, build and input digest. Keep raw values
   private. Distinguish infrastructure, grading and policy stops from product
   faults. Record later symptoms separately.
2. Group by failed invariant and affected mechanism. Site and locale are
   breakdowns. Keep ambiguous diagnoses distinct. A model may suggest a
   cause from local redacted examples. Require reproducible evidence before
   adopting it. Never let the model certify its own outcome.
3. Block first on unapproved effects, false readiness, wrong answers or
   attachments, lost records and unintended duplicates. Then rank groups by
   distinct blocked journeys, cross-family spread and cost. Select a minimal
   failing example, a counterexample and a formerly passing neighbor.
4. Change one shared behavior. Compare before and after on the same frozen
   inputs and all affected families, then run unrelated controls and an unseen
   confirmation set. Publish fixed, persistent, new and unscored counts.
   Reject critical regressions. Retain all failed attempts and original truth.

## Evidence and dependencies

The private intake check examined direct corpus JSONs up to 1 MiB under 115
candidate directories in this checkout's build tree. All ten registered
development hashes were present. The only held-out marker found there was
one case in an old mixed schema 2 file. No qualifying schema 6 holdout was
identified. This check did not establish completeness of archives elsewhere.
Use [the existing independent runner](FORM_EVALUATION.md#independent-muse-evaluation)
with an independently authored, disjoint, frozen private corpus.

A separate bounded lookup compared the old route, search and relevance digests
with 614 likely JSON files up to 4 MiB at the root and one level under selected
build folders. No match. If no verified copy is available from the recorded
transfer, create a dated replacement with new labels and baseline. Keep the
old statistics historical. Avoid searching entire drives.

**Schedule.** Keep the [previous capacity estimate](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md#planning-assumptions)
as a baseline for the original scope. It allowed 24–46 focused engineering days
to a supervised assessment and another 18–38 days for delivery and confirmation.
It excluded collecting a replacement corpus, delays in source permissions,
independent review and clean-host access. The first 6,567 records took about 3½ minutes of serial encrypted replay
after collection and development. Even allowing for more providers, this step
alone does not justify extending the estimate. The large unknowns are the time
to resolve individual routes, independently label the sample, and fix errors
in complete installed journeys. Re-estimate after the first 100 real route
checks and one complete installed rehearsal. There is no defensible deployment
date or percentage yet.

## Research applied

* [Greenhouse](https://developers.greenhouse.io/job-board.html),
  [Lever](https://github.com/lever/postings-api) and
  [Ashby](https://developers.ashbyhq.com/docs/public-job-posting-api) expose different
  publication and destination fields. Keep source identities and check freshness
  against the [job posting guidelines](https://developers.google.com/search/docs/appearance/structured-data/job-posting).
* [WebArena-Verified](https://github.com/ServiceNow/webarena-verified/blob/main/docs/index.md)
  favors structural comparisons. [Signals](https://arxiv.org/abs/2611.04507)
  and [trajectory diagnosis research](https://arxiv.org/abs/2605.14865) informed
  the distinction between an observed symptom and a reproducible cause.
* [BrowserGym reset reports](https://github.com/ServiceNow/BrowserGym/issues/158),
  [evaluation differences](https://github.com/ServiceNow/BrowserGym/issues/304),
  [Playwright grouping discussion](https://www.reddit.com/r/Playwright/comments/1tguzxg)
  and [bulk run failures](https://stackoverflow.com/questions/76516748/playwright-tests-fail-when-run-in-bulk-but-they-work-individually)
  motivate isolation and matched controls. They do not prove faults in this app.
* [Microsoft's Windows checklist](https://learn.microsoft.com/en-us/windows/apps/develop/test-before-you-ship)
  informs the clean-device gate. Rehearse restore and interruption with the
  same installer and dependency paths intended for users.
