# When someone saves the application link · 29 December 2026

A job can have two addresses. [Lever](https://github.com/lever/postings-api)
publishes `hostedUrl` and `applyUrl`. [Ashby](https://developers.ashbyhq.com/docs/public-job-posting-api)
separates `jobUrl` and `applyUrl`. Someone saving the second address by
hand may use different wording for both the title and the company. That
used to leave no comparison to review in our controlled example.

## What the app does

1. Save either record first. An exact match between the current board
   application link and the other saved address adds a pending comparison.
   Both jobs remain available. No application page is contacted.
2. Open **Possible duplicates**. **Matching application link** explains
   what connects the jobs. The comparison prompt gets the same information.
   A form may serve several roles. Only the person reviewing the pair
   decides whether these are the same opening.
3. When a board withdraws or changes a link, recheck affected pairs.
   An earlier decision remains in the history. The old comparison cannot
   authorize a new decision. An identical refresh preserves the decision.

The store checks the publisher, listing address and current destination.
It uses exact indexed lookups in both directions. The normal text
candidate limit cannot displace this evidence. Migration 78 adds the
reverse index and checks existing routes inside the schema transaction.
It skips stale routes and preserves existing decisions. See the SQLite
[query planner](https://www.sqlite.org/queryplanner.html).

## Controlled replay on Windows

We used [archived public feeds](POSTING_REPLAY_2026-12-28.md) from
28 December. For each raw posting we saved its application address with
a synthetic, unrelated title and employer, no location and no requisition.
We ran both save orders in separate encrypted workspaces, reopened each
one, repeated the feed and compared every manual record's review page
with the exact pair of URLs in the raw feed. **Extra** counts suggestions
on the manual records only. Board-to-board suggestions are a different
population.

| Frozen feed | SHA-256 prefix | Listings | Board first | Link first | Extra |
|---|---|---:|---:|---:|---:|
| CoinsPaid, EU | `25adbac75458` | 11 | 11 | 11 | 0 |
| Palantir | `69ee33154085` | 315 | 315 | 315 | 0 |
| Veeva | `260749347876` | 869 | 869 | 869 | 0 |

The baseline executable (`ca4cecab8a37`) found zero of the eleven EU
pairs in either order. The revised executable (`8ade157b395a`) found
2,390 of 2,390 expected pairs across the two orders. The first Veeva
capture had failed. Its successful replacement had a separate receipt,
so the initial batch stopped before that feed. We verified the replacement
digest before running it. The three checks took about 22, 150 and 448
seconds respectively. Each test removed its temporary workspace.

To repeat, use the encrypted workspace test binary with the frozen feed
settings described in the linked replay and the exact ignored test
`public_discovery::posting_replay::replay_application_copies`. Use the
full independently recorded SHA-256. Keep raw feeds and logs private.

The test covers 1,195 real listings with manufactured copies. It does
not estimate prevalence, unrelated false positives in the wild, independent
cross-provider recall, translation accuracy or completed applications.
No inference, live form actions or submission occurred in this replay.
