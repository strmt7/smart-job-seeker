# Strata fit assessment on Windows

The [development profile](../RUNTIME_SETUP.md#job-fit-assessments) now runs
the fit scorer on Qwen4 Compact. Search and fit share process ownership,
artifact checks, GPU and host memory guards, the renderer and the token parser.
Each assessment opens one verified engine and closes it before returning.
An independent task starts fresh. This profile handles structured text only.

```mermaid
sequenceDiagram
    participant App as Rust fit task
    participant Model as Owned Strata session
    participant DB as Encrypted workspace
    App->>DB: Read job, reviewed facts and preferences
    DB-->>App: Inputs bound to a digest
    App->>Model: Start private worker and one HIP engine
    loop Each required review
        App->>Model: Numbered prompt
        Model-->>App: Numbered object, usage and stop evidence
        App->>App: Check quotations, evidence and contradictions
    end
    App->>Model: Finish and collect totals
    Model-->>App: Engine exit and final receipt
    App->>App: Verify process exit and owned group cleanup
    App->>DB: Check inputs again and save the assessment
    DB-->>App: Saved score, range, rubric and model profile
```

The [Rust adapter](../../apps/web_app/src/strata_runtime.rs) starts reading
worker output before the first request. Frames are bounded to 256 KiB and
numbered within the session. A complete answer with malformed JSON can enter
the existing scorer's bounded repair path. Broken framing, missing reasoning,
truncation, cancellation and a failed exit invalidate the session. The
[worker](../../apps/web_app/src/strata_runtime.py) keeps reasoning text private.
The scorer still validates the meaning of the structured response and computes
the percentage from the evidence weights.

## Frozen workflow

Run `tools/qualify_search_model.py --case fit --lifecycle` with the selected
engine, pack and tokenizer. The [shared evaluator](../../tools/qualify_fit_workflow.py)
checks the [frozen input](../../tools/tests/fixtures/fit/workflow-input.json),
[expected criteria](../../tools/tests/fixtures/fit/workflow-truth.json) and
[licence change](../../tools/tests/fixtures/fit/workflow-licence-control.json)
separately. The app receives the fictional job and qualifications only.
The executable SHA-256 for the measured baseline was
`3c58be0ef56c1830851869dadd4658c38d41aa36882b7d065e654235fcaa29d3`.

The expected score was 55% with a 40–70% range. The candidate had 18 of
36 required months, wrote commissioning reports in French, and reconciled
record discrepancies. A road-safety course did not establish possession of
the required licence. The rubric assigned four supported points, three
contradicted and three unknown. The midpoint gave half credit for each
unknown point. Three consecutive baseline assessments matched all four
criteria, citations, weights and numeric checks. Reopening the app preserved
the rubric. Each assessment used seven successful calls and 3,561 generated
tokens with zero invalid answers.

| Trial | Native decode ms | Tokens/s | Assessment seconds | Lowest sampled free RAM GiB |
|---|---:|---:|---:|---:|
| Initial corrected fit run | 59470.4 | 59.76 | 88.206 | 26.85 |
| Repeat before fixture correction | 58553.4 | 60.70 | 87.450 | 22.72 |
| Fresh paired baseline | 58465.3 | 60.79 | 86.010 | 26.84 |

Rates exclude one initial token per call and use summed native decode time.
Assessment time includes preparation, model loading and cleanup. Other host
activity varied. These are observations from one RX 9070 XT and one fictional
role. The three trials are repeated measurements, not independent jobs.

## Paired application result

The final tested app, SHA-256
`c3e99c00415986bf06e8bae00f71ab6c0fcb5c4c9cd574e0f15b89928579a7c1`,
passed the frozen baseline and changed-evidence control. Adding only a
current Category C licence changed its status from unknown to supported.
Duration remained contradicted, and the alternative language and reconciliation
criteria remained supported. The prior assessment was current on reopen,
stale immediately after the edit, and replaced by a current assessment after
rescoring. The saved input digest changed and the runtime profile stayed fixed.

| Evidence | Score | Range | Calls | Generated tokens | Decode ms | Tokens/s | Assessment seconds |
|---|---:|---|---:|---:|---:|---:|---:|
| Original | 55% | 40–70% | 7 | 3561 | 58888.9 | 60.35 | 86.827 |
| Licence added | 70% | 70–70% | 7 | 2974 | 49995.4 | 59.35 | 78.478 |

The grader verified all 14 ordered calls, stop reasons, reasoning presence
and usage totals. Both workspace launches exited normally with closed
listeners. The supervisor took 170.696 seconds including both launches
and cleanup. Minimum sampled available RAM was 26.40 GiB. Maximum sampled
adapter usage was 14.12 GiB including other programs. A narrow score range
means the rubric has no unresolved weight. It does not imply hiring certainty.

## Separate evidence checks

The [source-bound evidence test](../../apps/web_app/src/fit_semantic_qualification.rs)
used the [existing five fictional cases](../../tools/tests/fixtures/fit/assessment-cases.json)
and [separate expected judgments](../../tools/tests/fixtures/fit/assessment-oracle.json).
It passed all 15 pairs, including two missing credentials with workshop
distractors and two explicit shortfalls. Inventory paraphrases and the
added credential share a role family. The test supplies an individual
requirement and candidate fact to the model. It measures the comparison
step only. It does not measure evidence selection, overall job scoring or
application completion across those five cases.

With the [fit environment](../RUNTIME_SETUP.md#job-fit-assessments) configured,
run the following command separately from other GPU workloads.

```powershell
./apps/web_app/scripts/build-windows.ps1 -Test -Ignored -TestFilter strata_evidence_panel -NoCapture
```

The run took 88.08 seconds and verified 15 generations, 6,314 prompt tokens,
3,410 generated tokens, no malformed answers and normal engine exit.
No expected status was included in a prompt. The case and fact selection
used the oracle to isolate the specific relationship under test.

## Failures retained

- The first interactive search stalled because the output pump started too
  late. The owned headless app was stopped and its process tree exited.
  The corrected search lifecycle passed, including cancellation, restart
  and stale inputs. A two-message child-process test covers the deadlock.
- The first fit attempt failed during structured extraction. The revised
  request specifies one JSON object. The parser accepts a single object
  or one complete JSON code block and refuses extra prose or duplicate keys.
  The earlier failure remains outside the three corrected baselines.
- The first changed-evidence replay reused a loop variable and attempted to
  insert an existing qualification. The app refused the duplicate. That
  trial only establishes baseline and reopen behavior. A regression now
  checks the exact fact sequence sent by the shared harness.
- The corrected harness then found a real model regression. With the new
  licence the scorer correctly accepted it but downgraded the unrelated
  record-reconciliation skill to unknown. The score was 65% (60–70%)
  against the expected 70%. The adapter used the generic inference trait
  default for a caller-supplied schema, losing the names and allowed values
  of the evidence review fields. The revised adapter includes the complete
  schema in that request. A prompt constraint requires independent result
  validation even when the model follows it.
- The first run with this change stopped at the host memory guard while a
  separate compilation was running. No score was saved. The observed message
  does not distinguish an unavailable sample from a reserve or delta violation.
  The build completed before the isolated retry. Resource limits did not change.
- Providing the schema alone left the changed score at 65%. The final
  evidence request also distinguished contextual text from the two
  sources eligible for verbatim quotations, named all fields and specified
  how to handle exact punctuation and more specific descriptions. The
  independent evidence review validated one disputed pair and passed it
  to the existing component check. The rubric, oracle and source matching
  rules were unchanged. The runs do not isolate which wording change helped.

No public job queries, employer interactions, external messages or submissions
were part of this test. Semantic selection over larger fact pools, unfamiliar
jobs, long contexts and vision need separate evidence before broad adoption.
