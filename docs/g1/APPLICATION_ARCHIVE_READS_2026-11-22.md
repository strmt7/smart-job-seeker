# Application archive reads under file stalls

22 November 2026 · [Workspace startup qualification](WORKSPACE_STARTUP_2026-11-22.md)

The Windows workspace server admits authenticated archive reads after checking
the selected job. One owned process reads each record and returns its result on
a private pipe. Two further requests can wait. Report verification uses its own
reader, so a stalled screenshot or history page leaves it available. A check
that exceeds its deadline closes its reader and returns a retryable response.
The server confirms process exit before admitting the next request.
[Archive reader](../../apps/web_app/src/archive_read.rs) · [Owned file retrieval](../../apps/web_app/src/capture_child.rs)

The reader uses the selected encrypted database in SQLite read-only mode when a
history page or a career-history answer comparison needs current inputs. The
workspace rechecks those inputs before returning a current comparison and adds
the latest email handoff state to the history response. Screenshots, review
activity and answers without a career-history reference read directly from the
selected application record. [Archive projections](../../apps/web_app/src/attempt_history.rs)

## Compiled Windows qualification

The baseline at `33d80cfa` and both candidates used copies of the same encrypted
fictional workspace. A Windows file hold deferred the completion of each
selected read while a second connection exercised the workspace controls. The
baseline's storage status timed out after one second while either the legacy
summary or the screenshot remained held. The final comparison preserved the
normal response bodies for all seven selected archive and report routes after
normalizing the copied workspace paths.

| Held file | Concurrent control | Final response |
| --- | --- | ---: |
| Legacy history summary | Storage status | 18.5 ms |
| Legacy history summary | Stop for an active saved-page preview | 39.6 ms |
| Screenshot | Storage status | 17.9 ms |
| Screenshot | Independently verified page report | 128.0 ms |
| Screenshot with two reads already queued | Retryable response to an additional archive request | 16.6 ms |

The two held reads returned a timeout response after approximately five seconds.
In both cases the observed reader process exited with the file still held. The
queued reads finished after the screenshot reader exited. Releasing each hold
restored its original response. The stopped preview reached its cancelled state.
Temporarily moving the copied workspace key while the app was running left
all five file-only routes available. History reported an unavailable database
and recovered after the key was restored.

The final candidate completed 753 of 753 mixed requests over 35 seconds using
four concurrent clients. Across 284 storage status requests, the 95th percentile
was 51.5 ms and the maximum was 88.0 ms. The screenshot image's 95th percentile
was 191.2 ms, compared with 284.0 ms in the earlier candidate that reopened the
database for each requested image. These are measurements from this workspace
and workload. Validated request totals and method timings remain in the private
receipts. The build, warnings-denied Clippy and 1,546 Rust tests passed, with 666
ignored.

The final fixture Job peaked at 19.6 MiB of committed memory and drained. Minimum
sampled available RAM during the mixed run was 31.56 GiB, with 31.90 GiB at the
closing snapshot. No matching processes, scheduled tasks or startup entries
remained. The firewall log added zero records during the comparison. Service
enumeration was unavailable. The read-only registry inventory found no matching
services in readable entries and four entries were inaccessible.

The email draft preparation path still uses a synchronous export-provenance
lookup. The whole-workspace load and remaining native launchers still need
qualification. [Draft preparation](../../apps/web_app/src/main.rs)

| Private receipt under `target/archive-control-33d80cfa/` | SHA-256 |
| --- | --- |
| `baseline/result.private.json` | `9abb81fe697a546abed42afceaebee65a3dbe9c2125cdb82d8727d483d4e280b` |
| `final/live/result.private.json` | `c7297b42ea7b942c48e27e23ac5817f50f1dcd2da2a73d52cf62311d28c9f03f` |
| `final/build-receipt.private.json` | `6f3ec4f2045a167a2fb3799efcf2f14eb1947c032e01a5107ab45fb1718822ed` |
