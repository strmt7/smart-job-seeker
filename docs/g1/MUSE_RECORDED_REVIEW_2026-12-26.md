# Saved form review on Windows, 26 December 2026

R02 remains open. These checks use the frozen revision 7 fictional development
cases, an isolated headless browser and no delivery. The earlier
[direct rehearsals](MUSE_WORKSPACE_RECONCILIATION_2026-12-26.md) and historical
model comparisons have separate denominators.

## Compiled baseline

The Windows app at `bc824e9b` opened a saved listing, prepared it once,
restored the active view and reopened the saved workspace. Native and
visual evidence were graded independently of the app's completion status.
Entry ordering and detail zoom were off.

| Case | Expected and observed result | Verified fields | Model calls | UI seconds |
|---|---|---:|---:|---:|
| Closed vacancy | Manual review, no editable fields | 0 of 0 | 0 | 28.096 |
| Embedded contact | Final review | 1 of 1 | 8 | 250.361 |

This covers one of 13 eligible final reviews and one of seven expected
manual stops. Eighteen cases were unobserved on this build. Neither case
claimed a false final review. Each removed all 2,009 staged files.

The shared Muse profile reported 7,907 prompt tokens, 6,571 generated
tokens including 6,281 reasoning tokens, 48.067 s of prefill and 69.306 s
of decoding. The 94.8 tokens/s rate excludes prefill, queue time, browser
work and startup. Minimum available physical RAM sampled by the client
was 20,313,600,000 bytes. Peak client UI Job commit was 512,626,688
bytes. The shared server is outside that Job.

| Baseline evidence | SHA-256 |
|---|---|
| Frozen corpus | `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399` |
| Build inputs | `d31ffc97de3db4c0d4733284155786ac1e8ea0ccbaa56ff3db21acf21cd52fd1` |
| App | `7431e59f55921dab2225af90528c8970436a40292954a6de2cce32efb07540ec` |
| Closed vacancy receipt | `8c80a5eff45f114368477e3b69279fa9405a3a6a5ac564f2aeed73b33d232424` |
| Embedded contact receipt | `e387faf9990f59f39a5fae5de0f87e09473adc804cf463e69580397a72a48925` |

The revised grader accepted both records with the original worker
bytes restored from Git into a temporary directory. Replacing those
bytes with the new worker caused the expected profile mismatch. Source
copy, entry URL, archive inventory and bodies, saved summary and reopened
record must agree even when a manual stop used no inference. Zero model
use still needs an observed page and correctly typed native evidence.

## Changes and checks

**Late changes.** A page can change an answer on
[pointer entry](https://www.w3.org/TR/pointerevents3/#the-pointerenter-event)
while the button stays in place. A [browser automation report](https://github.com/microsoft/playwright/issues/42270)
also describes differences after replacing hovered nodes. The regression
observes the resulting value and activation counts directly. With an
unchanged schema, the fictional edit replaced the checked answer and
the app recorded zero presses and zero clicks. Four isolated Rust tests
passed, including unchanged review, swapped button, parent replacement,
mixed-form changes and a nested document transition. No real employer
page was operated.

**Long inputs.** Before the change the worker rejected a 492,030-byte
multilingual JSON line. A second limit rejected a synthetic list of
520,192 six-digit token IDs, leaving no opportunity to check the 4,096
tokens reserved for output. Test the transport separately from generation.
The [HTTP response reader](https://docs.python.org/3.13/library/http.client.html#http.client.HTTPResponse.read)
can return fewer bytes than requested. The client now checks a declared
length before and after the bounded read. Keep short responses bounded
independently of tokenizer arrays. The [runtime guide](../RUNTIME_SETUP.md)
describes the request envelope. A maximum-context generation was not run.

**Shared host.** The qualification launcher now carries a caller's
[single Cargo build job](https://doc.rust-lang.org/cargo/reference/config.html#buildjobs)
through nested qualification steps. This setting does not change test
thread counts. A busy shared engine deferred an attempted start before
creating a case directory. No additional engine or queue was started.

## Matched replay on `1edc8f0d`

The same two cases passed on the updated build with the same corpus,
profile settings and candidate inputs. They were graded as a separate
pair. Both workspaces reopened and removed all 2,009 staged files each.
The closed vacancy used zero model calls. The embedded form verified
one of one answerable fields and reached the declared final review in
eight generations. Both reported zero false readiness. The other 18
cases are still missing on this build.

The UI took 27.526 s for the manual case and 142.585 s for the embedded
form. The latter used 7,907 prompt tokens, 6,758 generated tokens
including 6,468 reasoning tokens, 19.537 s prefill and 73.670 s decode
(91.7 tokens/s). Minimum sampled available physical RAM was 18,900,205,568
bytes. Client UI Job commit peaked at 520,585,216 bytes. Another project
was using the shared service at admission. One matched pair cannot isolate
the effects of queueing, caching or host load.

| Revised evidence | SHA-256 |
|---|---|
| Build inputs | `8b2ec639aef972d6be2a55a15f27914cad09f61fafad7e1b94c103de464e2c0c` |
| App | `32ce37109a1a4712413fd4f24748d49e29ccb1caa29078d04b108894d7e8372c` |
| Closed vacancy receipt | `f477b962ae3ef597be5e774e6c9d8c3cab560d9fd35edd93f893f649a3aba364` |
| Embedded contact receipt | `788ad6cbb12d905cda0e7ed061992b38abe0ba1cecedb4763a66261ef482deb0` |

Focused checks passed for 222 Python tests and 12 active Windows Strata
runtime tests with three opt-in tests ignored. The Rust pipe test sent a
long UTF-8 prompt followed by a short request to the same worker. Workspace
Clippy and formatting passed. The late-change classification below was
developed after these two UI runs.

## What the user sees when verification fails

The first guard stopped a changed answer before pressing but mapped
the stop to an unsupported button. That reason left the saved answer
marked as verified. The revised guard preserves the cause through dispatch.

- A failed current-form readback produces `field_changed`. The app
  retires verification for the affected scope and keeps the original
  observations for review.
- A changed button cannot inherit the earlier visual decision. A
  request outside the replay takes precedence over a control failure.
- If an enclosing form cannot be verified, entry stops for navigation
  review. The app checks its answers separately after leaving the frame.
  The mixed-form test changed the enclosing applicant's answer, stopped
  before activation and verified that the supervisor's answer in the
  embedded form remained unchanged.

The contained checks covered those paths, competing parent controls,
continuation to another editor, frame-owner replacement and nested
document navigation. The source-copy UI regression verified the wording
for an answer that could no longer be confirmed. These are individual
checks. They do not measure held-out accuracy.

## Work still needed

1. Keep the 20-case compiled run on a single build. Exercise repeated
   work history, dependent selections, address resets and role-specific
   PDFs. Keep manual stops in their own denominator and preserve failures.
2. Measure repeated image-review costs in the interactive form workspace.
   A separate request for each tile can repeat model verification. Compare
   logical bytes hashed, physical reads and elapsed time. Only reuse held
   read-only files within a verified live review. Preserve per-tile
   source, model and listener checks, cancellation and ownership.
3. Check cancellation while sharing the model. Confirm the other client
   and listener survive. Keep development cases separate from the frozen
   held-out set until its review is complete.
