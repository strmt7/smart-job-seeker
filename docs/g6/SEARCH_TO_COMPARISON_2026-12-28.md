# Finding a second copy and comparing jobs · 28 December 2026

## Search and recovery

The Windows debug app built at `155b3d66` (executable SHA-256 prefix
`4bf8e69df4cf3f06`) searched for three previously checked positions. The
phrases were the employer and role followed by jobs or careers. Each query
had one page, default ordering and no candidate details. We used the
app's loopback batch endpoints. Neither a browser nor a paid API was used.

| Target | [FreeSerp](https://freeserp.ai/docs.php) links | [Wiby](https://wiby.me/about/) links | Public posting number in a result URL |
|---|---:|---:|---|
| Canonical · Developer Relations Engineer | 10 | 0 | FreeSerp rank 3 |
| Figma · Software Engineer, Distributed Systems | 10 | 0 | FreeSerp rank 1 |
| Vercel · Software Engineer, AI Gateway | 10 | 0 | None |

All six pages succeeded. Engine availability was unreported throughout.
The 30 returned addresses were distinct. None was the exact Greenhouse
address with the expected board and post. A number in a URL alone doesn't
prove a match. One address digest matched [Canonical's own listing](https://canonical.com/careers/5143011)
and the public title and posting number matched the [publisher copy](https://job-boards.greenhouse.io/canonical/jobs/5143011).
The other candidates remain ungraded. This is a small retrieval sample
with known target titles. It does not measure broad discovery recall.

Each provider's exact page history and task ID survived a forced stop
of the isolated test app and reopening the same encrypted workspace before
the next search. We exercised one saved batch at a time. This does not
test simultaneous provider histories. Windows briefly held a database
file open during first cleanup. We verified all owned processes had exited
and exclusive file access was available, then removed the disposable test
workspace. The next local check allowed a bounded wait for handle release.

## What a 100% title overlap means

We used Add job through the compiled app in a separate disposable workspace.
One pair comprised the two Canonical addresses above, using the same board
metadata for each. Two controls came from retained Canonical metadata.
One pair had identical titles and different publisher role IDs. The other
had identical titles and a shared role ID. The app received the six links,
titles, company and location, with no private IDs or invented descriptions.
The internal role IDs were withheld for comparison. This tests link intake,
not automatic extraction of employer-page contents.

All six records remained separate and each pointed to its paired record
for review. All three pairs scored 100 for title overlap and stayed pending.
The selected listing stayed shortlisted, its copy stayed unselected and
all six review results survived reopening. Adding all six links again
returned the same identities. We made no duplicate decisions and submitted
nothing. Distinct role IDs do not always imply different openings.

## Comparing dates in the workspace

The previous comparison display only understood numeric seconds.
The original [posting sample](POSTING_REPLAY_2026-12-28.md) contains
5,372 Greenhouse publication timestamps with offsets and 1,195 Lever
creation timestamps in milliseconds. The connector prefixes the latter
with `unix:`. All 6,567 inputs fell outside the earlier parser.
The revised JavaScript display agreed with independent Python UTC date
conversion for all 6,567. The UTC date differed from the printed source
day in 623 cases. A creation or publication date is not a last-seen time.
The tests also cover invalid dates, unknown zones and absent values.

The source UI now compares both records with [column and row headings](https://www.w3.org/WAI/tutorials/tables/two-headers/).
Why these look similar opens the original reason and addresses. Previously
saved decisions and changes stay visible. A fictional rendered component
test caught broken words at enlarged text. At small widths each row label
now appears above both values. The repeat checked 612, 390, 356, 355, 320,
246 and 218 CSS pixels, including expanded details, overflow and header
roles. We visually checked 612, 320 and 246 pixels. This was an isolated
source-asset review, separate from the compiled API tests. All 204 UI test
files and the accessible-name inventory passed.

Private evidence is under `target/web-retrieval-fmiz0id2` and
`target/interface-review-fq1pl_uo/design-okzqpquw`. The two private
search scripts and summaries contain no candidate data. The test used
the saved URL digests to check exact addresses. No provider payloads
or personal details are required in Git.
