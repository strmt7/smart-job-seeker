# Listing changes during field entry

On 18 December 2026 the Windows form preview suite passed 32 enabled
tests. The 31 ignored cases were outside this run. Reproduce the
specific case with the Windows build script and
`-Test -TestFilter source_route_prefill_rechecks_binding_before_writing`.

The test uses a fictional driver, a static job feed and a temporary on-disk
workspace. It changes the saved description from a second connection
during the last value comparison before entry. The approval is already
consumed in both cases.

| Change timing | Observed field commands |
|---|---|
| Before the first edit | No text entered |
| Before the second edit | First value retained, second never entered |

The first case starts with a second job awaiting duplicate indexing and
verifies the queue empties during the comparison. An archive reader sees
each changed description. The other job retains its shortlist state,
destination and description without a duplicate hold through both cases
and after reopening.

Each listing check uses a fresh database snapshot. It releases that
snapshot before browser I/O. This catches changes visible at the check.
A database commit and a browser command cannot be made atomic by this
mechanism. The test controls execution order on one thread. The following run adds native evidence.

## Windows browser recovery

The [embedded form rehearsal](../LOCAL_VISION_QUALIFICATION.md#embedded-form-review)
uses the actual fill route with the headless offline browser. A test-only
callback starts and joins a writer thread after the first native readback.
It replaces the saved description on a separate connection. The second
edit stops and a repeat request receives a listing conflict. The browser
reported zero non-read requests. Its saved failure viewport showed Avery
in the first field and an empty last name, matching native readback.

After closing the browser and reopening the workspace, the original ad
remained in the single attempt while the saved job had the revised text.
Answer history retained two requests and one verified command. The attempt
required manual review and submission was unassessed. The other job stayed
shortlisted without a review reason or attempt.

The endpoint returns HTTP 409 with `fill_review_invalidated` for loss of
saved job eligibility during entry. This includes failed eligibility
reads. The workspace disables the plan and displays the actual progress
and any capture or network warning. The earlier `listing_changed` response
still describes a refusal before entry. The partial-fill UI test checks
both paths and excludes automatic visual review on a retired plan.

The native results SHA-256 was
`efb181de0590acd66e19401e081fa4cd0c14d843c02a4b50585ba9d5264ddfbd`.
This controlled ordering does not establish behavior during simultaneous
expiry and background indexing, a process crash, or a live employer visit.

## Expiry and background indexing

A second Windows run used the same two shortlisted jobs and inserted
one unrelated discovery awaiting indexing. The archive reader held a
snapshot across a duplicate index step. Both reads saw the pending queue
and identical answer history. The test allows the indexer either to commit
outside the snapshot or report contention. A scoped worker checks and
advances outstanding work alongside the server's expiry routine. After
joining it, the test retries any deferred step and requires an empty queue.

An unexpired review stayed active. Expiring the partial review twice
left one interruption event. On reopen, the pending inspection reason
was gone, both manual review reasons remained, and the second job still
had no attempt. The archive returned identical answer history before
and after expiry. Indexing and expiry use separate connections. The
database now replaces only the original inspection revision in the same
transaction that records the interruption. The browser is retired before
attempt files are updated.

The six-case results SHA-256 was
`6bc1c2bc497012cef624ef7e30ced9514c7a68ba37470ac8b116b0ae52f9769f`.
This exercises the scheduler's expiry function directly on a real review
session. It does not time the HTTP server loop, establish a particular
thread interleaving, or simulate process death.
