# Saved Jobicy listing availability

2 December 2026 · CPU discovery qualification

Jobicy's public feed has a seven-day publication window. A posting can age
out while it is still open. The publisher's batch endpoint accepts up to 100
positive posting IDs and returns `active`, `closed` or `unknown` for each one.
`checkedAt` records when the publisher generated the response. Its underlying
status data may have been collected earlier. [Batch status contract](https://jobicy.com/jobs-rss-feed#japi-status-check) · [Data use and attribution](https://jobicy.com/jobs-rss-feed#japi-fair-use)

## In the workspace

1. Select a saved Jobicy listing and open **Check saved Jobicy listings** in
   Job details. One anonymous request covers the selected listing and up to
   99 more saved listings, prioritizing those whose checks are oldest or
   missing. The batch carries public numeric posting IDs from their URLs.
2. The app keeps the entire observation only after Jobicy returns a complete
   report for the requested ID set. It stores the publisher's check time and
   the exact saved listing URL. A later arrival with an earlier check time,
   an incomplete response, and an unavailable transport leave the previous
   evidence in place.
3. **Active** excludes jobs that Jobicy explicitly reports as closed or
   cannot verify. **Closed or unverified** shows both outcomes with distinct
   labels. **All** retains every saved listing. A check leaves the user's
   archive choice, shortlist stage, attempt history and documents intact.
   The job returns to Active after a later explicit open result if the user
   has left it unarchived. **Active** is the workspace's review filter, not
   an employer-vacancy classification. The publisher may list a future
   talent pool instead of an active job; the job card's expanded details,
   selected job and application preparation explain that publisher
   availability verifies neither a current vacancy nor its application
   route. [Public advertisement study](CPU_DUPLICATE_REVIEW_2026-12-02.md#public-cross-publisher-advertisement-study)
4. The workspace allows one status batch per hour. A later retry deadline
   supplied with a provider overload or rate-limit response also pauses a
   new Jobicy feed request. Start the next check from any supported saved
   Jobicy role. A failed or interrupted check does not imply closure.

## Evidence

On 6 December, a fictional saved Jobicy listing with an open-status
observation demonstrated the new scope notice at 1,280 and 412 pixels.
The old compiled app lacked the notice; the revised app showed it in all
three review surfaces while retaining the original status and application
stage. The independent non-Jobicy listing did not receive the notice.
There were no provider requests, external browser requests or page errors;
all five owned app listeners closed. The first fixture attempt had an
ambiguous nested-summary selector; the corrected selector retained that
failure and passed the same steps. Compiled binary SHA-256:
`6e270f7a3ee2ee8c6d7963bf2beee962c14f38b53ce40eddda024a03d3ed2000`.
Receipt SHA-256:
`3728e98acfe2ac8ebc56932a79f143a8c26490aa469de34620ad9ed209426bdf`.

| Check | Result |
| --- | --- |
| Anonymous provider HTTP | An independent robots-permitted read returned five postings and one 273-byte status report with the same five IDs. All five were `active`. The report SHA-256 was `c63aab294cc9e6a09bc90f0389c0b5b848d29e6974a1de4bcad2daf3930a5cce`. |
| Compiled public request | One direct request using the compiled Linux transport could not reach Jobicy from this cloud host. The five saved roles acquired zero status observations, and the workspace process and listener closed normally. |
| Hosted Windows public request | The compiled Windows app saved 50 public results for `data engineer`. The native batch returned an open observation for each of the 50 and saved all timestamps. Cold reopen returned the same listing records and observations. Both app processes and listeners closed. [Native Windows run](https://github.com/strmt7/smart-job-seeker/actions/runs/46899006610/job/143523119663) |
| Exact response replay | The workspace imported the captured public feed and parsed its exact 273-byte status response. The reopened compiled app returned all five observations as open with the provider's recorded check time. |
| Compiled provider fixtures | Open, closed and unknown appeared in the workspace projection after reopening. The closed job stayed shortlisted, and the archive choice and last sighting were unaffected. The test derived IDs from listing URLs despite unrelated employer requisition text. |
| Browser journey | At 1,280 pixels, the compiled UI started a controlled check by keyboard, kept focus through refresh, and left the open and unchecked roles in Active. At 412 pixels after restart, the two review labels stayed distinct and all four jobs remained in All. The shortlisted closed job's unsent one-PDF email matched all 1,166 original bytes. The browser and three workspace listeners closed. |
| Incomplete and out-of-order data | The parser rejected extra, missing and duplicate IDs and unrecognized status values. Older response times and superseded URLs left the current record unchanged. Invalid timestamps and mismatched ID sets caused no status update. |
| Provider pacing | The hourly reservation survived workspace reopening. A later retry deadline paused both operations across restart, and a shorter subsequent hint did not advance it. |

A later fixture moved a listing to a new address and then back to its
original address. The earlier reply had been able to replace a newer check
once its address matched again. The saved observation time now advances
across addresses. On return to an earlier address, availability stays
unverified until a newer observation for that address arrives.

The batch limit applies to distinct publisher IDs. A fixture with 101
distinct IDs and two saved copies of one listing asked for the first 100
eligible publisher IDs. It stored 101 exact local observations. Both copies
retained their separate saved records and shared that provider result.
[Batch selection](../../crates/waypoint_workspace/src/jobicy_status.rs) · [Observation update](../../crates/waypoint_store/src/jobicy_observations.rs)

### Planning a batch in a large workspace

One SQLite query now reads the saved Jobicy IDs and addresses in check order.
It uses an observation only when the observed address still matches the
saved address. The selected listing comes first, then unchecked listings
and older observations. A batch covers up to 100 distinct postings. The repeated
101-posting regression proves the next check prioritizes the posting left
out of the previous batch.

A matched compiled Linux run used 50,000 other jobs and five fictional
Jobicy listings. The app planned the batch and returned the same hourly
limit response in both builds. A recorded reservation prevented a provider
request. Across 21 measured requests per build, the median fell from 216.7
ms to 6.8 ms and peak app memory fell from 56.9–58.7 MiB to 16.8–17.2 MiB.
The timing sample excluded two explicit database-busy responses on the
candidate build. At 500 other jobs, the median fell from 4.2 ms to 0.5 ms.
All 16 app processes and listeners closed.

### Recovering an interrupted local response

If the start reply is interrupted, the browser repeats the local request once
with the same request ID. The app can replay the most recent task admission
while that task remains in memory. It verifies both the originating saved job
and its current listing address before returning the same task ID and count.
That replay leaves the provider request and hourly reservation alone. An
interrupted poll resumes reading the same task within the existing wait.
The provider's `checkedAt` and the saved observation remain the source of the
displayed status after an app restart.

In a compiled Linux browser comparison, the baseline stopped after the
first interrupted start. The candidate, at 1,280 and 412 pixels, replayed the
start with the same request ID, recovered one interrupted poll and displayed
completion. A later hourly limit reply remained visible and was sent once.
The browser used recorded responses and made zero public requests. Four
owned listeners closed. Separately, a Rust fixture replayed the same
admission before and after completion, rejected a different saved job and
recorded exactly one provider callback. It verified that the three stored
observations and the hourly reservation survived reopening.
The compiled candidate executable SHA-256 was
`2b685f94a8f0935899acc5a22b621aaa527e7c9d97b6bc59813d4a2643955b92`.
[Task owner](../../apps/web_app/src/jobicy_status_task.rs) · [Jobicy's timestamp and status contract](https://jobicy.com/jobs-rss-feed#japi-status-check) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

Extend the public routing cohort with independently labeled closed and
inaccessible roles. The five live rows establish the current public format
and an active sample. The closed and unknown cases above use controlled
fixtures. Repeat the hosted check on the target installation for its own
network and runtime evidence. The check speaks for the publisher's listing
and its observation time. Verify the employer application route separately.

## Native Windows qualification

The optional `jobicy_live` CI input runs one anonymous `data engineer`
search and one status batch through the compiled app. The qualifier checks
the source's coverage count, exact saved listing records, observation counts
and timestamps, and a cold reopen in a separate process. Its receipt records
the executable digest and both listener exits. A failed or empty search
reports its state and ends the run before the batch. The hosted check has no
candidate profile and logs counts without posting titles or URLs.

Run `46899006610` passed at `69f44893` with executable SHA-256
`09619a82b60e04f998f24fe164e405bde950c4dbe4697975167650271e91c505`.
All 50 rows were open in that sample. The fixture checks above supply the
closed and unknown cases. [Hosted evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46899006610/job/143523119663)

Run the check at most once per hour. From a built Windows checkout, the same
check is available through the qualification tool.

```powershell
python -B tools/qualify_jobicy_live.py --executable target/release/waypoint_web.exe --check-public-provider
```

[Windows qualification](../../tools/qualify_jobicy_live.py) · [Jobicy fair use](https://jobicy.com/jobs-rss-feed#japi-fair-use)

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
