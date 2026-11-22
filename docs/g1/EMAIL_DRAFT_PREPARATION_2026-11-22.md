# Responsive local email draft preparation

22 November 2026 · [Application archive qualification](APPLICATION_ARCHIVE_READS_2026-11-22.md)

On Windows, the workspace server validates the job, candidate revision,
attachments and connected sender before admitting a draft. An owned process
opens the selected database read-only, checks visual and export receipts,
builds the MIME message and writes the attempt files. Its private result pipe
returns a digest-bound receipt and the exact saved message. The workspace
checks the original inputs again before returning the download and recording
any review reasons. The existing Gmail re-review flow continues to bind new
approval to the current context and the saved message bytes.
[Draft preparation](../../apps/web_app/src/email_prepare.rs) · [Windows worker](../../apps/web_app/src/email_prepare_worker.rs)

Draft preparation searches bounded attempt metadata and export receipts. Job
listing captures and page-copy summaries stay outside attachment provenance
lookup. The attempt appears as incomplete until the original listing, selected
materials, review evidence and MIME bytes have been saved. A completed local
record remains available in history if a later input change prevents a pending
download. A timed-out worker must exit before the next worker starts.
[Attempt record](../../apps/web_app/src/attempt_record.rs)

## Compiled Windows qualification

The comparison used copied encrypted workspaces, a fictional job and a
fictional PDF imported through the normal document upload. At the `a40a396d`
baseline, a held legacy summary blocked a concurrent storage status request
past its one-second deadline. Draft preparation completed after the file was
released. The candidate produced its draft with the same unrelated summary
still held. The harness decoded each downloaded MIME packet and checked the
attachment, original job, export evidence, stored MIME bytes and audit event.

| Held file | Observed operation | Final response |
| --- | --- | ---: |
| Unrelated saved page summary | Save and download the draft | 261.9 ms |
| Unrelated attempt metadata | Save and download the draft | 272.2 ms |
| Unrelated attempt metadata | Find document visual reviews | 29.7 ms |
| Selected export receipt | Storage status | 27.9 ms |
| Selected export receipt | Retryable response to a concurrent draft request | 20.1 ms |
| New draft metadata during finalization | Storage status | 34.9 ms |
| New draft metadata during finalization | Stop for an active saved-page preview | 20.6 ms |

Holding the new draft metadata delayed the final record update. The worker
returned a timeout after 15.0 seconds and its process exited before the hold
was released. The attempt retained its incomplete state. The stopped preview
reached its cancelled state and a fresh draft completed. When profile details
changed while a selected export receipt was held, the save was acknowledged in
25.4 ms and the older draft request returned an error without a download.

The maximum 10 MiB attachment produced a 14,349,525-byte MIME message and
decoded back to the exact source bytes. Under 27 seconds of mixed profile,
document, storage and draft traffic, 532 of 532 requests completed. The 95th
percentile for storage status was 63.5 ms across 198 requests. The canonical
Windows build, warnings-denied Clippy and 1,547 Rust tests passed, with 666
ignored. The Gmail packet and explicit re-review regressions used fictional
account data. The native comparison prepared local drafts and sent zero emails.

The fixture Job peaked at 80.5 MiB and drained. The available RAM sample reached
a minimum of 30.38 GiB during the mixed run and closed at 31.33 GiB. The final
snapshot found zero matching processes, scheduled tasks and startup entries.
The firewall log added zero records during the comparison. Service enumeration
was unavailable. The registry showed zero matches in readable entries and four
entries could not be inspected.

Selected Gmail packet review and document-review reads still run on the
workspace owner when opening their own saved artifacts. Those routes remain
open for the held-file qualification. [Development queue](../ACTIVE_DEVELOPMENT_PLAN.json)

| Private receipt under `target/email-prepare-a40a396d/` | SHA-256 |
| --- | --- |
| `baseline-final/result.private.json` | `7175aea23940d302da8fe8a8cee5c16e5e754ee48df273da328aa0e525478947` |
| `final/metadata-baseline/result.private.json` | `88bc17d0ba3602ad5908449dfe64da826a534b9d8cb483c064dd78928826228e` |
| `complete/live/result.private.json` | `f6a8c917aaf92bcc46649ba2b0e4ea265d754c046e32480276563f2e249f6584` |
| `complete/build-receipt.private.json` | `52dee4b9bba8618cbd6e5eee42d2b0f92d56461e3f5d942bfbf9e1cdebdf4f21` |
