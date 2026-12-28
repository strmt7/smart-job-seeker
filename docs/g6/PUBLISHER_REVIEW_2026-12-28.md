# Which postings belong together? · 28 December 2026

## What the publisher can tell us

The [Greenhouse job board API](https://developers.greenhouse.io/job-board.html)
distinguishes a post ID from the underlying job ID. A board can publish
[multiple posts for one job](https://support.greenhouse.io/hc/en-us/articles/217267766-Create-multiple-job-posts-for-a-single-job).
A [reported location mismatch](https://github.com/aaron-seq/CareerAgent/issues/67)
and a [recruiting discussion](https://www.reddit.com/r/recruitinghell/comments/1yb39r4/)
illustrate opposite errors. Two listings for different cities may be
independent positions or recruiting for the same team. Neither the title
nor the city settles the question.

We checked all ordinary review pages in nine encrypted workspaces after
importing, reopening and reimporting the [frozen feeds](POSTING_REPLAY_2026-12-28.md#repeating-the-checks).
Each board was isolated. The check compared the displayed relationship
with the original positive internal IDs, mapped by exact saved URL. Each
pair counts once. The last two columns are subsets of the first two.

| Board | Shared record | Distinct records | Shared with different titles | Distinct with identical titles |
|---|---:|---:|---:|---:|
| Anduril | 2,295 | 4,321 | 1,906 | 283 |
| Canonical | 406 | 235 | 402 | 1 |
| Cloudflare | 34 | 1,418 | 33 | 40 |
| Databricks | 246 | 3,162 | 120 | 290 |
| Discord | 0 | 2 | 0 | 0 |
| Figma | 0 | 236 | 0 | 0 |
| Reddit | 18 | 340 | 2 | 3 |
| Stripe | 32 | 1,360 | 16 | 65 |
| Vercel | 5 | 69 | 4 | 3 |
| **Total** | **3,036** | **11,143** | **2,483** | **685** |

An independent count across the full feeds used n × (n − 1) / 2 within
groups by board and job ID, exact title, and the intersection. Of 5,372
postings, one had no positive internal ID. There were 553 pairs sharing
both title and job ID, 2,513 sharing only the ID and 685 sharing only the
title. All 685 title-only pairs reached ordinary review.

The 5,372 postings produced 14,179 ordinary comparisons. Every relationship
agreed with its source. None was unknown in this sample. The separate
related-postings view recovered 30 more shared pairs, nine at Cloudflare
and 21 at Stripe. All 6,132 directional sibling checks passed. Ordinary
comparison coverage was still bounded on 3,941 postings. This is a
development replay. A shared record cannot tell us whether two cities
require separate applications. Distinct records may include reposts.
The 11,143 count measures review workload, not false positives.

## How evidence reaches the decision

- The existing joins check the saved URL, board and source on both
  postings. The workspace now passes a typed relationship to the reader
  and to the advisory comparison. Unknown evidence stays absent. This
  does not add a second index, a schema change or another model call.
- One database snapshot binds the pending pair, board relationship and
  descriptions. The digest includes the relationship and full texts.
  A changed revision or digest invalidates advice. The publisher summary
  is separate from listing text and cannot supply either required quote.
  Each comparison now admits up to 32,000 serialized bytes per listing,
  previously 2,600. Longer text retains marked samples from the beginning,
  middle and end. The multi-listing search budget is unchanged.
- The [record review pattern](https://knowledge.hubspot.com/records/manage-duplicate-records)
  informed the list and detailed comparison. Each row identifies the
  counterpart. The board note appears before the table. A lone pair,
  a previous decision requiring review or a missing counterpart stays
  visible. No item is dismissed, combined, preferred or approved from
  publisher data or model advice.

## Paired model check

We selected three Vercel postings from the original metadata snapshot.
Two shared an exact title and differed in location and publisher job ID.
The London post and a differently named post shared an internal ID. The
test used the production discovery path for just those records, reopened
the encrypted workspace and required both pairs to be pending. Muse
Glimmer 1.5 30B through Strata read the same listings with and without the
publisher relationship. Only the relationship was withheld for the
control, with the order reversed for the second pair.

| Pair | Relationship withheld | Relationship supplied |
|---|---|---|
| Same title, different cities and records | Possibly different | Possibly different |
| Different titles, shared record | Possibly same | Possibly same |

All four calls had a verified completion, xhigh reasoning, a 524,288-token
ceiling and valid nonempty excerpts from both listings. The original
pending comparison digest still matched after every call. The test took
212.06 seconds including cold startup. Minimum sampled available RAM was
12,176,232,448 bytes against a 6,830,538,752-byte reserve.

There was **no observed verdict change**. This does not measure explanation
quality or prove a gain from supplying the relationship. These are selected
cases from one board, with no full job descriptions. Test long and
conflicting descriptions separately before generalizing.

## Verification and reproduction

- The workspace test executable `b437c894fe9f` (SHA-256 prefix) ran
  the nine frozen `replay_encrypted_posting_sample` checks. Private
  receipts and aggregate logs are in `target/routes-zxtyc6fq`. Eleven
  focused workspace tests passed.
- Use the Vercel snapshot and digest from the same replay. Set
  `WAYPOINT_COMPARE_PAIRS` to
  `[[6298893004,5752958004],[5752958004,5752956004]]` in the test
  process. With the registered Muse profile, run the exact ignored
  `duplicate_compare::tests::observe_publisher_comparison` test under
  the isolated Windows launcher with `--nocapture`. The test uses no
  public network. Keep the receipt and logs private. Test executable
  `67c2aaa0e16c` ran seven focused web tests and the separate native
  check under `target/routes-ryfe46zn`.
- Two isolated Chromium passes used fictional jobs, including Greek, at
  widths 1,376, 1,060, 920, 851, 390, 320 and 246 with enlarged text on
  narrower screens. The first showed redundant single-page controls.
  The second hid those controls, checked the count, expanded the intended
  London comparison, checked the unknown case and traversed two pages in
  both directions with no overflow. Private runs were `versions-uuph7x9o`
  and `versions-k365yuva` under `target/interface-review-fq1pl_uo`.
  These were component checks using current assets. They did not mutate
  a real pair, upload a document or apply to a job.
- Next, label independent cross-provider copies and distinct postings
  with changed destinations. Evaluate unresolved pairs by risk and
  review time while keeping existing decisions and application holds.
