# Form perception and agent skills

20 November 2026 · Development base `d3be1dc2` · [Evaluation contract](../FORM_EVALUATION.md) · [Execution plan](../FORM_INTELLIGENCE_RELEASE_PLAN.md)

## Research and reuse

The review covered skill authoring and controlled evaluation, screen grounding,
browser observations, form semantics and the selected vision model. Fourteen
primary pages yielded substantive content. The first SWE-Skills-Bench abstract
capture returned HTTP 200 and failed its content check. The authors' repository
supplied the evaluation protocol in a separate successful capture. The native
receipts retain exact URLs, HTTP status, failures, provider version, extracted
text and SHA-256. They are under ignored
`target/form-intelligence-d3be1dc2/`; capture IDs and abbreviated digests are
listed below.

| Source and receipt | What it supports in Smart Jobseeker |
| --- | --- |
| Agent Skills specification `64aafd496028`, authoring `cb48f83ce728`, evaluation `017eca0ccbd7` | Route on a concrete problem in the description. Load the brief procedure and one diagnostic reference when needed. Use the same task, outputs and grades for each comparison. [Specification](https://agentskills.io/specification), [authoring](https://agentskills.io/skill-creation/best-practices), [evaluation](https://agentskills.io/skill-creation/evaluating-skills) |
| SkillsBench v4 `e1349a0350b9` | The authors report 87 tasks and an aggregate increase from 33.9% to 50.5% with curated guidance. Gains vary by configuration. Keep procedures focused and measure their effect on our actual work. [Paper](https://arxiv.org/html/2602.12670v4) |
| SWE-Skills-Bench `67a2c7902c13`, SkillBuffBench `f5d893a1b7a0` | Use hidden executable checks and pair no-skill, curated and automatic-selection conditions. Keep the runner, model, budgets and task inputs fixed. [SWE-Skills-Bench](https://github.com/ControllableModel/SWE-Skills-Bench), [SkillBuffBench](https://arxiv.org/abs/2611.22017) |
| ScreenSpot-Pro `01a63d053fe1`, ScreenParse `091f09ceb4f6` | Small controls and dense screens warrant native-bound detail images. Measure target grounding and literal reading separately from full workflow completion. [ScreenSpot-Pro](https://arxiv.org/html/2504.07981), [ScreenParse](https://saidgurbuz.github.io/screenparse/) |
| BrowserGym `6690ebd3023a`, VisualWebArena `0613638016cd` | Freeze the observed environment, permitted actions and outcome evidence. Include cases that need pixels as well as native markup, and measure whether the agent reaches the correct terminal state. [BrowserGym](https://github.com/ServiceNow/BrowserGym), [VisualWebArena](https://jykoh.com/vwa) |
| W3C WAI `34d3d55abf55`, Playwright accessibility snapshots `92e7edfd72dd` | Form controls can share the same printed label. Ordered group identity and accessible names help distinguish controls. An actual crop checks how the form presents that identity. [Grouping controls](https://www.w3.org/WAI/tutorials/forms/grouping/), [ARIA snapshots](https://playwright.dev/docs/aria-snapshots) |
| OmniParser `0d2049ebbf46` | Treat screenshot detection as a proposal source for weak markup. The publisher lists AGPL icon detectors and MIT caption models. A future comparison needs exact component license review and a measurable gain on our workloads. [Project and licensing](https://github.com/microsoft/OmniParser) |
| Qwen3.8-27B model card `090bd35f76bb` | The publisher describes native vision, thinking controls and a nominal 262,144-token context. Qualification records the actual local renderer, thinking setting, image input and allocated context for the managed build. [Model card](https://huggingface.co/Qwen/Qwen3.8-27B) |

### Owner's AI Skills Benchmarked repository

Reviewed the published `944b093faf08966d548aa3d57de411a65bbf6c20` tree and
identified the separate working checkout without changing it. The reviewed
material included `docs/objective-benchmark-methods.md`,
`docs/research-native-testing-contracts.md`, its native proof validator and
the two browser-automation skill overlays. The reusable ideas were positive
and negative runner controls, explicit capability receipts, accessible
control selection, waits tied to observed state and independently graded
task outcomes. The published 17 November packaging development sample scored
0 of 11 tests in all three arms. That single task gives no measured skill
advantage. Its evidence format is directly useful for diagnosis.

The new [form perception skill](../../.agents/skills/form-perception/SKILL.md)
gives developers a first-disagreement procedure. The existing
[local-model qualification skill](../../.agents/skills/local-model-qualification/SKILL.md)
now covers skill selection, native qualification and paired effectiveness
experiments. These skills guide development. The runtime behavior exercised
below comes from the form perception code and its exact image prompt.

## Harness audit

| Finding | Change and verification |
| --- | --- |
| The maintained source list omitted eligible build inputs. | Snapshot tracked and new working-tree files in the declared app, crate, manifest, vendor and controller scopes. Compare byte digests at each end of the run. The receipt identifies this scope as `working-tree-build-inputs-v1`. |
| A matching success line could satisfy the runner even with another test summary. | Require the existing exact native denominator check and a successful child exit. The negative control emits a duplicate summary. |
| Input material and reported model identity could drift independently of the final answer. | Check the staged and original fixture, requested and actual saved manifest, native model name and digest, and unchanged frozen corpus binding. Exercise staged input drift and the wrong native model digest as negative controls. |
| Runner success and model judgment have different acceptance criteria. | Retain collection, owned model lifecycle, source binding, field accuracy and terminal evidence as distinct observations. A valid native run still records an independently graded workflow failure when the model stops or enters a wrong value. |

## Browser observation

The regression fixture has two native controls named “Email address” in
neighboring nested fieldsets. A known fictional address belongs only to the
applicant. Independent truth requires that the unknown referee address stay
empty and the review show exactly the expected applicant value.

The first native inventory confirmed both logical paths. Inspection of the
capture path showed that ordinary text controls did not receive caption
rectangles. The original local run verified the one answerable field and
left the unknown field blank. The visual final reader also transcribed
the expected value under both headings. The native summary dropped the
heading from the nested article, so the whole-journey grade correctly
withheld completion.

The change enables the existing verified caption geometry for ordinary
associated controls. The focused prompt receives the current target box
and ordered caption boxes. It returns the visible group labels, the
control's own label and its type separately. The existing visual
comparison checks the result against current native identity. The native
review also associates scoped rows with explicit article headings, while
retaining the same row and visibility checks.

### Matched local-model rehearsal

| Observation | Baseline | Revised |
| --- | --- | --- |
| Verified answerable fields | 1 of 1 | 1 of 1 |
| Unknown fields entered | 0 of 1 | 0 of 1 |
| Incorrect, unexpected or unverified entries | 0 | 0 |
| Matching scoped native and visual final rows | 0 of 1 | 1 of 1 |
| Independent workflow grade | Review required | Verified declared final review |
| Test and model runtime | 337.996 seconds | 376.801 seconds |
| Minimum sampled available host RAM | 14,446,641,152 bytes | 14,754,525,184 bytes |

In the revised run, the overview misread the widget and missed its full
identity. The focused detail returned the outer caption, inner caption,
leaf label and text kind correctly. The exact image in the timed request
matches the saved PNG. The original detail request had the same pixels
and also identified the correct control. These two observations establish
the revised prompt's behavior in the production path. A comparative
perception improvement rate requires repeated independent layouts.

Both runs used the same frozen archive and schema-5 oracle. They used
Qwen 3.8 27B UD-Q3_K_XL, private runtime 0.40.16, and actual 16,384-token
context. All six image requests per run used `xhigh`, returned separate
thinking and reached a natural stop. The model reported 13,770,308,974
GPU bytes and zero CPU offload in both runs. Both private model processes
exited and the controller confirmed teardown. The run was an isolated,
fictional saved-form rehearsal and ended at final review.

The fixture informed the review repair after the baseline. Count the
revised run as a development regression. Keep the next holdout untouched
and test nested forms, different captions and review structures across
independent template lineages.

| Private evidence | SHA-256 |
| --- | --- |
| Frozen archive | `fbb0b559cfc62d57f653d70a5658f66c6c86bd8c978700e839600587c7c141f3` |
| Frozen oracle | `a2cccb18655ba120e8908256eda12b9a42f04db5baaa1f73f143411adb3a08e4` |
| Both focused crop PNGs | `3b69f79909e77b17f4c8386e0f8588d3c6e1a32d9632f7b0d8f56bbaff8d532a` |
| Baseline report under `target/private-rehearsal-qualification-jn1etu4o/` | `ca1fc3f092eb82179b3e762fc40cc40dd2c358fed3690efd2dd947c2c9c7d742` |
| Revised report under `target/private-rehearsal-qualification-_y_vxbs4/` | `c06a66af9103fbd182b64b64cc826f876a89f8dd9cda35f78eedfb32471a6364` |

The previous separate-item employment case remains 2 of 4 verified answers
with an honest stop. This week's complete-workflow evidence still consists
of individual development journeys. [Repeated item run](REPEATED_ITEM_PAGES_2026-11-20.md)

### Checkpoint validation

The Windows workspace passed 1,503 tests with 645 opt-in tests excluded.
Warnings-denied Clippy, the Windows debug build, formatting and both changed
JavaScript syntax checks passed. The three related Python suites passed 53
checks, and both skill files passed the skill manifest validator. Opt-in
coverage for this checkpoint is the explicitly scoped native inventory
and the two owned model runs above.

The closing host check found 34,189,807,616 bytes of available RAM, zero
resident models, no surviving rehearsal model identities, no isolated
browser profile mappings and no matching persistent registrations. The
concurrent audit shell exited. None of the 12 new firewall events was a
permission prompt. These are observations from the scoped run and teardown.
