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

All five missed pairs opened through the compiled comparison endpoint. From
either listing the endpoint returned the same pending pair and revision. Each
retained the selected keeper after an application restart. The browser check
used one of those missed pairs at 1,280 and 412 pixels. It tested no-result
feedback, opening by URL, keyboard focus and the keyboard decision, then
reopened the confirmed pair from the other listing with the pointer. The
owned application instances exited normally and their loopback listeners
closed. The workspace passed 1,476 Rust tests across 43 sections with 326
ignored. All 172 targeted JavaScript UI scripts passed.

## Remaining measurement

The authored cohort measures how the comparison behaves under its chosen text
and identity changes. The next corpus should add independently labeled public
roles with recycled identifiers, overlapping employer-board imports and
cross-provider syndicated copies. Record the review workload, missed pairs,
incorrect manual choices and retained application history. The automatic
comparison criteria remain at the measured baseline.

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
