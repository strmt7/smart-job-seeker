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
comparison settings. This is focused evidence, pending a fresh full
integration run.

The revision 7 fictional closed-vacancy rehearsal passed the native
runner and independent regrade. The result was one correct manual stop,
zero model calls and 19 missing cases out of 20. The run preceded the
workspace refactor. Do not mix it into a new build's results. The
minimum sampled available physical memory was 8,675,139,584 bytes
against a 6,830,538,752-byte reserve. Peak Job commit was 5,063,135,232
bytes. These observations include the test harness.

- Frozen development corpus SHA-256 `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399`
- Direct receipt SHA-256 `0c0dce0c325b20c7415a204e8ddaf4d344fa0cfc40d94cb6153c866fe18a0ab3`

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
