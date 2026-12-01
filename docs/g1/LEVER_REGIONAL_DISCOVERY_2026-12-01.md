# Lever regional discovery

1 December 2026. Lever publishes separate global and European posting feeds
and hosted listing origins. The old refresh sent both to the global API.
Choose `lever-eu:board` in **Search several boards** for a European board.
The saved listing's hostname selects the right feed on refresh. The workspace
keeps the original provider and separately identifies each region's saved
posting and application route. [Lever Postings API](https://github.com/lever/postings-api)

## Public feed comparison

Read `leverdemo` once from each documented API origin after checking each
origin's `robots.txt`. Both robots responses were HTTP 200 and specified a
one-second crawl delay. Both posting responses were HTTP 200. Freeze the
demonstration requisition named in Lever's reference before comparing the
responses.

| Observation | Global | European |
| --- | ---: | ---: |
| Public posting rows | 10 | 324 |
| Documented demonstration requisition returned | 0 | 1 |
| Rows saved by the workspace when replaying the captured response | 10 | 324 |

Two posting IDs appeared in both feeds with different descriptions. The
workspace replay imported both records for each ID, retained all 334
application URLs and counted all 334 observations as unchanged on a second
pass. A fictional regression also preserved the ID and shortlist state of a
European listing saved before the feed distinction.

The compiled app's live check on this Linux cloud runner received connection
refusals on both API origins, showed two network errors and exited cleanly.
The replay exercised the workspace discovery and SQLite persistence path with
those same public responses captured independently. The application URLs
remain provider observations. Form availability and reachability require
separate checks.

## Evidence

The exact response bodies and compiled-app receipt are retained outside Git.

| Capture | SHA-256 |
| --- | --- |
| Lever developer reference | `451dec4831f206cf4e47eb9a9b4e87ff56324cc12aa3d5a55de239cf412bc1a4` |
| Global API response body | `7f214eec723a2fe8ada51da679d2dd35b6028c13b6057ef64e2ce9c53310c7b3` |
| European API response body | `f14276e6ac21f93e0ce969173b52bc24c235714489c69538907bc5985d93ba82` |
| Identical robots response body from each origin | `6aa3556bd611889c4480a143bb6186f9d0c5e919c6b4c9901f3a6a8141549a1b` |

## Duplicate review follows the posting site

Replaying the same 334 records on the previous workspace revision produced
two pending pairs labeled with matching requisitions. Both pairs reused the
same posting number across distinct Lever sites. The updated workspace keeps
both pairs available because their listing text also warrants comparison.
It shows the distinct board scopes in place of the matching requisition hint.
A fictional pair with unrelated role text stays outside duplicate review in
both ingestion orders. Existing review decisions keep their recorded status.
[Lever site and posting scope](https://github.com/lever/postings-api)

## Wider read-only route sample

Five employer boards supplied a frozen set of 60 posting routes across
Lever and Greenhouse. All 60 initial reads returned HTTP 200 after robots
checks. Fifty-nine met the literal role-title check and contained form and
file-input markup. The last route matched its saved role after normalizing
whitespace. Twelve frozen role-and-location queries returned 120 ranked
FreeSerp results. The earlier total of 119 groups results by host and path
within each query, combining two different query strings. The exact
listing or application URL appeared in zero of the 12 searches. The role
and route labels came from the employer feeds.
[Lever postings](https://github.com/lever/postings-api) · [Greenhouse job boards](https://developers.greenhouse.io/job-board.html) · [FreeSerp API](https://freeserp.ai/docs.php)

Reviewing the returned titles and excerpts against the employer data found one
publisher-confirmed copy at rank three. The OLX listing linked to the exact
same Lever posting path and shared seven description excerpts with the
employer feed. Another result resembled a target vacancy, but its source
returned HTTP 403. Nine selected results received read-only checks. Four
returned HTTP 404, two HTTP 200 pages lacked the advertised vacancy, and one
HTTP 200 result was the employer's broader listings page. These observations
describe the frozen query set. [NIST test collection methodology](https://trec.nist.gov/overview.html)

The confirmed OLX copy uses `Aplikuj teraz` followed by a screen-reader
new-tab warning. Smart Jobseeker recognizes the Polish application link and
keeps its full accessible name for review. The query-bearing destination
still requires the user to select it. [W3C new-window warning technique](https://www.w3.org/WAI/WCAG22/Techniques/general/G201)

The route plan SHA-256 is
`1e1aa0008a6b20004f411c5a935a3cd774791d7d20c063b7fb7c23a1d26e246d`.
The search plan SHA-256 is
`7bae3498e40c670a6d28b464178cd91db303882d81b340415150f252c36d6cdd`.
The ranked relevance receipt SHA-256 is
`7192227bdbe21af664f5ba3a5be51031ef7a0e2e590edacbcdfac9b7504da590`.
The native responses and receipts stay outside Git.
