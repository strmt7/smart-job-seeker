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
mechanism. The test controls execution order on one thread. Scheduler
timing, expiry, partial attempt files and recovery through the native
browser and HTTP routes still need separate evidence.
