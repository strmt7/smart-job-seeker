# Real posting import and recovery · 28 December 2026

## What we measured

The first R07 sample used **13 employer feeds** from two providers, including
both Lever regions. Twelve returned 6,567 distinct postings with 6,567 distinct
listing URLs. Spotify returned an empty array. It provides no positive test
case and doesn't prove the employer has no openings. The observations are a
convenience sample of public postings, heavily weighted toward US employers.
A posting may advertise one role in several locations.

We read public [Greenhouse job metadata](https://developers.greenhouse.io/job-board.html)
without descriptions and [Lever postings](https://github.com/lever/postings-api)
with descriptions. Each request used the default registry, public network
client, provider robots checks and serial GETs. No listing destination was
visited. No candidate data, application action, login or email was involved.
The private snapshots total 23,889,089 bytes. Digests below are abbreviated
for identification. Replay requires the full SHA-256 from the capture log.

| Board | Postings | Reached comparison limit | SHA-256 prefix |
|---|---:|---:|---|
| Greenhouse · Anduril | 2,649 | 2,449 | 9a91f743d533 |
| Greenhouse · Canonical | 319 | 119 | ba9fffc22cca |
| Greenhouse · Cloudflare | 537 | 337 | 28bef1bdad49 |
| Greenhouse · Databricks | 715 | 515 | d3fbdaa7b93a |
| Greenhouse · Discord | 27 | 0 | 7b3b984a6d21 |
| Greenhouse · Figma | 152 | 0 | 835e35d93edc |
| Greenhouse · Reddit | 171 | 0 | cc216e7e8ac4 |
| Greenhouse · Stripe | 721 | 521 | 5a945c2cb43b |
| Greenhouse · Vercel | 81 | 0 | d2bb18285498 |
| Lever · Palantir | 315 | 115 | 69ee33154085 |
| Lever · Spotify | 0 | — | 4f53cda18c2b |
| Lever · Veeva | 869 | 669 | 260749347876 |
| Lever EU · CoinsPaid | 11 | 0 | 25adbac75458 |

The [opt-in checks](../../crates/waypoint_workspace/src/public_discovery/posting_replay.rs)
compare raw rows with the production parser. For each nonempty feed we
verified provider, namespace, posting identity, title and destination.
Greenhouse checks also cover reported total, location and available positive
internal job IDs. Lever checks include preservation of supplied application
links. Rejected links must be inspected separately before calling them errors.
The check does not follow them or establish application availability.

Each nonempty feed went into its own temporary **Windows SQLCipher and DPAPI**
workspace using the normal discovery and storage functions with frozen input.
The tests checked the title and URL multiset, then reopened the database,
compared record IDs, titles, URLs and content hashes and imported again.
All 6,567 were unchanged. There were zero new or updated records on replay.
The twelve isolated jobs took 207.545 seconds including launch and teardown.
Peak Windows Job commit was 69,050,368 bytes. Temporary directories were
removed. The test binary used the optimized comparison code before the web
worker progress callback was added. These checks do not time the browser,
combined feeds in one database, or simultaneous activity.

## Failures and changes

* Palantir returned 6,236,985 bytes. Veeva exceeded the first 8 MiB test
  limit. A second GET with the shared network limit returned 12,218,529
  bytes and parsed all 869 rows. The web worker had a separate 4 MiB limit
  that excluded both. It now uses the same bounded network budget as the
  workspace with a 30-second board request timeout. The single worker and
  one-message buffer remain. Recheck full-content feeds and responsiveness
  through the compiled workspace before claiming support for large boards.
* Duplicate matching repeatedly split earlier descriptions into words.
  The store now reuses normalized words within one import by matching exact
  saved text. A 16 MiB estimate limits retained entries. Uncached comparisons
  run normally and changed text cannot inherit a previous score. One Windows
  debug comparison with the same plain temporary store and feed took 90.408
  then 20.840 seconds for Palantir. Peak job commit rose from 30,040,064 to
  38,195,200 bytes. Veeva hit the 220-second watchdog before the change and
  finished in 38.507 seconds afterwards. These single observations include
  other host activity and extra checks in the revised runner.
* A full report channel could expire while a previous board was still being
  saved. Progress on another posting now renews the delivery deadline. A
  polling client alone cannot extend it. Only a committed transaction counts
  as saved. The timeout and failed checkpoint controls are separate from the
  real feed study.

## Duplicate coverage

Of 5,372 Greenhouse postings, 5,371 supplied an internal job ID, with 3,958
distinct board-scoped internal IDs. Of those roles, 706 had multiple postings
and 547 had multiple titles. Conversely 57 exact employer, title and location
groups contained 125 different internal IDs. Matching titles alone would
both miss and conflate jobs. Preserve separate postings and show evidence
for review. A shared role ID alone does not authorize a merge.

The ordinary candidate comparison reported bounded coverage for 4,725
postings. No rows were waiting for indexing. These counts do not measure
the accuracy of proposed duplicates across unrelated publishers.

### Independent sibling checks

Seven Greenhouse feeds contained more than one posting for a known role.
The check grouped the original response by internal ID within each board.
It then repeated encrypted import and restart, followed each related-posting
cursor, and checked both directions of every expected pair. It rejected
unexpected links from the publisher-ID lookup. The generic review queue may
contain legitimate candidates with different IDs. This study did not rate
those candidates.

| Feed | Expected pairs | In ordinary review | Additional pairs from publisher IDs |
|---|---:|---:|---:|
| Anduril | 2,295 | 2,295 | 0 |
| Canonical | 406 | 406 | 0 |
| Cloudflare | 43 | 34 | 9 |
| Databricks | 246 | 246 | 0 |
| Reddit | 18 | 18 | 0 |
| Stripe | 53 | 23 | 30 |
| Vercel | 5 | 5 | 0 |
| **Total** | **3,066** | **3,027** | **39** |

All 6,132 directional checks passed. This measures retrievability in the
workspace's two review interfaces. It does not show whether people find
the related listings in the UI or whether a role accepts a single application
across locations. The replay used the same saved bytes and adds no new postings.

The highest-value follow-up is to compare unrelated publisher copies, alternate
destinations and ambiguous pairs against independent labels. Preserve the 39
additional cases when changing candidate ordering. Measure the effect on
unrelated suggestions and review time, including ordinary cases under the limit.
Keep accepted, distinct and undecided pairs separate.

## Regression checks

The initial workspace library suite passed 100 tests with three opt-in
checks skipped. After the import changes, 65 focused search, storage and
workspace tests passed with seven opt-in tests outside that run. The web
application passed ten discovery tests including cancellation, interrupted
checkpoints and timeout accounting. The UI suite passed all 204 files and
the accessible-name inventory. The rendered [appearance checks](WORKSPACE_PREFERENCES_2026-12-28.md)
preceded the last discovery wording edits. Their regression tests check
the wording and the distinction between an absent listing and a closed role.

## Repeating the checks

Use a fresh private subfolder of the checkout's ignored `target` directory.
Set process-local `WAYPOINT_SAMPLE_DIR` to its absolute path,
`WAYPOINT_PROVIDER` to `greenhouse`, `lever` or `lever-eu` and
`WAYPOINT_BOARD` to one permitted public slug. Use the normal Windows build
environment and one worker. The test selector is
`cargo test --locked -p waypoint_workspace --features sqlcipher --lib public_discovery::posting_replay::TEST -- --ignored --nocapture --test-threads=1`.
Choose one exact test name in place of `TEST`.

* `capture_posting_sample` checks the current policy and saves one new
  response without overwriting an earlier snapshot. Review the full digest.
* Set `WAYPOINT_SAMPLE_SHA256` to that capture digest and use
  `replay_encrypted_posting_sample` on Windows for offline recovery.
  `replay_posting_sample` uses an ordinary disposable database for
  comparison. Never use a candidate's workspace.

Local evidence remains under `target/page-check-8epjd4i0`. Preserve the empty
capture, size failure and interrupted baseline. Public Git history contains
no snapshot bodies, database files or candidate records from the study.
