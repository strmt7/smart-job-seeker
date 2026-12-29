# Saved review list · 29 December 2026

The Applications panel now retains the order of up to 20 selected jobs in
the workspace. A user can move the first job to the end, remove it, open
job details or clear the list. An old tab can offer its earlier selection
for explicit import only while the workspace has never recorded a list.
Clearing a list keeps its revision, so reopening an older tab cannot revive it.

## What survives

Schema 82 adds a single versioned selection to the existing workspace
database. The record contains job IDs, a digest of the listing revision
and application route for each item, optional inspection task IDs and a
digest of the last edit. It stores no duplicate descriptions or profile
data. The Windows application uses the existing encrypted workspace.

| Local POST request | Behavior |
|---|---|
| `/api/jobs/review-list` | Read a consistent snapshot. Return the decimal revision as a string, ordered summaries and current eligibility. |
| `/api/jobs/review-list/save` | Compare the expected revision and replace the ordered IDs. Recognize an exact replay of the last edit. Retained jobs keep their original bindings. |
| `/api/form/inspect-start` with `queued_review` | Require the list revision and first job. Recheck the current listing and eligibility. Commit the task binding with the pending reason before starting the worker. |
| `/api/jobs/review-list/advance` | Require the live session and matching first job, task and listing. Ignore unrelated or obsolete acknowledgements. |

After an ambiguous edit response, the browser checks the saved order.
It never automatically repeats a write. Closing an inspection without
rendering it preserves the job. A changed listing requires checking and
adding it again. The existing per-selection eligibility query remains
available to draft batches.

The review list records a user's choices. It does not enqueue 20 model
requests. Strata admits inference for all local projects. One task can
generate and two can wait. A telemetry observation reserves no capacity.
Five focused admission tests covered prior reservations, checks before
file access and generation, warm model reuse and loss of the shared server.
The host reported a loaded Muse instance with one reservation and two
places free during this check. No inference was submitted for this work.

## Verification on Windows

- Two store tests covered competing connections, duplicate IDs, clearing,
  reopen and wrong-key refusal under SQLCipher.
- All 461 JavaScript UI tests passed, including stale tab and lost reply cases.
- Six focused web tests covered order, replay, stale changes, inspection
  rollback, late acknowledgements and listing revisions.
- A seventh test held a fictional readiness response, cancelled the inspection
  and sent a late acknowledgement. The first job stayed in place and the
  previous revision could not start another worker. A first attempt to
  query the archive worker here returned 503. It needs a file database and
  the application executable. A disk-only fixture still returned 503 because
  the Rust test binary has no archive entry point. The owner test now
  checks the returned acknowledgement snapshot. The compiled scenario
  separately reads the persisted list through the archive process.
- The compiled workspace check used two separate browser contexts.
  At 1440 × 900 the test created fictional jobs, imported the tab selection
  and deferred the first entry. At 390 × 844 a new context without tab
  storage recovered the Greek job first, kept inspection disabled for
  unshortlisted jobs and confirmed an empty list at revision 3 after clearing.
  At each width the first link opened the exact saved ID and job title.
  Both processes exited successfully. Peak Windows Job commit for the
  final run was 323,932,160 bytes. This measures committed memory for
  the test tree, not system RAM consumption or model memory.
- The first browser run requested the temporary startup page before
  the workspace was ready. The runner now waits for the ready URL and
  verifies the served assets against the checkout. The isolated browser
  had zero capabilities and no loopback exemption. Only the test
  controller forwarded permitted requests to the disposable workspace.

Repeat with `py -3.13 -B tools/qualify_review_ui.py --browser-bundle $browser --review-list`
using the [isolated setup](../LOCAL_VISION_QUALIFICATION.md#replay-a-stopped-review-in-the-compiled-workspace).
Build the current web executable first. Keep screenshots and private
receipts under the ignored target directory.

## Next boundary

This covers ordering and the transition to inspection. It does not
deduplicate different saved IDs for the same vacancy, restart an active
browser after process loss, bind candidate revisions across a preparation
run or authorize delivery. The next fixture needs two URLs for one job
and a same-title control. Verify one surviving intent after interruption,
then repeat during contention on the real shared model.

Design references include [tab storage lifetime](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage),
[SQLite transactions](https://www.sqlite.org/lang_transaction.html),
[private in-memory databases](https://www.sqlite.org/inmemorydb.html)
and contention discussions in the [SQLite forum](https://sqlite.org/forum/forumpost/fddb15bd69)
and [rusqlite project](https://github.com/rusqlite/rusqlite/discussions/1406).
