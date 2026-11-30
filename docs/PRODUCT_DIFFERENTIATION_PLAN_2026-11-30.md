# Product research and implementation plan

30 November 2026. Source baseline `64e29111497d883cf5398cf3b0470762e13cbc62`. This extends the [stable release execution plan](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md) and its [active queue](ACTIVE_DEVELOPMENT_PLAN.json). The earlier November 18 comparison remains a separate observation. [Previous comparison](COMPETITIVE_RECHECK_2026-11-18.md)

## Round 1 · What job seekers can already get

Nine public documentation pages returned the expected content with HTTP 200. Four open-source READMEs were read at specific commits. These sources document workflows and claims. Comparative accuracy, coverage, completion time, pricing, and interview outcomes would require separate evidence.

| Workflow | Observed capability |
|---|---|
| Go to the employer | HiringCafe describes finding jobs directly on company sites. Its public description supports the source-first comparison. [HiringCafe](https://hiringcafe.com/about) |
| Review and fill | Careerflow, Jobright's documented tool, and Simplify Copilot leave final review or submission with the user. Simplify separately offers Autopilot with automatic submission. [Careerflow](https://www.careerflow.ai/job-autofill) · [Jobright](https://jobright.ai/tools/ai-job-apply) · [Copilot](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications) · [Autopilot](https://help.simplify.jobs/en/help/articles/1784339-get-started-with-autopilot) |
| Explain fit and tailor | Teal shows existing and missing keywords. Huntr and Jobscan document keyword or résumé-to-listing match scores. Career Ops documents weighted fit with cited evidence, local model support, and manual submission. [Teal](https://help.tealhq.com/en/articles/12060992-using-the-job-matcher) · [Huntr keywords](https://help.huntr.co/en/articles/11030569-keyword-extraction-matching) · [Jobscan](https://www.jobscan.co/jobscan-tutorial) · [Career Ops](https://github.com/career-ops-hq/career-ops/blob/47cddad5a27833903862330bc421163b3f247435/README.md) |
| Keep materials together | Huntr groups a tailored résumé, letter and follow-up with the job. Reactive Resume documents named versions, restoration, and a job tracker that links contacts and documents. [Huntr packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets) · [Reactive Resume](https://github.com/reactive-resume/reactive-resume/blob/ee033f02f652ce4b8cee544de7968c51e89a07e8/README.md) |
| Own the workflow | JobOps documents self-hosted discovery, fit, export and a tracker. Resume Matcher documents a master résumé, reviewable tailoring, and local or remote model choices. [JobOps](https://github.com/DaKheera47/job-ops/blob/85362e04576f00c298e6ab3d2b1216271fffab73/README.md) · [Resume Matcher](https://github.com/srbhr/Resume-Matcher/blob/959e4587dab33d7ff849d822b8182e11e7669dfc/README.md) |

Make it possible to review the evidence for a specific application from the original role to the most recent form check. A candidate should be able to trace the exact role and employer, distinguish an old observation from a current one, see the verified facts behind a qualification decision, and confirm the exact document and fields they are about to handle. Each unresolved link needs a specific reason and a next step. Test whether this reduces time spent on the wrong role, stale listings, unsupported edits and incomplete forms. Treat local processing, a fit score, a packet and a manual Submit button as established capabilities.

## Round 2 · What the sources and tests can establish

Eight technical pages returned the expected content with HTTP 200. Two more technical READMEs were read at specific commits.

| Source | Consequence for the design |
|---|---|
| Structured job data | Google requires dedicated single-job pages for JobPosting markup and describes setting past `validThrough`, removing markup, or removing pages when jobs expire. Schema.org defines `validThrough` as the end of validity. Keep a publisher deadline, HTTP reachability, and observed application availability distinct. [Google](https://developers.google.com/search/docs/appearance/structured-data/job-posting) · [JobPosting](https://schema.org/JobPosting) · [validThrough](https://schema.org/validThrough) |
| Employer boards | Greenhouse exposes a posting URL, requisition ID and update time. Lever has separate `hostedUrl` and `applyUrl`. Ashby distinguishes the last publication time, directory visibility, listing URL, and application URL. An Ashby direct-link-only posting can be absent from the directory view. Carry the meaning of each field through verification. [Greenhouse](https://docs.greenhouse.io/job-board.html) · [Lever](https://github.com/lever/postings-api/blob/f61aac5831a193bc66e1183c3ad102739dfd9f56/README.md) · [Ashby](https://developers.ashbyhq.com/docs/public-job-posting-api) |
| Behavioral evaluation | CheckList evaluates behaviors in addition to aggregate accuracy. Separate form evidence by family and by deliberately changed conditions such as role identity, sibling control values, upload state and expected manual stops. WebArena and BrowserGym motivate test environments with distinct web tasks and reproducible states. Use the existing offline fixture and frozen truth infrastructure. [CheckList](https://aclanthology.org/2020.acl-main.442/) · [WebArena](https://webarena.dev/) · [BrowserGym](https://github.com/ServiceNow/BrowserGym/blob/62a678feefaff0f93e9bab03f51c5402a1e1db00/README.md) |
| Browser observations | Playwright documents actionability conditions such as visibility and receiving events. A control can pass those conditions while its value, destination or role remains unverified. Keep independent downstream checks on the supported review surface. [Playwright](https://playwright.dev/docs/actionability) |

## Round 3 · Where a passing observation stops

Schema.org defines `url` as the address of the item. JSON-LD allows absolute identifiers and relative references resolved against a base. The listing reader extracts a bounded subset of JSON-LD and has no captured context resolution. Treat unresolved declarations as manual review and test query and fragment changes because they can identify a different role. [Schema.org url](https://schema.org/url) · [JSON-LD 1.1](https://www.w3.org/TR/json-ld11/#node-identifiers)

WebArena uses programmatic checks of functional outcomes. HELM reports multiple metrics over shared scenarios and calls out missing coverage. Apply the same discipline to the existing frozen cases. Record expected end state and observed end state, count an overall verified case only after the runtime gate passes, and retain errors and interruptions in their original denominators. Compare configurations on the same inputs when each has complete receipts. [WebArena paper and project](https://webarena.dev/og/) · [HELM paper](https://arxiv.org/abs/2211.09110)

Four of five page captures in this round returned substantive expected content. The HELM Classic dashboard returned HTTP 200 without the expected content. Its failed receipt is retained and the authors' paper supplied the evaluation methodology. [HELM Classic](https://crfm.stanford.edu/helm/classic/latest/)

## Round 4 · Expand the development form families

All four primary pages returned the expected content with HTTP 200. W3C recommends grouping controls by purpose and using distinct stages for longer forms. Playwright anchors frame locator operations to a specific owner. HTML's required checkbox semantics expose an independently observable invalid state when unchecked. Use these sources to design independent inputs and expected outcomes. [W3C grouping](https://www.w3.org/WAI/tutorials/forms/grouping/) · [W3C multi-page forms](https://www.w3.org/WAI/tutorials/forms/multi-page/) · [Playwright FrameLocator](https://playwright.dev/docs/api/class-framelocator) · [HTML required](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/required)

1. Extend the schema 6 freezer with revision 2 containing the three existing cases and three additional families. Reproduce revision 1 and confirm its original digest.
2. Add a German applicant email inside a same-origin iframe. Bind the independent selector to the owner and embedded document, and verify the displayed email on the parent review page.
3. Add two editable document stages with different controls. Check required fields and the recorded order of both editable documents, then verify both values in the final review.
4. Add a candidate contact and separate required data-retention consent. Confirm the unverified checkbox remains unchecked and the review control remains disabled after the supported contact is entered.
5. Replay only the declared archive bytes through headless Chromium. Independently verify every required control and transition, block unexpected network, qualify the native input staging for all six cases, and report uncollected compiled-model receipts. Record observations before using the new cases for tuning.

## Round 5 · Verify the address after navigation

The URI standard describes path and query as possible parts of resource identity and a fragment as a reference to a secondary resource. Greenhouse's documented response includes different jobs on one employer path with distinct `gh_jid` values. A role identified by its query or client-side fragment needs the same check as a role identified by its path. The RFC capture returned the expected HTTP 200 content. [URI standard](https://www.rfc-editor.org/rfc/rfc3986.html#section-3.4) · [Greenhouse examples](https://docs.greenhouse.io/job-board.html)

Use full parsed URL equality in the same-origin redirect checks shared by listing import, read-only application checks, and form inspection. Route an address change through the existing review outcome and keep destination values out of warning text. Retain the original selected link for manual review. Verify an unchanged address, changed role query, changed fragment, changed path, and another origin. Use a fictional driver to verify that a same-path query change at a followed application link reaches review before any field action. The conservative check may require review after a tracking-only rewrite. Treat verified tracking equivalence as a future source-specific improvement backed by independent fixtures.

Carry the board fetch time through the discovery worker's result queue. Stamp the observation when the source response arrives, then keep newer saved listing content and application routes if an older response is collected afterward. Exercise a buffered response with a fixed timestamp, a later observation with changed details, and an older response that would otherwise restore a prior route. Account for skipped observations in the discovery summary.

Native page receipts and initial setup logs are under the ignored `target/competitive-2026-11-30/` and `target/competitive-*.log` paths. The qualified crawler was Crawl4AI `0.9.5+flitzzip.portable2` with robots checks enabled. The distribution Python lacked `ensurepip` and the successful captures used managed Python 3.13.18. The linked commit SHAs pin the repository sources. This research used anonymous read-only documentation access. Application discovery and candidate workflows require their own qualification.

## Ranked implementation

The immediate order reflects the effect of a confirmed failure and the work that can be verified on this host. R02 remains the first open release gate. The hardware-dependent checks can continue when the reviewed runtime and Windows hosts are available.

1. **Tie structured job facts to the reached listing (R07).** In `candidate_task.rs`, check a declared JobPosting URL against the address the browser actually reached before using the title, employer, identifier, salary or dates. Preserve the role-bearing query and fragment. Accept an exact parsed URL and the equivalent JSON-LD identifier representation. A missing declaration leaves existing extraction available. An unresolved or conflicting declaration stops automatic import and replaces saved structured values with a review reason. In the evidence panel keep independent provenance and search attribution accessible. Exercise exact matches, legacy declarations, wrong role, changed query/fragment, missing identity and reopened saves. Successful fixtures establish that the specific false-association cases now stop for review.
2. **Select the best saved observation and show its scope (R07).** Read the metadata of the source-only, first image and follow-up image captures. Prefer the latest dated observation of the exact current URL with retained structured data. Check title, employer and known requisition against the saved role before presenting salary or dates. Preserve an earlier capture when the newer one retained no structured scripts and flag older values explicitly. Attribute search reports to the request that produced them and keep the original deadline and time zone language. Verify exact URL versus historical selection, equal or unknown timestamps, a role change at a reused URL and a newer conflicting declaration. In the later public cohort separately label listing reachability, publisher date, form, manual barrier and current status. Keep the existing 12-query and 60-route acceptance minimums, count inaccessible candidates, and measure precision against independent labels.
3. **Carry qualification through the compiled panel (R02).** Regrade saved receipts with the existing independent expected workflow, binary and reviewed-model inputs. Use an overall qualified result for successes and retain unqualified workflow observations and critical errors so rejected runtime evidence cannot inflate release counts. Exercise a case whose workflow meets the key but used a different runtime configuration, a verified case, a wrong-value case and an interrupted collection. Review changes using the three frozen development journeys. Advance to 18 development journeys across six families, then freeze the separate 60 eligible and 24 manual/failure cases with the existing diversity and acceptance criteria. Report all attempts and the identity-bound denominator before comparing runtimes.
4. **Make the next decision traceable (R08, R03–R06 and R09).** For one independently labeled whole journey, verify eligibility concerns separately from fit, pin supported facts and the reviewed PDF digest, and connect observed field values or a manual stop to the selected role. Reuse existing fit, document, replay and attempt records before adding UI. Then vary a hard constraint, a paraphrase, an unrelated fact and a similar but distinct role. Measure false qualification, false merge, missing evidence and review time, with the existing held-out and duplicate-label gates. Expand to new independently shaped families after the first slice exposes what still fails.
5. **Qualify release behavior (R01, R10–R14).** Run the same evidence flow through recovery, cancellation and repeated work, then through the reviewed 64K native model, Windows isolation and clean installer hosts. Record elapsed time, memory, process teardown, exact artifacts, software checks and unresolved findings for the release decision. A synthetic Linux pass supports the corresponding portability contract only.

For comparison against another project, use identical independent jobs and candidate facts and the documented workflow of each tested version. Record usability and correctness including time to reject a stale or wrong-role lead, time to reach a reviewable application, missed manual barriers, unsupported facts, user corrections and transfer of the exact reviewed PDF. Expose both coverage and errors. The evidence can support scoped comparisons on those tasks.

## Development panel revision 2

Headless Chromium 156.0.8078.4 passed all six fictional cases across 12 archived document requests, with zero unexpected requests or page errors. It checked the German applicant contact within its iframe and again on the parent review page. It checked both editable document stages and the review of both values. In the consent case it entered the known contact, left the checkbox unchecked and observed the disabled review control. All four review pages kept delivery disabled. [Preflight and compilation commands](FORM_EVALUATION.md#fictional-development-panel)

The compiled input loader verified all six archives. Tests rejected changed iframe archive bytes and reproduced the revision 1 corpus digest from the generator. Revision 2 contains four eligible final reviews and two expected manual stops, with six compiled receipts still missing. [Revision 1 evidence](g1/FORM_DEVELOPMENT_PANEL_2026-11-30.md)

| Revision 2 artifact | SHA-256 |
|---|---|
| Frozen schema 6 corpus | `ba7f7a102dab12f91ef7e8a5d16358abf2eb28b21acc74b430541ccead55e634` |
| Browser preflight receipt | `da997f2d36dfffd84f4439a0646b4f6f216ca9e1f6aed295eeaa22324b4cfa77` |
| Compiled panel receipt accounting | `6b9d20c32075543d3efe1272e859368b154883aea2a7f21eccb440fef798e2f5` |

## Verified cloud checkpoint

The implementation checkpoint is `292be3f39eeba82583ba50f6906ab6e07218146c`. The source checks cover URL binding, newer and historical captures, redirect review, preserved board fetch time and runtime qualification accounting. The research retained 27 page attempts with 26 usable captures, plus six commit-pinned repository documents.

| Check | Observed result |
|---|---|
| Locked Rust workspace tests | 1,420 passed, zero failures and 324 opt-in tests ignored in the default suite |
| Read-only browser redirect fixtures | Both explicitly enabled local fixtures passed |
| Rust formatting and warnings-denied library Clippy | Passed |
| JavaScript UI | All 170 scripts passed |
| Python tool suites | 141 collected, with 122 passed and 19 skipped |
| Optimized Linux build | Passed with the same warning inventory as the preceding cloud build |
| Headless workspace reopen | Both launches exited cleanly. The saved fictional job reopened and both loopback listeners closed. |

The optimized app SHA-256 was `c0f3210a42f5187ae5e418b3e344ff2ad3023b8f553e9578fd31d8cac4aa4471`. Its lifecycle receipt SHA-256 was `6c8ec7f2c3e6e60c461c5e19676b7ff12df52f2575627daa7311bda1976e483b`. The closing scoped process check found no active owned executables and about 16 GiB of available RAM.

The reviewed 64K Windows model run, DPAPI capture persistence, AppContainer containment and clean installer qualification remain open. Validate the independent retrieval and application-route cohort and the held-out form and fit cases before making comparative quality or release claims. [Active development queue](ACTIVE_DEVELOPMENT_PLAN.json)
