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

Run the existing `trace_native_fit_and_evidence_controls` test with an owned
runtime and an exact copy of the input file in the isolated qualification
directory. The test invokes the production assessor for all five cases. Pass
its `semantic-results.private.json` to `tools/grade_fit_panel.py`. Preserve
the controller's source, native artifact and process receipts alongside the
grader output. The grader checks the complete source span, exact candidate
fact, scoring version, weight, score and range. Unrecorded cases stay in the
denominator. The panel requires complete reasoning traces and a recorded
runtime shutdown before it qualifies. Each retained call must match the
reported context, completion allowance and reasoning effort. A case with
omitted diagnostic records cannot qualify. The runtime's verified completion
count must reconcile with the case records.

The three grader tests passed with synthetic outcomes. They cover the expected
score relationships, false credential credit, a shortened requirement, a
duplicate criterion, an incomplete run and a report with the wrong input hash.
Two further tests passed for omitted records, mismatched settings and an
unreconciled completion count. Live panel results and a matched comparison run
remain open.
