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
