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

## Public cross-publisher advertisement study

6 December 2026 · Frozen public evidence; no employer application actions.

The 2 December Jobicy feed retained a publication for each of the selected
opportunities. An independent 6 December read of the publisher page and
the employer's own listing established the labels before any comparison
was run. Seven pages returned substantive role content with HTTP 200.
Two more attempted captures, for the Impact Producer advertisement, returned
410 from [Jobicy](https://jobicy.com/jobs/158360-impact-producer) and 404
from [the employer](https://elevenlabs.io/careers/974c2288-d49d-4f05-8d74-0feb08445637/impact-producer),
although the search index still returned the employer page. Those failures
stay in the evidence and are not counted as current advertisements.

| Publisher and employer evidence | Independent label |
| --- | --- |
| [Spotify on Jobicy](https://jobicy.com/jobs/158394-senior-software-engineer-19) · [Employer listing](https://lifeatspotify.com/jobs/senior-software-engineer) | Likely the same advertisement: same role, team, distinctive duties and Toronto location (the publisher's country label is broader). |
| [Korean network on Jobicy](https://jobicy.com/jobs/158328-ai-trainers-network-korean) · [Employer listing](https://jobs.lever.co/weloglobal/9fdfb774-6bc5-40bb-a76e-5a306036833e) | Likely the same advertisement: matching language requirements and contributor-network purpose. Not an active vacancy. |
| [Flemish network on Jobicy](https://jobicy.com/jobs/158352-ai-trainers-network-flemish) · [Employer listing](https://jobs.lever.co/weloglobal/47011529-0a0d-45e3-8e15-84dcd9bc99e4) | Likely the same advertisement: matching language and Belgium requirements and contributor-network purpose. Not an active vacancy. |
| [Separate bilingual employer listing](https://jobs.lever.co/weloglobal/8a8092fe-366b-4933-9fde-9b48df0c78b2) | Distinct from both monolingual networks: different language requirements and a separate posting address. |

Publisher descriptions and employer descriptions were compared as observed;
the publisher's application controls were not activated. Neither shared
descriptions nor same title establish a shared employer requisition. Therefore
the positive label is **likely same advertisement**, not verified same
vacancy. All 21 unordered pairs of the seven listings were labelled;
18 pairs referred to separate advertisements. No active-vacancy or form
reachability credit is given to the language talent networks. Publisher
status is not verification of an active employer vacancy.

The compiled application received the frozen listing fields through its
ordinary local manual-add route. Collection enumerated every review page from
both ends of each pair, verified stable page totals and cursor progress, and
counted each unordered pair once. The app offered all three likely copies
and six of the 18 separate advertisements for comparison; the latter were
monolingual or closely related bilingual network postings. All nine proposals
were pending, with zero automatic decisions. Repeating the identical inputs
in reverse order preserved all seven saved identities and the exact queue;
closing and reopening also retained the full queue with zero pending index
work or bounded records. Both application listeners closed normally.

The public study is small and not held-out model accuracy or a representative
retrieval benchmark. Do not tune away the six related but separate advertisements
on this cohort alone. A larger frozen, independently adjudicated set with
actual recycled requisitions and direct application-destination evidence is
still needed. The native public page captures, failed captures, frozen input
and receipts are private; no employer listing body is checked into Git.

### Repeating the public-advertisement qualification

The separate [public corpus runner](../../tools/qualify_public_duplicate_review.py)
is intentionally read-only toward employers. It starts a disposable local
workspace and permits only manual intake, state and review-page reads. It
does not start discovery, navigate application pages, prepare materials or
make review decisions. Freeze a private JSON document before running it:

```json
{
  "schema_version": 1,
  "listings": {
    "first": {"url": "https://example.invalid/one", "title": "Analyst", "employer": "Fictional"},
    "second": {"url": "https://example.org/two", "title": "Analyst", "employer": "Fictional"}
  },
  "pairs": [
    {"left": "first", "right": "second", "label": "unresolved", "basis": "No independent application destination"}
  ]
}
```

The listing fields are `url`, `title`, `employer`, and optional `location`,
`description`, `requisition_id`. Use unique URLs and stable aliases. A pair
requires one independent label (`same_observed_destination`,
`likely_same_advertisement`, `separate_advertisements` or `unresolved`)
and a nonempty evidence basis. `same_observed_destination` additionally
requires `destination_evidence` with `source` and `target` aliases naming
the two endpoints, the complete `observed_url`, and `capture_sha256` matching
the source's `captures[alias].sha256` entry. The observed and target posting
addresses must have the same HTTPS host, port, non-root path and fragment.
If their query strings differ, include a nonempty `query_basis` supported by
independent provider evidence. This binds an observed posting destination,
not a shared employer vacancy. The runner never fetches the destination or
infers a relationship from URL or text similarity.
Optional root metadata can record capture hashes, exact extraction scope,
observation dates and limitations; the receipt binds the entire input bytes.
An unlabelled proposal remains unlabelled and is not scored as an error.

```powershell
py -3.13 -B tools/qualify_public_duplicate_review.py `
  --executable target/release/waypoint_web.exe `
  --corpus target/public-advertisements.private.json `
  --receipt target/public-duplicate-review.private.json
```

Keep the original [fictional qualification](#repeat-the-cpu-qualification)
separate. It now also reports the complete unique, labelled and unlabelled
review workload instead of counting only selected case pairs. With the
unchanged 104-pair input, all 86 offered pairs were labelled; every previous
case outcome and explanation matched, the five misses remained manually
recoverable, seven decisions reopened and the 1,165-byte unsent fictional
email survived each run. The public runner neither constructs that draft
nor applies a review decision to a real listing.

A dense fictional control gave 18 saved roles 17 counterparts each,
crossing the ordinary 15-pair page size. Both views agreed on all 153
unordered proposals: one independently labelled and 152 deliberately
unlabelled. Reverse-order intake and cold reopen preserved every proposal.
The previous and revised compiled binaries produced identical case outcomes
and workload in all three studies (public, frozen fictional and pagination).

| Private evidence | SHA-256 |
| --- | --- |
| Frozen seven-listing public input | `a5fe7f88c0a92a4c9f02116783d9705a3e3d15fd9bfcb7d339675b3ab768b168` |
| Revised executable | `6e270f7a3ee2ee8c6d7963bf2beee962c14f38b53ce40eddda024a03d3ed2000` |
| Public-study receipt | `53969b6cc7a350479609322f033f9ec22fa857695dc221c5bde0ffa1f2ebc245` |
| Frozen fictional receipt | `1a1c2942eefce7011f1358bec6e9bf28f2d37201fabbbcfbd147b15fd179a785` |
| Pagination fixture | `93628991a8e477ae2f4996a45b030cd4dd5f153f6a91defe956efd2d521dfce9` |
| Pagination receipt | `9d396bf27d7c65b73245127d93e27eb5700fc8a803bb6ec4dac890dae9115a62` |

## Observed posting destinations and shared requisitions

6 December 2026 · Independent extension; unchanged production binary
`307da780`.

Six additional public pages returned HTTP 200 and substantive role content.
The labels were frozen before the app received any of their listing fields.
They distinguish the observed destination from an employer's internal hiring
identity, and keep a publisher's access barrier separate from role relevance.

| Independent evidence | Label |
| --- | --- |
| [OLX publisher advertisement](https://www.olx.pl/oferta/praca/key-account-manager-CID4-ID1c81FD.html?reason=seller_listing%7Colx_shop_premium) · [Employer posting](https://jobs.eu.lever.co/olx/16e9583e-167c-4030-ae0e-06b339905baa) | Same observed destination. The publisher's application anchor names the exact Lever posting host and path. The same link appeared in the 1 December capture and the role descriptions agree. The publisher's query is retained, not discarded. |
| [We Work Remotely advertisement](https://weworkremotely.com/remote-jobs/dun-bradstreet-pursuit-channel-operations-manager-r-20201) · [Employer posting](https://jobs.lever.co/dnb/8a26d1bb-7133-4d08-b3e8-59914b7bb776) | Likely same advertisement. Both identify R-20201 and the same role and duties. The publisher's Apply control leads to account registration; no exact publisher destination was observed or bypassed. |
| [Florham Park posting](https://jobs.lever.co/dnb/3a3a3b8f-c975-4fde-90aa-12ce502b357d) · [Jacksonville posting](https://jobs.lever.co/dnb/6b8563ef-4332-4359-ade3-945ff06ebafd) | Unresolved. Distinct hiring addresses and locations carry the same employer requisition R-20086 with substantially matching duties. The public pages do not establish whether the employer intends one opening or separate headcount. |

[Lever's custom job-board guidance](https://help.lever.co/s/article/Share-Postings-on-Custom-Job-Boards)
explains that the `lever-origin` and `lever-source` query parameters record
the recruiting source. The first development crawler read returned only a
loading/error shell despite HTTP 200; a bounded ten-second render wait and
the required content marker recovered the substantive primary guidance. Both
receipts are retained. The observed URL, source capture digest and query
basis are part of the independent label. The tool validates that those
identities agree with the frozen pair; it does not adjudicate the underlying
job relationship or grant application authority.

| Label | Pairs | Offered for review |
| --- | ---: | ---: |
| Same observed destination | 1 | 1 |
| Likely same advertisement | 1 | 1 |
| Unresolved | 1 | 1 |
| Separate advertisements | 12 | 0 |

The complete three-proposal queue remained pending, and all six saved
identities and the exact queue survived reverse-order manual intake and cold
reopen. The original private experiment and the checked-in tool returned
identical pair membership, labels and explanations. Only structured binding
metadata was added to the original frozen corpus; no pair was relabelled
after observing the app. The prior seven-listing and dense eighteen-listing
controls also retained every case and queue proposal. These are separate
small studies, not a population estimate of precision or recall. No
recycled requisition across distinct observed publication periods was
established. A subsequent archived-board study reaches November 2025,
observes two same-posting reappearances and five metadata corrections,
and still confirms no genuinely recycled opening. These labels remain
separate from vacancy identity. [Archived temporal evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#archived-board-membership-and-same-posting-reappearance)

| Private input or receipt | SHA-256 |
| --- | --- |
| Original frozen six-listing corpus | `21f7b9f7eb8bb86154def09d29895da1eeed250fc4012134e4de778d9bd47665` |
| Bound derivative, unchanged independent labels | `cb9ac4fd32d69a24eed24978f77d89f4754c087d3963f99efe508e17d2b39834` |
| Current compiled-app receipt | `92ec3bbb1ebf6d3153487da59260167f0ab1790d9022ea25abc385ce66400bab` |
| Substantive Lever guidance capture | `a4976d0108465b745bee567ca1ffc932f77c2cef6a332da741c6e4d8282f29f5` |
| Earlier loading-shell capture (rejected) | `6975e7bfb1c829ff15de5f682a3cbeb525a8475962d90d509eca28803dc031f4` |
