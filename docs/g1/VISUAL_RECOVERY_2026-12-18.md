# Visual result recovery on 18 December 2026

A model worker can finish writing an observation while the application
still has a pending review. Schema 76 adds an optional attempt identifier
to that reason. Starting an archived capture saves the reason and the
identifier in one transaction. A newer revision discards the old binding.
The worker syncs the result before publishing it without replacement.

On workspace startup, before new work starts, the application reads the
partial index in pages of 32. It loads only the expected result under the
validated job and attempt. It checks the task ID, job ID, attempt ID and
pending revision. The queue update compares that exact binding again.
A mismatched or already retired row is left alone. No archive scan or
inference is needed.

| Interrupted state | Queue outcome |
|---|---|
| Matching saved observation | Inspect the current form again |
| Matching failure | Manual review after visual failure |
| Missing file, unreadable file or invalid binding | Manual review without a verified result |
| Newer occurrence of the reason | Preserve the newer occurrence |

The Windows child-process test used five fictional tasks. One result was
complete, one failed, one file was absent, one revision was wrong and one
pending reason was superseded. The parent confirmed the three distinct
manual outcomes, retention of the newer reason, cancellation before work,
and idempotent recovery. No field or application was marked successful.

The upgrade test migrated schema 75 with an existing review. Wrong-attempt
and superseded receipts left the queue untouched. Only the matching
receipt retired the pending reason. The older unrelated reason survived.

The test uses the real storage and recovery functions with synthetic
observations. It does not kill a live application during inference or
test a power failure. Legacy reasons and sessions without an attempt
remain unbound and require manual review. Local archive contents are
advisory. Matching metadata cannot establish page freshness or prove
that a field still contains the observed value.

## Native observation replay

The isolated `contact-sections` workspace run used Strata with
Qwen4-35B-A3B-Unbound-Compact, HIP inference, CPU vision encoding,
32,768 context tokens and xhigh reasoning. At 1440 × 900 the model
transcribed both applicant fields correctly. Native readback agreed
on both. The two professional reference fields stayed under manual
review. The page identity, visual freshness and final signature were
unchanged. The browser reported zero non-read requests. A separate
process reopened the archive. Whole-host available RAM reached a sampled
minimum of 24,302,882,816 bytes over 429 observations.

The private native report SHA-256 was
`ceb0d884839897dd5c7d15ef18f51c7ee15e390a4a5a498a718ce90efc7e0c27`.
The saved visual result SHA-256 was
`51bd43b1d39a100772f6d83808adcfaa14c86fb7fe4afd560d3ffcd82d358400`.

A separate child-process test replayed that observation through the
result writer. The parent opened the temporary workspace through the
application startup path. The observation survived intact without a
freshness claim. The former session's status request returned HTTP 400.
This was a replay after a successful native run. The native worker was
not terminated during generation.

The status route now returns the task ID. The workspace checks that ID
and the acknowledged page signature before displaying a completed result.
The UI tests cover replacement during polling and the loss of a task on
restart. The latter clears the original receipt without starting new work.
## Rendered restart

The integrated run replayed the same frozen observation. After the staging
child exited with code 43, two successive launches of the compiled Windows
app opened the same private database. The first launch ended cleanly on
stdin closure. In the retained headless tab both launches showed four
review reasons. Missing and mismatched observations shared one reason.
The newer pending review survived. Labels hide internal task IDs while
resolution still carries the original reason and revision.

The port changed. The runner navigated to the new launch URL with a fresh
token. Browser storage stayed separate by origin. To test a stale receipt
it inserted a fictional task at the second origin and reloaded. Exactly
one status request occurred. The workspace cleared the receipt and showed
manual recovery advice without starting a replacement task. Automatic
reconnection and actual port reuse remain untested.

The two 1440 × 900 expanded lists produced identical PNGs with SHA-256
`fe15d0699011515967a23acf247ff8e8d3e5643323eed012706db853a252e6e8`.
The warning view showed separate action buttons. Both app processes and
the isolated browser exited with code zero. The result SHA-256 was
`f60ae60462bc8c38109d1ffeab641ec9fe7aaf77a8dde6a2b3e7d719c5ea38e0`.
No inference or employer interaction occurred during restart.
