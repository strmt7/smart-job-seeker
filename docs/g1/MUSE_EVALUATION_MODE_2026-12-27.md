# Independent Muse evaluation | 27 December 2026

The [procedure](../FORM_EVALUATION.md#independent-muse-evaluation) now has a
separate launcher and receipt format for the independent assessment.
The [historical transfer](FORM_INTAKE_COMPARISON_2026-12-26.md) is still
unverified. No new independent application has been scored.

## What ran

On Windows, the command parser and preflight checked the five recorded
development corpora against a disposable input set made with the test
fixture builder. The five corpora contained 62 records across overlapping
revisions. The control had 60 eligible journeys, 24 expected manual stops,
ten families and two locales. All declared document references resolved.
No exact overlap was reported. Removing a required development panel
stopped preflight with exit 2.

The grader received an empty first segment. It returned 1 and counted all
84 cases as missing. The synthetic input tree and report were removed.
This exercised the program's preflight and negative grading path. It did
not exercise model inference or demonstrate independent authorship.

The focused suite passed 224 tests with Python 3.13 and Pillow 13.0.0.
It covered form intake, the compiled controller, direct rehearsals, candidate
PDFs, staging, grouped pixels, mixed reviews and plan verification. Controls
included changed model or build identity, a different browser, reused and
misordered segments, developer settings, a simulated launch refusal, a
simulated interruption and a closed manual stop with no model generation.
Tests used fictional evidence. A native independent trial remains outstanding.

The updated grader also reproduced the [matched development reports](MUSE_COMBINED_PANEL_2026-12-27.md#matched-default-comparison)
and [two rebuilt application checks](NATIVE_CHOICE_AVAILABILITY_2026-12-27.md)
from their retained inputs without running Muse again. The parsed report
contents matched, including comparative counts. They retain their development
status and provide no additional independent cases.

## Evidence boundaries

The development and evaluation commands use the same compiled workspace.
Only the separate evaluation command accepts the independent profile. Each
segment receives a fresh identity. The next manifest binds the previous
receipt bytes. Scoring checks the chain against the actual retained files
and rechecks the build and tool identities against the original checkout.
Direct and earlier development receipts cannot be promoted in place.

The design follows [held-out data guidance](https://scikit-learn.org/stable/common_pitfalls.html#data-leakage)
and compares [Inspect's evaluation sets](https://inspect.aisi.org.uk/eval-sets.html)
with reports of [metadata loss on resume](https://github.com/UKGovernmentBEIS/inspect_ai/issues/4539)
and [cached outputs crossing model identities](https://github.com/EleutherAI/lm-evaluation-harness/issues/4063).
Those reports suggested regression cases. They establish no defect in
Smart Jobseeker. No third-party service or runtime was added.

Hashes establish consistency with recorded inputs. The reviewer must
separately attest authorship, exposure history, template independence,
the chosen source revision and authorized scope. Keep every repeat and
failure. The measured thresholds alone cannot establish release readiness.
