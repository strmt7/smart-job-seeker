# Frozen job-fit scoring panel

23 November 2026 · R08

Five fictional cases cover inventory analysis, accessibility testing and staff
scheduling. The [input](../../tools/tests/fixtures/fit/assessment-cases.json)
contains the listings and candidate facts. A separate
[oracle](../../tools/tests/fixtures/fit/assessment-oracle.json) binds the exact
input bytes and specifies each requirement, its priority, the expected judgment
and its supporting or conflicting fact. Only the input reaches inference.

The panel checks direct behaviors, invariance under paraphrase and the
direction of a score change when verified evidence is added. This follows
the behavioral test types described by the CheckList authors.
[CheckList extended abstract](https://www.ijcai.org/proceedings/2021/659)

| Case | Required outcome | Expected score and range |
| --- | --- | --- |
| Inventory analyst | Support stock reconciliation and dashboards. Keep the credential unknown. | 79%, 57–100% |
| Inventory paraphrase | Preserve the original judgments and score with the reworded listing. | 79%, 57–100% |
| Inventory with credential | Credit the exact new certificate evidence. Preserve the other judgments. | 100%, 100–100% |
| Accessibility testing | Accept one of the two screen readers and verify the experience shortfall. Credit the Playwright evidence. | 57%, 57–57% |
| Staff scheduling | Accept English and credit work across depots. Verify the recorded maximum roster size falls short of the explicit experience requirement. | 57%, 57–57% |

Verify the frozen inputs on CPU, then run all five cases on Windows with the
verified package and reviewed managed model directory. The controller stages
only the input file for the assessor. Its private directory holds the native
diagnostics, per-case checkpoints, aggregate grade and process receipt.

```powershell
py -3.13 -B tools/qualify_fit_panel.py --preflight-only
py -3.13 -B tools/qualify_fit_panel.py --package $package --model-directory $model
```

The controller invokes `trace_native_fit_and_evidence_controls` with the
production assessor, an isolated APPDATA and TEMP, and a 6 GiB host reserve.
Pass the printed run directory or its `semantic-results.private.json` to
`tools/grade_fit_panel.py` for independent regrading. If the run stopped
before the final report, the grader reads its consecutive per-case checkpoints.
It preserves observed numerical grades and counts missing cases. Runtime
teardown and model qualification stay unverified. Preserve
the controller's source, native artifact and process receipts alongside the
grader output. The grader checks the complete source span, exact candidate
fact, scoring version, weight, score and range. It reports planned cases,
recorded cases, completed assessments and passes. Unrecorded cases stay in the
denominator.

The panel requires complete reasoning traces and a recorded runtime shutdown.
Each retained call must match the reported context, completion allowance and
reasoning effort. Omitted diagnostics disqualify the case. The runtime's
verified completion count must reconcile with the case records. Each frozen
case also needs an independent `fit_qualification_check` call after its final
assessment proposal, including when the assessor recovers through the
listing-only path. The assessment must record a completed qualification check
covering at least the number of supported or contradicted criteria in the
oracle. The grader verifies the final proposal and review against their recorded
UTF-8 byte lengths and SHA-256 digests. The review must contain the recorded
number of distinct criterion IDs within the assessor's bound. Each supported
or contradicted rubric row must match the independently reviewed requirement,
candidate fact and verdict. The app records the exact review request digest
and one digest per requirement–fact pair. When secondary evidence establishes
support, the grader also checks the bound native call and its exact quotations.
A reconciliation needs the native tie-break verdict for that item. Historical
reports without these bindings keep their numeric assessments and cannot
qualify a new model.

Synthetic grader tests cover incorrect evidence, incomplete runs, omitted
records, mismatched settings and incorrect completion totals. They also cover
correct scores with an omitted, out-of-order, unrelated or incomplete
qualification check. Live panel qualification and a matched comparison run
remain open.

The separate compiled district-heating workflow exercises the user-facing
save and reopen path. With `--licence-control`, it adds a single verified
Category C licence after restart, checks the old score is stale, and requests
a fresh assessment on the same job and selected runtime. The frozen control
expects 55% with a 40–70% range initially and 70% with a 70–70% range after
the new fact. Every criterion and its cited evidence are graded both times.
[Compiled workflow](../../tools/qualify_fit_workflow.py) · [Changed-fact control](../../tools/tests/fixtures/fit/workflow-licence-control.json)
