# Public discovery and posting contracts

20 November 2026 · Discovery candidate `a8d9569f` · [Release execution](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

The frozen cohort contains twelve anonymous role-and-region queries. Six
reference roles were selected from the current Vercel employer feed before
general search. The other six queries explore additional occupations and
locales. Their results still need independent relevance labels.

| Observation | Observed outcome |
| --- | --- |
| Greenhouse employer feed | 85 public posting rows received and 85 retained by the compiled app. All six reference listings appeared in the workspace. |
| Bound posting questions | All six official job-detail responses supplied the expected posting ID and URL plus 16–17 application questions, of which 10–12 were required. |
| FreeSerp general search | 12 of 12 pages returned in two batches, with 106 returned links, zero page errors and zero of the six exact reference URLs. |
| Lever API | The Spotify request returned HTTP 500. The Box request returned HTTP 404. |
| Ashby API | Fetching the API host's robots resource returned HTTP 401, so the current Ashby and Notion feeds were left unqueried in this sample. |

Greenhouse documents public job-detail requests that include application
questions when requested. Those responses establish current provider-side
field evidence. Access to a rendered application page and later workflow
steps requires separate browser evidence. The compiled-app run took the same
public discovery and web-search paths the workspace uses and left the
browser and tray closed. [Greenhouse Job Board API](https://docs.greenhouse.io/job-board)

The general index added discovery breadth. This limited reference set
demonstrates why official employer feeds contribute independent retrieval.
It provides no estimate of relevance for the remaining returned links. The
first FreeSerp robots request timed out. A bounded retry returned HTTP 200
and allowed the documented search path before the app sent its queries.
[FreeSerp documentation](https://freeserp.ai/docs.php)

## Ashby payload compatibility

Ashby's published job-board example identifies a posting by its public
`jobUrl` without an `id` field. Its `isListed` field tells clients to
omit direct-link-only jobs from the public result list. The previous
parser rejected a fictional posting with the same documented structure
because `id` was required. The published Lever contract also reports
separate posting and application URLs. Current live-provider results
remain scoped to the statuses above. [Ashby public posting API](https://developers.ashbyhq.com/docs/public-job-posting-api) · [Lever Postings API](https://github.com/lever/postings-api)

The revised parser accepts public postings with a usable listing URL
when the ID is absent. A canonical Ashby UUID scoped to the requested
board preserves the same identity if the explicit ID appears on a later
refresh. Other usable HTTPS job URLs retain URL-based identity. The
parser excludes explicitly unlisted jobs and keeps the source-bound
application URL and secondary locations. The same compiled fixture
check that reproduced the missing-ID error now passes. Separate coverage
checks the listing flag, explicit-ID compatibility and a mismatched
board namespace.

## Evidence

The raw primary documentation receipts, official HTTPS JSON and both
loopback workspace reports remain under ignored
`target/employment-long-budget-a8d9569f/`. The first FreeSerp documentation
capture was rejected because its marker named the wrong API path. The
corrected capture verified the documented `api.php` endpoint and retained
its own native receipt.

| Artifact | SHA-256 |
| --- | --- |
| Frozen query set | `99c4db5a0f10e74503d60fde5f6c36db96e6ae2e196d6cc812e8f9ecbd6b22f7` |
| Six independent question captures | `c93653a7462aca88bca1e5d18d087932d272adcf6311e37c7b19fe1c012973a0` |
| Direct board report | `a0eb37bb73dfab44a7d01fce4a24f1eb07234ec549f4bae642b7ed5f2ada8cc2` |
| General search report | `75cc47f2930749764760710299da71c8c0494fffec23d1212020a76a5506324e` |

Both app instances drained their owned jobs. The board and general search
runs sampled at least 13,810,696,192 and 13,841,022,976 bytes of available
RAM respectively while the separate employment rehearsal was active.
