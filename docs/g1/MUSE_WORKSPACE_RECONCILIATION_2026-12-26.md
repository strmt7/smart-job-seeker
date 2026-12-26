# Muse workspace review, 26 December 2026

R02 remains open. This review follows one path from model selection to
an independently graded browser result. The inventory covered all 16
workspace members. Code changes concentrate on the Windows app, local
workspace, qualification tools and their shared contracts. This review
does not certify every line or establish a release date.

## What changed

1. **Settings and setup.** The workspace determines the active engine
   before exposing file management. A Strata request takes its assets
   from the active registration, even when the workspace has an older
   file selection. Keep the saved choice and its checks intact. Reject
   stale file installation and reset requests in the server too. A
   profile check must name the active model, complete two generations,
   verify vision and close its session. Its result cannot overwrite a
   historical file check.
2. **Execution.** Search, fit, mapping, history and visual review resolve
   the same profile. The Rust client and Python launchers protect at least
   one tenth of visible physical memory, rounded up. Invalid measurements
   stop admission. A stricter per-operation requirement still applies.
   The installed server checks cold-start capacity independently. A client
   using a verified live instance does not charge the entire model again.
   Strata owns admission across projects. Avoid adding work when another
   project is busy. Disconnect the client and leave the shared server alone.
3. **Evidence.** A verified page without editable fields can terminate
   before the first generation. Check the expected manual outcome and
   record zero model completions. In the direct development path, rebuild
   the job-specific candidate binding from the frozen contacts, manifest,
   staged candidate and original corpus. Regrade the native result and
   screenshots. Reject altered settings, receipts and mixed builds.
   Keep missing cases and failed starts in the denominator.

The [Windows physical memory counters](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information)
and [Windows Job limits](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_extended_limit_information)
describe different quantities. A Job commit limit does not reserve
physical RAM. Periodic sampling cannot prevent a sudden spike from
another process. The [Strata admission implementation](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/serve/server.py#L5817-L5846)
and [local request measurements](STRATA_QUEUE_2026-12-26.md) establish
one generating request and two waiting places on this installation.

## Windows observations

The pre-fix Windows web suite reported 1,179 passes, one failure and
236 ignored tests. The saved-file receipt test used the active Strata
entry point with a receipt for a different engine. The same test failed
on the preceding main revision in CI and coverage. Exercise archived
checks independently and test the active Windows route with a previous
custom selection, including wrong-model and stale-revision failures.

After the change, all three model preference tests and 45 focused
runtime, setup, capture and replay tests passed on Windows. The focused
selection also matched 12 opt-in tests that remained ignored. Workspace
Clippy passed for all targets with warnings denied. The 202 UI test
files passed. The Python suite ran 367 tests with two skips. The 83
corpus tests passed again after adding negative checks for unobserved
comparison settings. [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/52000879588)
and [coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/52000879617)
subsequently passed for `6c0ad728`. These runs precede the worker changes
described below.

The revision 7 fictional closed-vacancy rehearsal passed the native
runner and independent regrade. The result was one correct manual stop,
zero model calls and 19 missing cases out of 20. The run preceded the
workspace refactor. Do not mix it into a new build's results. The
minimum sampled available physical memory was 8,675,139,584 bytes
against a 6,830,538,752-byte reserve. Peak Job commit was 5,063,135,232
bytes. These observations include the test harness.

- Frozen development corpus SHA-256 `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399`
- Direct receipt SHA-256 `0c0dce0c325b20c7415a204e8ddaf4d344fa0cfc40d94cb6153c866fe18a0ab3`

## Capacity checks before model verification

The installed worker previously read the entire engine, weights, drafter
and optional projector before discovering that a queue was full or a
cold load would not fit. It now checks capacity after binding the small
registration and interpreter. On the active installation, a read-only
probe of the shared Muse listener took 68 ms in one observation. This
measures process, telemetry, status and memory checks only. The probe
made no generation request and did not reserve a place in the queue.

An admitted workflow still checks every file. Compare the listener
before and after verification using [process identity](https://psutil.readthedocs.io/en/latest/#psutil.Process)
and repeat the capacity check before each generation. If a previously
shared listener disappears, stop the request. Tests cover a full queue,
insufficient cold and warm memory, a competing engine, invalid status
and a replaced listener. No separate queue or persistent worker is needed.

On the new build the same closed vacancy passed again with zero
generations. The outer Windows Job peaked at 4,722,663,424 bytes of
commit including the rebuild. All 154 host samples succeeded and the
lowest observed available physical RAM was 18,744,991,744 bytes.
Direct receipt SHA-256 `0f38e68ffbfa2ed563a2ebc0eacb6b91b9cfad153378b262dfdf0fb6115d5460`.
The result remains a manual stop without model credit.

## Final review and native token accounting

The first deferred-validity replay reached a read-only review page. It
failed in the client on generation eight with a prompt-count mismatch.
Ten fictional screenshots survived. The grader correctly gives this
attempt zero credit. Receipt SHA-256
`378cb84cce9562a6a5a9aa6a8421362a56c0fa66eee33d76001162030adc49e2`.
The shared listener stayed available. Peak client Job commit was
276,398,080 bytes, excluding the existing server. Minimum available
physical RAM was 19,826,667,520 bytes.

An [earlier vision report](https://github.com/Niko1221/Strata/issues/11109)
described square image resizing. The [tagged image encoder](https://github.com/Niko1221/Strata/blob/v0.2.44/engine/src/glimmer/glimmer_vision.cpp#L1482-L1558)
uses a rectangular grid. The final 1,280 × 900 viewport contributed 988
image positions. Replaying only that fictional frame and its schema
against the live tokenizer gave 646 tokens before expansion and 1,635
after expansion. Two diagnostic requests on the same loaded server
isolated the discrepancy. Their reduced output budgets deliberately
exercise the transition and are excluded from workflow scores.

| Output budget | Reasoning tokens | Generated tokens | Native prompt count | Extra prefix |
|---:|---:|---:|---:|---:|
| 1,024 | 512 | 549 | 2,153 | 518 |
| 1,536 | 1,024 | 1,082 | 2,665 | 1,030 |

[Control reserves room for the answer](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/serve/server.py#L7866-L7887).
When the budget is reached, it [continues from the generated prefix](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/serve/server.py#L8491-L8554).
The [Muse channel markers](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/serve/muse_dialect.py#L70-L78)
use seven tokens in this tokenizer. One is included in the reasoning
counter. Both probes gave exactly the expanded prompt plus reasoning
plus six. A [community report](https://github.com/Niko1221/Strata/issues/11349)
describes a different failure with tools at this boundary. It does not
establish that these forms used tools or that the final answer is valid.

Validate the marker sequence with the active tokenizer when counts
differ. Require an exact image budget transition, native totals, a
valid answer and agreement between Rust and independent grading.
Preserve the engine's second count as `continued_prompt_tokens` on
the image frame. Charge original input and generated tokens once.
Reject unexplained differences. The grader now uses the registered
524,288-token context for the input bound. Keep the 8,192-token image
generation budget and the 4,096-token minimum generation allowance.
The updated implementation passed 152 focused Python tests and 11
Windows Strata runtime tests with two opt-in tests ignored. Workspace
Clippy and Rust formatting passed.

## Next acceptance checks in impact order

1. Run an editable development journey through Muse when the host is
   available. Record the source and runtime identity, first failure,
   stage, native value, screenshot agreement, queue and teardown. Check
   interruption with an owned client. Verify the shared server survives.
2. Cover frame ownership, conditional redraw, late changes, repeated
   history and ambiguous contacts. Reproduce each failure with the same
   input. Repair the common cause and retain a negative control. Keep
   [earlier Qwen observations](RECORDED_CONTROL_CHANGES_2026-12-26.md)
   separate, including the failed ordered-employment start.
3. Collect the complete 13-final and seven-manual development panel on
   one build. Compare detail scaling and entry ordering independently.
   Track false-ready outcomes, untouched unknowns, verified fields and
   complete journeys separately. A direct run cannot substitute for
   the rendered workspace check.
4. Review the independent 60 eligible and 24 manual inputs across
   13 families and seven locales before evaluating held-out performance.
   Preserve the freeze. Continue the other release criteria in the
   [active plan](../ACTIVE_DEVELOPMENT_PLAN.json), including packaged
   setup, cancellation and authorization. No external delivery tests.
