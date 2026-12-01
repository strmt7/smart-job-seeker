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
