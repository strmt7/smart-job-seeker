# Saved-job duplicate review on CPU

2 December 2026 · Fictional cohort · Compiled Linux application

An independent set of labels assigned 104 saved-job pairs to four classes
before import. Each job entered through the normal add-job route. The compiled
comparison baseline was `130a88c6555860d4c1e1c9eb8bf75d3dc7b2297a` and the
fixture JSON SHA-256 was
`e01e45fae7938641490da52315f23046b93742918261897674a477d49fb0db7f`.
All 208 records reached the idle comparison index with zero pending or
bounded records. The test read the review pages from both jobs.

| Authored relationship | Pairs | Offered for review | Left out of review |
| --- | ---: | ---: | ---: |
| Same vacancy with similar text | 26 | 26 | 0 |
| Same vacancy with rewritten title or description | 26 | 21 | 5 |
| Separate repost or requisition | 26 | 26 | 0 |
| Distinct job | 26 | 13 | 13 |

The app proposed 47 of 52 known same-vacancy pairs. It also offered 39 of 52
separate postings for review. These were pending proposals. No authored pair
was automatically merged. An explicit same-job choice and a separate-posting
choice survived closing and reopening the workspace. The previously saved
one-PDF unsent email for the kept, shortlisted job retained its exact bytes.

## Comparing jobs that the index missed

Open **Job details → Duplicate review → Compare another saved job**. Search by
title, employer, location, saved identifier or URL. Archived jobs remain
available for comparison. Choose a result to inspect the two records and make
the existing keep or separate decision. Selecting a previously reviewed pair
opens its saved decision. **Show all pairs** returns to the ordinary queue.

A confirmed match on the alternate record offers **Open kept listing**.
The action opens the saved workspace record and focuses its heading. In the
1,280- and 412-pixel browser checks after restart, the keeper remained
archived and shortlisted, and its application history reopened. The unsent
one-PDF email matched all 1,166 original bytes at both widths. The browser
and four application listeners closed. [Keyboard focus conventions](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/#discernibleandpredictablekeyboardfocus)

All five missed pairs opened through the compiled comparison endpoint. From
either listing the endpoint returned the same pending pair and revision. Each
retained the selected keeper after an application restart. The browser check
used one of those missed pairs at 1,280 and 412 pixels. It tested no-result
feedback, opening by URL, keyboard focus and the keyboard decision, then
reopened the confirmed pair from the other listing with the pointer. The
owned application instances exited normally and their loopback listeners
closed. The workspace passed 1,476 Rust tests across 43 sections with 326
ignored. All 172 targeted JavaScript UI scripts passed.

## Posting identifiers across job boards

Lever names each job board by employer site and distinguishes its global
and European origins. Ashby returns the hosted listing for each employer's
board. Jobicy supplies a posting number. These identifiers help compare jobs
when the saved address shows which board assigned them. An employer's own
requisition can still appear in more than one applicant tracking system.
[Lever postings](https://github.com/lever/postings-api) · [Ashby job-board API](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Jobicy listing IDs](https://jobicy.com/jobs-rss-feed#japi-status-check)

A second fictional cohort used the ordinary add-job and duplicate-review
routes. All seven pairs appeared on the baseline. The revised comparison
kept six suggestions and preserved their pending status.

| Authored case | Revised behavior |
| --- | --- |
| Unrelated roles with a copied Lever and Ashby ID | The ID alone no longer creates a suggestion. |
| Same job title on Lever and Ashby with copied ID text | The title and employer still reach review. The explanation identifies different boards. |
| Two Ashby boards with the same ID text and title | The comparison reaches review with the distinct-board explanation. |
| Two addresses on the same Ashby board with the same posting ID | The posting ID remains a review signal despite a rewritten title. |
| An employer requisition shared by two systems | The matching requisition remains a review signal. |
| The same ID text on global and European Lever boards | The existing regional distinction remains visible in review. |
| Two addresses for the same Jobicy posting | The public posting ID remains a review signal. |

The compiled workspace reran the original 104-pair corpus with identical
membership for every suggestion. The two retained decisions reopened and
the archived email matched exactly. An older stored proposal with the
original requisition explanation reopened with the board distinction. Its
recorded decision and revision remained available. The comparison never
merges jobs on the basis of an identifier.

The 86 unchanged proposals carried 16,166 bytes of explanation, down from
18,676. The published Qwen tokenizer counted 3,313 tokens across the new
explanations and 3,777 across the old ones, with special tokens disabled.
That measures the displayed explanation text. It leaves native model usage
and latency unmeasured. [Tokenizer and counting protocol](TOKEN_EFFICIENCY_2026-12-01.md)

## Repeat the CPU qualification

Run the checked-in fictional cohort against a compiled application. The
Windows command below uses the release-profile binary. On Linux, use
`python3.13` and the executable path ending in `waypoint_web`.

```powershell
py -3.13 -B tools/qualify_duplicate_review.py `
  --executable target/release/waypoint_web.exe `
  --receipt target/duplicate-review.private.json
```

The tool derives the same 104 pairs from its source recipe, checks every
pair from both saved jobs and records the exact corpus and binary digests.
It also manually compares any misses, saves one decision of each type, and
verifies the chosen keeper's archive state and exact draft after restart.
The first run reopened seven decisions, including all five misses, and
matched all 1,165 bytes of the archived keeper's unsent email. It recorded
both application exits and closed listeners. Compare the receipt's case
membership and reasons when changing discovery or duplicate review.
[CPU qualification tool](../../tools/qualify_duplicate_review.py)

## Remaining measurement

The authored cohort measures how the comparison behaves under its chosen text
and identity changes. The next corpus should add independently labeled public
roles with recycled identifiers, overlapping employer-board imports and
cross-provider syndicated copies. Record the review workload, missed pairs,
incorrect manual choices and retained application history. The automatic
comparison still needs broader public fixtures for recycled identifiers.

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

## Reviewed pair revisions and publication evidence

5 December 2026 · source `76d5d788`

The ordinary pair review now shows the saved publication date (UTC),
source and workspace observation dates separately. The four authored
recycled, syndicated, identifier-collision and date-correction cases
retained their exact source dates and manual decisions after reopen.
The pair revision is part of the advisory input identity; editing
and then restoring a listing cannot reactivate an old reviewed
comparison. An interrupted comparison can be recovered by its
original receipt. If another pair is open, **Check earlier comparison
status** collects only the original status, not its advice in the
new pair.

[Google JobPosting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
and [Schema.org JobPosting](https://schema.org/JobPosting) distinguish
the posting date, identifier and expiration. A saved date is
source-reported, not independent evidence of current availability
or vacancy identity. The 104-pair frozen qualification retained
every proposal and reason, including all five previously missed
pairs and seven reopened decisions. Each run retained its own
1,165-byte unsent draft. These fictional cases are not substitutes
for the remaining independently labeled public cohort.

[Exact comparison qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-comparisons-to-the-reviewed-pair)

## Exact search-page recovery

5 December 2026 · source `178925f7`

Related, next-group and all-jobs scans retain their original job and
page even if a start response is lost. Retry follows that scope rather
than starting another assessment. A partial scan retains its page;
unrelated or unsaved results cannot advance the cursor. The same
receipt also scopes cancellation. These changes do not alter the
model's evidence or the frozen cohort's proposal membership, and
do not replace the independent public labeling requirement.

[Exact search qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-search-to-the-original-page)
