# Document preparation across tabs · 29 December 2026

**Create drafts** now hands an ordered selection to the open workspace.
Closing the browser tab leaves the work running. Exiting the workspace
stops progress. On the next open the workspace recovers a matching saved
result, marks any missing in-flight result interrupted and pauses pending
work. A new tab only reads progress. Older tab-owned batches retain their
existing recovery path.

## What the workspace owns

Schema 83 stores one active batch and retains completed receipts in the
encrypted database. It stores identifiers, hashes and outcomes. Only the
existing sealed draft store holds document text. The application owner
uses its existing collection timer to advance one document at a time.
There is no background service and no additional inference queue.

| Local POST request | Contract |
|---|---|
| `/api/preparation/start` | Send a new random `request_id`, one to ten unique saved `ids` in order and `kind` of `cv`, `cover_letter` or `both`. Replaying an identical command returns its receipt. A different command cannot reuse its ID. |
| `/api/preparation/status` | Read the latest batch or one exact request. An empty workspace returns a null batch. Includes the saved draft ID only for a saved or historical result. |
| `/api/preparation/control` | Send the request ID, exact decimal string revision and `pause`, `resume` or `stop`. Pause and stop let the current draft finish. Stop cancels waiting documents. Late controls cannot overwrite newer work. |
| `/api/draft/read` | Opening a batch result passes `batch_id` alongside `id` and `draft_id`. Recheck membership, listing, duplicate decisions and candidate context before displaying a current draft. Older documents stay readable. |

The preferred listing must be selected. Confirmed copies are skipped.
Conflicting, unresolved or previously attempted groups need review.
The controller checks the sorted group membership, job revision,
description, destination, profile revision, profile contents and active
facts before starting and when collecting. Draft review also checks the
template contents. A changed input cannot silently transfer work to another
job. A new request may intentionally create a new draft for the same job.
No document action grants delivery permission.

## Windows checks

- 14 focused web tests passed. These include distinct jobs with the same
  title, a renamed mirror, transitive disagreements, a later merge,
  changed inputs, lost replies, stale controls and encrypted restart.
  The restart test recovered exactly one sealed result. A new duplicate
  link made that result historical when reopened from the batch.
- Six store and 17 workspace tests passed with simulated delivery.
  All 464 web interface tests passed, including out-of-order replies,
  exact document selection and rejection of the wrong document kind.
- The compiled headless review-list check used two fictional jobs with
  no shortlist permission. The four expected refusals survived a new
  browser context. Inspected English and Greek labels at widths 390 and
  1440. The isolated run took 22.318 seconds with 334,958,592 bytes peak
  Windows Job commit. The direct link was tested separately in JavaScript.
- An earlier live development check used the shared Muse model on one
  fictional analyst job. After the start response, no client advanced the
  batch. One CV with two paragraphs and three verified completions was
  saved, reopened from the encrypted database and returned on replay.
  The batch took 80.832 seconds and workspace shutdown took 149 ms.
  Minimum sampled physical RAM available was 20,724,908,032 bytes.
  This predates the engine update and the group-membership digest.
  It does not measure document accuracy, generation speed or a full packet.

The expanded test is `py -3.13 -B tools/qualify_history_drafts.py --suite preparation --strata`.
Use an existing verified shared service. It requires two saved drafts on
the selected preferred job and zero on the confirmed mirror. The receipt
records generation counters separately from total elapsed time. The
elapsed and shutdown fields describe the whole batch and occur on both
rows. Never add those fields together.

## Updated Windows runtime

The second run used Desktop 0.2.45 and the registered offline Muse profile
with Control and Windows HIP Glimmer 0.1.97 on an RX 9070 XT. The engine
manifest and executable matched the [upstream release](https://github.com/Niko1221/Strata/releases/tag/v0.2.45)
after checking its Windows HIP archive against the published SHA-256.
The Control server, frontend and structured output modules matched
[the tagged source](https://github.com/Niko1221/Strata/tree/233fe3b3d56092434d36943ce7128b102cda3534/terminal/serve).
The old app pinned the previous server and engine, and emitted fixed version
strings. We now check and report the matched pair. The current qualification
profile grades the new engine against an independent checksum.

The service ran one Muse Glimmer 1.5 30B GSQ-RCO-IQ3_XXS engine with
DFlash Q4_K, Q8_0 KV, xhigh reasoning, a 524,288-token maximum and CPU
vision. Queue telemetry showed one effective slot, two waiting places
and zero reservations before the run. The client checked capacity on
each request. No second project was deliberately loaded.

The compiled test used two fictional listings with a confirmed duplicate
decision, the mirror selected first. After accepting the order the client
disconnected. The service saved both requested documents on the preferred
listing and zero on the mirror. Both reopened as current after encrypted
restart. Replaying the same command yielded the same draft IDs.

| Document | Verified completions | Generated tokens | Reasoning tokens included | Prediction seconds | Tokens/s |
|---|---:|---:|---:|---:|---:|
| CV | 3 | 4,672 | 4,438 | 52.0647 | 89.7 |
| Cover letter | 3 | 4,103 | 3,893 | 42.1251 | 97.4 |
| Both | 6 | 8,775 | 8,331 | 94.1898 | 93.2 |

The batch took 121.304 seconds including 7.239 seconds of prompt
processing. Workspace shutdown took 187 ms. The lowest available physical
memory in the document receipts was 24,590,176,256 bytes. The outer
controller recorded 266 samples without error and a 127,791,104-byte
peak Job commit, excluding the shared engine. A separate compiled
text-and-image check returned the exact reference F-318 and read Berlin
from the fictional form. Both the engine and listener exited after the
owner and instance IDs matched and no queue reservations remained.

These timings cover one run. The earlier CV-only run and
[short queue tests](../g1/STRATA_QUEUE_2026-12-26.md) used different
inputs. They cannot establish a speedup. The visual check does not
measure full-page accuracy. No generated document received an independent
quality grade in this check.

## Shared controller and native sampling

After removing application generation overrides, the compiled Windows
workspace reran `tools/qualify_history_drafts.py --suite preparation --strata`
against the [saved Muse settings](../g1/STRATA_CONTEXT_2026-12-29.md).
A fictional applicant selected a listing and its mirror. The initiating
client disconnected. A fresh encrypted connection recovered one four-paragraph
CV and one two-paragraph letter for the preferred listing. The mirror
received neither. Replaying the same command returned the original IDs.

| Draft | Verified calls | Generated tokens | Reasoning tokens | Prediction seconds | Lowest free physical bytes during inference |
| --- | ---: | ---: | ---: | ---: | ---: |
| CV | 3 | 5,199 | 4,921 | 172.8309 | 22,261,743,616 |
| Letter | 3 | 3,881 | 3,664 | 102.5327 | 20,790,599,680 |

The batch took 303.611 seconds. The owner drained in 131 ms. The lowest
free physical memory sampled across the outer run, including the build,
was 19,500,765,184 bytes. The local client closed. Strata continued
serving. This verifies recovery and routing. Document quality and delivery
were outside this check.

## Remaining work

Repeat under contention with a second tab observing. Measure status latency, pause
and stop while a worker is active, and restart during work. Connect the
same job and evidence checks through reviewed PDFs, offline form answers
and the attempt archive. A completed batch can include refusals. Count
usable job packets separately from saved drafts.

## Design references

[Greenhouse](https://docs.greenhouse.io/job-board.html) distinguishes
jobs and postings. [Lever](https://github.com/lever/postings-api) exposes
separate listing and application URLs. The workspace therefore reuses its
duplicate decisions and binds the route independently.
[Temporal's workflow identities](https://docs.temporal.io/workflow-execution/workflowid-runid)
and [its restart discussion](https://community.temporal.io/t/workflows-with-the-same-workflow-id-but-different-run-ids/3002/7)
informed the separation of command replay from child task recovery.
The implementation uses the existing [SQLite transactions](https://www.sqlite.org/lang_transaction.html)
and a unique active index. No new runtime or network service is required.
