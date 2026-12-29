# Last link checks · 29 December 2026

## What changes in Job details

Opening a saved job now shows the most recent collected check of its
listing and, separately, its source application page. The two can
disagree. A page may move, be unavailable to a visitor, require sign-in
or show unrelated fields. None of these observations confirms that a
vacancy is open or closed. A failure after following an application link
is identified separately from an HTTP error on the starting page.

[Lever's posting states](https://help.lever.co/s/article/Understanding-the-differences-between-job-posting-states)
distinguish distribution from availability. Applicants report conflicting
results on [an aggregator and company site](https://www.reddit.com/r/jobs/comments/vr6ots)
and [an employer page and application system](https://www.reddit.com/r/biotech/comments/185ty9j).
These reports motivated controls, not prevalence estimates.
[Huntr's job card](https://help.huntr.co/en/articles/12640406-understanding-the-job-card)
and [activity log](https://help.huntr.co/en/articles/10042702-activities)
helped guide placement. The result belongs with the job. A link check
does not advance an application stage.

The default uses local dates and shows both checks side by side where
there is room. **Settings → Job list → Link checks** adds **Stack link
checks** and **Show check times in UTC**. The two preferences follow
the existing tab settings, search and reset. Neither starts a check or
restores a browser session. **Links** goes directly to these switches
from the Job list shortcuts. The results use the same reveal transition
as comparisons and respect reduced motion. Plain text keeps observations
distinct from actions, following the [GOV.UK status research](https://design-system.service.gov.uk/components/tag/).

## Data path

1. The browser worker records the observation time and a typed outcome.
   Inspected pages can report a field count, upload control, followed
   link, changed address, obstacle, sign-in or verification signal.
   Navigation failures preserve validated HTTP status codes when
   available. Failures before inspection stay incomplete.
2. On first collection the application verifies the current saved job,
   full description and selected entry point while holding the workspace
   writer reservation. It saves the observation and manual review in
   one [transaction](https://www.sqlite.org/isolation.html). A failed
   write rolls back before the task is acknowledged. An acknowledged
   response replay reads the existing result.
3. Schema 81 stores at most one observation per job and entry point.
   [Conditional replacement](https://www.sqlite.org/lang_upsert.html)
   distinguishes a repeated receipt from a new check. The new table
   contains no URL, page text, contact values or model output. Existing
   manual review reasons keep their separate lifecycle. Removing a
   review does not certify the page or erase its dated observation.
4. [Change triggers](https://www.sqlite.org/lang_createtrigger.html)
   invalidate the binding on job identity and description edits. An
   application address change invalidates only the source route. Restoring
   the old text or address does not revive invalidated evidence. Stage and
   last-seen changes do not discard results.
5. The selected description response includes `link_checks` from the
   same snapshot. The binding is checked again on read. A changed record
   shows the date and prompts a new check, with the old finding omitted.
   Dashboard rows and side-by-side description responses do not load this
   history. The history cannot restore contacts, submit, approve or retry.

This evidence begins with newly collected checks. A task lost before
collection cannot be recovered from this table. Older free-text reasons
are preserved without inventing timestamps or outcomes. The saved
binding identifies the starting address. It does not reconstruct the
redirect chain or attest to the current contents of a live page.

## Encrypted upgrade

The ignored SQLCipher test
`duplicates::tests::measure_encrypted_prefix_upgrade` uses the
[28 December snapshots](POSTING_REPLAY_2026-12-28.md). Verify each input
against the full original capture digest. In filename order, project
Greenhouse rows to company_name, title and location.name. Project Lever
rows to the board slug, text and categories.location. Preserve row order.
Write an array of three-string arrays using compact JSON, UTF-8, no ASCII
escaping or trailing newline. The test reads
`target/titles-<sha256>.private.json` and verifies its size and digest.

The sample contained 6,567 real titles. An independent scan found no
spaced, explicit city prefixes matching the location or its first
component. We added 256 matching and 256 deliberately mismatched
prefixes. The v79 fixture contained jobs, populated role keys and a
manual review. It had no personal data, documents or full descriptions.

| One Windows debug run, SQLCipher | Observation |
|---|---:|
| Rows before and after the v80 and v81 upgrade | 7,079 |
| Requeued matching controls | 256/256 |
| Other rows requeued | 0 |
| Historical link results invented | 0 |
| File size before / after reopening | 3,915,776 / 3,923,968 bytes |
| Time inside migration | 711 ms |

The test reopens the encrypted file, verifies every requeued ID, retained
review and job count, then removes the fixture. The time includes both
migrations on one machine. It excludes later background reindexing,
full workspace startup and recovery after interruption.

## Verification and next steps

- The prepared application-check route test reopens an encrypted Windows
  workspace after collecting a fictional HTTP 410, changing the source
  destination and restoring it. The selected description response returned
  the correct date and hid the invalidated finding. Separate tests covered
  replay, same-URL description changes, rollback with a review and
  independent listing and application results. An injected SQLite failure
  aborted the first review write after the destination changed. Restoring
  the original URL and retrying kept stale contacts and inference hidden.
  The focused route, binding and description run passed 27 tests with 24
  skipped. The SQLCipher library run passed 165 tests with six skipped.
- `tools/qualify_review_ui.py --comparison-order --browser-bundle <engine>`
  exercises the Job list section, Links shortcut, switches, reset, styles and
  history renderer with fictional responses and no server. An initial
  screenshot selector matched both sections and was scoped to the intended
  section. The revised pass tightened spacing and distinguished a failed
  linked page from an unavailable listing. We inspected screenshots at
  320 and 1,440 CSS pixels and checked eight widths from 246 through 1,440.
  The final run reported no requests, no page errors, complete cleanup
  and seven audited browser processes. All 206 UI test files passed.
- These checks do not prove live browser accuracy. Replay independently
  labeled rendered pages for closed, unavailable, changed, sign-in,
  verification, email-only and usable application paths. Verify destination
  identity through redirects, edits and restart. Keep unavailable or
  ambiguous cases visible. Confirm the same behavior in an installed build.
