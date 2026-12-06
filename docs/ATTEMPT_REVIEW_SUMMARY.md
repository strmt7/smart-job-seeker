# Saved attempt review summary

Checkpoint: 2026-11-10. Application records now offer **View review summary**
alongside their saved answers and screenshots. The action reads that attempt's
own activity log and explains selected recorded events in normal language:
interrupted entry, unverified attachments, unavailable request observation,
missing captures, changed pages and stale advice. Inspection, requested answers,
field checks, document selection and recorded visual findings also appear.

This is a selective history view, not an assessment of the current application.
Older issues may since have been resolved. Successful later checks do not erase
past failures or establish resolution. Neither the browser session nor candidate
answers are automatically restored, replayed, retried or submitted. Existing
manual-review flags, approvals and application state are unchanged.

On 6 December the archive assigned each displayed record a programmatic
group name containing its page position, date and recorded status. Identical
timestamps no longer leave the repeated review controls without record
context. **View review summary**, **View answer history** and **View saved
screenshots** retain keyboard focus while their own read is pending. The
button communicates temporary unavailability and the result panel communicates
busy state; repeated activation is ignored until that read completes. Reads
of different records remain independent, and the read never changes historical
submission, approval or reconciliation state.
The answer and screenshot paging panels each retain their latest request
ownership. Refreshing the first page while an older page is loading cannot
be overwritten by that older response or its delayed error.

## Read and display contract

- The job must exist and the attempt's directory and metadata must match that
  job and attempt. No arbitrary filesystem path is accepted by the endpoint.
- Read at most the latest 2 MiB of `events.jsonl`, with the read bounded on the
  open handle. New appended bytes belong to a later refresh. Incomplete boundary
  lines are excluded. Parse at most 5,000 latest complete lines and display at
  most 40 recognized activity items in append order, newest first in the UI.
  Timestamps are observations, not a trusted ordering key.
- Missing logs are explicit. Byte/line limits and malformed or partial entries
  produce partial coverage. Counters describe the inspected portion; omitted
  activity and other event types remain visible. A complete log read does not
  imply complete event classification, complete preparation or valid evidence.
- Only selected event identifiers, positive timestamps and fixed explanatory
  text are returned. Raw error messages, page URLs, applicant answers, document
  contents and untrusted notes are not copied into the summary. Original
  materials, answers and logs remain in their existing plaintext archive.
- `resolution_status` and `submission_status` are both `not_assessed`. The UI
  never presents a success indicator based on this summary. It points the user
  to saved evidence and a fresh inspection before repeating uncertain actions.

The new read-only route is `POST /api/attempts/review-summary`, using the same
local workspace token and job/attempt selection as the existing history routes.
Summary loading is on demand; job-list rendering does not scan every event log.
The existing shared buttons, typography, cards, review messages and scrolling
styles are reused.

## Measured evidence

Six focused Rust checks cover retained failure ordering, candidate-value
exclusion, explicit unknown outcomes, missing/damaged/partial/unknown evidence,
byte/line/display limits, workspace reopen, the actual HTTP endpoint, ownership
rejection and preservation of manual-review flags. The managed web suite passed
**759 tests with 403 opt-in tests ignored**. Clippy, formatting and the managed
Windows build passed. All **165 JavaScript scripts** passed on final source.
One existing test's extraction boundary was adjusted for the newly inserted
summary button; its original integrity-message checks remain intact.

The compiled app passed **10 headless checks** with production handlers and
fictional records: history button loading, no returned private error text,
unchanged source log, 320/390/768/1440/1920 widths, last-guidance reachability below
fixed mobile navigation at 320/390, truncated-log refresh, and a missing legacy
log. Screenshots of the actual interface and summary at 390/1440 were directly
inspected. Two earlier harness selector ambiguities were retained as failures;
they were corrected by selecting the actual summary element within its nested
history disclosure, without weakening product behavior. No API response or
frontend asset was substituted.

Final private evidence: `target/attempt-review-ui-LUTlqr/result.private.json`,
SHA-256 `75e62c9a7cc9d378deacf639bd4db0518f679a755d22d9a0ffffd2facf45b87f`.
Compiled executable SHA-256:
`16e665f78d2724f25c135f7dd5c7201144202333e14f6f69b648c5fcc9cf98e4`.
The wrapper took **4.722 seconds** inside a 4 GiB job. Ten nominal 500 ms samples
reported at least **19,293,753,344 bytes (17.969 GiB)** of free physical host RAM.
This is a short whole-host sample, not an application/GPU peak or reservation.
Code fingerprints were unchanged during the rendered check. Logs, screenshots,
workspace fixtures and wrapper receipts remain under ignored `target/`.

## December archive focus and read ordering

6 December 2026 · CPU-only qualification.

The [WAI-ARIA group role](https://www.w3.org/TR/wai-aria-1.2/#group) describes
related objects that do not need separate page-landmark entries. The
[WCAG information and relationships guidance](https://www.w3.org/WAI/WCAG22/Understanding/info-and-relationships.html)
requires programmatically determinable relationships. The
[APG keyboard-interface guidance](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/#focusabilityofdisabledcontrols)
explains why native disabled controls leave keyboard navigation and why
some temporarily unavailable controls should retain focus. These support
the archive's named record groups and guarded, focusable busy read buttons;
they do not by themselves establish assistive-technology conformance.

The previous compiled app lost focus from **View review summary** when a
local read was held at both 1,280 and 412 pixels. Two records with the same
timestamp and status had no distinct named groups. A second controlled
browser case held an older answer or screenshot page, refreshed the first
page, then delivered the older successful response or error. Both kinds
overwrote the newer result at both widths. This used only fictional records
and delayed loopback responses. No employer or model request was made.

The archive now owns the latest answer/screenshot request per independent
result panel. Its historical capture notices are extracted into a dedicated
documented presentation function, with the exact old ordering and controls.
The three initial read buttons share a documented read owner. A matched
1,024-case synthetic presentation comparison retained every displayed
message, class, ordering and source-copy control call. The original 7,319-byte
handoff and document-review tail of the record renderer is byte-identical;
this work does not alter its consequential action rules.

On the revised compiled app, the two same-time records appeared under
distinct named groups in Chromium's native accessibility tree at both
widths. The pending read retained focus, reported busy state and suppressed
the duplicate activation. Both records were read independently; delivering
their replies in reverse order displayed the matching activity in each
record. In the separate page-order case, all eight stale-success/error
observations (two endpoints, two widths and two late outcomes) left the
newer page untouched. The exact request sequences and attempt IDs remained
unchanged. The page-order responses were controlled fictional loopback
responses, distinct from the real local archive-summary reads. All ten
owned app listeners across the two matched tests closed normally; neither
test issued an external request or page error.

The checked-in qualifier below now waits for the ready workspace rather
than the opening listener address and closes the owned headless app through
its input stream. It passed 11 cases, including same-time groups, pending
focus, the existing five-width summary checks, truncated and missing logs.
The full JavaScript suite passed 436 tests and the Linux Rust workspace
passed 1,660 with 334 ignored. The compiled layout matrix passed 358 cases,
10 semantic samples and 438 named controls. One earlier full JavaScript
run refused a literal minified-source slice in the capture-notice test;
the corrected test invokes the documented presentation function and also
covers the remaining notice states. No behavior assertion was removed from
that test. Actual target Windows screen-reader speech still requires separate
acceptance. The nested pager issue is measured separately below.

| Exact private evidence | SHA-256 |
| --- | --- |
| Revised compiled executable | `d72dc926ab507e50ab0762e47073063c33cc6ec273f07c2497f75341459df865` |
| Matched named groups and focus | `51f9c3886f69b58aca531fc47d3e5870bc83c916e510e513adb1fffd718ae6ed` |
| Matched answer/screenshot page races | `d7585d3c2984800103be7bbe68db109604f2adc6e790e94e2d974073c5952b5e` |
| Checked-in compiled qualifier | `47ac9871b76f3843e505e1255a9290abdd3a47d481f274d7e77654ac46b152cc` |
| Capture presentation comparison | `917d4794a13ad8debc43031e574daa96f3cb54f9ee8c87fd92d812288901eea2` |
| Compiled layout result | `541bdba458efd133b954d3620e71210e4ee41f09845b710b2ec1f288c94d5aff` |

The source captures, paired harnesses, failure and final receipts stay in
private development evidence rather than Git. These tests do not measure
actual spoken Windows assistive-technology output.

## December nested archive paging and recovery

6 December 2026 · Compiled CPU workspace; paired prior production build
`34c7a880` and revised executable.

Keyboard navigation within saved answers and screenshots removed the
focused pager on the previous build. A failed page read also removed
the current page. At 1,280 and 412 CSS pixels, both answer and capture
pages now retain existing evidence and the focused pager during a read.
They expose busy state and suppress duplicate activation; on a successful
read they focus the corresponding new pager, the other available pager,
or the enclosing initial read control. They do not move focus back from
an independently focused control outside that panel. Only the latest
request owns visible content, its error and busy state.

The page controls share one documented cursor renderer and read lifecycle.
Answer pages are prepared in a detached element before being published,
so even a renderer exception does not erase the previously readable page.
The existing answer renderer (6,690 bytes), screenshot display/action
body (5,671 bytes) and application record renderer (8,711 bytes) remain
byte-identical. No request address or method changed.

At both widths, the paired compiled browser exercised both endpoints.
All 12 matched pending-focus observations lost focus on the preceding
build and retained it on the revised build. The eight additional retry and
supersession observations passed. All four matched next-page and
four first-page success cases restored focus, and all four failed
reads kept the previous page and allowed retry. A separate four-case
malformed-response comparison retained the previous page and focus in
each revised case, where the preceding build lost both. Repeating the
earlier stale successful/failed reply comparison against the original
pre-ownership build gave eight old overwrites and zero revised
overwrites, with identical page-request sequences. Fifteen owned app
listeners in these matched tests closed normally. Replies were timed,
fictional loopback responses; there were no external requests or page
errors.

The checked-in qualifier passed 15 cases, including the four new nested
pager samples. The full JavaScript suite passed 438 tests; the Linux
Rust workspace passed 1,660 with 334 ignored, and the compiled layout
matrix passed 358 cases, ten semantic samples and 438 named controls.
The two new focused JS tests also cover simultaneous different pagers,
latest busy ownership, same-pager focus, fallback to the enclosing
control and a partial answer-render exception.

The accessible-control decisions follow the
[ARIA keyboard guidance](https://www.w3.org/WAI/ARIA/apg/practices/keyboard-interface/#focusabilityofdisabledcontrols)
and [WCAG status messages guidance](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html).
The latter was read from a successful native capture on 6 December.
These checks observe focus, busy state and status roles; actual spoken
waiting/completion announcements still require the target Windows
assistive-technology pass. This is not a claim of WCAG conformance.

| Exact private evidence | SHA-256 |
| --- | --- |
| Revised compiled executable | `b333b4b01ffe34eefcf3d7c470cf8e2c09cf5b3a52e10e2f888e56d5ee14b525` |
| Matched keyboard and failed-read recovery | `8aeeab6de40fabd6a0dcd22c61cd9e01663c65f95e1f9091964094702fba44cf` |
| Matched malformed-read recovery | `66387dd97f009010831cd8444b6941e0c255b26923e823f63e2ffc3cf03995df` |
| Repeated stale-reply comparison | `c946cbd722eeeec3d4a5482a61ffa938fbe8c1b4efac03eaa4049f0257b70d90` |
| Checked-in archive qualifier | `6619214bd0650c212bb4794092c192f95ee9dfa09beb4415c198492404df7e66` |
| Compiled layout result | `48282094154f539cbbd66b6d1a034043d14475574abb607cb4c58e482081986f` |
| Native W3C status messages capture | `d008bfa3a3395d1d1b950881d074d2b51e50d47d7c09f9a9e11c05eb7ab6d996` |

## Remaining work

The summary covers selected existing event types. It does not supply a durable
browser checkpoint, prove which answers remain on the employer site, validate
server-dependent questions or resolve historical review events. Form completion,
local-model reliability, isolated replay, the complete preparation archive,
installation and release gates remain governed by the [current release plan](RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md). All checks used fictional data;
no employer form, application delivery, email delivery or desktop interaction
occurred. No release was created.

Reproduce after building the app:

```powershell
node apps/web_app/scripts/qualify-attempt-review.cjs --browser <absolute-headless-browser> --executable <absolute-app-executable>
```

The development script requires the existing private `target/layout-qa`
Playwright dependency and explicit runtime paths. Run under the shared bounded
process wrapper, as in the retained evidence; these are development dependencies,
not product installation assumptions.
