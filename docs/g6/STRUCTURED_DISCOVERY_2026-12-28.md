# Checking the whole listing · 28 December 2026

## What changed

The browser used to stop collecting JSON-LD after eight scripts. A ninth
could contain the only job or a second job that should stop automatic
extraction. The [JSON-LD specification](https://www.w3.org/TR/json-ld11-api/)
describes extraction across script elements. Smart Jobseeker reads a limited
subset of inline data. It does not retrieve contexts or execute linked code.

The driver now reads up to 64 nonempty blocks within the existing 1 MiB
budget. Crossing either limit stops the inspection. Inert template and
noscript contents do not count as active metadata. The archive uses the
same count, keeping the previous byte limits. The version 2 hash manifest
with 64 structured files, five image tiles, text, view and capture metadata
takes 7,292 bytes in the current pretty-printed format, within 8 KiB.
Old records keep their original evidence. A previously omitted ninth block
cannot be reconstructed from them.

We also accept a [primary entity](https://schema.org/mainEntity) explicitly
typed as a [job posting](https://schema.org/JobPosting) under a WebPage.
Both declared URLs must match when present. Arbitrarily nested recommendations
remain outside this path. Multiple jobs still need review, consistent with
[Google's distinction between a posting and a list](https://developers.google.com/search/docs/appearance/structured-data/job-posting).
After collecting the page the app checks the structured posting again.
Unrelated metadata changes can pass. A changed identity, lost posting or
second posting stops the save. This comparison covers extracted fields,
not every possible change to a page while it is open.

## One employer page through duplicate review

We selected the third URL from the first FreeSerp page in the
[earlier search](SEARCH_TO_COMPARISON_2026-12-28.md) by exact digest.
A separate Greenhouse feed supplied the expected title and employer.
All current requests were anonymous reads through the public reader, with
no redirects, candidate, browser interaction, model, email or submission.
See the [publisher's terms](https://canonical.com/legal/terms).

The first employer request returned a network gap. The next returned
HTTP 200 and two structured blocks. Before the change the parser refused
the posting. The declared URL had an additional
[Greenhouse source token](https://support.greenhouse.io/hc/en-us/articles/216902526-Tracking-a-candidate-s-source).
We now allow a single literal `gh_src` token of letters, digits, underscores
or hyphens on each HTTPS address when comparing public listing metadata.
The parsed addresses must otherwise agree, including remaining query order,
encoding and fragment. We preserve the address reached. Approval, navigation
and destination checks retain their own rules.

The Windows test binary used the production parser, inspected-job intake,
encrypted workspace and review queries. Each run seeded one real board
record in isolation through the connector. We checked the following two
pairings against the same employer URL.

| Board record paired with employer page | Response SHA-256 prefix | Pending comparisons from each side |
|---|---|---|
| Same posting | `9e376ac0080f` | 1 and 1 |
| Different title and posting ID at the same employer | `3f8273f7f53c` | 0 and 0 |

Both responses contained 291,692 bytes and two blocks. The second matched
the full body digest from the pre-change refusal. The title and employer
matched the publisher, the 5,281-byte extracted description survived
reopening, and importing the employer page again reused its ID. Neither
run merged the two records. A separate direct read of the board HTML
returned HTTP 200 with no structured posting blocks. The text path still
needs testing there.

These are two development comparisons for **one** employer listing. They
do not establish general accuracy. Static HTML differs from a rendered
page. The check did not run the live browser capture, render the comparison
or verify application availability.

### Repeating the observation

On Windows with SQLCipher, select a permitted public posting and verify
its literal HTTPS URL against an earlier search digest. Provide
`WAYPOINT_LISTING_URL`, `WAYPOINT_LISTING_SHA256`, `WAYPOINT_LISTING_TITLE`
and `WAYPOINT_LISTING_EMPLOYER` in the process environment. To compare a
board record, provide the [frozen board inputs](APPLICATION_DESTINATIONS_2026-12-28.md)
and `WAYPOINT_PEER_SHA256` for exactly one published URL in that feed.
Keep responses, configuration and logs private. Run only the ignored test
`candidate_task::structured_sample::observe_public_listing` with
`--exact --ignored --nocapture` under the normal isolated test launcher.
A zero exit can accompany `gap=`. Check the actual status, identity,
reopen, repeat and both directional comparison lines.

Private run directories under `target` were `routes-udjmc2r9` for the
baseline and `routes-lqxpqkyy` for the comparisons. The revised test
executable had SHA-256 prefix `954c17149236`. No response bodies are
needed in the repository.

## Search controls and recovery

The provider picker now explains the difference between general search
and independent websites. It indicates the active provider with a check
and shows the host again beside grouped searches. No provider is selected
by default. Changing away from FreeSerp clears the recent-pages option,
which other providers reject. Restoring settings refreshes the same controls
because [assigning an input value](https://developer.mozilla.org/en-US/docs/Web/API/Element/input_event)
alone does not send an input event.

A [page number](https://docs.searxng.org/dev/search_api.html) depends on the
provider and ranking. We applied the [same-order pagination principle](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/paginate-search-results)
to retries. Changing provider or ordering before resuming now stops the
request and explains how to start over. The backend checks both values
against the original saved task before reusing earlier results. Legacy
records without both values remain readable and can supply phrases for
a fresh search. Live indexes can still change between reads.

## Checks on Windows

- 21 browser traversal tests passed with one ignored. The focused listing,
  capture and destination group passed 16 with four ignored. Nine connector
  checks and 11 workspace checks passed. The final targeted retry and listing
  group passed four, including one repeated listing case. These are separate
  runs. The explicit read-only observations above were separate again.
- Three isolated Chromium passes used the current web assets and fictional
  workspace data. We checked the active choice, a similar-looking host,
  hidden sorting, restoration, interrupted searches and the message shown
  after a provider change. On the second pass the warning was below the
  visible list and the old notification remained visible. The final pass
  brought the warning into view and replaced the notification. At enlarged
  text the form and choices fit 920, 851, 390, 320 and 246 CSS pixels.
  All 204 UI test files and the accessible-name inventory passed.
- Each browser reported cleanup and both owned children exited successfully.
  Six Windows firewall add events had matching delete events by rule ID.
  Private screenshots and receipts are in `target/interface-review-fq1pl_uo`
  under `provider-o5_l3_nz`, `provider-y7eyt8at` and `provider-2f99v4cd`.
  These checks did not send any search terms to providers.
