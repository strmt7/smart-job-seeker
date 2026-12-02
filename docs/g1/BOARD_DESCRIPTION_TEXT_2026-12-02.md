# Imported listing text and reviewed descriptions

2 December 2026 · CPU discovery qualification

A fictional board description combined a quoted `>` in an element attribute,
a literal `C++ <class>` and the instruction to verify pressure `< 5`. The old
import produced `b'>Use C++ and verify pressure`. It also lost the sentence
that said remote work was unavailable. The title alone contained `(Remote)`.

The importer now uses the HTML tokenizer already resolved for the app. It
keeps character references in the text stream, recognizes markup with quoted
attributes and omits the contents of script and style elements. Greenhouse
can concatenate a plain introduction with HTML escaped by its editor. For
that shape the importer unwraps the confirmed outer markup once, then
tokenizes the fragment. Plain-text fields retain their existing handling.
[HTML tokenization](https://html.spec.whatwg.org/multipage/parsing.html#tag-open-state) · [Greenhouse job-board API](https://developers.greenhouse.io/job-board.html) · [Tokenizer interface](https://docs.rs/html5ever/0.40.1/html5ever/tokenizer/trait.TokenSink.html)

When a provider returns a changed observation for the same source, the
workspace checks whether the saved text still reproduces the previous
provider revision. If it does, the new source description replaces it. If
the retained description differs from the previous observation, the import
keeps that text and counts the retention in the board report. The current
source revision, sighting and remote evidence still advance. Use the existing
listing reinspection when you want to adopt the changed description.

## Verification

| Check | Result |
| --- | --- |
| Fictional connector | Raw HTML and an escaped Greenhouse fragment after a plain introduction retained the technical characters and the full sentence about remote work. The conflicting source wording prevented a confirmed remote classification. |
| Saved workspace | Two saved roles received the same corrected description. The role with the reviewed description kept that text and its shortlist stage. The untouched role received the complete new description. Both retained the new source observation and current remote evidence after restart. |
| Recorded public responses | Replayed 15 Greenhouse rows, eight Lever EU rows and five Jobicy rows through the pinned connectors before and after the change. All 28 listing URLs, normalized descriptions and remote evidence values matched exactly. The retained snapshots preserve the source bytes and scope of that comparison. [Greenhouse feed](https://boards-api.greenhouse.io/v1/boards/indeedflex/jobs?content=true) · [Lever EU feed](https://api.eu.lever.co/v0/postings/sportalliance?mode=json) · [Jobicy public API](https://jobicy.com/jobs-rss-feed) |

The recorded public bodies establish equivalent output for those responses.
For a future parser change, repeat the comparison against a frozen mixed
sample before attributing any change in downstream fit or retrieval to it.

## European boards and published company names

Greenhouse's documented global API returned HTTP 200 for two public boards
whose job addresses all use `job-boards.eu.greenhouse.io`. Both API requests
passed the provider's robots rules. The separately suggested European API
hostname did not resolve on the research host. The app keeps using the
documented API and retains each exact hosted listing address.
[Greenhouse Job Board API](https://docs.greenhouse.io/job-board) · [Hosted board tokens](https://support.greenhouse.io/hc/en-us/articles/360020776251-Job-board-URL-for-Greenhouse-hosted-job-board)

| Board token | Published company name | Exact listing addresses | Response SHA-256 |
| --- | --- | ---: | --- |
| `hrwallingford` | HR Wallingford | 6 | `f3269ad587213fd9976c77741655ede1cfb7e13bd1da8401ca18af3b4a3ac83d` |
| `thirdbridge` | Third Bridge | 156 | `94979d9f2d70be779a25b9668020c411ce9a1968af5cdbfebe36fb0cc72da51b` |

The parser uses a valid `company_name` for display and keeps the board
token and public posting ID for identity. A later response without a usable
name keeps the last saved label. A new role without a name uses its board
token. The parser reads the documented envelope and the legacy bare list.
A present `meta.total` that differs from the returned array length yields a
degraded board result and retains the existing workspace.

The optimized old importer inserted all 162 roles under their board tokens.
The new importer refreshed those same rows with their published company names
and inserted none. Replaying the same response again found all 162 unchanged.
The normalized descriptions, source addresses, dates and remote evidence
matched across the builds. Third Bridge had 156 public postings and 87
distinct internal job IDs. The replay retained every public posting.
The compiled app reopened all 162 exact listing addresses. Keyboard search
by each published company name returned the same six and 156 roles at
1,280 and 412 pixels, and all three app listeners closed.

A fictional refresh also preserved an archived role's shortlist stage,
description and saved ID across the name correction, restart and subsequent
response without a company name. A response claiming one role and returning
zero was reported as parser drift.
[HR Wallingford feed](https://boards-api.greenhouse.io/v1/boards/hrwallingford/jobs?content=true) · [Third Bridge feed](https://boards-api.greenhouse.io/v1/boards/thirdbridge/jobs?content=true)

A second fictional refresh returned one posting ID twice, as a number and a
string, with conflicting routes. The old importer reported two results and
replaced the archived role's saved route. The new importer reports parser
drift with zero results and preserves the exact saved route and description
digest. It also checks repeated exact URLs in legacy rows without posting
IDs. The optimized importer still accepted all 162 recorded public postings
with the same normalized listing field digests.

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
