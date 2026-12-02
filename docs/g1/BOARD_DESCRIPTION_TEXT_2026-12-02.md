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

[Release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
