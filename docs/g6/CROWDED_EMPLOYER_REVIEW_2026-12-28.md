# Duplicate review at a large employer · 28 December 2026

## What we found

Two listings can have the same employer and similar titles without sharing a
URL or requisition number. The regular comparison prioritizes URLs and
requisitions. For a common employer token it then takes rows in ID order.
The [first replay](POSTING_REPLAY_2026-12-28.md) found 4,725 listings with
incomplete comparison coverage. We tested the first records outside that
window in the compiled local app.

## Inputs and comparison

We sorted the 319 public Canonical listings by SHA-256 of the UTF-8 bytes
of each exact Greenhouse address. We imported positions 1–214 in this
order. We checked positions 201–214 on the employer site before measuring
the app. The employer page titles and posting numbers agreed with the
publisher on all 14. Examples include the [employer page](https://canonical.com/careers/5517891)
and [board listing](https://job-boards.greenhouse.io/canonical/jobs/5517891).
Position 7 was the [previously discovered copy](SEARCH_TO_COMPARISON_2026-12-28.md).
These are labels for copies of a posting. They do not establish which
postings share an application process.

Each build received the same 214 board records, followed by 15 employer
links and 15 fictional variations. The first example in each set of 15
was the in-window control. The variations replaced the first Senior
with Sr. or appended a gender notation, changed the employer suffix
and used a fictional address. We retained the public location and left
description and requisition blank throughout. The posting numbers were
part of the links only. The test did not fetch the URLs at intake.

The loopback client used Add job, the selected listing and every page of
duplicate review for each of the 30 probes. We required distinct saved IDs,
the original addresses and titles, consistent pagination, pending status
and unchanged results on reopening and adding the 45 focus links again.
No pair decision, model request, application, upload or email was involved.

## Changes

* The store adds a second candidate lookup if ordinary comparisons hit a
  bound. This follows the idea of [multiple blocking rules](https://moj-analytical-services.github.io/splink/topic_guides/blocking/blocking_rules.html).
  It uses the existing normalized employer and title word sets, including
  the rule for an explicit location suffix. The original candidates remain.
  Up to 200 additional rows can come from the same normalized role, subject
  to the existing scorer. Coverage still says bounded. No automatic decision
  follows from a key or title match.
* Schema 77 adds a derived key to the employer index. Existing invalidation
  rules remove it with the index marker. Migration reads 64 rows at a time
  in the schema transaction, then queues bounded rows with a matching peer
  for ordinary rechecking. Prior decisions stay in place. The
  [partial index](https://www.sqlite.org/partialindex.html) excludes absent
  keys. Migration latency on large existing installations remains unmeasured.
* The first candidate build stopped with a typed database-busy refusal
  after at least 200 successful saves. Its process exited and the listener
  closed. We did not recover a comparison from that run. We cannot identify
  the exact lock owner from the response. The idle duplicate worker used to
  request a [write transaction](https://sqlite.org/lang_transaction.html)
  even on an empty poll. It now checks for work first. Manual job entry
  retries the same local snapshot for up to two seconds only for an
  explicit HTTP 503 with code `workspace_busy`. Other failures propagate.
  The comparison client itself does not retry.
* The duplicate worker and local email approval checks now share the same
  outstanding recheck list, including the Unicode location pass. No delivery
  permissions or retry rules changed.

## Results

| Expected board-to-copy proposal | Original | Revised |
|---|---:|---:|
| Employer links beyond the first 200 | 0/14 | 14/14 |
| Fictional title changes beyond the first 200 | 0/14 | 14/14 |
| In-window controls | 2/2 | 2/2 |

Both completed runs kept all 244 listings distinct through restart. The
revised app retained all 78 proposals touching the probes and added 33.
Those include the 28 above and five employer-to-variation comparisons
for the same originals. The 78 existing suggestions are ungraded. This
single employer study measures recovery of known pairs, not precision.
The revised run had no busy response. SHA-256 prefixes for the private
input and Windows executables identify the runs below.

| Input | Original | Interrupted | Revised |
|---|---|---|---|
| `7d65a66e6f86` | `4bf8e69df4cf` | `f46574fa5ad9` | `bce38c221766` |

We also replayed the seven frozen Greenhouse boards with publisher-linked
siblings through isolated encrypted stores (test binary `5146fc0486a3`).
All 5,193 records imported, with zero missing or pending index markers.
All 6,132 directional sibling checks still yielded proposals. The ordinary
scorer accounted for 6,072 and the publisher relationship for 60. On
Stripe, 18 checks moved from the latter to the former. These are related
openings, not labels for duplicate applications. 3,941 rows still had
bounded coverage.

In isolated Chromium we rendered four pending comparisons from the revised
app's responses with both saved listings, links and explanations. The four
widths from 218 to 612 CSS pixels had no horizontal overflow. This component
check does not verify automated web discovery or the entire review journey.
