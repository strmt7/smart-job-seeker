# Listing boundaries and neighboring jobs · 29 December 2026

## Why paragraphs matter

[The French example](LISTING_REQUIREMENTS_2026-12-29.md) lost its
description and failed a combined title and employer comparison. We
could not tell which field differed. The opt-in test now reports each
comparison, candidate byte lengths and offsets, the selected range,
the number of additional roles, omission reasons and the presence of
each expected paragraph. It rejects an empty description before saving.

[Lever](https://github.com/lever/postings-api) distinguishes the position
name, description and lists. [Google's job posting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
also distinguishes a role title from the page title. An employer may use
different languages for those fields. A translated or shortened title
can change which listing gets saved.

The earlier text reader used the same space between an inline word and a
new job heading. [HTML headings and paragraphs](https://developer.mozilla.org/en-US/docs/Learn_web_development/Core/Structuring_content/Headings_and_paragraphs)
carry structure even when the previous item lacks punctuation. Reports
of [adjacent text merging](https://github.com/mozilla/readability/issues/939)
and [offset alignment](https://github.com/google/langextract/issues/259)
motivated checking source ranges and the saved record separately. Neither
report establishes the cause of the French failure.

## From page to saved job

1. The [browser](../../crates/waypoint_browser/src/lib.rs) emits one line
   break between semantic blocks, including headings, paragraphs, list
   items and table rows. Ordinary text nodes and inline markup keep their
   usual word separation. The reader skips the same control and script
   subtrees. Empty blocks add no bytes. The general form text reader
   continues to produce a single line.
2. [Listing inspection](../../apps/web_app/src/candidate_task.rs) uses
   the same block representation for initial text, saved capture, selected
   section and tail checks. A text change between interpretation and capture
   still prevents saving. Previously saved records are untouched.
3. The selector keeps short line endings as possible boundaries. Pages
   with over 500 breaks in the 32,000-byte sample keep the breaks in the
   text but group short fragments to limit prompt expansion. A range must
   still be verbatim, contain the initial quote and pass an independent
   role check. A boundary alone cannot establish that the role is correct.

The browser test checks all byte cutoffs in a mixed French, Greek, Japanese
and Arabic example, including an inline title and a bare text node after a
heading. The selector test keeps a short final condition before another job.
Markup in generic containers, CSS-generated text, inaccessible frames and
visual ordering can still differ from the captured reading order.

## Paired source check

The [frozen inputs](POSTING_REPLAY_2026-12-28.md) and
[selection method](LISTING_REQUIREMENTS_2026-12-29.md) are unchanged.
`measure_adjacent_role_boundaries` appends one fictional job to each
labeled posting. The two versions differ by one separator, a space or a
line break. We call the actual segmenter, then give the resolver the ideal
start and end if available. A pass requires the entire original text
through the last requirement and no part of the second job.

| Feed | One space | One line break | Lost after change |
|---|---:|---:|---:|
| CoinsPaid | 2 / 7 | 7 / 7 | 0 |
| Palantir | 164 / 301 | 301 / 301 | 0 |
| Veeva | 98 / 807 | 807 / 807 | 0 |
| Total | 264 / 1,115 | 1,115 / 1,115 | 0 |

Private run `require-lragrz3w`, executable digest prefix
`decb524926603256`. These 2,230 checks use the same revised binary.
They isolate the value of the boundary. They do not measure performance
on 2,230 distinct jobs or show that Muse chose the right boundaries.
The other role is synthetic. A website with no meaningful structural
break can still exhibit the flat result.

## Browser and model checks

The private `native_text_sections` test accepts
`WAYPOINT_LISTING_LAYOUT=flat` (default) or `blocks` alongside the
[existing row and paragraph inputs](LISTING_REQUIREMENTS_2026-12-29.md).
A separate `listing_blocks_survive_browser_capture` check uses the
existing isolated listing manifest and digest plus
`WAYPOINT_LISTING_TEXT_SHA256` for the expected UTF-8 bytes.

For the French case we verified the frozen feed and hosted URL digests,
then escaped the text into an offline article with a supplied employer,
one job heading and a paragraph per nonempty line of descriptionPlain.
This is reconstructed markup, not the employer's rendered layout. No
external scripts, links, forms or applicant data were used. The section,
tail, listing and archive agreed on 7,761 bytes across 33 lines. We
verified the text against the independently assembled lines with SHA-256
`e9cfcefd8ce3470bd740b693e5727f3834034de960275a24b8d67dc469bb9f66`.
The ordinary reader returned the space-separated version. The archive
check rejected that version when compared with the new capture.

Private run `listing-blocks-dbhchpfm`, executable digest prefix
`b9007f5713ba493c`. Two screenshot tiles were captured. We did not
grade their contents. The Windows AppContainer had zero capabilities.
Both temporary firewall rules had matching removals. The process exited
successfully and the scratch directory was removed.

Local checks passed for 89 focused web app tests and 23 browser traversal
tests. The offline capture is separate from the text model. The earlier
French failure remains open. Repeat flat and block interpretation with
the same Muse profile when physical memory permits. Compare both identity
fields, paragraph retention, unrelated content and encrypted reopen.
