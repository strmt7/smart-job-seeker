# Comparing saved job descriptions · 29 December 2026

The [independent listing study](COMPARING_LISTINGS_2026-12-29.md) found
one listing with 26 possible matches. Titles and locations can be similar
even when the duties differ. Open **Possible duplicates** and choose
**Compare job descriptions** to read the saved text before deciding.
**Find difference** moves within one description. Closing the comparison
clears both texts. Reopening checks the pair again.

## Design and boundaries

* [HubSpot's comparison](https://knowledge.hubspot.com/records/manage-duplicate-records?tab=tab-crm)
  separates examining properties from deciding a match.
  [Practitioner feedback](https://community.hubspot.com/t/rejecting-a-duplicate-merge-from-popup/112876)
  highlights the cost of switching screens. We kept both texts in the
  pending comparison and kept local model review separate.
* [VS Code's comparison editor](https://code.visualstudio.com/updates/v1_81)
  offers ways to focus on differences. For jobs, unchanged context can be
  decisive. We keep it in both panes. Wide panels show both columns.
  Narrow panels stack them. Reading settings apply to both.
* [Unicode sentence boundaries](https://www.unicode.org/reports/tr29/)
  and [the browser segmenter](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Intl/Segmenter)
  support more scripts than splitting at periods. Browser, locale and
  abbreviations can affect boundaries. This view cannot judge semantic
  equivalence, the significance of a change or whether a job is still open.

## Read contract

The workspace handles `POST /api/duplicates/descriptions` as a read.
Supply distinct saved IDs `id` and `other`, a positive pending pair
`revision`, and both `content_hash` and `other_hash`. Send an explicit
null when the saved row has no hash. The existing counterpart response
now includes its content hash. Within one database snapshot, the server
checks the pending pair and each listing revision before returning either
description. It responds with the revision and ordered `first` and
`second` objects. Each contains `job_id`, `description` and `truncated`.
The existing saved-description reader supplies at most 30,000 UTF-8 bytes
per posting, ending on a character boundary. A hash can be absent, so a
null check alone cannot certify text identity. No decision or grant is issued.

The browser checks order, revision, types and size. An old reply cannot
populate a closed, replaced or reopened panel. Blank and shortened texts
disable highlighting for both sides. No markup in a description is
interpreted. To compare sentences, the browser normalizes canonical Unicode
and spacing only for lookup. Each occurrence consumes one match. A reordered
sentence can still match. Consecutive runs share a marker. If segmentation
is unavailable or either side would need over 512 runs, show the full
available text without highlights. There is no model request, link fetch or
additional persisted copy.

## What we measured

The [Lever posting format](https://github.com/lever/postings-api) separates
the introduction, lists and closing text. We used **only** the
`descriptionPlain` introduction from every saved record in the three
[existing captures](LISTING_REQUIREMENTS_2026-12-29.md). We verified
the file digests against the capture logs. The source highlighter ran
under Node 24.22.3 with ICU 78.3 on 1,195 nonblank introductions.

* Insert a single English or Greek work-permit sentence on its own line at
  the first newline at or after the midpoint, or at the end if none follows.
  All 1,195 edited copies highlighted that sentence. Concatenating each
  side's runs reproduced both inputs exactly. These are controlled edits.
* For every repeated exact title in a feed compare its introduction with
  the first occurrence. Of 624 pairs, 448 were identical, 53 differed but
  had matching sentence counts after normalization, and 123 showed at
  least one unmatched occurrence. The largest result across both exercises
  had 30 runs on one side. This says nothing about omitted list sections,
  the accuracy of duplicate decisions or the time a person needs to review them.

The [UI tests](../../apps/web_app/tests/duplicate-descriptions-ui.test.js)
cover repeated sentences, decomposed accents, Greek, Japanese, Arabic,
plain-text markup, incomplete data, wrong IDs, old replies and closing
during a read. Fourteen workspace read tests passed, including a fictional
pending pair with Greek text, wrong revisions, missing hashes and a saved
decision. All 205 UI test files passed.

## Compiled workspace

The private Windows run `descriptions-2b_szwkv` under
`target/interface-review-fq1pl_uo` used the local debug build with SHA-256
`f73811f284e040e8d6fcdefebbbeb575940e77349ca00759e4820b8303a1db85`.
We checked that the embedded HTML, JavaScript and theme matched source.
The test saved two fictional jobs with the same employer and title,
different locations and different experience requirements. The UI read
the pair and both descriptions from the encrypted workspace, with no
substitution for those responses. Both descriptions matched the inputs
as a set. No description comparison request ran until expansion.
The browser displayed four highlighted passages. We moved to the second
difference in one pane, closed the comparison, checked removal and
reopened it with a second read.

The panes had no horizontal overflow at 246, 320, 390, 420, 768, 851,
920, 1060 and 1440 CSS pixels. We inspected screenshots at 320 and 1440.
The zero-capability isolated browser reported seven audited processes
and complete cleanup. Both temporary firewall rules had matching removals.
The browser and app exited successfully. This was a local Windows build,
not a packaged upgrade or an accessibility certification.
