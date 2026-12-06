# Saved workspace response on CPU

2 December 2026 · R01, R13

The saved workspace now builds typed response rows. Strict and excluded jobs
use the same projection for location evidence, current routes, availability,
and archive state. The local endpoint serializes that projection directly.
The browser receives the same response fields and ranking order and can keep
the existing local search and selection behavior. [Response source](../../apps/web_app/src/workspace_read.rs)

## Measured result

Two optimized Linux builds read the same disposable workspaces over their
normal loopback endpoint. Each size used six reviewed qualifications, a
remote and location filter, and one archived job in five. The four fresh
processes at each size ran in baseline, candidate, candidate, baseline order.
Each process made two warm-up requests, then seven timed requests. The
table gives the two medians for each build. It measures the HTTP read through
the last response byte and excludes client-side JSON parsing.

| Saved jobs | Response bytes | Baseline medians | Candidate medians |
| ---: | ---: | ---: | ---: |
| 500 | 403,167 | 14.97 and 15.06 ms | 9.26 and 7.98 ms |
| 5,000 | 4,035,070 | 255.50 and 163.09 ms | 164.56 and 112.11 ms |

Parsed content matched after removing observation ages that advance with the
clock. This includes every saved job, its rank and the archive fields. The
5,000-job timings varied substantially between processes. These are local
measurements on the supplied cloud host and dataset.

At 1,280 and 412 pixels, a separate compiled browser check found and opened
one active and one archived job by keyboard from the 5,000-job workspace.
The active job displayed its saved description. The browser observed four
main-thread tasks over 50 ms at each width, with maxima of 85 and 113 ms.
Those observations include startup and the search and selection actions.
Attributing them to response parsing or rendering requires a separate trace.
[Chrome long-task guidance](https://web.dev/articles/optimize-long-tasks)

## Pane measurement after content changes

A later Chromium profile identified pane geometry reads during startup.
The layout code now measures all split widths before writing pane CSS.
Resize notifications schedule work when the observed width changes. The
document observer tracks whether both review panes have content, so unrelated
document updates leave pane geometry alone.
[Chrome layout guidance](https://web.dev/articles/avoid-large-complex-layouts-and-layout-thrashing) · [ResizeObserver border-box size](https://developer.mozilla.org/en-US/docs/Web/API/ResizeObserverEntry/borderBoxSize)

On the compiled 5,000-job fixture, layout geometry reads on startup changed
from 12 to 9 at 1,280 pixels and from 18 to 9 at 412 pixels. At both widths,
a controlled height-only change and an unrelated document insertion each
changed from three reads to zero. At desktop width, drag increased the jobs
pane and double-click restored its original width. The narrow layout kept
the divider hidden.

The native headless geometry suite passed all 90 cases with zero script or
cleanup errors. It exercised viewport widths, document previews, dragging,
dialog resizing, tab preferences and an exact saved email download. Cloud
Chromium blocks unpacked extensions, which the full suite uses for browser
zoom. The geometry result records `browserZoom: false` and the Windows
qualification reader requires a full-zoom result for that gate.

```bash
node apps/web_app/scripts/qualify-layout.cjs --geometry-only --browser /usr/bin/chromium --executable target/release/waypoint_web
```

The baseline source is `6ac4d368`. Baseline and candidate Linux executable
SHA-256 digests are
`ac4fa1905cf3290c3718fd99c23d95d5c503fab114c93dfeb61f5474968cf38b` and
`f1f6b8551d1db1d70ec81dd03765c863a3715440c51b0014bbd850f9b3673407`.

## Layout qualification summary

The Windows qualification controller requires a nonempty rendered case list,
an explicit completion flag and a confirmed app exit. A viewport-only report
cannot qualify real browser zoom. Successful runs print the checked case
count, whether they used source assets or quick mode, and the SHA-256 of the
exact native report that was graded. Those fields are available in CI logs
even when the full artifact is stored separately. [Qualification controller](../../tools/qualify_layout.py)

## Default filtering with 20,000 saved jobs

The compiled app combined and normalized the title, employer and location for
16,000 fixture jobs during an empty startup search at each width. It now skips
that work until the user enters a query and builds the manual-review lookup
only when that filter is enabled. Both matched builds returned the same
14,396,000-byte workspace snapshot. Keyboard search reopened the same active
and archived roles and their current saved details at 1,280 and 412 pixels.

The direct filter comparison retained the same ordered IDs across active,
archived, all, availability, manual-review and observation filters. It also
retained case-insensitive multibyte searches. The earlier profiling trace
recorded five long tasks at 1,280 pixels and four at 412 pixels. The trace
includes test-driver work. The measured improvement is zero unused search-key
conversions with the empty query. The full response still warrants an indexed
page design. [Filtered list](../../apps/web_app/web/app.js)

## Visible job selection and reload

In a compiled Chromium comparison using the same 500-job workspace, pressing
Enter on **Select visible** selected all 88 eligible rows on the page at 1,280
and 412 pixels. Session-storage writes fell from 88 to one per action at both
widths. Both builds saved the same sorted job IDs and restored them after
reload. Selecting the archived view disabled the action. The focused UI test
also retained an existing selection from another page.

## Qualification matching within the saved workspace

Ranking now indexes each distinct reviewed qualification by its first token.
It scans the listing's tokens once, checks the remaining phrase words where
the first token matches, and returns the matches in the original profile order.
It uses the same lowercase conversion and punctuation rules as the old scorer.
Greek and French casing, dotted skills, short language names, duplicate
qualifications, and a phrase that spans the title and description are covered.
[Matcher](../../crates/waypoint_search/src/lib.rs) · [Unicode case conversion](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/)

Matched optimized Linux builds made seven timed loopback requests after two
warmups per process. Four separate processes ran baseline, candidate,
candidate, baseline. Except for observation age, both builds returned the
same response values and ordering. Half of the fixture jobs had known remote
constraint failures. One in five was archived.

| Saved jobs | Qualifications | Response bytes | Baseline medians | Candidate medians |
| ---: | ---: | ---: | ---: | ---: |
| 500 | 1 | 356,273 | 8.91 and 7.82 ms | 9.76 and 9.51 ms |
| 5,000 | 1 | 3,569,676 | 85.65 and 160.69 ms | 88.31 and 97.01 ms |
| 5,000 | 6 | 4,060,040 | 119.92 and 200.40 ms | 102.37 and 97.16 ms |
| 20,000 | 42 | 18,285,670 | 1,534.02 and 1,446.39 ms | 527.44 and 543.92 ms |

The 20,000-job response arrived almost one second sooner on this fixture.
The 500-job single-qualification case took roughly one extra millisecond.
The 5,000-job timings varied across processes. Transfer, browser parsing and
profile-change refreshes still need separate profiling.

### Qualification phrases in titles and descriptions

The literal overlap score now requires the entire qualification phrase in
one title or one description. In a compiled fixture, `Data science` had
received credit when the title ended in `Data` and the description began
with `Science`. That row now has zero overlap. The three roles with the
complete phrase in the title, description or both retain their single
match. The unrelated role retains zero overlap.

A second matched check compared two processes per build on 5,000 roles and
six reviewed qualifications. The 3,660,813-byte ranked responses agreed
after ignoring observation ages. The median response times varied by
process. All nine app processes from the field comparison and the larger
check closed their listeners.

The scorer keeps one match set across the two fields and preserves the
original qualification order, case handling and punctuation for terms
such as `C++`, `C#`, `.NET` and `node.js`. The workspace's free-text search
still covers the visible title, employer and location together.
[Qualification scorer](../../crates/waypoint_search/src/lib.rs)

## Comparing changes from a stale profile editor

When a second editor saves, **Compare and rebase edits** now reads only the
saved profile and its revision. Both fields come from the same stored value.
The dashboard still reads the complete workspace when a save succeeds.
[Read routes](../../apps/web_app/src/workspace_read.rs)

A stale save returns HTTP 409 with a stable conflict code. The comparison
action uses that code, so changing the notice text leaves edit recovery
available. [HTTP Conflict](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5.10)

In both compiled browser runs, the first editor changed the fictional name.
The second editor saved another name and a different city. The first editor
got a conflict, kept the unsaved name, merged the city after review, and then
saved the rebased profile. The selected role stayed open. Archiving it put
focus on **Restore job**, and keyboard navigation reopened the same role in
the archived view. All application listeners closed.

| Viewport | Comparison response before | Comparison response after | Time to compare before | Time to compare after |
| ---: | ---: | ---: | ---: | ---: |
| 1,280 px | 16,196,394 bytes | 637 bytes | 996 ms | 86 ms |
| 412 px | 16,196,394 bytes | 637 bytes | 1,048 ms | 89 ms |

Each width ran once per optimized Linux build with 20,000 saved roles and
six reviewed qualifications. Time runs from keyboard activation of the stale
save through the appearance of the comparison action. The large cold restore
also reopened the original profile and revision, the unsent draft and its
five exact PDFs.

In both viewport checks, Tab reached **Compare and rebase edits** from the
stale save. Enter now moves focus to the visible conflicting field that
needs review. The previous build sent focus to the page body. The UI tests
also cover returning focus to **Save personal details** when there are no
field conflicts or a saved template option is unavailable. [Focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html)

### Edits made while a save is in flight

In each browser width, the test paused the successful profile-save response
after the app committed the city. The user typed a newer name while another
client saved the surname. The old interface closed the editor and replaced
the newly read surname in the summary with the earlier value.

The current interface keeps the newer draft visible and focused. The summary
shows the newest saved profile. A second keyboard save reports the conflict,
and the comparison adopts the saved surname while preserving the newer
name. The final save moves focus to the editor summary. A separate unit test
checks that a successful write followed by a failed refresh reports the
saved details and preserves the editor. All 12 processes from the compiled
comparison and recovery checks exited and closed their listeners.

## Browser response transport at 50,000 jobs

The compiled browser now requests gzip on the workspace read. The existing
plain endpoint still serves JSON for callers that request it. One SQLite
read produces the snapshot. Its JSON is encoded in bounded chunks with
separate limits for the encoded frame and the decoded browser body. It uses
the already resolved compression package. [Read routes](../../apps/web_app/src/workspace_read.rs) · [HTTP content coding](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.4)

| Saved jobs | Previous plain response | Compressed response | Decoded JSON |
| ---: | --- | --- | ---: |
| 500 | 403,667 bytes | 53,377 bytes | 403,667 bytes |
| 32,000 | 25,933,376 bytes | 2,981,691 bytes | 25,933,376 bytes |
| 50,000 | HTTP 500, transport budget exceeded | 4,560,366 bytes | 40,538,876 bytes |
| 90,000 | HTTP 500, transport budget exceeded | HTTP 400, decoded limit exceeded | — |

The decoded rows and rank order matched below the old transport limit,
except for clock-driven observation ages. At 500 jobs the two medians were
10.72 ms. At 32,000 jobs medians were 812 ms plain and 774 ms compressed
across three local requests per build. The single 50,000-job compressed
read completed in 1.27 seconds. Both compiled Chromium widths loaded all
50,000 records and reopened one active role and one archived role by
keyboard. The 90,000-job fixture returned a complete error response at the
64 MiB decoded limit. All 15 app listeners closed. Hosted Windows throughput
at this size remains unmeasured.

The compiled viewport qualification passed all 90 Linux cases. The separate
source-assets qualification retained access to the plain endpoint on the
previous executable and passed all 90 viewport cases with the new scripts.

### Plain snapshot response budget

The compatibility read now checks its byte budget as it serializes JSON. A
90,000-job fixture previously prepared a body it could never deliver, then
returned a generic transport failure. It now returns the workspace-size
diagnostic without finishing the oversized body. Two cold processes per
build used 220.20–220.38 MiB before and 184.70–185.45 MiB after.

A 32,000-job workspace returned 25,933,376 uncompressed bytes on both
builds. Its ranked rows, filters and other saved data matched the gzip
read after ignoring the current observation age. All ten app processes
exited and closed their listeners.

## Search updates on the same visible page

Two optimized builds opened the same 50,000 saved roles, with 40,000 active.
Six query edits reduced the result to 20,000 matches and eventually one. The
first five edits kept the same leading 100 roles. The app now updates the
match count and pagination without rebuilding those cards or their detail
panels when the workspace revision, selection and observation time match.
The final edit rebuilt the list with the single result. The test also
verified that a fresh workspace revision or observation time rebuilds the
affected view.

| Browser width | Earlier handler medians | Current handler medians |
| ---: | ---: | ---: |
| 1,280 pixels | 51.6–53.1 ms | 9.3–9.4 ms |
| 412 pixels | 39.5–42.9 ms | 9.4–10.1 ms |

Each value is the median of the last five synthetic input handlers in one
of two runs per build. The clock stayed fixed within each input sequence so
the test could check card identity separately from time-sensitive notices.
Both builds produced the same counts, opened the same active and archived
roles by keyboard, and closed all 12 app listeners. The compiled Linux
viewport suite passed all 90 cases.

A separate candidate cached lowercase text. It saved less handler time,
added about 3.5 MB of retained browser heap and slowed the first query in
the paired run. The current app keeps a reference to the rendered page of
up to 100 rows and uses the existing search comparison. Paint timing and
typical user interactions need separate measurement. [Interaction to Next Paint](https://web.dev/articles/inp) · [WeakMap lifetime](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/WeakMap)

## Next steps for large workspaces

1. Trace full refreshes after a successful profile save and a fit result.
   Measure server work, JSON parsing, DOM work and requests separately. Include
   500, 5,000 and 20,000 saved roles and a long multibyte description. The
   stale-profile comparison and keyboard archive journey have separate evidence above.
2. Keep the saved job ID as the selection and application-history key. Bind a
   job-list revision to listing content, reviewed qualifications, search
   criteria, visibility, manual review and source availability. Publish a new
   rank projection only when those input revisions still agree. Put work
   requiring SQLite writes on the workspace owner so installed read workers
   can continue opening read-only connections.
3. Index the active sort keys and the stable job ID. Retain the current
   constraint buckets, evidence overlap, alphabetical ties and excluded-row
   recency. Bind each page cursor to the projection revision, filters and
   sort. When the snapshot changes, restart the page read and keep the
   already selected role addressable by ID.
   [SQLite scrolling queries](https://www.sqlite.org/rowvalue.html#scrolling_window_queries)
4. Keep the current role selected across a profile change, archive update and
   a page transition. Exercise bulk selection within the visible results and
   manual assessment of a role outside the search criteria. Verify that
   revised counts and recovery messages are announced without moving focus.
   [WCAG status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)
5. Compare the same workspace and interaction trace before and after each
   change. Check exact rows, unknown criteria, out-of-order reads, restart and
   reopen of an archived job's saved files before changing the default path.
   Include a coherent page read while a competing editor archives a job and
   a dataset above the present full-response budget.

### Indexed page experiment

An isolated SQLite experiment used 100,000 fictional pre-ranked jobs with
80,000 active. It compared 100-row pages from the same materialized keys,
including tied scores and non-ASCII employer names. The database used a
covering index on revision, active state, score key, employer, title and job
ID. The observed `EXPLAIN QUERY PLAN` used the tuple bound with that index.
[SQLite row values](https://www.sqlite.org/rowvalue.html#scrolling_window_queries)

| First row in the active result | Offset median | Indexed cursor median |
| ---: | ---: | ---: |
| 101 | 0.059 ms | 0.063 ms |
| 10,001 | 0.331 ms | 0.065 ms |
| 50,001 | 3.133 ms | 0.076 ms |
| 75,001 | 4.525 ms | 0.069 ms |

Each pair returned identical rows in 21 local iterations. In a separate
read transaction, a committed generation change preserved the previous page
and revision until the reader committed. A fresh query bound to the old
revision found zero rows. The product should check the current revision
first and return a stale-cursor response so the UI can request a new page.
The experiment measured SQLite page reads on precomputed keys. Ranking,
arbitrary text filters, and the excluded bucket's date order still need
separate implementation and measurement.

### Indexed substring search experiment

A second isolated projection used 100,000 fictional jobs with accented
city names, Greek and Turkish text, punctuation and phrases that cross
display fields. SQLite 3.53.1 returned the same exact counts and first 100
ordered rows for all ten test queries with at least three Unicode scalar
values. The index used FTS5 with a case-sensitive trigram tokenizer over
already-lowercase text. The direct comparison used `instr` on the same
text. Both counted matches and sorted the requested page. The two-character
query `qa` needed the direct scan for its 18,461 active matches.
[SQLite trigram tokenizer](https://www.sqlite.org/fts5.html#the_trigram_tokenizer)

| Search on the precomputed projection | Scan median | Trigram median |
| --- | ---: | ---: |
| `editor` | 133.4 ms | 19.9 ms |
| `fictional employer 173` | 254.4 ms | 19.2 ms |
| `αθήνας` | 136.8 ms | 15.3 ms |
| `engineer fictional` | 125.9 ms | 50.8 ms |

The prototype index added 15.25 MB to a 7.41 MB projection and took 0.42
seconds to build. These figures describe a synthetic local SQLite database.
The Windows app's SQLCipher build and the write cost of replacing records
still need measurement before choosing an index.

Rust and the development Node runtime agreed on the lowercase mapping of
all 1,112,064 Unicode scalar values under Unicode 17. They also agreed on
nine multicharacter examples with final sigma, combining marks, punctuation
and emoji. Verify the bundled browser and supported external browser
versions before moving the lowercase operation to the server.
[Unicode case mapping](https://www.unicode.org/versions/Unicode17.0.0/core-spec/chapter-3/#G33992)

The current UI reads `state.jobs` on 30 lines. Migrate exact job
lookups for task recovery, the selected job and linked listings first.
Give document-to-job pickers their own bounded, searchable read. Next move
bulk-selection reconciliation and automatic fit admission to revision-bound
IDs returned by the workspace. Exercise existing selected and pending jobs
outside the loaded page and stale cursors after a concurrent archive. That
leaves the list renderer free to switch to a small ranked page while the
compatibility snapshot is available for comparison.

### Choosing a job for document checks

The three document actions used to create one native option per saved job.
A headless Chromium session opened each action on the same fictional
20,000-job workspace before and after the change. Times below measure one
synchronous panel-opening handler per width and action. They exclude paint,
search time and subsequent document work.

| Document action | 1,280 px before → after | 412 px before → after | Options before → after |
| --- | ---: | ---: | ---: |
| Visual PDF review | 681.1 → 6.7 ms | 357.1 → 5.8 ms | 20,001 → 51 |
| CV readability check | 771.0 → 6.9 ms | 499.8 → 4.8 ms | 20,001 → 51 |
| Saved evidence for a job | 488.5 → 5.2 ms | 366.9 → 4.5 ms | 20,001 → 52 |

All three now share a labeled native job selector. Larger lists show 50
matches per page. A current or pending selection outside the page gets its
own option. At both widths the browser found an archived role near the end
of the list, retained it across an unrelated search, and opened its exact
document check. Keyboard paging retained focus, both layouts fit their
viewport, and the fixture closed its browser and three workspace listeners.
The 90-case compiled viewport matrix completed with zero layout, script or
cleanup failures. Linux executable SHA-256 values were
`c0a8f6e555c7f3607cc520a845cc4e6e7846a68b868dbd4c0054c6e4b645bb05`
and `61b28e594006771444f197c9c276edbd2719ea294142e2d23e195d5631734348`.

This first checkpoint used the loaded job snapshot. The later scoped picker
reads bounded pages and resolves the selected job by ID above the decoded
response limit.
[DOM size and interaction latency](https://web.dev/articles/dom-size-and-interactivity) · [Native fieldset behavior](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/fieldset)

### Keeping saved document checks with the selected job

Changing the role for a PDF now clears the previous role’s findings and
follow-up actions. The role picker remains usable while a check runs. The
current request must still match the document panel and selected role before
its report can appear. Changing the recorded visual review also clears the
previous report’s findings.

At `108f679b`, the compiled comparison used a fictional PDF and two roles
in a 120,000-job workspace. The baseline left the first role’s report and
CV-check button visible after selecting the second role. At 1,280 and 412
pixels, the candidate cleared that output. A delayed live check for the
first role arrived after the second role’s report and left the second report
in place. Each candidate viewport made three saved-evidence requests and
one ranked workspace request. Four app listeners closed. The browser made
zero external requests and started no model. The same build passed all 358
compiled layout and zoom checks.
[Scope checks in the browser](../../apps/web_app/tests/document-job-check-ui.test.js) · [Handling responses that arrive out of order](https://react.dev/reference/react/useEffect#fetching-data-with-effects)

### Reading and resuming the exact CV check

The CV readability request reads the selected document, saved role and
reviewed qualifications in one workspace snapshot. It uses the exact
document ID and the existing bounded qualification selection. The text
worker starts after that read and compares the document against the saved
posting. Status and recovery use the same task owner as admission.

The browser stores the task, PDF or DOCX ID, and role ID together. A late
terminal response or a missing-task reply clears that pointer only when
all three identities still match. Changing the role clears the displayed
report. Reopening the original panel can collect the same task.

At `fc3beed7`, two compiled Linux applications matched ten validation
responses, two busy responses and two complete DOCX reports. The checks
covered a short posting and a longer multilingual posting that used the
existing bounded qualification selection. Both applications replayed each
completed report by its exact task ID. The paired receipt SHA-256 was
`1eefcf1f8735ae56e3c57c5673c7a2d8e3306b8853c4008f70aeb5c8bc8bb66f`.

In the compiled browser fixture, the first check completed at the server,
and the browser held its response. Reopening that check collected its replay
and allowed a second CV check to start. The baseline erased the second
pointer when the first response arrived. At 1,280 and 412 pixels the
candidate kept the second pointer and completed both checks. Four owned
listeners closed. The checks made no external requests and started no
model. The unit fixture also verified a late missing-task response. The
same compiled build passed 358 layout and zoom checks.
[CV check HTTP owner](../../apps/web_app/src/ats_check_routes.rs) · [Browser recovery tests](../../apps/web_app/tests/ats-check-recovery-ui.test.js) · [SQLite read transactions](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions)

### Reading only the requested document for CPU tools

At `3aa6f62e`, PDF conversion, page preview and text extraction load the
selected name and bytes in a single SQLite read snapshot. Conversion and
preview check the name before reading bytes. The read closes before
conversion, rasterization or extraction begins.

Two compiled Linux applications used separate fictional libraries of 20,004
documents. They matched 25 error responses, including occupied workers and a
second collection of a consumed preview. Four extraction runs matched for
plain text, DOCX, normal PDF text and PDF layout. The fixed PDF reported
page two as missing selectable text. The rendered PNG matched by hash.
The two apps also matched the receipts for native DOCX, text and PNG
conversions. Each app reopened all three saved outputs after a process
restart and returned its exact original bytes. Six listeners closed, and
the fixture made no external requests and started no model.

The compiled loopback read for one small text document took a median
18.259 ms before and 0.379 ms after across 20 timed requests per build.
SQLite's plan confirmed an indexed search of the selected ID. This
measurement covers the local text request in that library. The decoded
comparison receipt SHA-256 is
`83f2b24ae60dc8cda343492fb6768d7214e6e9c2b7eff627bda0c4bece29cfdd`.
[HTTP owner](../../apps/web_app/src/document_read_routes.rs) · [SQLite query plans](https://www.sqlite.org/eqp.html)

### Binding selected files in job-specific document tools

At `7de7b105`, template planning, transcription, visual review, document
suggestions and form attachment staging read the selected document's name
and bytes in one workspace snapshot. Operations that restrict the format
check the saved filename before loading bytes. A focused test compares the
exact template name, bytes and planning digest across a failure decoding
an unrelated filename.

The baseline reached all five advisory routes with healthy metadata. One
unreadable filename prevented four admissions. The candidate reached all
five in both conditions, including in a 20,003-row library. Each response
reached the same platform stop on Linux. SQLite reported an indexed lookup
for the selected ID. The separate form attachment path shares the reader.
Its installed form verification remains a release-plan step. Nine app
listeners closed across three loopback runs. The candidate binary SHA-256
was `4fc15882d329316f43b1bf65f790ce6c2ac64f93b935d18aec2f94a05a4569b5`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/7de7b1054aaa2444345437bb3c36b31a11a25313) · [Scoped reader](../../apps/web_app/src/document_read_routes.rs) · [SQLite query planner](https://www.sqlite.org/queryplanner.html)

The Windows route fixture at `26e82416` opened the staging route with one
unreadable saved filename. Missing and unsupported IDs left the fictional
file input empty. The reviewed PDF produced one attachment. The browser
verified the staged filename, and the fixture reopened the attempt and
checked its exact document ID, filename, PDF bytes and manifest digest.
The test ran from the compiled Windows test target. Repeat through the
installed app with the final review-context renderer.
[Windows route check](https://github.com/strmt7/smart-job-seeker/actions/runs/47284956481/job/144879287593)

The later Windows fixture at `887f836d` passed from review context through
staging and archive verification in the same session. It obtained the
document ID and website filename from the degraded context response, used
them to attach the PDF and compared its staged and archived bytes. The
fixture also checked that the original role, profile and inspection task
remained present in that response.
[Combined Windows form context and staging check](https://github.com/strmt7/smart-job-seeker/actions/runs/47289431750/job/144893984651)

### Reopening form review and finding a saved PDF

At `a981ca30`, the current form review reads available PDF metadata and
the unreadable library count in the same workspace snapshot. The existing
role, session, navigation task and profile checks still apply. The browser
shows the unreadable count beside file controls. Each field has its own
search and pages, and its selected PDF, expected website filename and
review remain bound to that field while the available options change.

The compiled Linux form-route test previously failed when an unrelated
DOCX filename could not be decoded. It now reopens the same role, profile
and navigation task with the known gap and the readable PDF. Repairing the
filename returns the original response. A separate Chromium fixture used
compiled assets with recorded fictional inspection and attachment responses.
With 5,003 saved PDFs and two file fields, the baseline mounted 5,004
options per field including the prompt. The candidate mounted 51 per
field, retained the earlier PDF while the user searched, and sent one
request with the exact selected ID, adjusted filename and acknowledged
review. Both 1,280 and 412 pixels passed. Four app listeners closed and
Chromium made zero external requests. The optimized executable SHA-256
was `d6ac01cee00e95683c86566c5e265bd5fcee5b2f80c5e14055fff65a12f66a63`.
[Form context](../../apps/web_app/src/form_review_context.rs) · [Picker regression](../../apps/web_app/tests/attachment-name-ui.test.js) · [Select value](https://developer.mozilla.org/en-US/docs/Web/API/HTMLSelectElement/value) · [WCAG form labels](https://www.w3.org/WAI/WCAG22/Understanding/labels-or-instructions.html)

At `33ffae66`, reopening a form reads saved PDF metadata only if the
current review offers an upload field. Context selection and attachment
staging use the same test for a reviewable field. The text-only native
fixture previously failed if the document table could not be read. It now
reopened its role, profile and navigation task with an empty attachment
list and completed the phone-country check. The same test also withheld the
library for a file field requiring separate review, and returned the exact
available PDF when that field was eligible.
[Context owner](../../apps/web_app/src/form_review_context.rs) · [Native file inputs](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/file)

### Checking converted PDFs with installed tools

At `862bcb2a`, the installed-package check recovers conversion by its task
ID and replays the saved result. It extracts the converted PDF through
the synchronous and background routes, compares their normal text and
coverage, checks layout output, and renders the first page through the
preview route. Both extraction modes replay the same terminal report.
When the same installed executable creates and restores the workspace,
the check downloads the converted document by its original ID and compares
all bytes. On the predecessor path, it runs these document tools after the
candidate opens the restored workspace.

The Linux executable at `3aa6f62e` exercised both qualifier paths with real
Office and Python runtimes attached to local package-layout entry points.
Both paths extracted the expected text and returned the same preview PNG
digest. The first reopened the converted PDF byte-for-byte. Four owned
listeners closed. The Python suite passed 175 tests with 19 skipped, and
the PowerShell qualifier parsed.

All five Windows jobs passed at `862bcb2a`. The installed app converted one
DOCX, completed normal and layout extraction and rendered one preview page.
The relocated workspace reopened the converted PDF byte-for-byte along
with five application attachments in 14 workspace files. Its three
listeners closed. The package passed repair, uninstall and 90 installed
viewport cases. The reviewed-export test also passed with the bundled
Office and PDF interpreter. The active queue records the bundle,
executable, converted PDF and preview image digests.
[Compiled recovery qualifier](../../tools/qualify_workspace_backup.py) · [Installed package check](../../apps/web_app/scripts/qualify-installed-workspace.ps1) · [Completed Windows package](https://github.com/strmt7/smart-job-seeker/actions/runs/47236760457/job/144717811917)

### Recovering a conversion for the selected source document

At `a11469e1`, the conversion worker reports the saved source document ID
alongside its pending task. If the browser loses the start acknowledgement,
it makes one lookup and collects the pending conversion only when the
source ID matches the document the user selected. An HTTP refusal keeps its
original error. The browser serializes the startup recovery check and
manual conversion admission. Document cards keep the same format-specific
actions, labels, button order and selected template markers.

The compiled Linux fixture uploaded two distinct text files under an
identical filename and let the app start real Office conversion before
dropping its response. The earlier build left the task waiting. At 1,280
and 412 pixels the candidate collected the exact source, saved one PDF,
replayed the same receipt and downloaded the PDF with the matching
selectable text. At both widths a second click sent no overlapping start
request. A separate pending conversion for the same filename stayed with
its own document ID. Four app listeners closed and the fixture made zero
external requests.

Two Linux package-layout runs also checked the pending source ID using
real installed-style Office and PDF entries. Both passed normal and layout
extraction, one replayed preview, both reviewed edits, and five restored
packet PDFs. The same-app restore verified identical converted PDF bytes.
The other fixture seeded the workspace with the preceding program. Four
additional app listeners closed. The candidate executable SHA-256 was
`174024da781712e09abc17492f50638003ce1a8c47de149733620275f743a65e`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/a11469e1c171758c1a891fb416035ff68fda5cae) · [Recovery regression](../../apps/web_app/tests/conversion-recovery-ui.test.js) · [Installed qualification](../../tools/qualify_workspace_backup.py) · [Fetch response handling](https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API/Using_Fetch)

All five Windows jobs passed at `ca3e5961`. The installed qualifier verified
the pending conversion's source ID, retained the exact PDF through restore,
and verified normal and layout text extraction. It replayed the one-page
preview and both reviewed template edits. The reviewed-export test also passed with
the bundled tools. The package passed 90 viewport cases, repair and
uninstall. The restore compared five PDFs and nine packet members in 14
workspace files. The same optimized binary verified 4,051 history records
across 82 pages. It reopened the original order after restart, refused a
superseded revision and recovered the older PDF review. Six app listeners
closed across the two fixtures. [Installed package and history job](https://github.com/strmt7/smart-job-seeker/actions/runs/47248873082/job/144759105242)

### Reopening a conversion receipt after another save

At `f39e9939`, one conversion owner keeps the active task and the eight most
recent terminal receipts for the running app. Collection saves the PDF once,
retires its worker and keeps the small result. Later polling returns that
same result. A failed write keeps the converted PDF available for another
collection attempt. The retained receipts contain result metadata.

Both compiled Linux builds converted two fictional text documents through
real Office. Each saved two PDFs with independently verified, distinct text.
After collecting both, the earlier build returned HTTP 400 for the first
receipt. The candidate returned HTTP 200 and replayed both original results.
The library held exactly the two converted PDF IDs. Both app listeners
closed. The focused test also replayed a terminal failure, filled the
eight-receipt limit and verified that only the oldest receipt expired.
The candidate executable SHA-256 was
`619ab4d7227038772b510d3453e8419f544ed6ce7e3f6ca7073690fe6b9056bc`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/f39e99395c353c4b49718f2e5ec766715440a08a) · [Conversion worker and regression](../../apps/web_app/src/convert_task.rs) · [Rust queue operations](https://doc.rust-lang.org/std/collections/struct.VecDeque.html)

### Qualifying reviewed edits with the installed tools

At `bb456844`, the installed-workspace qualifier exercises a user-reviewed
DOCX replacement and a direct PDF replacement through the compiled
application. It checks each pending task ID, replays the completed result,
checks the replacement in the resulting files and compares the original
bytes. The DOCX edit saves a DOCX and PDF. The direct PDF edit saves one
PDF. The package gate checks these formats and the output digests.

Both Linux package-layout runs used real local Office and PDF runtimes.
The same-app and predecessor-path runs each verified both originals and
both terminal replays. All four listeners closed. The PowerShell check
accepted the valid receipt and refused a DOCX output on the direct PDF
result.

All five Windows jobs passed at `bb456844`. The installed DOCX edit saved
one DOCX and one PDF. The direct PDF edit saved one PDF. Both originals
matched the uploaded bytes and both terminal responses replayed. The
installed app ran the reviewed-export test, extracted normal and layout
text, rendered one preview page and replayed that result. The encrypted
restore reopened the converted PDF with identical bytes, five application
PDFs and 14 workspace files. The installed package also passed 90 viewport
cases, repair and uninstall. All three app listeners closed. The active
queue records the installed binary, bundle and output hashes for this
source revision.
[Document qualification](../../tools/qualify_workspace_backup.py) · [Installed receipt check](../../apps/web_app/scripts/qualify-installed-workspace.ps1) · [Expanded Windows qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47241155180/job/144732764225)

### Recovering a rendered PDF page after a lost response

The preview worker at `8de8b572` retains one terminal result until
another preview starts. The browser repeats a failed status read up to
twice for consecutive transport failures, sending the same task ID.
The next successful read resets the retry count. An HTTP refusal returns
immediately. The browser generation still binds a result to the open
document panel.

The loopback Chromium fixture allowed the server to finish a real PDF
preview and then dropped the response before it reached the browser.
The baseline displayed an error. At 1,280 and 412 pixels the candidate
replayed the same PNG for the original task, opened page two by keyboard,
and received the expected missing-task response for the replaced page.
Each candidate rendered two requested pages with no extra render for the
retry. Four app listeners closed, with no external requests or model starts.
The package-layout qualifier on Linux also replayed a preview in both
its normal and predecessor-path runs. The installed Windows gate now
requires that terminal replay when run on this source.
[Bounded preview worker](../../apps/web_app/src/pdf_preview_task.rs) · [Browser status checks](../../apps/web_app/tests/document-extraction-retry-ui.test.js) · [Browser response handling](https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API/Using_Fetch#handling_the_response)

### Recovering a completed document independently of the jobs list

A pending CV or letter now polls with its draft task ID and job ID. A live
result can only be collected for its owning job. After the process loses
its in-memory result, the same request can reopen the exact sealed draft.
The current title, employer and draft-context decision come from one
database snapshot. A historical document opens for reading and a current
one opens for review. Saved document bytes stay available under the
original job and draft IDs. The browser checks immediately on recovery,
then waits between polls while work is still running.

A Chromium replay used the 90,000-role workspace, the six reviewed facts
and search settings from the response-size experiment. The ordinary
dashboard reached the 64 MiB decoded limit. The earlier recovery issued
a second dashboard request, received the same HTTP 400 and made zero
draft-status requests. The revised workspace issued one draft-status
request and displayed the current document at 1280 and 412 pixels. At
412 pixels a historical result displayed its text with the export action
absent. Each run closed its browsers and workspace listeners.

The Linux browser replay supplied a fictional completed task response.
The request, encrypted-store fallback and job-binding logic have separate
Rust coverage. The Windows encrypted-store regression reopens a database,
evicts the completed task from memory and requests the same document again.
The two Linux executable SHA-256 values were
`055184c9e9d82afb9b17cfec56f5bea819861d64255da2aa597ec54a8a5ae70d`
and `9ffc242e82283ce61dc4cf55706fcbee3631fe420c630c89d341d51705b70aec`.
The browser's session storage keeps the task pointer across a reload.
SQLite read transactions keep the listing and the context inputs coherent.
[MDN session storage, updated October 2026](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage) · [SQLite isolation](https://sqlite.org/isolation.html)

### Finding an older CV or letter

**Saved AI drafts** is available in Applications for every selected role,
including a discovered job whose preparation actions are unavailable. Each
page contains up to 50 drafts. The user can move in either direction by
keyboard. The current page position receives focus after navigation.
Returning to a page uses its first draft ID, scoped to the same job. The
database seeks by creation time and draft ID using the existing
`generated_drafts_by_job` index. A draft for a different job cannot
serve as that page's starting point.

The matched Linux workspace contained 1,021 draft records for one role
and three for another. The baseline displayed the newest 50 and offered
no route to the other 971. At 1280 and 412 pixels, the candidate reached
all 1,021 records across 21 pages, including groups with identical
timestamps. The keyboard selection requested the exact oldest ID. A new
draft inserted during navigation appeared on a fresh read. Back opened
the original first page. The second job showed its own three entries.
Median loopback request times across those pages were 4.72 and 3.62 ms
at the respective widths. The browser and all four listeners closed.

The Linux fixture exercised native metadata queries with fictional contents
in the sealed column. The supported Windows test saves 55 additional
encrypted drafts for the same job and opens the oldest through the ordinary
list and read requests. The Linux candidate SHA-256 was
`5d6b9995227ec11daed6db6030abb49e71cba1beef62402dfbac293f1093651f`.
[SQLite row-value comparisons](https://www.sqlite.org/rowvalue.html)

### Preparing an email with a partial attachment library

At `4f11fa1a`, the composer reads the selected job and the available PDF
names and IDs in one snapshot. It uses the library's unreadable count to
show a status message beside attachment choices. Recovery and explicit
preparation apply the same response and preserve the exact selected job.
A delayed composer response cannot replace the newer choices or count.

The compiled baseline reopened the healthy library and returned HTTP 400
after a fictional filename became unreadable. At 1,280 and 412 pixels the
candidate displayed the unavailable record count, kept the healthy PDF
selectable and saved one unsent draft. An independent MIME parser found
one recipient and one attachment. The filename and PDF bytes matched the
upload. The archive returned the exact downloaded message bytes. Five
app listeners closed across the baseline and candidate fixtures. The
browser made zero external requests and saved no Gmail packets.
The optimized executable SHA-256 was
`78958b57ee4034a75bb0bcf68f850a00248d3c23559a727954bd7d425588cefb`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/4f11fa1a931e90fb51d26cc216cccc843e066729) · [Composer receipt regression](../../apps/web_app/tests/email-answer-recovery-ui.test.js) · [Python MIME parser](https://docs.python.org/3.13/library/email.parser.html)

### Finding attachments in a large PDF library

At `f6ffa692`, the email composer searches the saved PDF names and mounts
at most 50 available rows. It retains up to five selected rows and their
linked review controls while the person pages or searches. Submission
keeps the attachments in saved library order. The change bounds rendered
rows. The context request still returns all eligible metadata.

A compiled baseline mounted 5,003 rows. At 1,280 and 412 pixels the
candidate mounted 50 on opening. The fixture chose two PDFs in reverse
library order, started a linked review request, then searched while the
request was pending. The selected review remained available and applied
to the original PDF when the request completed. Removing and reselecting
an attachment restored visible keyboard focus. Independent MIME parsing
verified both PDFs' exact bytes and saved order in the local unsent draft.
Four app listeners closed. Chromium made zero external requests. The
optimized executable SHA-256 was
`cf74459546850c89fd2d4bda391964a2cb1a0f3ad80556e1ba63658b60279a4b`.
[Picker source](../../apps/web_app/web/app.js) · [Selection regression](../../apps/web_app/tests/email-answer-recovery-ui.test.js) · [Chrome DOM guidance](https://developer.chrome.com/docs/performance/insights/dom-size) · [WCAG focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html)

### Reopening an email suggestion and its attachments

When a tab reopens an email suggestion, the composer now reads the selected
role and saved PDF names in one SQLite snapshot. The lookup excludes file
contents. Each suggestion poll carries the job ID, title and employer the
person sees. The shared answer worker retains the originating workflow
through completion and replay. A stale title asks the person to reopen the
job. A temporary read error leaves the suggestion available for retry.

The comparison used 90,000 fictional roles, six reviewed facts and three
uploaded files. Previously the tab made two full dashboard reads, both of
which exceeded the 64 MiB decoded limit. It made zero email status requests.
The candidate made one composer read and one status request in each ordinary
recovery. The independent startup dashboard still reached its limit.

At both 1,280 and 412 pixels, the composer offered both PDFs, including the
uppercase extension, and omitted the text file. The recipient and message
started empty. A keyboard action copied the suggested text into the editor.
The tester selected one PDF, entered a fictional recipient and downloaded
the unsent email. An independent MIME parser recovered the exact recipient,
subject, message and selected PDF bytes. Four additional browser cases
covered a wrong-job result, an expired task, a transient failure and a newer
pending task arriving before the previous response. The transient case took
two status requests. All seven candidate app listeners closed.

The browser supplied the fictional model completion. Job reads, uploaded
PDFs, the expired status response, selection, visual-review lookup, local
email preparation and the download used the compiled app. The Rust route
test separately exercised the actual answer worker and its replay cache,
including a changed profile, a stale heading, a malformed profile followed
by repair, a form task and a wrong job. Email suggestions use the existing
in-process replay window of ten minutes. A saved unsent email has a
separate durable application record.
[Email suggestion context](../../apps/web_app/src/email_answer.rs) · [Answer worker](../../apps/web_app/src/answer_task.rs) · [Browser recovery regression](../../apps/web_app/tests/email-answer-recovery-ui.test.js)

### Sharing repeated evidence across ranked rows

The browser requests a gzip snapshot in which each distinct list of
matched qualifications, unknown constraints or exclusion reasons appears
once. Each row points to the appropriate list. The browser checks every
reference before applying the refresh and shares immutable arrays between
rows. The plain and previous gzip requests still return full arrays.
An explicit database-busy response can retry within two seconds. Other
read failures retain their ordinary diagnostics.

| Fictional workspace | Previous decoded bytes | Shared decoded bytes | Result through the normal browser |
| --- | ---: | ---: | --- |
| 50,000 jobs | 40,542,397 | 32,563,723 | Opened active and archived roles and their recorded details. |
| 90,000 jobs | Above 64 MiB | 58,640,576 | Opened active and archived roles by keyboard at 1,280 and 412 pixels. |
| 120,000 jobs | Above 64 MiB | Above 64 MiB | Both reads returned the complete size-limit diagnostic. |

For the 50,000-job case, both legacy endpoints and the shared representation
had the same rows, order and workspace metadata. The fixture included
missing descriptions, Unicode qualifications, 3,102 excluded jobs and
10,000 archived jobs. With the same Chromium build, viewport and completed
interaction, one forced collection reported 45,283,592 bytes of used
JavaScript heap before and 30,890,440 after. These figures come from one matched pair.

For the 90,000-job comparison, each half of the original database fit
through the previous build’s response. An independent reader reconstructed
the global sort using score and employer/title/ID ties for eligible jobs
and observation date and ID for excluded jobs. Every row and every position
matched, including all 5,621 excluded jobs. Clock-driven observation age was
removed from the row comparison. Seven distinct evidence lists were
sufficient for this workload. All sixteen owned listeners closed.

The optimized candidate SHA-256 was
`897358669ed4fc8f57d3d2765a079839a1428fef5d168481dcc37ce5a34a083e`.
Both the compiled and source-assets layout runs passed 90 resized cases.
The source-assets run exercised the legacy response. Server-side ranked
pages are still needed when unique rows exceed the decoded budget. The
hosted Windows qualification has a separate workload.
[Workspace reader](../../apps/web_app/src/workspace_read.rs) · [Browser regression](../../apps/web_app/tests/workspace-shared-evidence-ui.test.js)

### Recovering the document library independently · 3 December 2026

The document library has an independent metadata read through
`GET /api/documents/library`. One read transaction supplies saved file
metadata and the two selected template IDs. Upload and recovered conversion
results trigger this smaller read. The browser keeps the newer document
response if an earlier ranking request finishes afterward.

On the same 120,000 fictional jobs, both optimized executables returned
HTTP 400 for the ranked snapshot. The previous browser could not show the
saved CV. The candidate loaded the library in a 235-byte response at
1,280 pixels. After a successful upload, a 301-byte read displayed all
three files without another ranking request. At 412 pixels, a fresh app
process reopened that same library. Both widths identified the saved
template, then downloaded the exact PDF by keyboard. All four app
listeners closed. The separate role picker still needs an independent
page read before all document checks can start at this size.

The optimized candidate SHA-256 was
`2faec794365aee55331b924d6a607eaf54e3dc69ce96d8621b596d51b59d63c1`.
All 90 compiled Chromium layout cases passed. The PDF SHA-256 independently
verified at both widths was
`1caa5053fb8d167eb4161c40ba20a25769209f7a83e2e5e2bd707775144d6fdd`.
[Workspace route](../../apps/web_app/src/workspace_read.rs) · [Refresh ordering regression](../../apps/web_app/tests/state-refresh-order-ui.test.js)

### Browsing a large document library

At `4de7cc8c`, the library filters the complete saved metadata and renders up
to 50 matching cards in saved order. The filename and format filters return
to the first page. After a refresh, an out-of-range page moves to the last
available page. The page controls announce the new page and move focus to
the usable control when reaching an endpoint. If the page controls disappear
while focused, the filename filter takes focus. An open document preview
stays bound to the file the user opened.

The compiled fixture seeded 5,001 fictional local documents. The previous
build rendered 5,001 initial cards with 57,514 descendant elements. The
candidate rendered 50 cards and 575 descendant elements at 1,280 and 412
pixels. All three runs returned the same complete metadata in the same
order, with normalized JSON SHA-256
`8cb0fe0f16226a4e306ba5914b6f18ca2f557e569f6deb7200f8d21ec1c5da41`.
At both widths the candidate verified all 120 filename matches across
three pages, 61 matching PDFs across two pages, the empty and selected
template filters, and clamping after library shrinkage. It opened the real
PDF on page two by keyboard, retained its preview through navigation, and
downloaded bytes identical to the upload. Four app listeners closed. The
fixture made zero external requests. These counts describe the card list.
The API still reads the complete metadata and the profile retains its
separate template controls.

The compiled executable SHA-256 was
`4973880d036e5e1f0d159ac5326ccacb1c7d301627c99c22a0a6f9f250b5a8e9`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/4de7cc8c5899d339a7b6b2a848bc8330cbbe3f08) · [Regression](../../apps/web_app/tests/document-library-filters-ui.test.js) · [Chrome DOM size guidance](https://developer.chrome.com/docs/performance/insights/dom-size) · [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html)

### Opening readable files in a partial document library

At `bf5c4fee`, one unreadable metadata row leaves the other documents
available. The scoped library, plain dashboard and shared-evidence dashboard
use the same metadata projection. The whole query must still complete.
The browser shows the count of unreadable records and keeps that count with
the latest document list. When every row is unreadable, the status explains
that state. The profile editor retains the saved template ID until the
filename is available again.

The compiled baseline returned HTTP 400 from the library and dashboard
after a fictional filename became unreadable. The known good file still
downloaded by ID. The candidate kept its saved role and verified all three
response shapes. At 1,280 and 412 pixels it opened and downloaded the
readable PDF, then reported two unreadable records with no accessible
cards. Restoring the fixture metadata cleared the warning and recovered
both files and the original template selection. Five app listeners closed
across the baseline and candidate runs. The browser check made zero external
requests. The unchanged PDF SHA-256 was
`a8c1e2a063d7dd0df144aa61aad4493e4d71fd92f3a1872cffe9dd99cee86e28`.
The candidate executable SHA-256 was
`73afaea68f1c3a8d2df566d7b93dba387dd84469f876780894891be525f8c160`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/bf5c4fee1ccc9f9f4828808fced4db13a65d1a0a) · [Projection and route tests](../../apps/web_app/src/workspace_read.rs) · [SQLite data types](https://www.sqlite.org/datatype3.html) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

### Keeping profile template choices across refreshes

At `502da8b0`, the profile prepares one ordered list of eligible PDFs and
DOCX files for both template selectors. Each selector retains its option
elements when the identifiers and full filenames match. When a selected
document disappears, its unavailable entry still carries the chosen ID. A
later library refresh replaces that entry with the exact returned filename.
The same refresh preserves the user's current selection and profile edits.

The paired compiled Chromium fixture supplied 5,003 fictional saved
documents and 3,338 options per selector, including the empty choice. It
issued one scoped library refresh and one full dashboard refresh without
changing the records. The previous build removed 6,676 and added 6,676
nodes per selector across the two refreshes. At 1,280 and 412 pixels the
new build removed and added zero. All three runs matched the full ordered
choice list with normalized JSON SHA-256
`aa426de447dc68c4810a77c20a90a5a944872469ea25c359fa61bf9541b00e44`.
The exact text with consecutive spaces survived a document's disappearance
and return, the other selector and unsaved first name were retained, and
the saved profile remained the original. Five app listeners closed. The
fixture made zero external requests. The count measures changes to the two
select elements during refresh.

The compiled executable SHA-256 was
`7cfd56e00d9161c9b48fa89e70cb42c88256451181c15ccef60c987c16c8774a`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/502da8b06d81cefbf119d8d52097ad6c20d69286) · [Regression](../../apps/web_app/tests/state-refresh-order-ui.test.js) · [MDN document fragments](https://developer.mozilla.org/en-US/docs/Web/API/DocumentFragment)

### Seeking document role pages · 3 December 2026

The next step for document checks is a bounded role selector independent of
the ranked workspace. A page needs the saved role ID and display fields,
current archive marker and an exact lookup of any existing selection.
Use one read transaction for the page revision, its rows and the selected
role. Bind the continuation to the same query, order and revision. If a
listing or archive edit invalidates the cursor, refresh the first page
while retaining a still-valid selected ID. [GitHub page cursor semantics](https://docs.github.com/en/graphql/guides/using-pagination-in-the-graphql-api) · [SQLite row-value bounds](https://www.sqlite.org/rowvalue.html#scrolling_window_queries)

An isolated prototype compared two SQLite indexes against 120,000 fictional
roles. A tuple bound that specified `NOCASE` at each component scanned
the index. Page read medians rose from 0.069 ms at the beginning to
7.437 ms at row 119,900. Ordering by the stored title, employer and stable
ID with binary collation produced an indexed seek. Its medians ranged
from 0.123 to 0.133 ms across four tested positions, with every page
matching the expected rows. These measurements cover the SQLite cursor,
with application transport and browser effects still to be measured.

The title order can use the database index while query matching separately
normalizes Unicode, folds case and checks every entered word. The prototype
matched decomposed accents, Greek and dotted Turkish I. Scanning when no
role matched took up to 700 ms in the Python prototype. Qualify the Rust
scan on desktop and narrow views. Use a trigram candidate index only if
the measured search latency warrants it. Retain the exact substring
predicate for short words, non-indexable input and candidate validation.
[SQLite FTS5 trigram behavior](https://www.sqlite.org/fts5.html#the_trigram_tokenizer)

The compiled selector now reads pages of up to 50 jobs, in title, employer
and saved ID order. It retains an exact current selection outside the page
and normalizes search text. A listing or archive edit invalidates the cursor.
An application-stage update alone does not change the selector order.

The optimized Linux app upgraded a schema-64 workspace with 120,000
fictional jobs. The previous build loaded its document library and could
only show an empty role selector. The new build at 1,280 and 412 pixels
loaded the first page, retained an archived role outside that page, and
found that role with a decomposed-accent query. A second local session
archived another role. The old cursor refreshed to the first page while
retaining the archived selection. Both widths opened the saved check for
the exact role and verified its PDF digest. The ranked snapshot continued
to return its size diagnostic, and no document action reread it.

Single measured browser searches took 843.8 ms and 812.7 ms at the two
widths, including the 160 ms input debounce. Four app listeners closed.
The optimized executable SHA-256 was
`c76ddddebc5b83abc6cc36794dab06eb07a7b6cbe5f12d0d187b815bfc6789c2`.
[Role paging](../../crates/waypoint_store/src/document_roles.rs) · [Keyboard and stale-page checks](../../apps/web_app/tests/document-job-picker-ui.test.js)

### Opening a completed form review · 3 December 2026

The form review now asks the active session for the selected job label,
profile and saved PDF names in one read. The backend checks the session
ID, job, listing revision, profile and expiry. A changed job or profile
can still show the observed form for review. The browser clears its
pending inspection pointer after opening that review.

With 120,000 fictional jobs, the previous compiled app made two ranked
requests, received two size errors and did not open the completed review.
Both candidate Chromium widths opened the same fictional review after one
scoped context read. The initial jobs request still returned a size error.
The panel exposed the selected role, saved profile field and exact PDF
name at 1,280 and 412 pixels. Four app listeners closed. The optimized
candidate SHA-256 was
`78f3aeb84c6c17e27b9cc5ae26fc42380c05754e8e40869c5ec43b5fba693eb1`.

The browser supplied the inspection completion and review context as
fictional local responses. A separate native Chromium test exercised the
real server endpoint. It verified the job and PDF identity, refused a
mismatched session and job, and returned an informational response after
the profile changed. It returned file metadata with no file bytes.
[Review context](../../apps/web_app/src/form_review_context.rs) · [Inspection recovery tests](../../apps/web_app/tests/form-inspection-stop-ui.test.js)

### Reducing work for role searches · 3 December 2026

The selector borrows SQLite values during a search and reuses the text
buffer. It constructs response rows only for matches. It also retries a
transient busy response within the shared workspace read budget.

On the same 120,000 fictional jobs, two previous and two candidate
optimized app processes alternated. Each build returned identical
first pages, continuations and archived selections for all six searches.
Ten measured loopback reads per build and query gave these medians.

| Search | Previous | Candidate |
| --- | ---: | ---: |
| Empty query | 0.85 ms | 0.76 ms |
| Common title word | 0.80 ms | 0.64 ms |
| Decomposed accent and posting number | 235.51 ms | 213.90 ms |
| Two characters with no match | 235.79 ms | 207.26 ms |
| Three words with no match | 240.30 ms | 190.00 ms |
| Exact URL substring | 236.76 ms | 221.82 ms |

These are local HTTP timings. They exclude the input debounce and browser
rendering. The matched run needed zero retry requests and closed five
listeners. The candidate executable SHA-256 was
`a262ec588a1cd2741caca4653269fcbcbfdd44880d9bd7ccf96f903a33a989c6`.
[Role filtering](../../crates/waypoint_store/src/document_roles.rs) · [Browser retry and selection](../../apps/web_app/tests/document-job-picker-ui.test.js)

### Opening saved job details at the response limit · 3 December 2026

The saved-jobs pane can now find a role when the ranked workspace exceeds
its response limit. The bounded picker opens the exact saved job from one
read transaction. It uses the same qualification scoring, constraints and
source projection as the ranked dashboard. The details retain the role's
stage, archive state, saved description, evidence, original listing link
and application records. Whole-list ranking and batch actions still use
the ranked workspace.

The previous compiled app returned a size error with 120,000 fictional
jobs and offered no saved-job detail. The candidate opened an archived
role by keyboard at 1,280 and 412 pixels, then returned focus to the saved
job search. Each width used one scoped detail read. Its row and manual
review matched the previous build reading the same role in isolation.
A separate comparison of the full ranked response matched all 52,318
rows in order, including 7,558 roles excluded by the current constraints.
Only clock-dependent observation ages were omitted from the comparison.
All seven app listeners closed and all 90 compiled Chromium geometry
cases passed. The optimized candidate SHA-256 was
`f934d7efec2d57d513238797967fa4aca79f91d378ae1d01a2ad1bd9b9ac4eed`.
[Scoped workspace reader](../../apps/web_app/src/workspace_read.rs) · [Shared scorer](../../crates/waypoint_workspace/src/ranking.rs)

### Editing personal details at the response limit · 3 December 2026

When the initial ranked read fails, the browser opens the saved profile
through its own read. It keeps the editor hidden until the profile and
revision are available. An older ranking response cannot replace a newer
profile summary. The editor keeps its own revision and any unsaved fields.
The document library uses the same saved template IDs for its filter and
row labels. [HTML loading and hidden state](https://html.spec.whatwg.org/multipage/interaction.html#the-hidden-attribute) · [Request ordering reference](https://reactrouter.com/explanation/race-conditions)

With 120,000 fictional jobs, the previous compiled app opened an empty
profile editor after the ranked request reached its limit. The candidate
read a 670-byte saved profile at 1,280 and 412 pixels. At each width a
concurrent editor changed the saved surname, producing a real HTTP 409.
Keyboard comparison retained the local city and template changes and
adopted the other editor's surname. Saving returned focus to Edit. The
Documents template filter and row label identified the replacement CV.
Fresh app processes verified the final profile and template at both widths.
The narrow browser also kept the editor hidden while the initial profile
response was held. Each browser made only one ranked request.

All six app listeners closed, 194 JavaScript cases passed, and the
compiled Chromium geometry suite passed all 90 cases. The optimized
candidate SHA-256 was
`476aa77c171fed68568e2aa712e164ea0a0aa29f63b7b8279769bf03302c4375`.
[Profile and refresh tests](../../apps/web_app/tests/profile-revision-ui.test.js) · [Response precedence regression](../../apps/web_app/tests/state-refresh-order-ui.test.js)

### Archiving and restoring a selected job at the response limit · 3 December 2026

The selected-job fallback uses the same revision check as the ranked view
for Archive and Restore. A stale response refreshes only the selected job
and its saved-role options. A confirmed change updates the visible job
with the acknowledged revision. The normal ranked view tracks its own
pending reads, so a separate profile or document read cannot trigger an
extra ranking request after an archive change.

At 120,000 fictional jobs, the previous app opened an archived shortlisted
role without an archive control. With the candidate, a separate local
session restored it, and the original browser received HTTP 409 when it
tried to restore the older revision. At both 1,280 and 412 pixels, focus
returned to the current Archive control. Keyboard archive and restore each
saved once and kept the shortlist stage. The role picker showed the
updated visibility, and fresh apps reopened the active role at revision 4.
Each width made one ranked request and two selected-job reads. All six
listeners closed, 195 JavaScript cases passed, and the compiled Chromium
geometry suite passed all 90 cases. The optimized candidate SHA-256 was
`deff2b3de09939fc9c25a285178b359d62358f63c2cf7efeb3e9d9626435f4fb`.
[Visibility regression](../../apps/web_app/tests/job-archive-ui.test.js) · [SQLite revision check](../../crates/waypoint_store/src/job_visibility.rs)

### Maintaining qualifications at the response limit · 3 December 2026

The profile view can read qualifications independently of ranking. This
read uses the same saved IDs, text, order and review state as the dashboard.
It preserves the most recent qualification response if an earlier ranking
request completes late. The view identifies facts awaiting review before
they can support a match or draft.

The previous app showed an empty qualification list at 120,000 fictional
jobs. The candidate loaded the same eight saved entries in 375 compressed
bytes at 1,280 and 412 pixels. At both widths, keyboard add, correction and
excerpt selection saved once each and refreshed only qualifications. The
correction moved keyboard focus back to the saved list. Fresh app processes
verified the added fact, corrected fact, excerpt and original long text.
The selected-job score included the corrected qualification and excluded
the unreviewed one. All six listeners closed, 1,529 Linux Rust tests and
195 JavaScript cases passed, and compiled Chromium passed all 90 geometry
cases. The optimized candidate SHA-256 was
`ca8daed984c7098e01ca8bccb00ec1ee20be3e60616bb66b9ca241c02dd8a953`.
[Read projection](../../apps/web_app/src/workspace_read.rs) · [Response precedence regression](../../apps/web_app/tests/state-refresh-order-ui.test.js)

### Preparing a selected application at the response limit · 3 December 2026

Open a saved active role, shortlist it and move to its application pane
using the selected role read. A confirmed shortlist or draft creation
refreshes that role. Reading an existing draft uses the saved packet
directly. The Applications pane keeps its saved history and draft controls
for the selected role. Archived roles keep their history available.

The compiled app at both 1,280 and 412 pixels opened the same saved role
from 120,000 fictional jobs. Keyboard actions saved its shortlist stage,
prepared a factual draft with the existing offline generator and reopened
the same text. Focus moved to application preparation and then to the draft
heading. Each width used one ranked request and three scoped job reads.
Fresh app processes verified the prepared stage, exact draft and an
unchanged nearby role. All six listeners closed. The optimized candidate
SHA-256 was
`46cf70757b5540a42b4791aa468811eca7f2712486a9e197962a7e34b556cac0`.
[Job and application controls](../../apps/web_app/web/app.js) · [Saved packet implementation](../../crates/waypoint_workspace/src/work.rs)

### Reopening the selected application after reload · 3 December 2026

In the 120,000-job fixture, the application pane lost its selected role
on reload when the ranked list exceeded its response budget. The browser
now restores the saved selection directly without moving keyboard focus.
The compiled app restored the prepared role at 1,280 and 412 pixels and
reopened the exact saved draft. At 412 pixels, a held restoration response
arrived after the user chose another job. Both panes kept the newer choice.
All four listeners closed and all 195 JavaScript tests and 90 compiled
Chromium layout scenarios passed. The candidate SHA-256 was
`868f6312c09c0944feec48c342f2c3bac5d0deb65cceb1fcebfa58a75f458008`.

### Editing a template for a saved job · 3 December 2026

The compiled template editor now searches saved jobs in bounded pages and
waits for a linked job to resolve before starting an edit. With 120,000
fictional jobs, the previous editor showed no choices. At 1,280 and 412
pixels the candidate restored the linked job, retained it during a search,
and saved a manual PDF edit to the newly selected job’s application record.
The test verified the edited text and the original PDF bytes. The document
library refreshed through its scoped read, and only the initial ranked
request reached the response limit. All four listeners closed, 195
JavaScript tests and 90 compiled Chromium layout scenarios passed. The
candidate SHA-256 was
`cad763e5513819ddc44251bdeb715e9aad2b54ad00be0fa562fe39c7888dc591`.

### Comparing saved jobs · 3 December 2026

In a compiled workspace with 120,000 fictional jobs, the previous app
could open the saved listing but offered no duplicate review after the
ranking reached its response limit. At 1,280 and 412 pixels, the candidate
opened the bounded comparison picker, disabled the current listing, and
showed the archived counterpart and its exact source address. The browser
opened the pair, confirmed both listings described the same position, and
followed the kept listing. The same decision was read back after starting
a fresh workspace process. Only the initial ranked request reached the
response limit. All six listeners closed, 195 JavaScript tests and 90
compiled Chromium layout scenarios passed. The candidate SHA-256 was
`d5fec4a00440f90920af1ebb218a21751a457b3718d4b57294396c5bd5f910d3`.

### Capturing the source for reviewed template edits

At `c63c3c3e`, reviewed PDF and DOCX edits select the template by indexed
ID. The same snapshot supplies its original bytes, the queued change
bindings and the optional job context. The local editor starts after
the snapshot closes. Existing task IDs still resume and replay collection.

Two compiled Linux executables started with separate 20,003-document
libraries. They matched 17 error responses and two real editing receipts.
A two-change DOCX export and a direct PDF edit both retained the expected
text. Each app reopened its two original templates and three output files
byte-for-byte after restart. Updating the job after admission caused both
builds to return and replay the same failure during collection and saved
no files for that task. Six app listeners closed. The fixture made no
external requests and started no model.

In two repetitions with 20 requests per build, median rejection of an
unsupported text template took 13.6–34.5 ms before the change and 0.42–0.55 ms
after it. This measures document lookup and format checking in that library.
The matched receipt SHA-256 is
`a8cfc20dc3cfea21ec7f2f12a15b914a8935a3eaf1659c5a83a0c4bac2332f7d`.
[HTTP owner](../../apps/web_app/src/document_edit_routes.rs) · [SQLite read transactions](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions)

### Publishing edited files with the current template and job

At `ddda4a34`, the conversion worker finishes before collection reserves
the SQLite writer. Inside that transaction, collection checks the original
template and job binding, then commits the rendered files together.
A database error leaves the same rendered task ready to retry. The
application record follows a successful file commit.

The compiled fixture forced the second file insert to fail. The first
file rolled back and the original task saved both outputs on retry. While
a separate connection held a writer reservation and updated the job,
collection kept the rendered task pending. After the change committed,
collection rejected the stale output and replayed the same refusal.
The fixture saved no files for that stale task.

The 20,003-document comparison again matched 17 validation and busy
responses, two real edit receipts and the stale-context terminal response.
Original templates and saved outputs reopened byte-for-byte. The installed
tool paths were exercised twice on Linux with this executable. Both resumed
and replayed the reviewed PDF and DOCX edit results. Eleven app listeners
closed across these fixtures.
[Edited file collection](../../apps/web_app/src/docx_edit_task.rs) · [SQLite writer reservation](https://www.sqlite.org/lang_transaction.html#deferred_immediate_and_exclusive_transactions)

### Keeping the newest published application history order

At `82911335`, a complete history scan carries the published order revision
it saw before enumerating the attempt directories. At collection, the store
compares that revision and updates the ordinal rows in one SQLite write
transaction. A completion with an identical order can reuse it. If a newer
scan published a different order, the older completion asks the user to
refresh. Ordinary pinned reads still resolve the exact saved records.

The new regression failed on the previous code when an older response was
collected after the new one. It now verifies that a second copy of the new
result succeeds, the late old result requests a refresh, and the pinned
newer order remains available. A two-connection store check held another
writer while verifying that an unchanged order could still be reused. An
attempt to publish changed rows under that reservation left the original
order intact.

Both compiled Linux builds verified 4,051 fictional attempts over 82 pages
across three jobs. One job had 2,451 attempts. Insertion during paging held
the original order through restart, a fresh read accepted the new record,
and a superseded revision offered to refresh. The exact original review
reopened. The verified PDF report on an older attempt remained accessible
and the report was withheld while the saved PDF bytes differed. All six
app listeners closed. The candidate SHA-256 was
`e56b481e9f0fbed6e0f2d398260b5bc097ef2b9c39cdc84ae15cb0a804076a8d`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/82911335b09641ccd9a9720ea529c1b3cd2f57bc) · [History qualification](../../tools/qualify_attempt_history.py) · [SQLite transaction isolation](https://sqlite.org/isolation.html)

### Paging through readable history after an archive gap

At `a7374cc1`, a scan that reaches the end of the archive can pin the
order of its readable attempts and carry the known unreadable count on
every page. A scan that hits its budget still reports incomplete coverage.
Each pinned page verifies its original attempt files. Migration 71 adds a
default unreadable count of zero to existing orders and preserves their
revisions. Repairing a record and refreshing can restore the original
healthy order and expire the order with the gap.

The compiled baseline reported the unreadable record but supplied no page
revision. The candidate checked 4,051 attempts across 82 healthy pages,
then checked 16 degraded pages for an 801-attempt role. It kept the count
and exact page IDs after reopening the app. After repair, every page
matched the original order and the old revision requested a refresh. All
five listeners closed. At 1,280 and 412 pixels, a separate Chromium fixture
confirmed the gap stayed visible while paging and pressing Enter on Refresh
restored the repaired record. Six listeners closed across its baseline and
candidate runs, with zero external requests. The optimized executable
SHA-256 was `7c03405e1453781096c4123346c605809f81b1cd75f17ef87c3e5295c3163a1f`.
[Source change](https://github.com/strmt7/smart-job-seeker/commit/a7374cc16be37233f5029f05180373fab816e701) · [History qualifier](../../tools/qualify_attempt_history.py) · [SQLite column migration](https://www.sqlite.org/lang_altertable.html#altertabaddcol)

All five Windows jobs passed at `d26d07b8`. Its optimized executable
verified the same 4,051 records over 82 healthy and 16 degraded pages in
the encrypted workspace. The degraded order survived restart, repair
restored the earlier order, and the superseded cursor requested refresh.
The older reviewed PDF reopened by exact identity, and changing its bytes
withheld the result. Five app listeners closed. The Windows executable
SHA-256 was `73fd0486338779223c8c4653653dda418a36c893a74adb50b162153ccba5b428`.
[Windows archive job](https://github.com/strmt7/smart-job-seeker/actions/runs/47286373690/job/144883927012)

A separate Linux fixture at `a981ca30` grew one role to 16,501 records.
Its first page returned 50 records and reported that the scan stopped
early. It supplied no pinned order and refused page 331 at the current
scan limit. The direct read reopened the exact final attempt, and a
different 24-attempt role in the same archive kept its stable page order.
Both listeners closed. This case is the baseline for resumable indexing.
[Current scan budget](../../apps/web_app/src/attempt_record/history.rs) · [Rebuild plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md#3-prove-the-document-packet-and-the-effect-of-learning--r06-r09-r10)

### Resuming a large application history rebuild

At `441eff5f`, migration 72 adds a checkpoint and staged entries beside
the published history index. The archive worker sorts matching attempt
names, checks one batch of up to 512 records and returns the results to
the workspace owner. The owner compares the prior order and checkpoint
before it commits progress. Draft entries stay separate until the worker
finishes reading the current membership and the owner publishes the order.

The compiled Linux test scanned 512 records, closed the app, and resumed
at 1,024. It replaced one member during indexing, restarted the rebuild
for the changed membership, and verified all 16,501 identities across 331
pages after publication and restart. The earlier order remained readable
until publication. The app returned the same completion receipt twice and
the original exact attempt was still available. Nine native listeners
closed across this workload and the existing archive cases.

In Chromium at 1,280 and 412 pixels, a person could page the earlier order
while indexing ran. Selecting the rebuilt archive then opened the new
first page and restored keyboard focus. Each view used 33 batches. Four
browser fixture listeners closed and there were zero external requests.
The optimized executable SHA-256 was
`a06754a8467ef6f2e82cd51f0dcdd7f0eb366c1b1662cf54b4135f0b7f95d750`.
[Archive qualifier](../../tools/qualify_attempt_history.py) · [Staging storage](../../crates/waypoint_store/src/archive_rebuild.rs) · [Directory enumeration order](https://doc.rust-lang.org/std/fs/fn.read_dir.html)

All five Windows jobs passed at `34b47aa7`. The encrypted workspace
verified 82 healthy and 16 degraded history pages, replayed the older PDF
review, refused a changed PDF and exercised the 16,501-attempt role. It
resumed at 1,024 after the first 512-record batch, rebuilt for changed
membership and verified all 331 pages and the original exact attempt.
Nine listeners closed. The optimized executable SHA-256 was
`4d1ed561a79572cf913d66285ce4801ea4dd4f62e2543a10c93e006d7870ce01`.
[Hosted Windows history rebuild](https://github.com/strmt7/smart-job-seeker/actions/runs/47292211489/job/144903077539)

### Restoring a paused large archive rebuild

At `ba7685fb`, the workspace copy tool has its own limit of 65,536
combined files and directories. It still checks the 8 MiB manifest limit
and the selected byte budget. The earlier 25,000-entry limit refused the
16,501-attempt fixture, removed its incomplete output, and left the
original workspace's progress available.

The compiled Linux app closed after committing its first 512 records.
The tool copied and verified 16,503 files and 16,502 directories totaling
3,700,249 bytes in 79.7 seconds for backup and restore together. With the
original workspace path offline, the restored app resumed at 1,024 and
verified every record across all 331 final pages. The original exact
attempt reopened and nine listeners closed across the full qualification.
The verified manifest SHA-256 was
`f8e18890e603a7899ba0b5b639cf8b093fa54236ce0f2b8cd839073de41ea427`.
[Closed-workspace procedure](../RUNTIME_SETUP.md#back-up-and-restore-a-closed-workspace) · [Restore qualifier](../../tools/qualify_attempt_history.py)

At `357323c5`, all five hosted Windows jobs passed. The closed encrypted
copy and restore verified 16,504 files and 16,502 directories totaling
3,704,614 bytes. Copy and restore took 284.1 seconds. With the original
path offline, the Windows app advanced from 512 to 1,024 committed records,
rebuilt for changed membership and verified all 331 final pages and the
original exact attempt. Nine listeners closed. That same build passed the
reviewed native form entry and application-record test.
The restored manifest SHA-256 was
`b3aa990d21890dff24f17f70b1f2598348b1cb0691d79de70f4042f2209044b2`.
The optimized Windows executable SHA-256 was
`b62e01cf3fc5d3375715df2f6b9102cc143697e4028395ea3ff6bdb0504e83e2`.
[Hosted cold restore and form review](https://github.com/strmt7/smart-job-seeker/actions/runs/47293856095/job/144908514905)

### Browsing candidate PDFs for offline rehearsal

At `bbbb441e`, the offline rehearsal picker defers scanning the loaded document
library until the picker opens or a row needs it. Search and paging share
the same available results across rows. Every native select displays up to
50 available PDFs and retains its exact selected ID and linked visual check.
Browsers select an option by its value. The picker preserves the value when
it replaces the available options. [HTML select value](https://html.spec.whatwg.org/multipage/form-elements.html#dom-select-value) · [Accessible status messages](https://www.w3.org/WAI/WCAG22/Techniques/aria/ARIA22)

A matched compiled Chromium comparison used 5,003 saved PDFs. The earlier
picker mounted 201 options on the first row and offered search. The revised
picker opened with 51 options and browsed to page five. At 1,280 and 412
pixels, it kept keyboard focus on the paging control and retained the later
CV and its linked visual check when the user searched for the last PDF.
The recorded rehearsal admission received the exact two document IDs,
their CV and cover-letter roles and the linked check ID. No browser made
external requests. Four local listeners closed. The optimized executable
SHA-256 was `bfeef1c8fc3ccf38ca79b7264ea49dfdc8c400750208bbf74065ea93f936ec1c`.
[Picker implementation](../../apps/web_app/web/source-copy.js) · [Browser controller regression](../../apps/web_app/tests/source-copy-ui.test.js)

### Recovering an offline rehearsal admission

The saved-page controller uses its existing durable operation key when a
local start reply is interrupted. The retry repeats the job, source copy,
candidate input choices and selected PDFs. A successful replay returns the
original task. An explicit HTTP refusal remains visible. If a page task is
already running, the controller follows that task and tells the initiating
panel that its new preparation did not start.

The compiled browser baseline stopped after one interrupted start. The
candidate at 1,280 and 412 pixels repeated the exact request and collected
its original task. A separate narrow view reported an already-running task
and sent zero new admissions, then an explicit refusal in a fresh view
produced one start. The browser used recorded local responses, made zero
external requests and closed six listeners. A native route fixture reopened
a workspace with one terminal receipt, replayed it twice and refused a
changed candidate-input selection under the same key. One task row remained
and both of its listeners closed. The optimized candidate executable
SHA-256 was `86be4fda1c7b1a7cf85894a7ffe1e2b22641ab44473edf1727447ab01ccfb97a`.
[Browser controller](../../apps/web_app/web/source-copy.js) · [Native admission binding](../../apps/web_app/src/job_capture.rs) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

### Saving a reviewed export with its current context

At `d1910c48`, collection checks the saved job, qualifications, profile
and selected template in the same writer reservation that inserts the
completed CV or letter PDF. The application record uses the captured
template bytes after a successful commit. A writer conflict preserves
the rendered result on the original export task.

The focused test reserved a second writer during collection and confirmed
that the task stayed pending with zero saved PDFs. When the reservation
ended, the same task saved one PDF and replayed its receipt. The native
Office fixture then passed two real conversions, verified the original
draft evidence and edited text, rechecked selectable text in the PDF,
and returned a replayable failure when the selected template changed.
The compiled HTTP comparison matched 24 normal and validation responses.
Both comparison listeners closed.
[Export owner](../../apps/web_app/src/letter_export.rs) · [SQLite writer reservation](https://www.sqlite.org/lang_transaction.html#deferred_immediate_and_exclusive_transactions)

### Reopening the application review queue · 3 December 2026

With 120,000 fictional jobs, the previous queue displayed all four saved
IDs as unavailable after the ranking reached its response limit. The
optimized candidate reported the exact order, showed two ready jobs and an
archived job, and identified the missing entry. At 1,280 and 412 pixels,
skipping the archived job kept focus on Skip after the queue refreshed. An
older response then arrived and the three remaining entries stayed in
place. A second session archived the next job, and the real inspection
endpoint refused it before creating a task. Skipping again exposed the
other ready job. Clearing the queue returned focus to Application
preparation and announced the empty queue. The scoped replies ranged from
220 to 543 bytes. Only startup requested the ranking, and all four
listeners closed. The candidate SHA-256 was
`2626e992ed39d382cc1d2d21421b0246b54a443037489e475895b91f427ce6ab`.
[W3C guidance for announcing status without moving focus](https://www.w3.org/WAI/WCAG22/Techniques/aria/ARIA22.html)

### Adding a job as the workspace grows · 3 December 2026

An optimized app opened 90,000 fictional jobs. Another database connection
then added 30,000 jobs, and a user saved one more by URL. The previous app
committed the role but left the draft fields filled and displayed the
ranking failure. At 1,280 and 412 pixels, the candidate confirmed the save,
kept the previous selection until the user opened the new job, and then
showed the exact saved description. Entering the same listing again added
its requisition ID to the existing role. Both dimensions displayed and
reopened that exact ID in a fresh process. The two ranked responses were
HTTP 200 and 400. The second manual save used the scoped view without
another ranked request. All six listeners closed, 195 JavaScript tests and
90 compiled Chromium layout cases passed. The candidate SHA-256 was
`e9fa8f3670716681e391efdb4d2e3b1209369a81536da3d42d18d534b9cfe1c4`.

### Managing review reasons for a saved job · 3 December 2026

At 120,000 fictional jobs the previous ranked recovery view showed no way
to flag a job or resolve its reasons. At 1,280 and 412 pixels, the candidate
marked the exact job, opened its two saved reasons and kept both when an
older resolution was refused after a second session updated one reason.
It then resolved each current reason in turn. Keyboard focus stayed on
the reason section while one remained and moved to Mark for review after
the last resolution. A fresh process read the same job with no remaining
flag and the same application stage. Only startup requested the ranking.
All six listeners closed, 195 JavaScript tests and 90 compiled Chromium
layout cases passed. The candidate SHA-256 was
`5f25a1837f417fa1fa2dfe2e5f3e653c0de40385ddef554fefb51d7f7f205bb1`.

### Shortlisting a saved selection · 3 December 2026

In a 5,000-job workload, the previous browser issued 51 writes and changed
the stage of a job that had just been archived in another session. The
candidate checked each ID in the same transaction as the stage changes.
At 1,280 and 412 pixels it confirmed 47 new shortlist entries in the first
batch, reported the archived job, an already-shortlisted job and a job at
a different stage, and kept the final selection after an interrupted
second request. One retry saved the final job. Repeating that request
returned its saved stage. The archived job remained discovered and the
prepared job remained prepared after restart. Each candidate used three
browser requests including the interruption and retry. All seven listeners
closed. The 195 JavaScript tests and 90 compiled Chromium layout cases
passed. The candidate SHA-256 was
`7b04847e774ae8b1f1d52cfe496d76efb9f3860eb69e1de60f12cef80194c46d`.

### Adding selected jobs to the form review queue · 3 December 2026

At 120,000 fictional jobs, the previous recovery view could read a stored
queue but had no way to add a selected job. At 1,280 and 412 pixels, the
candidate queued two exact shortlisted roles from Application preparation.
Reloading recovered both roles in the same order, and removing the second
role retained the first. Focus stayed on the queue action throughout the
keyboard changes. The test recorded zero inspection starts. Only startup
and reload requested the ranking. All four listeners closed, 195 JavaScript
tests and 90 compiled Chromium layout cases passed. The candidate SHA-256
was `39c9d9145d2e509341ae1a1b110d0a88e4c211c950410154e3649a2e25171060`.

### Maintaining selected jobs for the form review queue

The dashboard at `34c78922` reads job eligibility only for the items
selected for review. It skips an empty selection and stops when every
selected ID is accounted for. The selected checkboxes retain their
insertion order. Adding them to the queue preserves the saved-job row
order and checks the resulting IDs through the scoped queue route.

With 90,000 fictional jobs, the baseline and candidate selected three
roles before another database connection archived one. The next refresh
removed that selection and retained the shortlisted and prepared roles.
At 1,280 and 412 pixels the candidate saved those two roles in the same
queue order as the baseline. Each view made two dashboard requests and one
scoped queue read. Four app listeners closed and no external request ran.

A separate local JavaScript benchmark matched all outputs across 120,000
rows, including empty, early, late and stale selections. In two repetitions
with 20 samples per case, median empty-selection reconciliation fell from
17.9–19.4 ms to under 0.001 ms. Creating a queue with stale selected IDs
still scans the rows and had variable timings, 2.4–6.1 ms after the change
and 3.5–4.1 ms before. These are controller timings with in-memory rows.
[Refresh regression](../../apps/web_app/tests/state-refresh-order-ui.test.js)

### Rechecking a single shortlist action · 3 December 2026

A second session archived the job while Shortlist was visible. The previous
app changed its stage. The candidate returned HTTP 409, refreshed the saved
job and moved focus to Restore job. Restoring allowed a successful shortlist.
Archiving the shortlisted job redirected its preparation view to Job details.
The desktop used 5,000 fictional jobs
and the narrow browser used 120,000. The narrow browser reached the ranking
limit only at startup. Both reopened the expected archive revision and
shortlist stage, and all seven listeners closed. The 195 JavaScript tests
and 90 compiled Chromium layout cases passed. The candidate SHA-256 was
`b2c515f26e31cb6274df0279e2acdc624ee67ca5366e39558d957acfc96e3d00`.

### Browsing by archive status after ranked recovery · 3 December 2026

At 120,000 fictional jobs, the saved-job picker now offers archived and
unarchived views. At 1,280 and 412 pixels, a second session restored a job
while the archived picker was on page two. Continuing detected the changed
revision and restarted at page one. The restored listing opened through the
unarchived filter. Switching filters kept that exact selection and labelled
it outside the current view. Keyboard focus and page bounds held. Only
startup requested the ranking. All four listeners closed, 195 JavaScript
tests and 90 compiled Chromium layout cases passed. The candidate SHA-256
was `4b5126279ebe664807740545f091cf6cf217c9d2acd085b63878d2e6ed3949e4`.

### Preparing a first draft in one transaction · 3 December 2026

With a fictional database failure during the stage update, the previous
app left a saved draft on a job still marked Shortlisted. At 1,280 and 412
pixels over 120,000 jobs, the candidate rolled back the draft and preserved
the stage. Retrying after the failure was removed saved both together.
The candidate also refused a first draft while the job was archived and
reopened an existing draft that had the older, incomplete stage. Archiving
the prepared job kept its exact draft readable. A fresh process read the
same text and stage. Only startup requested the ranking. All seven listeners
closed, 195 JavaScript tests and 90 compiled Chromium layout cases passed.
The candidate SHA-256 was
`0771a5d5d866bbc7d1b4c9702390d6ec87964d699912559f7e53afc0d940134c`.

### Prototyping stable ranked pages · 3 December 2026

A disposable SQLite prototype stored 120,000 fictional ranked IDs under a
generation and ordinal. After collecting planner statistics, covering
indexes served active, archived, availability and manual-review pages.
Each query returned exactly the independently expected 50 IDs at the
beginning, middle and end. The candidate page seek medians ranged from
0.018 to 0.023 ms. At the end, offset medians were 5.189 ms for all jobs,
2.683 ms for active jobs and 0.585 ms for archived jobs. These are local
SQLite reads measured without creating ranks or serializing job details.

Inserting the generation took 732 ms and the indexed database occupied
19,738,624 bytes. An interrupted writer left its new generation invisible.
After a committed replacement, the old reader retained its original
generation and the WAL held 20,575,312 bytes until the reader closed. The
checkpoint then reduced the WAL to zero bytes. Keep production readers
short-lived and verify that an expired cursor can reopen the selected job.
Before a rollout, measure generation construction with the actual scorer,
source handling, search, encryption and write cadence.
[SQLite snapshot isolation](https://www.sqlite.org/isolation.html) · [Covering indexes](https://www.sqlite.org/queryplanner.html#covidx) · [WAL checkpoints](https://www.sqlite.org/wal.html#ckpt)

### Paginating the actual scorer output · 3 December 2026

The optimized library at `77d5238f` ranked 120,000 fictional jobs with four
literal match scores and both eligibility buckets. Three isolated reads
returned the same 89,925 eligible and 30,075 excluded IDs in exactly the
same order. The scorer median was 1,869 ms. The combined scorer and metadata
read took 1,898 ms, and peak resident memory reached 293,300 KiB on Linux.

The disposable indexed generation reproduced every ID in each full walk.
It stored 120,000 total, 95,657 active, 24,000 archived, 427 availability,
384 active manual-review and 452 Unicode search results. The median seek
for a page of 50 IDs was 0.018–0.019 ms for the five indexed views. The
first Unicode substring page took 13.688 ms with a plain `instr` predicate.
These are ordinal and ID reads within SQLite. The page timings exclude job
hydration and HTTP serialization.

Publishing the first generation took 768 ms and occupied 57,004,032 bytes.
A rolled-back build left the first generation visible. A committed
replacement accrued 57,960,192 WAL bytes while an old reader remained
open, and a checkpoint returned the WAL to zero after that reader closed.
The production design needs short reads and a bounded indexed search path.
Qualify those with the supported encrypted Windows workspace, serialized
pages and concurrent job updates before switching the dashboard.
[SQLite snapshot isolation](https://www.sqlite.org/isolation.html) · [SQLite trigram indexing](https://www.sqlite.org/fts5.html#the_trigram_tokenizer)

### Projecting ranked rows while scanning listings · 3 December 2026

The compiled dashboard now keeps each projected row as its listing is
scored. The shared response interns repeated evidence before sorting. The
workspace and the dashboard use the same eligibility buckets and sort
comparison. Exact decoded jobs, order and workspace fields agreed at 5,000
and 90,000 fictional jobs after normalizing the time-dependent age field.

| Workload | Previous peak | Candidate peak | Previous median response | Candidate median response |
| --- | ---: | ---: | ---: | ---: |
| 5,000, plain response | 32,546 KiB | 32,430 KiB | 110 ms | 103 ms |
| 90,000, shared response | 164,494 KiB | 110,962 KiB | 2,388 ms | 2,003 ms |
| 120,000, response limit | 207,868 KiB | 128,576 KiB | 2,779 ms | 2,678 ms |

The plain-response row uses eight processes for each binary. It follows
an initial two-process run that showed higher candidate latency. The
large workloads used two processes per binary, so their times describe
these runs. Both 120,000-job responses reached the 64 MiB decoded limit.
All 32 listeners closed, 195 JavaScript tests and 90 compiled Chromium
layout cases passed. The candidate SHA-256 was
`6858143bd5552933fceed6bd0356cf61aa5e243c9650e7a44e325ee20f2e7958`.

### Matching multilingual qualification phrases · 3 December 2026

The compiled matcher now applies the same token rules to reviewed
qualifications and saved listings. Canonically equivalent Unicode text
uses the same representation while the interface shows the original
qualification wording. The fixture matched Java with parenthesized
framework wording, a French phrase separated by punctuation, and the same
accented place name in composed and decomposed forms. C++ and .NET matched
in both versions. Distinct Hindi words and a phrase split between title
and description returned zero matches.

The previous build matched one of seven reviewed qualifications in that
fixture. The candidate matched four of seven and displayed the exact four
qualifications at 1,280 and 412 pixels. All four listeners closed, 23 search
tests and 90 compiled Chromium layout cases passed. The candidate SHA-256
was `d4e6ab6f52d7cb92eb0f1442e7dc6a188374afcad44bfad0834beb1ffca58fdb`.
[Unicode normalization forms](https://www.unicode.org/reports/tr15/) · [Unicode text segmentation](https://www.unicode.org/reports/tr29/)

### Resuming a shortlist selection after ranked recovery · 3 December 2026

With 120,000 fictional jobs and 53 saved selections, the recovery view
now shows exact titles and current eligibility in pages of up to 50. At
1,280 and 412 pixels, the candidate identified an archived job and a
missing ID. Another session archived one of the three jobs on page two
after it was shown as ready. The write preserved that job's stage and
shortlisted the two remaining jobs. The selected job details refreshed
from its own record. After removing the archived and missing entries on
page one, both browsers retained the other 48 selections after reload.
Only startup and reload requested the ranking. All four listeners closed,
195 JavaScript tests and 90 compiled Chromium layout cases passed. The
candidate SHA-256 was
`0cfed3f93eb3791c12c1dc77d3b6ebbe5ad4e510b51784f380d65c15c0a85988`.

### Scanning qualification text on demand · 3 December 2026

The matcher now stops tokenizing a field once it has found every reviewed
phrase. It checks the remaining words in each candidate phrase from the
same field. Six paired passes per binary returned identical match results
across four synthetic text shapes.

| Text shape | Previous median | Candidate median |
| --- | ---: | ---: |
| All phrases appear early in a long description | 279.18 ms | 41.02 ms |
| No phrase starts in the text | 185.97 ms | 180.61 ms |
| Many possible starts lead to no match | 178.71 ms | 182.46 ms |
| Canonical Unicode equivalents appear early | 246.69 ms | 223.07 ms |

The compiled app returned identical decoded ranking results at 5,000 and
90,000 jobs, with median 90,000-job response times of 1,941 and 1,886 ms
over two processes per build. Both 120,000-job requests reached the
response limit. All 15 app listeners closed and 90 compiled Chromium
layout cases passed. The candidate SHA-256 was
`704d0364d698492893b539391d8a97bd08d706272979df0d049d35dadbb6cc6e`.

### Checking when a ranking must be rebuilt · 3 December 2026

In a disposable copy of the workspace schema, editing a title, description,
remote observation or source binding advanced the order revision. Archive
changes, entering or leaving the availability filter and changes to queue
membership advanced the filter revision. An application stage change, an
availability timestamp change or a new reason on an already flagged job can
be hydrated from the current row. An edit to the candidate's name kept
the tested campaign fingerprint, and an eligible location edit changed it.

An archive change committed while a previous SQLite reader built its
view. The publishing transaction rejected the stale revisions and retained
the preceding generation. A fresh build could publish. The writer's own
commit left its `data_version` value unchanged, while a different connection
observed the commit. This supports storing explicit workspace revisions
for publication across workers. Six paired runs of 5,000 title edits took
median 310 and 295 ms on this fixture, with overlapping timings. Prioritize
the write and read lifecycle checks on the encrypted Windows workspace.
[SQLite data version](https://www.sqlite.org/pragma.html#pragma_data_version) · [SQLite isolation](https://sqlite.org/isolation.html)

### Repairing a saved form-inspection pointer · 3 December 2026

A session containing the literal JSON value `null` kept the form review
queue disabled in the previous compiled app. On reopening 120,000 fictional
jobs, the updated app cleared that value and restored the two saved queue
entries at 1,280 and 412 pixels. Skipping the first job and reloading kept the
exact second job and left the queue controls usable. The browser contacted
only the local app and sent zero inspection start or status requests.

Three JavaScript cases cover malformed values, resuming a valid queued
inspection for its exact role and preserving a newer pointer after an older
task lookup fails. All 198 JavaScript cases passed. The compiled browser
receipt used asset SHA-256
`73392d87e92385e46e6a5059ffbbac76411475198ab651666fbc757309ad2fce`.

### Browsing durable ranked pages · 3 December 2026

The compiled app now offers **Browse ranked pages** when a workspace exceeds
the full snapshot limit. It orders jobs with the existing scorer and tie-breaks,
keeps only the derived positions and search text in the workspace database,
and opens details separately by the selected ID. Each page shows up to 50 jobs.
It supports all jobs, active, archived, availability review, manual review and
case-insensitive search with canonical Unicode composition.

The loopback run walked 10,447 pages across 50,000, 90,000 and 120,000 fictional
jobs. Every ID matched the applicable filter of the existing scorer's complete
order, including mixed scores, exact ties and the excluded bucket. The first
120,000-job build and page took 2.62 seconds in this run. The median for cached
pages was 1.12–1.72 ms across the six views. The sparse availability and review
views spent 342 and 300 ms on their first pages, including exact counts. The
largest response was 4,379 compressed bytes and 12,528 decoded bytes across the
120,000-job views. The rank table and its index occupied 27,459,584 bytes.
The API walk retried six transient `workspace_busy` responses. Treat these
single-machine timings as measurements of this fixture.

Schema 65 upgraded to 66 on all three original workspace copies. A subsequent
archive write expired the cursor and reused the same order. A description
change produced a distinct generation, and a fresh process read that exact
order. The migration and rollback test left the previous generation intact
after a refused or interrupted publication. A second test verified that a
personal name or application stage edit preserves the current cursor and that
a reviewed qualification change requires a new order. At 1,280 and 412 pixels,
the actual compiled browser restarted an expired page, announced the change,
retained focus on the pagination control and kept the selected job available.
All 11 owned processes and listeners closed. The Linux suite passed 1,534 Rust
tests, 198 JavaScript cases and 90 compiled layout cases. The benchmark asset
SHA-256 was `27cf6e68935b10d5bf94df8f49b0ad690022d8d13d7078b856e1b61d56ee214f`.

The regular ranked workspace still uses the shared snapshot. The fallback
pages support browsing and exact selection. Fit order, observation-only
filtering and bulk actions still need their own paged checks before replacing
the regular view. At `caa6e3cc`, the native Windows ranking worker passed the
120,000-job encrypted fixture. It counted 48,000 assessment candidates and
24,001 archived tracker rows. It refused stale view and order cursors and
reopened the stored publication. The independent control completed during
the 2.40-second cold read. Both owned app listeners closed. Process
interruption and sustained cross-worker writes remain separate cases.
[SQLite query planning](https://www.sqlite.org/queryplanner.html) · [SQLite transaction behavior](https://www.sqlite.org/lang_transaction.html) · [W3C status messages](https://www.w3.org/WAI/WCAG21/Understanding/status-messages)
[Windows ranking qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47211498979/job/144629810155)

### Keeping one observation cutoff across pages · 3 December 2026

The compiled ranked fallback can filter for listings that may need rechecking.
It captures the cutoff on the first page and reuses it when opening either
the next page or the first page again. Refresh takes a fresh cutoff. The
same filter also includes closed and unverified observations. A malformed
timestamp remains undated even if it starts with digits.

On a 120,000-job fixture at 1,280 and 412 pixels, a listing crossed the
72-hour boundary while the list was open. The next page and the return to
page one kept the original 59 matching listings. Refresh showed 60 in the
same ranked generation. The Previous control held keyboard focus and every
ranked page request returned HTTP 200. All three owned listeners closed.
The compiled asset SHA-256 was
`7f82df3045b1b428710abcab59869de02f053b6357143e3f089fe216ce3fe329`.
[Stable query inputs across cursor requests](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/paginate-search-results) · [Pagination contract](https://google.aip.dev/158)

### Selecting jobs across ranked pages · 3 December 2026

Ranked rows now offer shortlist selection for active discovered jobs. The
visible selection action collects only the current page. Individual controls
can change the saved selection without affecting other pages. The existing
shortlist review checks batches of 50 IDs and the write rechecks each job
inside its transaction.

At 1,280 and 412 pixels, a 120,000-job fixture selected 50 jobs on the first
ranked page and three on the next. After the second review page opened,
another workspace connection archived one selected job and marked one
Prepared. The single write shortlisted the remaining eligible job and
preserved both changed records. After reload, the same original 50 IDs
remained selected. The visible selection action retained keyboard focus.
All three owned listeners closed. Linux passed 1,535 Rust tests in 43
sections, 198 JavaScript cases and 90 compiled viewport cases. The final
browser asset SHA-256 was
`7af56211c860b676e3ca0540e0738e8a5e117b8fb70ff1dfd662e517126617f2`.
[Batch results](https://google.aip.dev/234) · [SQLite transaction behavior](https://www.sqlite.org/lang_transaction.html)

### Keeping a full shortlist selection after reload

The regular and ranked job lists share the 10,000-role selection limit.
In the earlier compiled app, selecting the visible page with 9,999 saved
selections added two roles and removed the saved selection from the tab.
The candidate fills the last available slot and reports the limit. Removing
one selected role makes room for another.

The 10,120-job fixture at 1,280 and 412 pixels verified that all 10,000
expected IDs survive reload after keyboard selection and replacement. An
attempt to exceed the limit retains focus and reports how to make room.
Four owned app listeners closed. The browser made no external, shortlist,
or model-start requests. A separate 20,000-row reconciliation check preserved
the selected IDs and order in three workloads. The empty selection visited
zero rows and a selection fully accounted for in the first 100 rows stopped
after those rows. A missing or archived role still required a full scan.
Linux passed 1,563 Rust tests, 218 JavaScript cases and 358 compiled layout
and browser zoom checks at `ed4c5b91`. The app exited cleanly after all
three keyboard divider checks. The executable SHA-256 was
`258991b26958fdeb6b08d9548644ea3f0711c795266ed519e419c86629f82db8`.
[Tab storage and reload](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage) · [Status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages)

### Keeping a newer email composer open · 3 December 2026

In a 120,000-job fixture, the earlier compiled app reopened a pending email
for job A after the candidate opened the composer for job B. Its manual
composer also used the saved library names from startup after an attachment
was renamed and another was removed.

At 1,280 and 412 pixels, the updated app opened job B with the current PDF
name and excluded the removed document. A deliberately delayed, successful
response for job A left the newer composer and the saved task intact. An
explicit return to job A resumed that exact task and copied the fictional
suggestion into the message only when the user chose it. The browser made
one ranked request at startup and zero mail preparation or delivery
requests. All four listeners closed. Linux passed 1,535 Rust tests in 43
sections, 198 JavaScript cases and 90 compiled viewport cases. The evidence
asset SHA-256 was
`f6bb7947dd67d155f95406982346e76b62f8652f73aa0ddcdef9a71550822243`.

### Queueing form reviews from ranked pages · 3 December 2026

The ranked fallback uses the same saved form review queue as the selected
application. Each ranked row checks its current stage, archive flag and
availability before offering the queue action. The existing queue checks
the exact saved IDs again before allowing inspection.

At 1,280 and 412 pixels, a 120,000-job fixture queued two roles from
different ranked pages. The selected application's button reflected the
same queue, and both widths retained the exact queue after reload. When
another workspace connection archived the first job, inspection stayed
disabled. Removing the second job from its ranked row kept keyboard focus
and left only the archived job queued. Each browser made five scoped queue
reads and zero inspection starts. All three owned listeners closed.

Linux passed 1,535 Rust tests in 43 sections, 198 JavaScript cases and 90
compiled viewport cases. The evidence asset SHA-256 was
`95d70dcc251ed1eb1952433b8378d03b5ea4519fed4f429ce2cf46d7db0f0560`.

### Retrying a linked PDF review · 3 December 2026

An interrupted PDF review lookup now has a retry on the attachment that
owns it. The review selector stays unavailable until a current result
provides a choice. Retry returns keyboard focus to the attachment checkbox.

At 1,280 and 412 pixels, a 120,000-job fixture held the first PDF response,
unchecked that PDF, and interrupted the second lookup. Retrying recovered
only the second PDF's fictional finding. Delivering the older response had
no effect. The first PDF then reopened with its own finding and an unchecked
acknowledgement while the second retained its acknowledgement. The browser
made zero mail preparation or delivery requests. All four listeners closed.
All 198 JavaScript cases and 90 compiled viewport cases passed. The
browser asset SHA-256 was
`b3ee49a5b322acc126f68f3dd2d52a563260c34ae9e9c258c716edac8d84fd46`.

### Reproducing the compiled 120,000-job checks · 3 December 2026

`tools/qualify_ranked_workspace.py --executable <path>` prepares a new
fictional database under the ignored `target` directory and checks it
through the compiled app's loopback interface. The opt-in Windows CI step
uses the application owner's normal encrypted workspace path. It checks
strict-order ties, exact active and archived totals, the selected archived
job, unrelated profile edits, separation from a workspace control request,
and the durable publication after a process restart.

The Linux dry run passed on 120,000 jobs and closed both owned listeners.
It recorded 1,559 ms for the first build and page, 1.68 ms for the next page,
and 77.60 ms to read the first saved page after restarting. The first page
occupied 1,137 compressed bytes and 17,442 decoded bytes in that fixture.
Changing archive membership reused the order, changing the campaign rebuilt
it, and an older cursor was refused in both cases.

All five hosted jobs passed in the opt-in Windows run for `a6f21e2d`. The
native qualifier recorded 1,671 ms for the first page, 115 ms for the next,
3,535 ms to rebuild after a campaign change, and 213 ms to reopen the
published rank. These are elapsed loopback request times, including worker
handoff. The stored workspace occupied 183,218,176 bytes. An independent
workspace request completed during the cold read. Archive and campaign
changes refused older cursors, and the archived job remained available by
exact ID. Both app processes exited cleanly and closed their listeners.
This uses a temporary native encrypted workspace. The ordinary installed
standard-account smoke is a separate workload.
[Compiled qualifier](../../tools/qualify_ranked_workspace.py) · [Native CI run](https://github.com/strmt7/smart-job-seeker/actions/runs/47107377507/job/144256670992)

### Opening saved jobs after a cold ranking failure · 3 December 2026

The compiled app opens scoped recovery when the initial ranked read fails or
returns incomplete data. A late failure cannot replace a newer snapshot.
During a later refresh, a temporary read failure leaves the existing ranked
view available. The response-size limit still opens the paged recovery view.

An A/B test over 5,000 fictional jobs injected HTTP 503 into the first
ranked read. The earlier compiled app reopened the document library, while
the job picker stayed unavailable. The updated app opened the exact saved
job at 1,280 and 412 pixels. A single retry returned the complete ranking
and retained that selection. The narrow browser also recovered from an
HTTP 200 response with incomplete ranking data. All five listeners closed.
The 198 JavaScript cases, 1,535 Rust tests in 43 sections and 90 compiled
viewport cases passed. The evidence asset SHA-256 was
`4f4240f3963163ca3299f20c0ed7674cc0de5648a6ff016a08d8b717e518fddd`.
[HTTP service-unavailable semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.6.4)

### Sorting ranked pages with saved assessment reviews · 3 December 2026

The regular view and ranked fallback now share the saved-assessment reader
and sort rules. The fallback asks the user to narrow results above 2,000
jobs. It reads the matching ranked IDs through one view, reads assessments
in groups of at most 20, and verifies the ranked cursor before showing the
order. Paging within the sorted results keeps the same eligibility groups
and stable ties. An expired view restores the regular ranked order.

At 1,280 and 412 pixels, a 120,000-job fixture compared every ID in two
106-job orders over three pages. It used fictional saved-assessment replies
including ties, a full-range review, excluded jobs and incomplete evidence.
Archiving a job while a reply was held discarded that sort and reopened the
105-job view. Restoring the default order kept focus on the sort control.
Each width made 18 bounded assessment reads and zero assessment starts.
All three owned listeners closed. The 198 JavaScript cases and 90 compiled
viewport cases passed. The browser asset SHA-256 was
`ae04df8d7be6247744a04e9b3b9d2e55fb794f790e9d8fd851e93ad52dd824bc`.

### Keeping a saved assessment sort on one revision · 3 December 2026

A sort now requests a revision on its first saved-assessment read. Each
bounded batch verifies the same effective instructions, active facts,
rank order, membership and saved-assessment revision in one read
transaction. A saved assessment and its revision commit together. The
sort verifies the revision again before displaying results and when
opening another sorted page. Clients that request only the summaries
retain their original response. Existing workspaces start at revision
zero until the next assessment save.

At 1,280 and 412 pixels, a 120,000-job browser fixture matched the same
two 106-job sort orders across three pages. It used the real compiled
revision route and supplied fictional saved assessment summaries. After
the first batch had been read, a concurrent archive change and a separate
edit to the review instructions both invalidated their pending sorts.
The ranked display returned to the current 105-job view. Each width read
14 batches of up to 20 summaries and six empty revision checks, with zero
assessment starts. All three listeners closed. Linux passed 1,536 Rust
tests in 43 sections, 198 JavaScript cases and 90 compiled viewport cases.
The evidence asset SHA-256 was
`ab746883c97181aa9b2120b27b8b39b4c569e422f26574825f21b9f405ffd061`.
[SQLite isolation](https://www.sqlite.org/isolation.html)

### Keeping replacement approvals current · 3 December 2026

The form preview now gives one control ownership of the current-answer read
and its approval. Clearing approvals or selecting another field retires an
in-flight read. Editing the answer clears its old approval. An explicit new
review can approve the edited answer. The fill path retains its existing
answer and live-page checks.

The older compiled app restored a cleared Given name review after its
delayed reply arrived. At both 1,280 and 412 pixels, the new app kept the
review cleared and the Clear button focused. It also kept Family name on
screen when an older Given name reply arrived, then cleared approval after
editing Family name and allowed an explicit new approval. Each width read
four fictional current-value snapshots and made zero fill, draft or
attachment requests. All four listeners closed. The 198 JavaScript cases
and 90 compiled viewport cases passed. The browser evidence asset SHA-256
was `219ff6d5fcc48f1b0101aa676476c4c2e15146bcb2e160b42eaef36609f746e9`.
[W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

### Reflowing the workspace during browser zoom · 3 December 2026

One ordinary Windows CI run recorded workspace overflow at 400 percent
zoom. At 320 CSS pixels the previous jobs column still extended to pixel
406. The width change had arrived while the desktop split attributes
were still present. A dedicated check reproduced the same condition on
Linux by retaining the older track width while reading layout before the
browser could run resize handlers.

The CSS now stacks both workspace panes and hides their divider at the
narrow breakpoint even if the desktop width remains set until the next
frame. The existing browser test checks this condition without waiting
for JavaScript. The earlier compiled app failed it. The updated Linux
app passed all 90 geometry and 358 browser-zoom cases, with zero
horizontal overflows or script errors. The evidence asset SHA-256 was
`a0e7853310dae4c008661ca26d0d2fd7ad6b946eeca174ed988902e3a06b029a`.
[Windows observation](https://github.com/strmt7/smart-job-seeker/actions/runs/47107341527/artifacts/15721527678) · [W3C reflow at 400 percent](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html)

### Retrying a linked PDF review in a form · 3 December 2026

The form and email preparation use a shared control for linked PDF
reviews. Selection clears the previous review and acknowledgement.
Retry returns focus to the document picker in a form or the attachment
checkbox in an email. While the form's attachment request is pending,
changing the PDF cannot start a second request from that field.

The earlier compiled form showed an interruption with no direct retry.
At 1,280 and 412 pixels, the new form retried the letter's lookup, kept
the selected letter review when an older résumé reply arrived, then
displayed the résumé's own review with a new acknowledgement. Both
verified the Windows-adjusted résumé filename and required acknowledgement
before the fictional letter request. Each width read four review responses
and made one intercepted attachment request with the exact selected PDF,
filename, session, field and review ID. Emptying the selection kept Attach
disabled when the earlier request finished. All four listeners closed.
All 198 JavaScript cases and 90 compiled viewport cases passed. The
browser evidence asset SHA-256 was
`b2aa419223b0e0dd86dcf90adf0e30d5077ae13b06ae5e35df2b0963ba74652c`.

A separate compiled form check held a Resume review response through a
local rescan that exposed only the Cover letter field. At both widths the
retired response left the new review empty. Selecting the PDF on the new
field read the matching review and left acknowledgement unchecked. All
three listeners closed. The form start and navigation replies were
fictional loopback data.

### Reusing saved assessment context · 3 December 2026

A saved-assessment batch reads the reviewed candidate facts and full
instructions once. It computes the common fact-coverage counts when the
first current assessment needs them. Each job still supplies its own
description, role identity, remote observation and sampled text. The
saved digest and coverage use that same listing read. Both individual
and batch reads use a consistent SQLite snapshot.

The compatibility case recomputed the existing digest with a multilingual
listing, a requisition ID, a remote flag and instructions longer than the
bounded excerpt. It matched the saved fingerprint, original coverage
counts and complete instructions. The real revision route and the two
fictional 106-job fit orders still passed on the 120,000-job fixture at
1,280 and 412 pixels. Both widths discarded an order after a concurrent
archive change or review instruction edit. Linux passed 95 focused tests
and 1,537 workspace tests in 43 sections. The compiled evidence asset
SHA-256 was
`ceb68e3955572bcebfbf45c3cfa6dd592532c01f1b37df875f81373449954e16`.

### Reopening ranked pages without another oversized read · 3 December 2026

When the full response reaches its limit, opening Browse ranked pages
remembers that view for this browser tab. Reload opens the first bounded
page and recovers the selected role by exact ID. The profile, facts and
documents load separately. Collapsing the results closes the preference.
An explicit full read clears the preference when the complete view opens.

At 1,280 and 412 pixels, a 120,000-job fixture issued one full request on
the initial visit and zero on the ranked-page reload. Both widths
reopened the selected job and loaded the document library. Collapsing
the ranked pages restored the ordinary full attempt on the next reload.
The earlier app issued the full request again. A small workspace with a
simulated first size-limit response also verified a successful explicit
full retry and preserved the selected job. All five listeners closed.
All 198 JavaScript cases and 90 compiled viewport cases passed. The
browser evidence asset SHA-256 was
`041ef98a929a8f90f38d48d7918fc4f1e242a6ff10aea4420a0b4cb9c1c192a4`.

### Resizing workspace panes with the keyboard · 3 December 2026

The three split dividers can receive keyboard focus while visible.
Left and Right resize within the same bounds as pointer dragging. Home
and End move to the smallest and largest available sizes. Each divider
reports its controlled pane and current percentage. Keyboard values use
the same tab preference as a pointer resize.

The previous compiled app lacked a keyboard range for the jobs divider.
The new app passed the keyboard bounds, focus, reported size and storage
checks for the jobs, library and paired PDF/text dividers in both
compiled suites. All 90 geometry and 358 browser-zoom cases passed with
zero script errors. The evidence asset SHA-256 was
`990a482992891db109bffe70f70198778de60a45cd9f97e10e8f908ba1681311`.
[W3C window splitter pattern](https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/)

### Reviewing changed fields after a rescan · 3 December 2026

A real Chromium fixture switched between Résumé and Cover letter sections.
Both fields used the visible caption “Upload document.” The native reader
returned the correct selector, requiredness and multiple-file capability
for each section. The schema digest changed. There were zero submissions.

The earlier compiled interface reported zero label changes when two file
fields shared their caption. The updated view compares the selector and
reviewed attributes. At 1,280 and 412 pixels, the new view named the changed
field and left an older PDF review response with its retired field. A
keyboard rescan moved focus to the new heading and associated the change
summary with it. When the test moved focus to a workspace tab during a
second rescan, that tab kept focus. The compiled UI tests used fictional
navigation replies. All four listeners closed in each browser comparison.
Linux passed 1,537 workspace tests in 43 sections, 198 JavaScript cases
and 90 compiled viewport cases. The focus asset SHA-256 was
`84ddc5edbc72ff1bb72149fbb30720cfabe222aad8fa861aa0e1e8c1f927ef30`.

### Measuring the shape of a portable job tracker · 3 December 2026

A CPU-only prototype read 120,000 fictional saved jobs from SQLite in
stable ID order. It included 24,000 archived jobs and one archived title
with French and Japanese characters. An independent JSON parser checked
each ID and verified its archive flag, field set and deterministic order.
The interchange shape used versioned UTF-8 JSON with 37,275,822
decoded bytes and 7,093,976 gzip bytes. The local Python encode took
2,048 ms in this fixture. The decoded SHA-256 was
`909028e5a1fac9779c402a6e36201f74ec6dcaff34c0ffaa29edfd56f20aca37`.

The compiled tracker download in Settings → Storage returned all 120,000
roles and 24,000 archived flags at 1,280 and 412 pixels, even after the
dashboard reached its limit. Each downloaded file had the same bytes
as the prototype. Both browser tests kept focus through a simulated
response-limit error and an explicit retry. The real endpoint also
refused a separate 120,000-row workspace with enough oversized titles
to exceed the decoded limit. It returned an error before any file body.

In the shared native qualifier, the compiled Linux workspace exported
120,000 complete jobs after one more job was archived. The frozen
fixture has longer listing URLs and different IDs. Its job tracker
contained 53,786,938 decoded bytes and 2,995,359 compressed bytes. The
request completed in 672 ms. Four owned listeners closed in the
browser cohort and two in the shared qualifier. Linux passed 1,538
Rust tests in 43 sections, 198 JavaScript cases and 358 Chromium zoom
cases. The opt-in Windows executable exported the same 120,000 jobs, with
24,001 archived and identical compressed and decoded byte counts, in
724.45 ms after reopening the encrypted workspace. The independent
control finished during the cold ranked read and both listeners closed.
The export step passed. A later keyboard divider check failed in the same
run after 336 viewport cases with zero geometry failures. A later
standard run on `259d24d9` stopped at the same keyboard minimum. The
standard run on the export source passed all five jobs. The
updated qualifier waits for live viewport geometry and focus before
sending keyboard input. It passed all three dividers and 358 zoom cases
on both Linux and Windows. The updated Windows workflow passed all five
jobs. Use the workspace backup to recover the full application and
document history.
[JSON interchange format](https://www.rfc-editor.org/rfc/rfc8259.html) · [Native export run](https://github.com/strmt7/smart-job-seeker/actions/runs/47118224320) · [Windows keyboard rerun](https://github.com/strmt7/smart-job-seeker/actions/runs/47128313126)

### Comparing canonically equivalent role names · 3 December 2026

Duplicate comparison now composes Unicode in title and description
terms before tokenization. A saved French title with combining accent
marks remains eligible when a new listing uses composed letters.
The job title and employer's stored lookup fields retain their original
text.

The earlier compiled app omitted the matching French title. The updated
app proposed it in both directions with 100 percent title overlap.
The unaccented spelling stayed outside the same-title proposal. The
original 104-case cohort retained all 86 proposals with identical
records and explanations. Seven decisions reopened, and each archived
unsent email matched its original 1,165 bytes. The qualifier now checks
the exact counterpart shown from each side and compares the shared
decision fields independently. It can still read older replies that
predate the counterpart field.

The rule applies during comparison and on normal reindexing after a
listing update. Previously indexed, unchanged pairs remain available
through manual comparison. Linux passed 51 duplicate-store tests and
1,539 workspace tests in 43 sections. The compiled evidence asset
SHA-256 was
`3d416fee4ae9670b04af34aa99db337e6b576d43257d13bb55f3492f118fd978`.
[Unicode Standard Annex 15, revision 58](https://www.unicode.org/reports/tr15/tr15-58.html)

### Keeping Greenhouse requisition references out of duplicate suggestions · 3 December 2026

A public board sample covered 3,314 postings from Anthropic, Canonical,
Cloudflare, Databricks, Discord, Figma and Stripe. Every returned count
agreed with its board's reported total. The providers exposed 231
groups where distinct posting IDs shared one internal job ID. Greenhouse
documents the internal ID as the job identity and the external ID as
the posting identity. Stripe's board displayed “See Opening ID” on
757 of 758 posts, across 727 distinct internal jobs. Two separately read
postings with different roles and internal IDs used that same label.
[Greenhouse Job Board API](https://docs.greenhouse.io/job-board.html#list-jobs) · [Stripe public board](https://boards-api.greenhouse.io/v1/boards/stripe/jobs)

To reproduce the sample, sort Stripe's public posts by external ID, keep
the first post for each internal ID with that exact label and choose
36 evenly spaced records. Use the record at index
`floor(i * count / 36)` for each `i` from zero through 35. Replay their
titles and locations under one fictional employer with inert Greenhouse
listing addresses. The captured board response SHA-256 was
`e6b12bfc1c8859ff8679a96eacf4db1a1ac20e18c72d4e1de1435812c7493222`.

The earlier compiled app proposed all 630 pairs of distinct internal jobs
in that sample for manual review. The updated app proposed four through
its existing title and employer evidence. A separate fictional pair
with a genuine shared requisition still appeared. A manually saved
separate-posting decision reopened from the other listing. The original
104-case corpus retained all its proposal memberships and exact reasons.
The updated connector keeps each external posting ID and omits the
reference label as a requisition. Existing records keep their saved
state and use the clarified review explanation.

The Canonical board returned one post with a missing internal job
identifier and a role-shaped detail page. The importer continues to
keep the public posting and its original source evidence. The release
plan treats the internal ID as potential corroboration within one
publisher board.

Linux passed 1,541 workspace tests in 43 sections. All six listeners
closed across the two compiled comparisons. The compiled evidence
asset SHA-256 was
`e3b234970435138364f23a8f9f7765e2cab9f3e7872bf7f68d32cbed2390d9e6`.

A separate Unicode check verified an explicitly separated location suffix
with a decomposed accent against the composed spelling. The earlier
compiled app omitted the matching pair. The updated app proposed it in
both directions with 100 percent title overlap and named the location
suffix in its evidence. It kept the original 104-case outcomes and
passed 51 duplicate-store tests.

#### Archived correction and held-out related postings

The compiled app saved the uncorrected reference with a prior binary,
shortlisted and archived that job, then reopened it with `6d8c5dcb`.
Adding the verified `REQ-42` updated the same ID. A later `REQ-43` did
not replace it. The next restart showed the same shortlist stage, archive
revision and corrected identifier. All three listeners closed. The focused
test also compared the original description. The correction build SHA-256
was `4f67c03d611549065955424c4ba3fb4ad59958b160533d69909311248ae1cb45`.

A separate held-out comparison used five public boards. Sort posts by
external ID and discard rows with a missing internal ID for this labeled
comparison. Make one list of groups that share an internal ID. Make a
second list of identical NFC case-folded titles that have different
internal IDs. Order the first list by internal ID and the second by title.
Take up to five evenly spaced groups from each list and compare the first
eligible pair in each group. Replay titles, locations and requisition
relationships under a fictional employer per pair. Keep the provider's
internal ID out of the replay so it serves as independent ground truth.

| Board | Related pairs proposed | Distinct same-title pairs proposed |
| --- | ---: | ---: |
| Anthropic | 5 of 5 | 5 of 5 |
| Canonical | 5 of 5 | 1 of 1 |
| Cloudflare | 4 of 5 | 5 of 5 |
| Databricks | 5 of 5 | 5 of 5 |
| Stripe | 4 of 5 | 5 of 5 |
| Total | 23 of 25 | 21 of 21 |

Both missed pairs had changed titles. One also had a different location.
All proposals were pending manual review. There were zero automatic
decisions. The held-out sample deliberately contains hard same-title
negatives and cannot estimate workload across an entire board. The
receipt SHA-256 was
`b9f720cf048386c3664d2c0e15d388f034e4a987f717f801bdcc2460a3c22d44`.
The study used the `4dd74d73` build identified above and closed its listener.
[Greenhouse public job-board fields](https://docs.greenhouse.io/job-board.html#list-jobs)

#### Same listing text in two Unicode forms

The compiled `6d8c5dcb` app refused to reopen an exact saved address
after the same French title and employer came back in composed form.
The `8e570549` build accepts canonically equivalent text, adds the
reviewed requisition on the existing job and preserves its original
display text and shortlist stage after restart. A separate submission
with the accent removed still received HTTP 400. The selected Greenhouse
pay parser accepted the same Unicode equivalents only after the exact
posting ID and listing address matched. Its other-posting and
other-employer controls still failed comparison.

The new compiled SHA-256 was
`500fc898b2232a73c1c825467ff219f05a140a09aecc157db29ac1075e339f9a`.
All three listeners closed. Linux passed 1,544 workspace tests in 43
sections. The existing pinned normalization crate gained a direct
dependency from the domain crate. The resolved package count stayed
at 393 and the refreshed locked attribution passed its three tests.
[Unicode Normalization Forms](https://www.unicode.org/reports/tr15/) · [W3C string matching](https://www.w3.org/TR/charmod-norm/)

#### Requisition recovery across board refresh

The compiled workspace test first reproduced a missing `REQ-42` after
the archived job's original Greenhouse reference showed up again.
With `1658238f`, an unchanged refresh and a changed description with a
canonically equivalent title both kept the exact saved requisition.
The same archived shortlist record and refreshed description reopened
after restart. A later real identifier `REQ-43` updated the same job.
When the publisher changed the role's title and omitted the requisition,
the new observation cleared the old identifier. The separate legacy test
still removed a public post ID previously mistaken for a requisition.
Linux passed 78 workspace-crate tests and 1,545 workspace-wide tests in
43 sections. Focused Clippy passed.

#### Board-reported job identity in duplicate review

Schema 67 stores public posting IDs and underlying job IDs from
permitted Greenhouse board refreshes. The comparison uses evidence bound
to the current listing addresses on one board. If the board supplies
different internal IDs, the reviewer sees that fact alongside the title
and requisition evidence. The test for changed or missing evidence also
refused a stale decision revision, preserved the existing reviewed
choice and kept both original application routes. A schema 66 fixture
reopened with its existing saved decision and revision.

A compiled workspace replay of the five-board holdout correctly explained
all 25 shared underlying jobs and 21 distinct same-title comparisons in
both directions. The normal matcher still proposed 23 of the 25 related
pairs. The two others were opened by explicitly selecting their exact
counterpart. All 92 posting identities survived restart, along with the
46 shortlist and archive flags applied to one side of each pair. The
replay input SHA-256 was
`306cc5aeb64e7618643cdfe4757c7273a78be902d98c78562faba8797fceea4a`.
The compiled workspace probe SHA-256 was
`587babcb594ca0cae3aaebd29a5dfde91111ccd4f0cfdc313cd816f62b73c687`.

The headless application repeated all 104 original fictional cases with
the same proposals and reasons. Seven decisions reopened. Its own
1,165-byte unsent draft was identical before and after restart. The
application SHA-256 was
`7950efebc4eb54fa66df3983b555a4db6efa6df33f35e1068453cc9b05ebbad7`.
Linux passed 1,547 workspace-wide tests in 43 sections and focused Clippy.
[Greenhouse public posting and job fields](https://docs.greenhouse.io/job-board.html#list-jobs)

#### Finding other postings for the same board job

Duplicate review now offers unreviewed same-board postings for explicit
comparison. The saved workspace reads one page at a time through the
schema 68 board and job index. The app binds the requested counterpart
to the current board evidence before opening the pair. Existing pending
or reviewed pairs stay in their ordinary review flow.

At 1,280 and 412 pixels, a compiled browser rehearsal walked the same
17 related postings over two pages, refused a posting whose evidence
was removed before selection, and opened the exact other address on the
next attempt. The saved decision, archive revision and shortlist stage
survived cold reopen. All six listeners closed. The build SHA-256 was
`1caa973c51eb3f620ac476e659fbb7b5b78bb9a5982dc2bcc2f1e898c33129ed`.

The compiled five-board replay found both previously missed pairs under
other postings. The 23 earlier related proposals and 21 distinct
same-title proposals kept their membership. The 21 distinct comparisons
produced zero extra suggestions. All 92 posting identities survived
restart. The original 104-case headless comparison also matched all
prior decisions and reasons. The holdout probe SHA-256 was
`a1cd92d664324d5949908f125448744e4d970d95c4ff2706851eddb3b54f1fc5`.

A separate 120,000-job fixture with board evidence on every post returned
all 53 mates of the selected job in four bounded pages. The SQLite
explanation used the composite board and underlying-job index. Twenty
loopback reads had a 1.16 ms median, 7.24 ms maximum and a largest JSON
response of 2,902 bytes. A job without a related record returned zero.
Both listeners closed. These timings describe one synthetic Linux
workspace. The `c5f6d6ea` source passed 1,548 workspace tests in 43
sections, 198 JavaScript cases and 358 Chromium zoom checks.

#### Refreshing a manually saved Greenhouse listing in place

The legacy import inserted another record when a user had already saved
the exact hosted Greenhouse post. The tested `e4d227f4` change compares the
board token and public posting ID against the hosted listing address and
checks the existing role wording. It updates that existing record and
persists the publisher binding in the same transaction. The first
observation preserves previously saved notes. A deliberately rejected
board receipt rolled back both the binding and the observation.

A compiled check saved and archived a fictional shortlisted listing in
the schema 68 app, then refreshed it through the schema 69 workspace. A
later observation moved the same post to the European Greenhouse host.
The app kept one saved job, retained the earlier address as an alias and
refused a board response whose address pointed to a different post. After
reopen it returned the exact 397-byte original unsent email. Both app
listeners closed. The rehearsal app SHA-256 was
`7dcdfaf6a193e298a8b7f89d6844571098b9585ffb528c4d86543acca8d9cc2c`.
It used the same import behavior before a formatting-only cleanup. Linux
passed 1,549 workspace tests and reran the focused regression after cleanup.
[Greenhouse posting identifiers](https://docs.greenhouse.io/job-board.html#list-jobs) · [Google JobPosting identifier guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)

#### Keeping attribution on a tracked application link

The paired import first reproduced a second row when the only difference
between the saved address and the board address was `gh_src`. On
`a196bce8`, a unique tracked address kept the same saved job and its
original application route. A query with separate meaning continued to
identify a separate record. Two tracked copies of the same official
post made the match unresolved. Both previously saved histories survived
and the board refresh reported the unresolved post without creating a
third copy.

The compiled schema 69 check reopened the exact tracked application and
its 397-byte unsent draft after the publisher moved the posting. The old
tracked and untracked addresses both remained resolvable. The app
SHA-256 was
`740c449acca76f6e3319209e33bd5fa90e9ad443b1656b72bf1ee7f4349e7219`.
Linux passed 1,550 workspace tests in 43 sections and focused Clippy.

The 120,005-row synthetic SQLite comparison used three URL-index seeks
and selected only the exact path, its query values and its fragments.
The ID-prefix plan examined the large manually saved cohort. Across 15
warm queries, the indexed median was 27.82 µs and the ID-prefix plan
median was 23.29 ms. The application still compares the parsed address
after candidate retrieval. This measurement is for the SQLite lookup.
[Greenhouse tracking links, updated 30 November 2026](https://support.greenhouse.io/hc/en-us/articles/216904366-Tracking-links-overview)

#### Recovering a pending automatic estimate from ranked pages

The compiled previous app left a saved automatic assessment uncollected
when `/api/state` exceeded its workspace limit. The `c73c0892` recovery
uses the saved task reference. It retries an interrupted result read,
keeps the task while it is running and clears the pointer after a result
is collected. Ranked recovery waits for a complete ranked view before
starting new automatic assessments. The existing eligibility test also
covers a switch to ranked recovery while checking the next task.

At 1,280 and 412 pixels, a 120,000-job browser rehearsal recovered an
earlier task after an interrupted response and recovered a second task
from a stored intent after reload. Each width read four status replies,
made one full ranked request total and started zero model tasks. Four
owned listeners closed. The compiled SHA-256 was
`1737d94a4200e79db3631dd9caa247cf7b0f9c2d88bb155cfa0284873cfa0a99`.
All 198 JavaScript cases and 90 compiled Chromium geometry cases passed.

#### Resuming a previously saved fit batch from ranked pages

In the previous build, the first pending assessment was collected but
the batch could not continue. Two full-ranked requests ran during startup
and the Resume control was hidden. At `9e3d947a`, startup establishes the
workspace mode once and collects only the in-flight task. The saved batch
and its Resume and Stop controls remain available while browsing ranked
pages. Resuming checks the exact saved jobs before starting each remaining
assessment. It skips archived, closed, unverifiable or missing listings.

In both the 1,280 and 412 pixel compiled tests, the paused progress
reopened at one out of three after reload. Each browser made one full
request total, then checked two exact IDs, skipped the archived job and
sent one intercepted fictional assessment request for the remaining job.
The saved batch cleared at completion. The native model made zero starts.
All four listeners closed. The build SHA-256 was
`29dc7b9d6cea08411584d439a61cd0a6ce44eca4afed2db5d74ed6dbfa6fdc80`.
All 198 JavaScript cases, 358 Chromium zoom checks and three keyboard
dividers passed. Both hosted Windows runs passed all five jobs.
[Standard Windows qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47137845963) · [Combined Windows qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47137876476)

#### Combined Windows ranked workspace and standard-account installation

At `9e3d947a`, one hosted run verified both the 120,000-job encrypted
workspace and the default CPU bundle under a fresh standard account. The
ranked worker rejected stale views and order, reopened the archived role,
and served an independent control during a cold page read. The tracker
included 24,001 archived roles and took 739.49 ms. It returned 2,995,359
compressed bytes and 53,786,938 decoded bytes. Both ranking listeners closed.

The installed app verified the shortcut, repair, LibreOffice conversion,
90 bundled-browser viewport cases, and uninstall. It restored 14 encrypted
workspace files totaling 36,074,120 bytes and recovered five PDFs and the
exact 14,346,385-byte unsent draft, including after missing-key recovery.
All three installed-workspace listeners closed and the disposable account
and profile were removed. The same executable passed the separate 358-case
real-zoom run. Its SHA-256 was
`46de166585e3d2f0e29f0b1fb2f1f4bfee5271af38cfc683f9c6848ff36810b8`.
[Combined hosted build job](https://github.com/strmt7/smart-job-seeker/actions/runs/47137876476/job/144364891869)

#### Keeping a recovered assessment with its saved job

At `5ff2537c`, manual, automatic and batch assessment controls send both the
task ID and the saved job ID. The owner checks the job before handing out a
result or accepting a stop or discard request. Completed replay retains the
job ID even when the response is a failure. A stale browser reference clears
its own saved task pointer and leaves the assessment with its original job.
A stopped batch holds its controls while a discard request is outstanding.

The compiled owner-loop test held a fictional runtime in preflight, refused
status, cancellation and discard for the wrong job, and then verified the
correct result path and normal shutdown. The completed-task regression
verified binding before collection and during replay. At 1,280 and 412 pixels,
the 120,000-job browser checks sent the exact job ID on each recovered status
request. They repeated the automatic and batch journeys, including reload and
the archived job skip. These browser runs intercepted fictional responses.
Each group closed all four owned listeners. Linux passed 1,552 Rust tests in
43 sections, 198 JavaScript cases and 90 compiled Chromium geometry cases.
The optimized asset SHA-256 was
`bcc4aa8813c2ba04980943cd8a03c2949be67a9318b221ad9e2a397937bc606f`.
[Operation identity guidance](https://google.aip.dev/151)

#### Portable tracker after a closed workspace restore

The expanded backup qualifier checks both a shortlisted archived role with
a saved application packet and an active role with a French and Japanese
title, a requisition and an exact listing link. It checks every field, the
version and the ID order, then reads the export again after the original
workspace is moved offline. The compiled Linux SQLite run verified that both
exports decoded to the same bytes. It also reopened 13 workspace files,
five PDFs and the exact 14,346,385-byte unsent draft and verified all nine
packet members. Both listeners closed. The decoded tracker SHA-256 was
`0c0949c752eeb9a0c8efb115f6ab07c9dab7d8f34b786cda1de6e95af60b65ed`.
The normal Windows backup step and installed qualification use this same
runner. The Windows build at `91e6c750` matched the same tracker digest
after restoring 14 encrypted workspace files totaling 36,049,544 bytes.
It reopened all five PDFs and the exact unsent draft. All three listeners
closed and all five hosted jobs passed.

At `fb05f0c5`, the installed standard-account CPU bundle returned the same
tracker digest before and after restoring 14 encrypted workspace files.
It verified the default shortcut, repair, the exact 14,346,385-byte draft,
five PDFs, 90 bundled viewport cases, uninstall and account cleanup. All
three installed-workspace listeners closed. All five jobs passed, including
the separate 358-case real-zoom check on the same executable.
[Compiled backup qualifier](../../tools/qualify_workspace_backup.py) · [Windows backup check](https://github.com/strmt7/smart-job-seeker/actions/runs/47143130319/job/144383779789) · [Installed tracker qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47144698275/job/144389410962) · [UTF-8 JSON interchange](https://www.rfc-editor.org/rfc/rfc8259.html#section-8.1)

#### Advancing a recovered form review queue once

When a queued inspection accepted a start and the response was lost, the
earlier owner reported the task and job without its queue origin. The old
browser reopened the exact review and still showed both queued jobs. The
owner at `00a40c85` returns whether the inspection came from the queue.
The browser retains that value in the recovered task pointer and advances
the queue when the exact job's review opens and still matches the first job.
A manual inspection or a changed queue head leaves the order intact.

At 1,280 and 412 pixels, a compiled 120,000-job fixture advanced to the
second role after one intercepted start response was lost. Each width
sent one start, one status read, one exact review-context read and one
full-ranked request. The browser used fictional responses and started zero
native models. All four listeners in the paired comparison closed. The
compiled owner test separately verified the `queued` flag for queued and
manual preflight. Linux passed 1,552 Rust tests, 199 JavaScript cases and
90 compiled Chromium geometry cases. The optimized binary SHA-256 was
`fcbd2f070c1fc5bb75843132bb7a793ae8c130bad7ea78f9603d99ebb674cedd`.
[Background operation response guidance](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/202)

#### Keeping a confirmed shortlist after losing its response

In the 120,000-job fixture, one of two selected jobs was archived after
the shortlist review opened. The real write shortlisted the first job and
reported the second as archived. The browser then lost the response. The
earlier build still showed both selected jobs after reload.

At `e9e70900`, the browser checked only the attempted IDs. It removed the
job confirmed shortlisted and retained the archived selection. This worked
at 1,280 and 412 pixels after one write per width, including after reload.
The saved stages and archived flag matched the database. A separate
JavaScript case confirmed that a reordered read cannot clear the selection
and that a loss in a later batch rechecks only those IDs. All four listeners
in the paired comparison closed. The build SHA-256 was
`5fb4159bdf26cc819b17bec458c5f4bd30f49e91dabb416d7d3329161cadfa33`.
[Safe retry and method semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

#### Resuming an exact document batch from ranked pages

At `6011e63f`, an explicit resume can collect a saved drafting task while
the full job view exceeds its response limit. The browser sends the job ID
and document kind with each status request. It checks each remaining exact
role before creating a request. The start route rechecks the archive state
for a batch and the owner refuses a stale job or document kind before
collecting a result.

The compiled 120,000-job comparison hid the Resume control in the earlier
build. At 1,280 and 412 pixels, the new build reopened the saved batch after
reload, collected the outstanding CV, skipped one archived and one missing
role, and sent one intercepted fictional start for the last eligible job.
Each width made one full request in total and checked three exact saved jobs
and three scoped status calls. A smaller 412-pixel fixture moved the original
assessment and draft controls back to their normal toolbar after an explicit
successful full read. These checks started zero models. Six owned listeners
closed across the two comparisons.

Linux passed 1,554 Rust tests, 203 JavaScript cases and 358 Chromium zoom
checks. The optimized binary SHA-256 was
`c580968ac76a4c095b195ff556c3f9cf8d972a0a111baad5322109b867d82411`.
[Draft status contract](../../apps/web_app/src/draft_review.rs) · [Exact eligibility read](../../apps/web_app/src/workspace_read.rs)

#### Reopening a previous version workspace

The CPU migration qualifier seeded the original workspace with the executable
from `c5f6d6ea`, copied it while closed, and opened its restored copy with
`c474f3ef`. SQLite reported schema 68 before and schema 69 after. The compiled
app reopened 13 workspace files totaling 35,819,900 bytes including the saved
profile, five PDFs and the exact 14,346,385-byte unsent draft. It verified all
nine packet members. The versioned tracker decoded to identical bytes and
both listeners closed. The predecessor binary SHA-256 was
`1caa973c51eb3f620ac476e659fbb7b5b78bb9a5982dc2bcc2f1e898c33129ed`.
The current binary SHA-256 was
`13b96c7d3a50bfbdb0bd32ce3885586f4d8266c1dae2c6a58f3c58d7fe98430c`.

The combined native workflow uses the same predecessor commit for SQLCipher
and DPAPI. The installed upgrade step builds both package versions,
checks the standard account's shortcut and program inventory, and uses the
retained predecessor to create the fictional workspace before restore.
[Restore qualifier](../../tools/qualify_workspace_backup.py) · [Windows migration and compiled upgrade](https://github.com/strmt7/smart-job-seeker/actions/runs/47156983148)

The compiled Windows migration passed at `376728e6`. It restored 14 encrypted
files totaling 36,037,256 bytes, reopened all five PDFs and the exact
14,346,385-byte unsent draft, and verified nine packet members. The tracker
retained the same decoded SHA-256 as the Linux migration. It also reopened the
draft after replacing the missing key. All three listeners closed. The separate
upgrade check stopped during packaging because the archived source tree had
no `target` directory for the private C++ runtime staging. The workflow at
`b9d290e7` creates that directory for the retained revision. The current
packager starts its own staging when given an external build directory. The
clean-source packing fixture verifies both the exact original build bytes and
the retained receipt across a concurrent rebuild.
[Native migration receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47156983148/job/144433629078) · [Clean-source package fixture](../../apps/web_app/scripts/test-package-windows.py)

The December 3 standard-account upgrade at `e7dc41d5` passed all five CI
jobs. Its minimal package used system PATH tools. The retained predecessor
and candidate bundle SHA-256 values were
`caeb22e5feb2dc5ddc0c1e634c468eb0f66ae0c642963545601641a76e8dfa0f` and
`d7b21431428feca947d402d694ab6c1093ed9b09a50aae38ea5549f129ebfe7a`.
The upgraded package verified the default install and shortcut under a
standard account. It reopened 14 SQLCipher and DPAPI workspace files
totaling 36,037,256 bytes, five PDFs, nine packet members, and the original
14,346,385-byte unsent draft. The decoded tracker SHA-256 remained
`0c0949c752eeb9a0c8efb115f6ab07c9dab7d8f34b786cda1de6e95af60b65ed`.
Missing-key recovery verified blocked access before restoring the key and
reopening the draft. All three listeners closed, the application uninstalled,
and the disposable account and profile were removed.
[Completed standard-account upgrade](https://github.com/strmt7/smart-job-seeker/actions/runs/47172253783/job/144488494140)

#### Keeping a selected listing current across tabs

Two Chromium tabs opened the same fictional 120,000-job workspace. The
first tab's observation view kept 59 jobs while paging in both directions
across the 72-hour boundary. The fixture then saved a closed observation in
SQLite. The second tab opened the changed listing. When the first tab asked
for the next page, the stale cursor restarted at the first page with 60 jobs
and the same rank publication. The older build still showed the selected
listing as open and displayed application preparation.

At `ebaaf7b6`, both 1,280- and 412-pixel browsers reread the exact selected
job after the stale cursor. The selected detail showed the closure, removed
preparation, and kept focus on Next. The qualification held a separate
selected-job response while the user chose another role. Delivering it left
the new role selected. All four listeners closed and all 203 JavaScript
cases passed. The optimized binary SHA-256 was
`6f788ff8593e7c13ffbd4e20c488ec5548ad9f190fe9476094cbf399a7233b1c`.
[Stable ranked views](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/paginate-search-results) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

#### Retaining the newest archive revision of the selected job

At `1252d0d0`, the ranked view uses one scoped refresh function for manual
actions and page updates. A later render, selection or read supersedes a
pending request. An archive receipt can update the current job only when
its archive revision is newer, and the update preserves the displayed
review context.

The compiled Linux fixture held the response for a real manual-review
refresh while the user archived the selected job. It then held a restore
receipt for revision 2 while another request archived the same job at
revision 3. The baseline showed Archive after both late responses. At
1,280 and 412 pixels, the candidate kept Restore and retained the manual
review flag. The saved job stayed archived at revision 3. The fixture
made no full dashboard read or external request, and all four app
listeners closed. A separate browser unit check confirmed that a failed
earlier read could not replace a later successful status.
[Browser regression](../../apps/web_app/tests/ranked-page-retry-ui.test.js) · [Resource freshness guidance](https://google.aip.dev/154)

#### Reusing the packaged PDF tools during setup

At `49c81698`, automatic PDF setup verifies the app's managed and packaged
interpreters before considering a download. It returns the exact verified
path and retains the terminal response for retry. The repair checkbox
requests a fresh copy. A custom interpreter still creates a separate
environment. Runtime setup uses the same verification, and the Windows PDF
worker can check the package when the managed interpreter lacks its modules.

The compiled Linux comparison placed a wrapper for a local Python 3.13
environment containing the pinned PDF packages beside each executable.
The earlier build reported that its automatic installer required Windows
even with the local interpreter present. The new build verified and returned
the package path twice through task replay. It preferred a working managed
interpreter, reused the package when the managed probe failed, and preserved
the managed pointer when explicit repair reached the platform limit. Both
listeners closed. The optimized binary SHA-256 was
`116638af482c92d304196c9675ecb34413810252daa121701fa887aa73f144e4`.
The native qualifier at `744891fc` verified the exact packaged interpreter
through the setup task as a fresh standard user. It converted a DOCX to a
one-page PDF, found the expected text and rendered the page with the installed
tools. The tool setup receipt confirmed the bundled path. The default shortcut,
90 installed viewport cases, repair, SQLCipher and DPAPI restore, exact tracker
export, missing-key recovery, uninstall and account and profile cleanup passed.
The restored workspace had 14 files and 36,074,120 bytes, five PDFs and the
original 14,346,385-byte unsent draft. All three listeners closed. The separate
compiled layout check passed 358 cases with real browser zoom. All five CI jobs
passed. The CPU bundle SHA-256 was
`1d5d3cd24347a05d54d75e3f85f1103fcb1a61ab119347faec5029585b64f222`.
[Setup guide](../RUNTIME_SETUP.md#pdf-setup-and-repair) · [Installed qualifier](../../tools/qualify_workspace_backup.py) · [Native Windows receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47163524020/job/144457233532) · [Python embeddable distribution](https://docs.python.org/3.13/using/windows.html#the-embeddable-package)

The compiled settings check at `f3075c34` lost the first setup-status
response. At both 1,280 and 412 pixels, a keyboard retry collected the same
native setup ID. The worker verified the exact package-local interpreter.
A second interrupted response affected the optional tool diagnostic, while
the confirmed setup path remained visible. The previous build replaced its
confirmation with that diagnostic failure. Each width started one setup.
There were no external browser requests, all three listeners closed, and
all 207 JavaScript and 358 real-zoom cases passed. The optimized candidate
SHA-256 was
`f82dfbbbf023d5800ceaba045631e297debc87ce1b6186f7af4c4bc0e2ef5b79`.
[Settings recovery checks](../../apps/web_app/tests/pdf-setup-recovery-ui.test.js) · [Long-running operation guidance](https://google.aip.dev/151)

#### Replaying the read-only PDF check

The earlier settings view could lose the task ID if the **Check PDF tools**
start response was interrupted. The next click encountered an uncollected
check. The process also discarded a completed check as soon as one status
request received it. The PDF probe now exposes its pending ID and replays its
latest terminal versions for the same ID. The settings controller collects
the existing check before attempting to start another.

At 1,280 and 412 pixels, a compiled Chromium check used the pinned Python
environment and interrupted the successful start response and the first
terminal response. Each width issued one accepted start. Retry displayed the
same Python, pypdf, PDFium and Pillow versions from the local worker. The
browser made no setup or external requests. All three listeners closed.
All 208 JavaScript and 358 real-zoom cases passed. The optimized candidate
SHA-256 was
`77ec9698abc9de1f73b24926a57a580b66c6d8d3b7b59399897065de19781ef1`.
[Read-only task owner](../../apps/web_app/src/pdf_probe_task.rs) · [Settings fixture](../../apps/web_app/tests/pdf-setup-recovery-ui.test.js)

The probe also participates in application shutdown. A controlled Linux
interpreter kept the actual probe running when the workspace closed. The
previous app exited while that child was still running. The fixture then
stopped its own child. With the new app, Linux reported that the exact child
had already exited when the workspace shut down. Both application processes
and listeners closed normally, with app exit observed in about 165 ms for
each build in this fixture. The optimized candidate SHA-256 was
`560d6ed849cb645cff9a3dbfdbd123b6634b58abe751720d89deb917c210f100`.
[Rust child process lifetime](https://doc.rust-lang.org/std/process/struct.Child.html) · [Windows Job lifecycle](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)

#### Keeping new form inspections on active roles

The compiled baseline offered a new inspection for a publisher-reported
application address on an archived role. At `09584e8b`, the archived card
retains its source link, status check and application records. At 1,280 and
412 pixels the browser withheld the new inspection control and the compiled
endpoint refused all three starts for that role. The cases covered a manual
inspection, the publisher-specific route and the review queue. Restoring the
role returned the inspection control. The fixture started zero browsers for
application inspection and all four workspace listeners closed. The optimized
binary SHA-256 was
`b244d821c1d41cbf897ba7dcbd3e29f9b37de588493fa0abf3fb892fe30d9635`.

The separate native form fixture reopened the same review after an archive
change. The role and session stayed available, and prepared profile data and
PDF choices were withheld. Restoring visibility reopened the exact previous
context.
[Form review owner](../../apps/web_app/src/form_review_context.rs) · [Archive and availability checks](../../crates/waypoint_workspace/src/shortlisting.rs)

#### Keeping a recovered review with its inspection and navigation

An active review for a saved job could previously consume a pending
inspection for the same job from a different task. That also advanced the
queue. The active-session response now includes the inspection that opened
it and the navigation that last replaced its page. The browser matches the
exact task and role before clearing either saved pointer. A superseded
session-status response cannot replace a newer review in the browser.

At 1,280 and 412 pixels, a compiled comparison held both task pointers when
the fictional active session reported different task IDs for the same job.
A matching response after reload advanced once and cleared the matching
pointers. A further reload kept the second role first. The prior build
cleared both pointers and advanced on the mismatched response. The scripted
fixtures started zero models and all four owned listeners closed. The
optimized binary SHA-256 was
`4bcec8e9cf06ca69be6bff99b08fda4f0acb0827c9d13e53b51204596f5d2a88`.
[Form lifecycle owner](../../apps/web_app/src/form_inspection_routes.rs) · [Recovery checks](../../apps/web_app/tests/form-navigation-recovery-ui.test.js)

#### Advancing the queue after the saved review opens

The previous compiled app advanced the queue on a matching active-session
response while the review was still closed in the browser. The tab now
checks which session or task the app owns before polling pending work.
The scoped review context returns both task IDs. The browser mounts the
page for the exact task and clears its saved pointer only after the preview
opens. Closing an unopened review clears that session's pointers and keeps
the queued role. A response superseded by a newer review cannot mount an
earlier page or advance its queue entry.

At `7b80604a`, the compiled browser fixture delayed the real ranked response
for a 120,000-job workspace and supplied controlled inspection and navigation
receipts. At 1,280 and 412 pixels, a failed scoped context read and switching
workspace sections left both queued roles in order. The retry opened the
same review and advanced the queue once. A manual field remained editable
and retained its test value when the ranked response arrived. Each width
made one ranked request and two scoped context reads. Four owned workspace
listeners closed. The fixture started no model and made no external requests.
Two separate native Chromium cases qualified the scoped task bindings,
phone-field recovery and reinspection of a wizard step.
[Scoped review context](../../apps/web_app/src/form_review_context.rs) · [Asynchronous request and status pattern](https://learn.microsoft.com/en-us/azure/architecture/patterns/asynchronous-request-reply)

#### Keeping a confirmed ranked page through a transient read failure

A failed next-page request previously removed the confirmed ranked rows
and disabled the action that could retry the same cursor. The browser now
keeps the previous page only for the same filter while no cursor or local
write has invalidated it. A known stale cursor restarts at the first page.
If that read also fails, the browser withholds the previous rows and leaves
the refresh action available.

At 120,000 jobs, the previous executable removed all 50 rows after an injected
503. At 1,280 and 412 pixels, the new executable kept the same ordered 50
rows, status and focused Next action through a 503 and an incomplete reply.
Retry sent the same cursor and showed the expected 10 rows. After a separate
session archived one matching listing, an invalidated cursor and an injected
first-page failure withheld the old rows. Refresh returned the confirmed
59-job view. All four listeners closed. All 204 JavaScript tests and 358
compiled real-zoom cases passed. The optimized binary SHA-256 was
`c9f13bc9a5f2d87ed800043de55df50ff99483aec42c0926cbc905dc8c2f21e4`.
[Retry regression](../../apps/web_app/tests/ranked-page-retry-ui.test.js) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) · [Status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

#### Starting an assessment from selected ranked jobs

The ranked view now exposes **Assess selected with local AI** for the same
saved job selection it uses for shortlisting. The explicit action starts or
continues a sequential batch of up to 100 jobs. Before each new assessment the
runner rereads the exact saved job and skips archived, closed, unverified or
missing roles. The normal full view and ranked view share the task owner,
status and stop action. An interrupted assignment can be resumed from either.

At 120,000 jobs, the previous executable hid the action. At 1,280 and 412
pixels the revised app selected three roles in reverse display order and made
no calls to start an assessment before the action. A separate request archived
the second selection. After keyboard activation, each width checked all
three exact IDs in selection order, skipped the archived job, and followed two
fictional worker responses one at a time. The selection remained available,
the completed task pointer cleared, and no additional full rank read occurred.
All four listeners closed. The optimized binary SHA-256 was
`c8b8f4487dbd603991cb0d0ad303d8a015043392955881531da7ecc79f91bae5`.
[Selection, limits and recovery checks](../../apps/web_app/tests/fit-selected-limit-ui.test.js)

#### Clearing selections across ranked pages

The ranked view now offers **Clear job selection** next to **Select visible
jobs**. Clearing updates the saved selection and disables batch actions that
require a selected job. It leaves the ranked page and its navigation in place.

At 120,000 jobs, the compiled browser selected 50 jobs on the first page
and one on the second. Both widths cleared all 51 from the second page by
keyboard without another ranked request. Focus stayed on the clear action.
Reload reopened the ranked view with zero selections and the assessment
control disabled. The previous build had no clear action. All four
listeners closed and all 208 JavaScript tests passed. The optimized binary
SHA-256 was
`6d49a002cb50e8ec2d84e79288e54aa6b6c7e4f20278dfe0ad4c5d4f5f76b7a8`.
[Selection and ranked paging regression](../../apps/web_app/tests/ranked-page-retry-ui.test.js)

#### Reviewing a selection of search results by keyboard

At `d3d44b71`, selecting a link in either web-search panel updates every
rendered checkbox for that URL. In **Review selected listings**, removing
an item moves focus to the next removal or back to the review summary after
the final removal. A background save retains the current removal focus.

The paired compiled Chromium fixture opened the same two fictional links in
quick-search and batch results. At 1,280 and 412 pixels the updated build
kept both copies consistent, recorded the same four ordered selection
changes against the loopback storage fixture and reopened with zero selected
links. The previous build lost focus and left the other panel unchecked on
selection. All three app listeners closed. There were zero external or
listing inspection requests. The optimized executable SHA-256 was
`3d727755e2a177d5d277cf5f648a329a4ec8d42afb6b2da8294d65155fb47dc0`.
[Selection regression](../../apps/web_app/tests/selected-candidate-review-ui.test.js)

#### Recovering PDF setup with downloads blocked

The native standard-account check at `2155cacc` passed all five CI jobs. A
program-scoped Windows Firewall rule blocked HTTPS for an isolated copy of
the installed executable. The copy started without managed PDF tools or a
bundled interpreter. Setup reported an actionable download failure, replayed
its terminal receipt, and left no staged files or runtime pointer. After
restart the same program verified the restored packaged Python, with the
rule still active, and replayed the exact interpreter path.

Both offline fixture listeners and all three workspace restore listeners
closed. The installer verified the default shortcut, repaired the package,
reopened 14 SQLCipher and DPAPI files totaling 36,049,544 bytes, and preserved
the five PDFs, nine packet members, exact 14,346,385-byte unsent draft and
tracker bytes. Uninstall and cleanup removed the temporary firewall rule,
account and profile. The minimal package SHA-256 was
`1b3d024054954bcd4c24c3cbc6cf0ba8eeed61549f06bb879b0af3c137f34d39`.
[Windows offline setup receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47184565554/job/144532836553) · [Offline qualifier](../../tools/qualify_offline_pdf_setup.py)

#### Running automatic estimates from ranked pages

At `fed65d21`, the ranked view can use the saved automatic assessment setting.
After the profile and qualifications load, **Start estimates for ranked jobs**
reads the fixed active candidate view. Each request returns up to 50
candidates. The browser checks saved estimates for up to 20 candidates at a
time and collects each started task by its exact job and task IDs. Stopping
lets the active estimate finish. Reopening the ranked view requires a fresh
start for new work. An assessment already owned by that tab can still be
recovered.

Three simulated controller tests walked 20,000, 36,000 and 48,000 ordered
candidates in the 50,000-, 90,000- and 120,000-job fixtures. They verified
the requested start order, skipped a role that became inactive and retained
the selected job. Separate tests exercised a changed cursor, a stop during
the pending check, an incomplete status batch and recovery from an owned
start intent before reading the next page.

The optimized Chromium app exercised the real ranked candidate endpoint on
121 fictional roles at 1,280 and 412 pixels. Each run made one initial full
view request and entered the ranked fallback. The controller issued no
candidate requests before opt-in, stopped after collecting the first
simulated estimate, then resumed and checked all 121 candidates in three
pages. It collected three exact simulated tasks and skipped one inactive
start per width. The selected role remained the same and the saved task
pointer cleared after collection. All three app listeners closed and no
requests reached an external site or the model worker.

The full Linux workspace passed 1,562 Rust tests with 332 ignored. All 214
JavaScript tests and 358 compiled Chromium layout and zoom cases passed.
The optimized executable SHA-256 was
`cd9a9557e8649774656eeeb176275c817c2aa7d32b4b742c05fb621d45a298fd`.
[Controller commit](https://github.com/strmt7/smart-job-seeker/commit/fed65d21e76fe8e8d021d50e9b11646dc01842c3) · [Controller regression](../../apps/web_app/tests/ranked-automatic-fit-ui.test.js)

#### Keeping ranked fit sorts current during a profile edit

The ranked view reads the candidate pages and saved assessment summaries
separately. An instructions-only edit can change the assessment revision
while the ordinary ranked publication stays current. The earlier build
checked the assessment revision before the final rank request. A change in
that interval left the completed sort visible with its earlier inputs.

At `2e2fae06`, the final rank read precedes the assessment revision check.
If the inputs changed, the app restores the ordinary ranked page and asks
the user to sort again. Sorted-page navigation also rechecks the local
generation after the saved revision response. The existing full dashboard
continues to verify its assessment revision before applying a sort.

Compiled Chromium compared both versions at 1,280 and 412 pixels. The
loopback app saved new instructions after the last nonempty assessment
batch and before the final rank read. The tests covered 111 and 2,000
roles, with six and 100 assessment batches respectively. Both versions
made one final assessment revision check per sort. The earlier build
received HTTP 200 before the profile edit and displayed a completed sort.
The updated build received HTTP 409 after the edit, restored the confirmed
ranked order and retained the selected role. All 11 app listeners closed.
There were zero model starts and zero external requests. All 214 JavaScript
tests and 358 compiled Chromium layout and zoom cases passed. The optimized
executable SHA-256 was
`bfdffa596b0975f8a5b8957fd4db43af1097b305f53fb2a80931fef04136d11e`.
[Sort fix](https://github.com/strmt7/smart-job-seeker/commit/2e2fae06a0b6df9a403add3f655af6eed43e4181) · [Browser regression](../../apps/web_app/tests/ranked-page-retry-ui.test.js) · [SQLite isolation](https://sqlite.org/isolation.html) · [Playwright responses](https://playwright.dev/docs/api/class-route#route-fetch)

#### Completing selected listing inspections from ranked pages

At `5f2b52bc`, the browser queue uses its ordered tab checkpoint to continue
when the full workspace view reaches its size limit. After accepting a saved
listing, it records the job ID before starting the optional application
check. An incomplete terminal receipt leaves the task ID available for
another status read. Retrying the receipt does not start a new task.

The paired Chromium tests resumed the same three fictional items at 1,280
and 412 pixels. The previous build saved the first listing, made a second
full view request and paused with that exact application check pending.
The updated build completed all three inspections and the two application
checks after one initial full view request. Both saved roles reopened by
their exact IDs with the original listing URLs. The uncertain result
produced a manual review message without a saved role or application check.
All eight app listeners closed. There were zero real browser inspection
starts and zero external requests.

The Linux workspace passed 1,562 Rust tests, all 215 JavaScript tests and
all 358 compiled Chromium layout and zoom cases. The focused tests exercised
100 sequential inspections in the normal dashboard, transitioning to
ranked recovery during the first accepted save, a lost start response and
collecting the same application check after an incomplete receipt. The
optimized executable SHA-256 was
`fc871fb16e5caddbc518cd0ad3fb4cb8679ecf8d74b2b100d48c98e91aed1f7b`.
[Queue change](https://github.com/strmt7/smart-job-seeker/commit/5f2b52bc34e29ef7e86efc492e69f49e6154d3b4) · [Queue regression](../../apps/web_app/tests/web-candidate-queue-ui.test.js) · [Browser tab storage](https://html.spec.whatwg.org/multipage/webstorage.html#the-sessionstorage-getter)

#### Refreshing saved jobs after an inspection batch

At `007e4574`, the browser preserves each accepted listing and inspection
checkpoint, then refreshes the full dashboard once at the end of the run
if saved jobs or application-page evidence changed. Stops and recoverable
pauses also refresh accepted saves. If every listing needs manual review
and no saved evidence changes, the batch skips the refresh. A dashboard
failure after completion preserves the exact saved-job open actions.

Two compiled Linux executables started with 90,000 jobs. Fictional
inspection responses accepted three saved listings and marked one result
for manual review. Three fictional application-page checks used the exact
saved IDs. At 1,280 and 412 pixels the candidate opened the expected saved
role with one dashboard request after startup. The baseline made seven
requests totaling 14,951,209 response-body bytes. The candidate read
2,135,975 and 2,135,977 bytes at the respective widths. The workspace save
and dashboard reads were real loopback operations. Four listeners closed,
and the fixture made zero external requests. The focused queue checks also
passed a 100-item batch, a stop, an interrupted status, all-manual outcomes
and a failed final refresh.
[Queue tests](../../apps/web_app/tests/web-candidate-queue-ui.test.js) · [Measuring request payloads](https://developer.chrome.com/docs/lighthouse/performance/total-byte-weight)

#### Opening the job named by an inspection result

At `ebc8cc79`, each accepted save adds an **Open saved job** button to the
inspection result. The button uses the exact saved ID, shares the manual
entry action and focuses the job details heading after opening. An uncertain
result keeps its review message and offers no saved-job action.

The compiled Chromium fixture replayed the three-item queue at 1,280 and
412 pixels. It held the original job response while the user opened the
second saved job by keyboard and verified focus on its heading. The second
job remained selected when the delayed response arrived. Each width
requested two exact scoped roles and made one initial full dashboard
request. The manual save also opened the exact job in the regular dashboard
at both widths. All 12 app listeners closed. Zero real inspection tasks or
external requests were started.

The Linux workspace passed 1,562 Rust tests, all 215 JavaScript tests and
all 358 compiled Chromium layout and zoom cases. The optimized executable SHA-256 was
`763c8d7931a7fbcda1271f0e015ca81bd0209a54e882b528454ebd6c31e65a9d`.
[Open saved job commit](https://github.com/strmt7/smart-job-seeker/commit/ebc8cc795c7f1a0c0af8465d68987b3d70c571c6) · [Queue and open action regression](../../apps/web_app/tests/web-candidate-queue-ui.test.js) · [W3C button guidance](https://www.w3.org/WAI/ARIA/apg/patterns/button/)

#### Retaining a single listing inspection result

At `259d9578`, collecting a terminal listing inspection preserves the save
even if the full dashboard cannot refresh. Ranked mode presents the saved
result directly. A transient dashboard error appears alongside the saved
result. The tab retires the exact task it finished or discarded, leaving a
newer task pointer available. Review-only results share the same messages
in single and batch views.

In paired Chromium fixtures, the previous build surfaced a dashboard
error during recovery even though the loopback workspace could read the
saved listing. The updated build returned the saved result on both the
1,280- and 412-pixel ranked views after one initial dashboard request.
The normal dashboard fixture retained the confirmed save and displayed the
transient refresh error separately. The review-only case reported the
uncertain outcome and its excerpt caveat after one initial dashboard
request. It saved no role. All 16 app listeners closed. The fixtures made
zero external requests and zero real inspection starts.

The focused regressions retained the exact task on an incomplete receipt
and preserved a newer task pointer when discarding an older result. The
Linux workspace passed 1,562 Rust tests, all 218 JavaScript tests and all
358 compiled Chromium layout and zoom cases.
The optimized executable SHA-256 was
`dcc240f949b93516a6be781851f65928e487f36d3f92e6dcbccbbaee5ad12f61`.
[Single inspection commit](https://github.com/strmt7/smart-job-seeker/commit/259d9578bb4f3fcb6424da99252320508f9a6ad9) · [Inspection receipt tests](../../apps/web_app/tests/nonjob-single-inspection-ui.test.js) · [Task reference tests](../../apps/web_app/tests/listing-recovery-message-ui.test.js)

#### Opening an individual search result after saving it

At `e1d75d58`, **Inspect and add** offers an **Open saved job** action after
the app returns a confirmed save. It uses the exact saved ID and names the
inspected role when the search title differs. The uncertain result keeps
its review message and excerpt caveat.

The paired compiled Chromium check exercised the same two fictional search
results at 1,280 and 412 pixels. Each updated view made one initial full
dashboard request and one scoped read for the confirmed job. Keyboard use
opened that job and focused its details heading. The review-only result
offered no saved-job action. All eight app listeners closed. There were
zero real inspection starts and zero external requests.

The Linux workspace passed 1,562 Rust tests, all 218 JavaScript tests and
all 358 compiled Chromium layout and zoom cases. The optimized executable
SHA-256 was
`3002c41c955f8cb2d37b7a0f32699f74cc542c730ac47607c4bf5e7656c1bad5`.
[Individual job open commit](https://github.com/strmt7/smart-job-seeker/commit/e1d75d5888c7ac4538c863b9c3bbb14d07ec7114) · [Search result regression](../../apps/web_app/tests/web-candidate-inspection-status-ui.test.js)

## Standard-account upgrade and fresh CPU installation

4 December 2026 · `d26d7835`. All five hosted Windows jobs passed. The two
installation steps used separate disposable standard-account profiles and
the same optimized application with SHA-256
`93c97f1e84b300244dee9d3d25881267fe7e41e3206dec1e36bf0aef54f7d329`.

| Installed fixture | Upgrade from preceding minimal package | Fresh package with CPU tools |
| --- | --- | --- |
| Bundle SHA-256 | `c8e885148117f1d2a1314a4b3ef45a7963fc36612a272b4c3d13385d5d5b4007` | `492d4849cfb873b23d96cc7ea31ac763db9ee45084d649166fc4a440b8213659` |
| Closed encrypted workspace | 14 files, 36,037,256 bytes | 14 files, 36,110,984 bytes |
| Recovery manifest SHA-256 | `0bf5d6c21a60761f315fa6afa6c4efa0dd694504850c0399d962a68af9a2d7fe` | `28fe2f22194bab3d7a70be65d91d222c2d1ca9e3403cd33780d3ffcc2474096d` |
| Packet and profile | 5 PDFs, 9 verified packet members, exact unsent draft and tracker | 5 PDFs, 9 verified packet members, exact unsent draft and tracker |
| Installed checks | Default shortcut and upgrade | Default shortcut, repair, 90 viewport cases, bundled Chromium and PDF setup |
| Cleanup | Uninstall, 3 listeners closed, disposable account and profile removed | Uninstall, 3 listeners closed, disposable account and profile removed |

The upgraded predecessor bundle was
`b3721a47b49e4f9e4b4f1142851398d494e9226b1eaf583f14e39b56fc71c7e1`.
Both runs reopened the 14,346,385-byte unsent draft and returned the same
tracker digest. A missing key blocked reads and writes until restored. The
fresh package rendered the converted PDF, verified the conversion source,
passed normal and layout text extraction, and replayed the page preview.
It also preserved both reviewed template originals and replayed the DOCX
and PDF edit results. The converted bytes were unchanged after restore.
[Hosted upgrade and installed results](https://github.com/strmt7/smart-job-seeker/actions/runs/47298011272/job/144922268584)

At `0e7fa97e` all five hosted Windows jobs passed. The previous installation
and upgrade both used complete CPU bundles under a standard account. The
workflow retained the predecessor Chromium and LibreOffice files before
removing that installation and checked their exact hashes. The optimized
upgrade executable had SHA-256
`6111dc73d201551881f9ad31b888ce4f02b154694a95ad80321ae50f48ee16a6`.
It verified the default shortcut, passed 90 installed viewport cases,
rendered the converted PDF, and checked both extraction modes, terminal
preview replay and reviewed DOCX and PDF edits. That path reopened 14
SQLCipher and DPAPI files totaling 36,037,256 bytes.

The separate fresh CPU run on the same executable used an administrator
profile. It passed repair, 90 installed viewport cases and the reviewed PDF
export regression using the installed Python and Office, and reopened the
same converted PDF bytes after restore. Its encrypted workspace contained
14 files totaling 36,110,984 bytes. Both paths verified five PDFs, nine
packet members, the exact 14,346,385-byte unsent draft and identical decoded
tracker bytes. Each exercised missing-key recovery, closed three app
listeners and uninstalled. The standard-account upgrade also removed its
disposable account and profile.
[Complete CPU upgrade and installed export](https://github.com/strmt7/smart-job-seeker/actions/runs/47306812591/job/144951822967)

At `1b5b97a8`, a separate hosted run passed all five jobs with the exact
CPU package under a fresh standard account. The fixture reversed the
publication rename after repair to reproduce the recoverable directory
state. The packaged `-RestoreFrom` command reopened the original program,
verified the Chromium and Office hashes, and preserved the default shortcut
and staged replacement. The recovered app passed 90 installed viewport cases
and reopened 14 SQLCipher and DPAPI files totaling 36,110,984 bytes. It
verified five PDFs, nine packet members, the original 14,346,385-byte unsent
draft and unchanged tracker. Missing-key recovery, three listener closures,
uninstall, profile cleanup and account cleanup passed. The same optimized
binary passed 358 separate layout and zoom checks.
[Standard-account interrupted repair](https://github.com/strmt7/smart-job-seeker/actions/runs/47318048677/job/144990068300)

## Standard-account upgrade to schema 73

4 December 2026 · `85cac3c5`. The Windows build and package job passed.
It built the predecessor at `801c9ef4`, which uses schema 72, and upgraded
its complete CPU bundle under a disposable standard account. A separate
fresh CPU bundle under an administrator profile passed the installed
LibreOffice and PDF tooling fixture. That fixture reopened the encrypted
workspace and collected the exact reviewed PDF receipt after restart.

| Check | Upgrade from schema 72 | Fresh bundle with installed tools |
| --- | --- | --- |
| Package SHA-256 | `8a994151e9b782812c18f933aa37d9cefa457a072f6b15634d157cc9b02be288` | `ce444a1c7e042306c756b04ed93cf2ade9bc4773d533d311268b2f9a6cc06229` |
| Closed SQLCipher and DPAPI workspace | 14 files, 36,057,736 bytes | 14 files, 36,119,176 bytes |
| Restore manifest SHA-256 | `30984273782548ec959a6eb72405b3d5673c86a4c1402d340e617cc4eae57863` | `4b350fbacec5469177419e1811e4eaf50213988b9cae4521be5b2fb35c715dfe` |
| Workspace evidence | 5 PDFs, 9 packet members, exact unsent draft and tracker | 5 PDFs, 9 packet members, exact unsent draft and tracker |
| Installed checks | Default shortcut and upgrade, 90 viewport cases, predecessor tool hashes | Repair, 90 viewport cases and the reviewed export fixture |
| Cleanup | Uninstall, 3 listeners closed, disposable profile and account removed | Uninstall and 3 listeners closed |

Both paths ran the executable with SHA-256
`67d039927ec34bb0e9d6aa2fc30c5750cce25e8c9a8bc4bea9a894233cad8985`.
The upgraded predecessor package had SHA-256
`573ae31d9afbc587bcb4f11dd9f07ccfd6ea3c0141ba1e2bb2198e403b86decd`.
Both workspaces reopened the 14,346,385-byte unsent draft and returned
identical decoded tracker bytes. A missing key blocked reads and writes
without changing the database, and restoring the key recovered the draft.
The Windows workspace suite passed 1,707 tests with 468 opt-in tests
ignored. A separate run of the optimized app passed 358 layout and zoom checks.

In the first workflow attempt, four jobs passed and the separate browser
job stopped at a fictional local WebSocket fixture that did not connect.
That job reported 144 passed and one failed. A previous standard run at the
same commit passed all five jobs. The retry ran only the failed browser
job. It passed the WebSocket fixture and all 145 selected browser cases.
The original workflow then concluded successfully with all five jobs passed.
[Installed and migration job](https://github.com/strmt7/smart-job-seeker/actions/runs/47325549962/job/145015679848) · [First browser result](https://github.com/strmt7/smart-job-seeker/actions/runs/47325549962/job/145015679928) · [Browser retry](https://github.com/strmt7/smart-job-seeker/actions/runs/47325549962/job/145048764017) · [Same-source standard run](https://github.com/strmt7/smart-job-seeker/actions/runs/47325490531)

## Reopening the 120,000-role tracker after the PDF archive change

4 December 2026 · `5bf5200f`. The optimized Linux app ran the compiled
120,000-role workspace qualifier after the assessment input and PDF archive
changes. The current ranking retained the archived role, refused stale
view, sort and assessment cursors and reopened its current order across a
process restart. Automatic assessment eligibility returned 48,000 saved roles.

The cold ranked page took 1,299.63 ms, the next page 1.36 ms and the
reopened page 78.46 ms. An independent storage request completed during the
cold read. The tracker returned 120,000 rows, including 24,001 archived roles.
Its 53,786,938 decoded bytes were independently checked and both workspace
listeners closed. The fixture started no model.
[Compiled qualification driver](../../tools/qualify_ranked_workspace.py)

## Current Windows build and encrypted restore

4 December 2026 · `af8f0fa5`. All five standard Windows CI jobs passed.
The workspace passed 1,708 Rust tests, with 468 ignored, and three separate
control tests also passed. The browser job passed 145 cases with four
filtered out. The optimized Windows executable passed 358 rendered layout
and zoom checks.

The restore fixture relocated 14 encrypted workspace files totaling
36,065,928 bytes. The app verified five PDFs, nine packet members and the
exact 14,346,385-byte unsent draft. The candidate profile and decoded
tracker reopened, and the tracker digest matched the original. With the
original key absent, reads and writes were blocked while the database
remained unchanged. Restoring the key reopened the draft. The original,
relocated and missing-key listeners all closed.
[Finished workflow](https://github.com/strmt7/smart-job-seeker/actions/runs/47336696636) · [Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47336696636/job/145053783308) · [Native Chromium](https://github.com/strmt7/smart-job-seeker/actions/runs/47336696636/job/145053783778)

## Windows assessment publication and workspace restore

4 December 2026 · `8b03a3aa`. All five standard Windows CI jobs passed.
The workspace passed 1,709 Rust tests with 468 ignored. The optimized app
passed 358 layout and zoom checks. The contender tests exercised both
assessment collection and review under a held SQLCipher writer reservation.
They checked the exact prior assessment bytes and revision before retry,
one revision increase after a successful save, and a read-only replay during
contention. Coverage also measured and retained a report for this source.

The same optimized executable relocated 14 encrypted workspace files totaling
36,065,928 bytes. It restored the original five PDFs, nine packet members,
candidate profile and exact 14,346,385-byte unsent draft. The decoded tracker
matched, and all three app listeners closed.
[Windows build, assessment tests and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774664/job/145074624979) · [Coverage workflow](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774568)

## Windows reviewed form and 120,000-role workspace

4 December 2026 · `f8f5658e`. The opt-in workflow ran the reviewed form
fixture and encrypted ranking fixture on the same source. All five jobs
passed. The form endpoint used a headless browser on a fictional local
form, with sealed drafts, reviewed values, a staged PDF and an application
record. It verified the screenshot and retained evidence through the normal
form handlers.

The optimized Windows app evaluated 120,000 saved roles in SQLCipher.
It retained 48,000 automatic-assessment candidates, refused stale view and
sort cursors, and kept the newly archived role. The tracker returned 24,001
archived jobs and 53,786,938 decoded bytes. The next page used the same
publication, and a fresh process reopened it. A storage control completed
while the initial rank request was pending. Cold, next and reopened page
requests took 2,348.92 ms, 225.46 ms and 316.38 ms on that runner. Both ranked
workspace listeners closed. The app also passed 358 layout and zoom checks.
[Opt-in Windows build and qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47346640349/job/145087974278)

## Windows saved-question freshness and encrypted restore

4 December 2026 · `a13641ce`. All five standard Windows jobs and Windows
coverage passed. Both Rust workspace runs passed 1,713 cases with 468
ignored. The archived question refused a prior preview after an omitted
title edit. The encrypted assessment test also returned a stale result and
preserved the saved review. Chromium passed 145 cases with four filtered out.

The optimized app passed 358 actual layout and zoom checks. It restored 14
encrypted files totaling 36,065,928 bytes, five PDFs, nine packet members
and the exact 14,346,385-byte unsent draft. The decoded tracker matched,
and the original, relocated and missing-key listeners all closed.
[Windows tests, optimized build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175547/job/145096773938) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175498)

## Retrying the job record for a published template edit

4 December 2026 · R06, R13

Two optimized Linux builds edited the same fictional job-linked DOCX
using local LibreOffice. A regular file at the application archive path
made the archive temporarily unavailable. Each build published the edited
DOCX and PDF, reported that the job record was unsaved, and kept the
original document. After the obstacle was removed, the baseline continued
to report the old failure. The candidate attached the three exact files to
one manual-review record using the original edit task ID. Repeated polls
returned the same document IDs and result. The original, edited DOCX and
PDF reopened byte-for-byte after restarting each app. The check closed all
four workspace listeners and started no model.

Chromium used the compiled Documents view at 1,280 and 412 pixels. At
both widths, the retry survived a same-tab reload while the app was open.
Keyboard activation saved the exact job record. The Documents status
reported the result and cleared the retry control. Both app listeners
closed. The compiled layout matrix passed all 358 cases, including real
browser zoom. The Rust workspace passed 1,590 tests with 332 ignored.
The JavaScript suites passed 229 checks. Focused Rust cases also verified
that changed instructions and an existing partial record preserve the
published files and retire the retry.

The candidate retains the latest collected edit in the running process.
Cross-process recovery remains open for template edit records. The
separate reviewed PDF export already has a durable receipt.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux candidate | `0c12944e84a46c9b9508ce5188e03c9f926d472ab6188b35898d96620cbacd54` |
| Paired HTTP qualification | `4ce85e3f61f341326f6d2292cfe0c49795be8fe5ee47e5ee5b7b868793acd4be` |
| Compiled browser qualification | `d387b929b7abf53e46532da30e81eea990a16800d0b18f753b5263d170215cd2` |
| Compiled layout matrix | `72237231a7f1975f99244a3b37709e3f87bff2e9c54a2fb5d1a6dbc0dddc682b` |

[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/42302dc67db961e62cd080c86040907f7aa8ffff) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47356316436) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47356316381)

## Recovering a published template edit after app restart

4 December 2026 · R06, R13

The receipt and the edited files now share the same workspace transaction.
Schema 74 adds a receipt keyed by the original edit task and linked to
the published PDF. Before the job archive finishes, the receipt retains
the reviewed changes, context digest, file IDs and material digests.
The workspace uses its configured sealer. Once the archive is confirmed
or requires review, the receipt retains the public result and drops the
retry inputs.

The optimized Linux comparison blocked the archive directory, admitted
a real LibreOffice edit, waited for the document IDs to be published
and restarted each app. The earlier executable returned
`Template edit not found` after restart. The current build discovered
the pending archive and saved one manual-review record. Its DOCX path
verified all three exact files, and its PDF-only path verified both exact
files. Both used the same published IDs and replayed the same successful
response. The candidate also upgraded the earlier workspace from schema
73 to 74 and reopened its three files byte-for-byte. Seven workspace
listeners closed across the comparison.

The compiled transaction check forced the receipt insert to fail after
the file inserts. Only the original document remained, and the same
task published both edited files after the obstacle cleared. A separate
failure interrupted the final receipt update after the archive finished.
The reopened app confirmed the existing archive and preserved its eight
files byte-for-byte. Two listeners closed. The separate closed-workspace
upgrade reopened a 13-file, 35,852,668-byte SQLite backup from schema 73
at schema 74. It verified the tracker, five PDFs, nine packet files and
the 14,346,385-byte unsent draft. Both listeners closed.

The pending receipt query used its partial index on 120,000 fictional
receipts, with the sole pending receipt at the oldest position. In SQLite
3.53.1, the medians across 100 timed reads were 3.8 microseconds with
the index and 3.7 milliseconds with the index removed. This measures the
query in isolation on the cloud host.

Two Chromium checks reopened the compiled app in fresh browser contexts
at 1,280 and 412 pixels. At both widths Documents restored the pending
control, kept the edited PDF visible, accepted an explicit keyboard retry
and reported that the job record was saved. Four workspace listeners
closed. The compiled layout matrix completed 358 cases, including real
browser zoom. The CPU checks started no model and contacted no external
site.

Rust focused cases covered an interrupted final receipt update, a changed
archived material, changed candidate instructions, an existing partial
record, the earlier schema and a duplicate receipt insert that rolls back
the new file. The Rust workspace passed 1,594 tests with 332 ignored.
All 230 JavaScript checks passed. The earlier Windows run stopped at
Clippy because one test binding was marked mutable. The candidate removes
it, and Linux Clippy passes with the existing platform-specific dead-code
warnings disabled.

The three opt-in DOCX tests passed with local LibreOffice and fictional
fixtures. The opt-in PDF glyph assertion still needs a fixture matching
`WAYPOINT_EDIT_PDF_FIXTURE`. The compiled PDF-only recovery had its own
selectable-text fixture. The isolated tool suite ran 200 cases on a
filesystem with the required free space and skipped 20 platform cases.
The exact Windows coverage job passed 1,720 tests with 468 ignored,
including the previous-schema receipt test.
The Windows build passed its 358-case layout matrix and reopened a
14-file, 36,082,312-byte encrypted workspace. It verified five PDFs, nine
packet files and the 14,346,385-byte unsent draft. The tracker matched,
and all three workspace listeners closed. The separate tooling job
timed out in a PowerShell fixture on its first attempt. All five jobs
passed in the completed rerun.

The previous-workspace Windows run opened the snapshot created by the
schema 73 executable with the schema 74 candidate. It restored 14
encrypted files totaling 36,065,928 bytes. The tracker matched, all five
PDFs and nine packet files verified, and the 14,346,385-byte unsent draft
reopened. Three workspace listeners closed. The verified manifest SHA-256
was `3144e0bcf534b681bd436e96ab9da6d94d4ecb0707dc95f447bdf207c37d489a`.
[Native cross-version restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47359419708/job/145132622854)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `6239060e7e6405be00ceacc094021954e4fa9835ec57c7f53950e15ed4ecaf01` |
| Restart comparison | `67ff2b45fce6fba78abcad04419de1fa9e8f72bd03d1225d591f04347548afb4` |
| Compiled browser recovery | `ed986829b1aa0edfba5b9910353b0f7bea5f0bfa3e119dccb07c20f2b73224b1` |
| Compiled layout matrix | `0a77de4868e759281f67d9690cec22791b578bdcb1e7e2511b3e0a99b4936073` |
| Receipt transaction recovery | `68741785005fed5affb9c3b34dd85df076ff50205bae68f053e632b36b477e59` |
| Closed-workspace schema upgrade | `27bcfc2f3b0b3fd67f781f0f6f02b3e438980fd4970b0e3cdc7cba1d789e704f` |

[Durable receipt checkpoint](https://github.com/strmt7/smart-job-seeker/commit/dcacfa2bbc07f6060fa4d0d5876ecc2a4d59daf2) · [First Windows Clippy result](https://github.com/strmt7/smart-job-seeker/actions/runs/47356316436/job/145121684084) · [SQLite transaction guarantees](https://www.sqlite.org/atomiccommit.html)

[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47359348538) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47359348709) · [Windows previous-workspace qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47359419708)

## Checking the visible glyph for a PDF replacement

4 December 2026 · R06, R13

Two fictional, pixel-identical input pages used a standard Latin font.
One of the font's explicit encoding assignments named a different glyph
from the Unicode replacement. The earlier worker accepted both edits
and extracted the same requested text. Rendering the edited pages
showed a difference on the edited line. The stream editor now checks
the glyph name assigned to each replacement ASCII letter or digit where
the font provides that evidence. It asks for manual review when the
assignment conflicts.

The optimized app reproduced the difference through its normal edit
route. The candidate kept the original and returned the manual-review
reason without publishing a PDF or job record for that case. The ordinary
edit and the edit using unaffected codes matched across builds
byte-for-byte. The comparison closed both listeners and started no
model. All five PDF Python suites passed. Four opt-in DOCX and PDF tests
passed with local tools, including the glyph check with its matching
fictional fixture. The separate restart comparison on the same binary
reopened both edited formats and saved their exact job archives.
A forced exit of a disposable Linux app process after publication also
preserved the pending receipt. The restarted app reused the saved IDs,
reopened and archived all three exact files, and completed one manual
review record. Both listeners closed.
Two overlapping collection requests for another published edit returned
the same saved result and created one archive. The earlier edit still
replayed after a second edit saved. That check closed its workspace
listener.
The exact Windows coverage job passed 1,720 tests with 468 ignored.

| Evidence | SHA-256 |
| --- | --- |
| Earlier executable | `6239060e7e6405be00ceacc094021954e4fa9835ec57c7f53950e15ed4ecaf01` |
| Candidate executable | `7f7d13c20ef42ef928170ca8343d383982480af4aa00bc1a7582bae5afbf104c` |
| Original render comparison | `80e53352d9f55b9f3db15943e7248b77c2c11473f317384993e2d9fa44b11db3` |
| Paired application results | `f77c4331fee51b07bb66a3f62ef7bc589f44969b4695aaca00b393721187c1cb` |
| Combined restart verification | `82f7be757dff9383cf623010282260471be0a907dc73dc75481b3e93fcc42f41` |
| Forced process exit and recovery | `d970e4110eb7b038186549df7727015d1da2e4c9cda37d37c31e157348f9191f` |
| Overlapping collection and later edit | `71b6f17a4a4756af38bba1176581d93ed94ec44a23a71f38cc0761d4b7bdaec0` |

[Glyph verification checkpoint](https://github.com/strmt7/smart-job-seeker/commit/349053fd92e58c41f6e616061a4414398f47706e) · [Stream editor](../../apps/web_app/src/pdf_stream_edit.py) · [PDF extraction guidance](https://pypdf.readthedocs.io/en/stable/user/extract-text.html) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47363692426) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47363692316)

All five jobs in that Windows CI run passed. The browser job passed 145
tests with four filtered out, and the optimized build passed 358 layout
cases. The same executable reopened 14 encrypted workspace files
totaling 36,082,312 bytes, five PDFs, nine packet files and the
14,346,385-byte unsent draft. The tracker matched and all three
workspace listeners closed. [Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47363692426/job/145147680223)

The administrator-run Windows bundle qualification passed all five
jobs. The installed executable restored 14 encrypted files totaling
36,135,560 bytes. It verified five saved PDFs and nine packet files and
reopened the same unsent draft. The bundled tools verified local setup,
both PDF extraction modes, source-bound conversion, and replay of the
same rendered preview. The DOCX and PDF template edit fixtures preserved
their originals and replayed the same collected outputs. The reviewed
PDF export test passed with the installed tools. The installed browser
passed 90 viewport cases. Repair and uninstall passed, and all three
workspace listeners closed.
[Installed Windows CPU bundle](https://github.com/strmt7/smart-job-seeker/actions/runs/47364720345/job/145151292767)

## Retrying several template job records

4 December 2026 · R06, R13

The compiled browser comparison preserved two published DOCX edits with
pending job records. On the earlier build, completing the newest retry
hid the action while the earlier record remained pending. At `09fbea8e`,
startup replaced an older cached pointer with the latest saved receipt.
Retrying that receipt exposed the earlier pending record in the same
tab. Chromium at 1,280 and 412 pixels saved both records with Enter twice
after focusing the action once. The second retry emptied the queue.

Each job had one manual-review attempt. Its archived original, edited
DOCX and edited PDF matched the exact library bytes. The browser used the
saved task IDs and started zero edits or models after opening the queue.
All three app listeners closed. Focused JavaScript tests also held a
pending lookup while a newer tab selection appeared and retried after
an interrupted lookup. Linux passed 1,594 Rust workspace tests with 332
ignored, 234 JavaScript tests and 358 Chromium layout and zoom checks.

| Evidence | SHA-256 |
| --- | --- |
| Earlier optimized executable | `7f7d13c20ef42ef928170ca8343d383982480af4aa00bc1a7582bae5afbf104c` |
| Current optimized executable | `6b47057bd3b29664a4fe61879975569ad4451b7d60efd10b1bc1b372ddfa662c` |
| Compiled two-record browser comparison | `97d59987dbb359c3fff09ab70f6789d704ea5581d8689748abab958a10122a86` |
| Compiled layout matrix | `3a6e0dda5dc3ae5c4e65aa4c64642b0fe6e7a6dcf8205d710e524cb5238883eb` |

[Template archive queue checkpoint](https://github.com/strmt7/smart-job-seeker/commit/09fbea8e67722a4600b9bc62ec9e831e3dae06fb) · [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html)

Windows workspace tests and coverage for that exact revision each passed
1,720 tests with 468 ignored. The optimized Windows executable passed 358
layout and zoom checks. It restored 14 encrypted workspace files, five
PDFs, nine packet files and the exact 14,346,385-byte unsent draft. The
tracker matched and all three restore listeners closed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47372901160/job/145180245653) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47372901019/job/145180321293)

The first native browser attempt passed 142 cases and timed out
during two browser starts and one navigation. Two involved unconfirmed
browser exit. The isolated Linux browser passed both affected caption and
autocomplete cases on the later draft batch checkpoint, which kept the
browser crate and those fixtures byte-identical. The Windows job retry
passed all 145 selected cases. [First Windows browser attempt](https://github.com/strmt7/smart-job-seeker/actions/runs/47372901160/job/145180245663) · [Windows browser retry](https://github.com/strmt7/smart-job-seeker/actions/runs/47372901160/job/145199848623)

## Rechecking role eligibility before batch drafting

4 December 2026 · R06, R13

A fictional saved shortlist included a role whose posting was closed, a
role whose observation changed while the browser held its eligibility
reply, and an eligible role. The baseline batch tried to start the closed
role and paused before the other two. The candidate recorded one skip
using the current scoped read. A second real admission refused the raced
role after it became unverified. The batch advanced to the eligible ID
and collected the matching fictional draft response. A direct single-role
request produced the same response across both builds.

Headless Chromium exercised the compiled app at 1,280 and 412 pixels. The
narrow run used an intercepted response-limit error to enter ranked pages.
Each width made one full read at startup and three exact eligibility reads.
The closed and raced roles used the real local API. The eligible role's
start and terminal result were simulated so qualification required no model.
All three app listeners closed. Linux passed 1,595 Rust tests with 332
ignored, 237 JavaScript tests, and 358 compiled layout and zoom checks.
The system Chromium refused the layout runner's unpacked zoom controller.
The existing isolated test browser ran the same matrix and closed cleanly.
The Rust regression verified both a
closed and an unverified posting using stored Jobicy observations. The
JavaScript regressions also verified a mismatched eligibility read and
recovery of an interrupted start.

| Evidence | SHA-256 |
| --- | --- |
| Candidate optimized executable | `fae3cad9f54b47ad033bc095d8fca12eea65044d0a227ae830dc32248cad78db` |
| Earlier browser result | `cf160f73be0a48bc14fff22780d3fb1ecbfba510e98ed81ae8b7b2b05c684614` |
| Candidate browser result | `29effeadb0401a8e12d99257de6b2013316b289ea800102f22c84cb53b44e6d2` |
| Compiled layout matrix | `63b1680743e673b7ac3c07f99267d8cb1488a91743a6ceb21a05295535cbfcb4` |

[Draft batch checkpoint](https://github.com/strmt7/smart-job-seeker/commit/c8875caaf54e3e357e3ea0de6417fa55de14f93c) · [Jobicy batch status](https://jobicy.com/jobs-rss-feed#japi-status-check) · [SQLite transaction isolation](https://www.sqlite.org/isolation.html)

Windows workspace tests and coverage each passed 1,721 tests with 468
ignored, including the new batch admission regression. The optimized
app passed all 358 layout and zoom checks. The encrypted restore reopened
the exact unsent draft and tracker with 14 workspace files, five PDFs and
nine packet files. All three restore listeners closed.
[Windows build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47376248959/job/145192000561) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47376248756/job/145191999807)

The first Windows browser attempt passed 144 cases. One fictional loopback
WebSocket fixture failed to connect. The browser crate and that fixture were
unchanged by this checkpoint. The retry passed all 145 selected cases.
[First Windows browser attempt](https://github.com/strmt7/smart-job-seeker/actions/runs/47376248959/job/145192000336) · [Windows browser retry](https://github.com/strmt7/smart-job-seeker/actions/runs/47376248959/job/145207889672)

## Keeping selected assessment refreshes scoped

4 December 2026 · R02, R13

In a 100-item browser-script fixture, the earlier regular assessment batch
made 100 full dashboard refreshes. The candidate made one after collecting
the batch and kept one assessment in flight. The paired compiled browser
case worked through the same three saved IDs and reduced full dashboard
reads during the batch from three to one. The initial workspace read stayed
at one in each build.

With 5,003 saved roles, the compressed bodies of the full dashboard
responses during the batch fell from 1,347,837 bytes to 449,466 bytes.
That measure excludes the startup read and the candidate's three scoped
eligibility responses. The paired assessment starts and results were
simulated, and both workspace listeners closed.

Two additional candidate cases changed the second posting to unverified
after the scoped read. The real admission handler skipped that exact job.
The batch collected the simulated results for the first and third jobs in
order. The 1,280-pixel regular view refreshed once after the batch. The
412-pixel ranked view made zero full reads during the batch after an
intercepted startup limit response. No model started, and each of the four
owned app and browser sessions closed. Linux passed 1,596 Rust tests with
332 ignored, 237 JavaScript tests, and 358 compiled layout and zoom checks.

A separate check reopened copies of all 102 frozen development and held-out
workspaces on the same executable. It verified the saved role, candidate
profile, application record and source inventory for each case. All 14
attached PDFs matched their original bytes, all 102 assessment reads
reported a missing saved assessment and every listener closed. The check
collected zero native scores.

| Evidence | SHA-256 |
| --- | --- |
| Candidate optimized executable | `a4b244411cb8c1b50fe25dd52366cd87a8b6fc7b43dfeeba3ed6bded169111f8` |
| Earlier regular browser result | `a26183b4887365e408bcb9791a92e041f535f67f4a10bba7ceb597b1d98f8eb8` |
| Candidate regular browser result | `a8039528062a21b383c0e152e988a711afcdcf84cc210ca67e1cb7cd3373426d` |
| Regular admission race | `fa5fb0594c59b6d980f86d496fb17ab0ab82dcc83f63af25fb9e78b37fe15d22` |
| Ranked admission race | `efcb0f2b3d16bd43e8ac416cda3b12fa2fc10a84b79c3ad0dfa448431d1fb55d` |
| Compiled layout matrix | `f33cfdc9f3dbb33cc0afd57a49c3486ca35724dbaff67c947fd403fb36fbe91e` |
| Reopened frozen workspaces | `827e4e56af7cd8b8921276ec5f5b5d59a195c26b6f48525ee86870e79fa53475` |
| Earlier regular browser at 5,003 roles | `b5d58210ed9fd42124c0f7da2be1da900c459adaca57c7238f3a9c680084a9b5` |
| Candidate regular browser at 5,003 roles | `3d59e8641a64047639c432e155f05fb3d71b9d727da2de4e0c86352d9ee5b378` |

[Selected assessment checkpoint](https://github.com/strmt7/smart-job-seeker/commit/a26919451e2ece59b5be797cee0d878be9521705) · [Targeted update guidance](https://tanstack.com/query/latest/docs/framework/react/guides/updates-from-mutation-responses)

The Windows browser suite on `316d3eae`, which contains `a2691945`,
passed all 145 selected cases with four filtered out. Windows coverage on
the same revision passed 1,722 tests with 468 ignored, including the new
selected-assessment admission check. All five Windows CI jobs passed.
The optimized app passed 358 layout and zoom checks, restored 14 encrypted
workspace files, and verified five PDFs, nine packet files and the exact
14,346,385-byte unsent draft. The tracker matched and all three restoration
listeners closed.
[Windows browser qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47379112396/job/145202083257) · [Windows workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47379112420/job/145202082858)
[Windows build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47379112396/job/145202083497)

## Recovering an interrupted listing inspection

4 December 2026 · R07

After a tab reload, the standalone application-check collector and the
selected-listings queue previously polled the same task twice. The
standalone collector replaced its earlier saved reference and then erased
it on completion. The queue now owns the task on both sides of the pending
lookup, including when the start response was interrupted before the task
ID reached the browser. At 1,280 and 412 pixels, the candidate made one
status request per batch and preserved the earlier standalone reference.
The client also checks that current route evidence belongs to the job
before it attaches the receipt.

When a listing status response is incomplete, the tab now keeps the task
ID. The recovery control can collect that receipt after the active slot
has cleared. It exposes **Open saved job** after collection. Both compiled
browser cases reopened the same saved job. The 412-pixel fixture forced
ranked mode with an intercepted size-limit response and verified one
scoped selected-job read. A completed result can be replayed while the
owner retains it in memory. An explicit missing-task result clears the
tab reference. [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

The paired check used real local job storage and simulated responses for
the inspection and application-check status routes. It started zero real
inspections and no models. All six workspace listeners closed. The Linux
optimized build, 244 JavaScript tests and all 358 layout and zoom checks
passed. [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/2d1413d62d170c0e274a5a1acf138934d577cdfa) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47386883076)

Windows coverage passed 1,722 tests with 468 ignored. In the first
Windows browser attempt, 143 selected cases passed. Navigation to two
fictional radio fixtures timed out before the form assertions ran.
[Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47386883022/job/145229507430) · [First Windows browser attempt](https://github.com/strmt7/smart-job-seeker/actions/runs/47386883076/job/145229457013)

Both radio fixtures passed three isolated Chromium repeats each with the
existing Linux test executable. The fixture and driver sources matched
the previously qualified revision. This records six Linux replays of the
two cases. The original Windows build job passed 358 layout and zoom checks
and restored 14 encrypted workspace files. It verified five PDFs, nine
packet files, the exact 14,346,385-byte draft and the unchanged tracker.
The second Windows browser attempt passed all 145 selected cases,
including both radio fixtures.
[Windows build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47386883076/job/145229458115) · [Windows browser retry](https://github.com/strmt7/smart-job-seeker/actions/runs/47386883076/job/145250047232)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `7ed3127b46d7f0f9f2c04893e1ef9be4db11cd3886750ecdea15723f3d2dabb5` |
| Earlier browser receipt | `7d14128e7a541b95d972e7289e126414647c8e2cf9b95aeadf9058ddf5731d22` |
| Candidate browser receipt | `122b234d44f2724571c3908fa246b15505db445a2561c1ba7ba0be77cc3215f8` |
| Compiled layout matrix | `2f2755b846c96208a2827b40c505e814ac0f966a0125d914a768022b81871a68` |

## Recovering results from a single web search

4 December 2026 · R07

A failed pending lookup previously ended startup recovery even when the
tab had the exact search task. The foreground path also cleared the task
when a successful HTTP response carried an unknown status. The candidate
checks the tab's saved task when the pending lookup fails. If a result is
incomplete, **Recover search results** collects the same task. An explicit
failed or missing-task reply removes its exact reference. A provider pause
still displays its retry time and storage message.

At 1,280 and 412 pixels, a simulated `503` during the startup lookup led to
one status read and displayed the expected candidate. In the foreground
case, the keyboard activated recovery after an incomplete status. One
start and two status reads displayed the same candidate, and focus
returned to **Search web**. A second interruption keeps focus on the new
recovery button in the script regression. The paired browser fixture used
compiled assets with intercepted loopback responses. It made zero live
provider requests, and all six workspace listeners closed. Linux passed
245 JavaScript tests and 358 compiled layout and zoom checks.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/b3f5b108ae9c60416e5530f6995b837ecdc7fa55) · [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `330fa6fa787ccfd9b1d34127fc274336dc10f0b892f5504cd435dbebab0939a6` |
| Earlier browser receipt | `baa57b50543e5709c4a2fd59a80bfe5262cfb2fb233b1d7031098c79f9b77875` |
| Candidate browser receipt | `69c6d8e0876331d904b6fa9a90aee6f315d8428321890dcef5021c2594227f98` |
| Compiled layout matrix | `5042ea88f2f6bb0c1f09b00206095ad40fc32c06623a8e8ae557a59605c6354e` |

## Keeping manual search text and newer phrase choices

4 December 2026 · R07

A suggested phrase waits for the planner to confirm its input revision.
In the earlier compiled app, that delayed reply could overwrite manually
typed text or a phrase chosen later for the same field. A late reply for
an older batch action could also clear the replacement plan from the tab.
The newer build lets the current field choice apply the phrase. Manual
typing ends that choice. An action removed from the current plan panel
leaves the replacement plan intact. The browser still verifies the
planner revision before using an active phrase. [DOM connection state](https://developer.mozilla.org/en-US/docs/Web/API/Node/isConnected)

The paired compiled browser verified manual typing, reversed reply order
and plan replacement. The 1,280-pixel earlier case reproduced all three
failures. The candidate kept the latest action at 1,280 and 412 pixels.
The fixture simulated the planner replies and issued no provider requests
or model starts. All three workspace listeners closed. Linux passed 245
JavaScript tests and 358 compiled layout and zoom checks. The five
focused suites also passed with CRLF browser source.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/f98d8eb6bc43fc296d6e113d642ff99372577250)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `8312730b4c95aa1b27c2b351d86cc40c2f8ac75f1edbb5f67b471ba315d7251f` |
| Earlier browser receipt | `bf4854f64c828c3550fc4564c8f8cbf1d40f44967291755dd2bbfdeb43862ba2` |
| Candidate browser receipt | `93c8ecc0a9a3d406d97d13e572ef1fd91f960e022ac4f20240eaa139c1b76cb6` |
| Compiled layout matrix | `981b9aaca1d696c7c2e1922372f1ed48be6d1e55c0f531a67bc7307f1794debd` |

## Collecting board reports when the dashboard cannot refresh

4 December 2026 · R07

Board discovery previously stopped collecting the current task if its
full dashboard read failed. The regular view now continues collecting
reports and shows a separate message if saved jobs still need a refresh.
The ranked view uses the existing bounded batch refresh behavior. An
incomplete status keeps the exact task ready to resume. An explicit
terminal result retires the task after the reports have been shown.
[Asynchronous status polling](https://learn.microsoft.com/en-us/azure/architecture/patterns/asynchronous-request-reply)

The paired compiled browser started the same fictional two-board run once
per view. The earlier build stopped after the first status reply and
made one full dashboard read during each run. After an intercepted `503`,
the 1,280-pixel candidate reached the second report and refreshed the
workspace on its next read. The 412-pixel candidate entered ranked mode
after an intercepted `413` during startup and reached the same completion
with zero full dashboard reads during the run. Both candidates made two
status reads for the original task. The fixture simulated board responses
and made no provider requests or model starts. All four listeners closed.
Linux passed 245 JavaScript tests and all 358 layout and zoom checks.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/30e0694ba6e74b92c73be117c96e5346d9e13c88)

Windows Chromium on `e48880dd` passed all 145 selected cases, including
both radio fixtures that timed out on the earlier listing checkpoint.
Four separately controlled cases were filtered out. Windows coverage on
the same revision passed 1,722 tests with 468 ignored.
[Windows browser qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47391851433/job/145247015412) · [Windows workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47391851315/job/145247071201)

All five CI jobs passed. The optimized Windows build passed 358 layout
and zoom checks and restored 14 encrypted workspace files. It verified
five PDFs, nine packet files, the exact 14,346,385-byte draft and the
unchanged tracker. All three restore listeners closed.
[Windows build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47391851433/job/145247015486)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `9710db93e0d06c47cd8b5de22e34aab6a89ee3b0fd33b29508807cc3d842ac98` |
| Earlier browser receipt | `96b17cb4ea98fdf8a8749747af94b5c3560ade3916fe3ea6032cc27e2b3f09a9` |
| Candidate browser receipt | `14f1e8ea668bec9f8aaa786a9cb1f7b4e8c1baccfd5b2204dc6d660243519ed6` |
| Compiled layout matrix | `86ee4f0a5e5fa1c62ffa861a6941b9d8340b10599c89fefa6408040b9821595b` |

## Recovering phrases without starting another plan

4 December 2026 · R07

A temporary pending lookup error used to stop the tab before it tried its
saved phrase task. The foreground path could also erase the task ID after
an incomplete reply. The new collector retains the exact task until a
confirmed failure, cancellation, expiry or input revision change. **Recover search phrases**
reads the owned result again. It shares the keyboard retry behavior with
single web search. [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

At 1,280 and 412 pixels, a failed pending lookup led to one read of the
saved task and displayed the original phrase. The foreground path used
one start request, then two status requests for the same task after
keyboard recovery. Focus returned to **Suggest phrases**. The browser
fixture simulated planner replies, started no models and closed all six
workspace listeners. Linux passed 245 JavaScript tests and 358 layout
and zoom checks. The six focused search and discovery suites also passed
with CRLF browser source. Four additional compiled quick-search replays
passed at the same two widths after the retry control was shared.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/363cb3581e44025b35643c2bc8d6f035a40956d3)

The same executable reopened all 18 development and 84 held-out workspace
copies. It verified each job, profile, saved source record and archive
inventory, then read all 14 attached PDFs and checked their byte digests.
All 102 workspaces reported a missing saved assessment and closed their
listeners. The detailed observations matched the earlier compiled reopen
for all 102 cases. The pass collected zero native model scores.

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `a053a8e1f0ec920719675b807d6f2390c1dda4b6670eb761198084efc96d07e3` |
| Earlier browser receipt | `58044462ad3ade3b83f3c615139d4668f3c72641b9c2cd7b33a60b1a0f51cc34` |
| Candidate browser receipt | `0be1feb4e25c08a181f9a0a56164041c2d6366d06415a1121602b968870d5f61` |
| Compiled layout matrix | `f09d61203ff0ce35b7093fa66788e21af80264d513bb3a8e1204a4c9cbe566b3` |
| Shared quick-search browser receipt | `53b035267bce13135bdc703b7586e97665cfc6c2a936c90d7d05df01439fe562` |
| Reopened frozen workspaces | `d81b1232745c2393f47d4ba3db647864cf6a969aad4081db0921a340e85cb3a9` |

## Renewing a superseded phrase plan

4 December 2026 · R07

The first retry change treated the planner's `stale` status as an
incomplete response. The planner uses `stale` when the saved profile,
qualifications or instructions change before a completed result is
collected. The browser now clears that exact plan and displays the
planner's request for fresh phrases. An interrupted or incomplete reply
still keeps the task available for collection.
[Planner HTTP owner](../../apps/web_app/src/search_plan_routes.rs) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/ce9b99d7775d58ae5af80f899a37288b2e7e319c)

The existing Rust planner fixture changed a saved fact after admission
and verified the returned stale status. All three planner tests passed
with the existing test executable. The paired compiled browser showed
the renewal message and removed the exact task at both 1,280 and 412
pixels. It made one status read, left no stale retry action and started
no plans per view. All three listeners closed. Linux passed 245
JavaScript tests and 358 layout and zoom checks.

The compiled app also served HTML, JavaScript and CSS byte for byte from
the corresponding files at `ea5a4be1`. The private listener closed. The
asset comparison receipt SHA-256 was
`663f9146bedcc91de3ddb2ebb7dc2c2668d8e385ecc45fc9a2baefe106f7e639`.

All five CI jobs passed on `ea5a4be1`. Native Windows passed all 145
selected Chromium cases with four filtered out. Coverage passed 1,722
tests with 468 ignored. The optimized build passed 358 layout and zoom
checks, restored 14 encrypted workspace files, and verified five PDFs,
nine packet files, the exact 14,346,385-byte draft and the unchanged
tracker. All three restore listeners closed.
[Windows browser](https://github.com/strmt7/smart-job-seeker/actions/runs/47397881335/job/145268158399) · [Windows workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47397881144/job/145268223486) · [Windows build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47397881335/job/145268158166)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `96d9b4b62950bb7d553ba2abc40b436fd8c94170fafbff4e7f2d77ab2412b7f5` |
| Earlier browser receipt | `d09ec705045b1537cd1ecf2fa280c2d85c66dc0bc6eef67c0e2ec7c3a1f71080` |
| Candidate browser receipt | `0ead74a3247f490ba89662c1f078f84f8aab27e489de5489336695c688ba8cd5` |
| Compiled layout matrix | `83c2f85d0ea9f4b5a03153ba6c17f38e86a2ff38977c149749704d4cf83fb735` |

## Qualifying the installed CPU package and reviewed form

4 December 2026

The Windows CI dispatch on `47e1067f` passed all five jobs with
`installed_workspace` and `reviewed_form_journey` enabled. The native
reviewed-form test passed in Chromium with the saved application record
and screenshot. The installed test used an administrator account and
verified bundled PDF tools, edited DOCX and PDF templates, and passed
one reviewed export test. The browser served 90 installed viewport cases.
The optimized development build passed another 358 layout and zoom checks.

The package check repaired the installation, recovered the previous
program from an interrupted replacement, preserved the staged replacement,
and uninstalled the tested program at the end. The encrypted restore
reopened the profile and all 14 workspace files. It verified five PDFs,
nine packet files and the unchanged tracker. All three restore listeners
closed. [Windows installed package and reviewed form](https://github.com/strmt7/smart-job-seeker/actions/runs/47395279492/job/145259064566)

| Evidence | SHA-256 |
| --- | --- |
| CPU tool bundle | `7806fe1a17768e209cca21afe0553d3bcda64188bf73b97207c0e6fb265e268f` |
| Windows executable | `89a8e41fb2339426cae449b17c62f5888b74a49dbdd10912529da4fbcb4d9aca` |
| Installed viewport result | `2b4d2f4182d9d8ff217fe74f2942255674306a6ad18e0dd66d0a23911e92ac1f` |
| Compiled layout and zoom result | `d48dbb5b0b3c676073856b5a2bb87d21ae9ef82f3cb7089e0b1997c02b448671` |

## Delivering board reports during a slow dashboard read

4 December 2026 · R07

The compiled browser held the first dashboard reply during a three-board
run. The earlier regular view issued one status read while the dashboard
reply was held. It completed after release and made three full dashboard
reads. The new regular view issued all three status reads and displayed
completion before releasing the dashboard reply. It made two full reads,
since the later reports shared one follow-up refresh. Ranked mode at 412
pixels made zero full reads in both versions after an intercepted limit
response at startup.

Both widths started one run per trial and collected the exact same task.
The fixture simulated board responses and issued no provider requests or
model starts. All four listeners closed. A script regression also verifies
that a delayed refresh failure from the first run leaves the second run's
summary intact. All 245 JavaScript tests and 358 compiled layout and zoom
checks passed. The focused board recovery test also passed with CRLF
browser source.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/73f3fd030bfe61ed0f73faf7a31996c621b1c912)

Windows at `a6166b7a` passed 145 browser cases with four filtered out.
Coverage passed 1,722 Rust tests across 28 test binaries with 468
ignored. All five CI jobs passed. The Windows build passed 358 layout
checks and recovered 14 encrypted workspace files, including five PDFs.
It reopened the exact nine-file packet and preserved the tracker export.
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47403247545) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47403247545/job/145286999583) · [Windows coverage job](https://github.com/strmt7/smart-job-seeker/actions/runs/47403247533/job/145286999180)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `d612aeeafefef69b66cc15c29c1f4d90553d2c0fe4901481b57fb091df3a9547` |
| Earlier browser receipt | `15bcca184ab709643464a109b8c2ec038b92cf260dc96f6ee5114c85b11e48` |
| Candidate browser receipt | `c273b84d0f27eace233b176295ae49e1ff21e3c3a052739e670c2ee10c334865` |
| Compiled layout matrix | `8e8c14ef9590961e4b03febb402ec9ff6be19f0c475db8a569c1207d9c154a68` |

## Admitting and recovering one board run

This earlier recovery policy is superseded by [identity-first board admission](#binding-board-discovery-to-its-durable-request).

4 December 2026 · R07

Start and recovery share a tab guard. An interrupted or incomplete start
receipt causes a lookup of the latest run. A saved receipt remains available
when the lookup fails, and ordinary reload still tries the saved ID first.
Recovering the existing run avoids replaying the admission request. RFC 9110
limits automatic retries of non-idempotent requests. Microsoft's
asynchronous request guidance describes the ambiguity between a lost reply
and a request that never reached the owner. Crawl4AI captured both pages
with HTTP 200 on 4 December 2026.
[Browser controller](../../apps/web_app/web/app.js) · [Board owner](../../apps/web_app/src/discovery_task.rs) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) · [Asynchronous request and status](https://learn.microsoft.com/en-us/azure/architecture/patterns/asynchronous-request-reply)

With the initial admission reply held at 1280 pixels, the earlier build
sent two start requests. The candidate sent one at 1280 and 412 pixels.
With an empty receipt, the earlier build saved the invalid literal
`undefined` and sent one status request without an ID. The candidate made
one pending lookup and collected the exact task.

A second paired replay supplied an older tab receipt. The intermediate
build read the earlier board report in each trial. The final candidate
collected the latest report for both an active run and a completed run.
It displayed the earlier report when the pending lookup was unavailable.
Every trial in this replay sent one start and one exact status request.
The cases used fictional replies, with no provider fetches or model starts.

The final binary also passed the delayed-dashboard replay. The regular view
showed all three board reports before the first held reply and used two
dashboard reads. Ranked mode showed all three reports with zero dashboard
reads. All 12 final browser trials closed their app listeners. The seven
existing Rust discovery-owner tests, all 245 JavaScript tests, the focused
recovery test with CRLF browser source and 358 compiled layout checks passed.
An independent loopback comparison matched 18 HTTP replies covering empty
pending state, unknown IDs, invalid targets, stale plan bindings and
unavailable saved listing boards. Both app listeners closed.
[Admission checkpoint](https://github.com/strmt7/smart-job-seeker/commit/6003eb544d5570619748ec3c860a05ebdd24b364) · [Latest-run recovery checkpoint](https://github.com/strmt7/smart-job-seeker/commit/f82d9879d04b47176221b74abceb56be6b473965) · [Recovery regression](../../apps/web_app/tests/discovery-recovery-ui.test.js)

Windows at `0a478221` passed 145 selected browser cases and 1,722
coverage tests. Four browser cases were filtered out and 468 Rust
coverage cases were ignored. All five CI jobs passed. The build passed
358 layout checks, recovered 14 encrypted workspace files and reopened
the nine-file packet with five restored PDFs. The tracker export matched.
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47406500309) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47406500309/job/145298357017) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47406500208)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `f92f859fdd5a51e230d8804c5ee41f59a41374661288c8b2dbefa10370022251` |
| Admission baseline | `a5b6634f6e0e0928a41d6349cc2df1c41a41200c2a97465aa73cf29047f4b737` |
| Admission replay | `0bd41d68425df0e20dd8780869b1877e81af78775c4dc0d4327265b9f35e7fd8` |
| Recovery baseline | `1c7761602b0513b28bc618a1410fdef19adce00c35bcb8906d0fe96f459b23f7` |
| Recovery replay | `7a7a1af725a98ec40564d4d07409d05b29c75084509b9d801553fa12c9a5c070` |
| Delayed dashboard replay | `a85a67eab770401c7917b987286bf1658d28d70510ba9d06be404d02ee3a244d` |
| Compiled layout matrix | `6b65daa54919a434b6865484a7a46bff65e1f0222a3729ea488f71e6230beb77` |
| Compiled board HTTP replies | `a2c091fc3e8d741d08592991b1deeabc56c4e2c6497c595d528a85415bc71005` |
| RFC 9110 capture | `16569591fad0219336caf641c7e44547954232bff805e24c678636679ae9c003` |
| Asynchronous request guidance capture | `c0fab3b60b5ff832400b3d7d4f2321fe90b3e75f6247bee663077b7d1129ab74` |

## Stopping board discovery after the current fetch

4 December 2026 · R07

A native fixture held board two while board one's report filled the
channel, then requested Stop and released board two. The earlier worker
reported one board. The updated worker saved both reports in order and
reported a stop after two of three boards. The fixture fetched exactly
two boards and reopened both jobs and the exact terminal report from disk.
The existing delivery deadline still bounds an unresponsive collector.
[Board owner and regression](../../apps/web_app/src/discovery_task.rs) · [Rust bounded channel behavior](https://doc.rust-lang.org/stable/std/sync/mpsc/struct.SyncSender.html#method.try_send)

The browser fixture held the Stop reply while the first run finished and
a second started. The earlier browser sent two Stop requests and showed
the first run's late notice during the second. The revised control
deduplicates requests while a reply is pending, keeps keyboard focus and
discards late notices after the run finishes. An incomplete reply for the
current run restores Stop for that same task. Both candidate widths,
1280 and 412 pixels, displayed the stopped report and closed their local
listeners. The earlier admission, recovery and slow-dashboard fixtures
passed another 12 replays with the same executable. All 14 candidate
listeners closed. The browser trials used fictional replies.
[Browser controller](../../apps/web_app/web/app.js) · [Button state guidance](https://www.w3.org/WAI/ARIA/apg/patterns/button/)

The optimized Linux web app passed 991 Rust tests with 166 ignored,
including all eight discovery-owner tests. Linux also passed 245
JavaScript tests, the focused recovery test with CRLF browser source and
358 compiled layout checks. Crawl4AI captured the Rust and W3C reference
pages with HTTP 200 on 4 December 2026.
[Report delivery checkpoint](https://github.com/strmt7/smart-job-seeker/commit/468a4423e46fd387c69d34f8e89f29e08de35b77) · [Stop control checkpoint](https://github.com/strmt7/smart-job-seeker/commit/c751c73e4d28820b69d47f107bef092510792eb6)

Windows at `0db5ac37` passed 145 selected browser cases and 1,723 Rust
coverage tests, including the queued-report stop regression. Four
browser cases were filtered out and 468 Rust tests were ignored.
[Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47410281031/job/145311638760) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47410280963)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `7fc0287fc12aca801f8270e806ca47a47fd2cdcf85f6a4e031916fc637ee333f` |
| Earlier native fixture | `ca2d10c2389fcb1c2b70e3930b80bd4e29a78d22c7a0fcf5daf2059098f612cd` |
| Updated native owner tests | `c8f145044a2f4c4dc033d46f93a680c3aed1e2006b4412291017ad7c2bb55a6d` |
| Full optimized web app test log | `9f2003a3d2a10f83315b3d071adca07b3807ceea2d8a2f4afb4f91406f188f82` |
| Earlier browser replay | `06caba7b056bda4fd0c8595c72419b67654c5f233c4a359a784f578d8426041d` |
| Updated browser replay | `fcb828aa1dd84a4cbc0692ae4722e3a735b6f93144e34e4dfac890be7b8f4d85` |
| Compiled layout matrix | `f71289578da6caf93bfbe99f8d07d2d4b006208d3db52cfa8ee089736c8982c4` |
| Rust bounded sender capture | `aed4a074a0d2353bc0c31cd566270579153d7041644d35eed5354cb3e3bde58a` |
| W3C button guidance capture | `1cfb520cb8614fec83e334968c5883d0fc367a62b4a600383f6e6108b35944eb` |

## Keeping one build through a qualification segment

4 December 2026 · R02

The preparation runner binds a segment to the first case's build inputs,
qualification tools and app and browser hashes. It compares source state
before allocating another case, then checks the sources and executables
before starting the UI. The existing checks after
the UI still detect changes during execution. Separately resumed
segments remain subject to the grader's common source, binary and runtime
identity checks.
[Runner source](../../tools/qualify_preparation_ui.py) · [Independent panel grader](../../tools/summarize_form_panel.py)

The paired CPU fixture ran the real frozen-panel preflight and supplied a
source change between two simulated case dispatches. The earlier runner
allocated both cases and wrote two deliberately unscored receipts. The
grader rejected that mixed-source segment. The new runner stopped after
the first receipt and allocated no second case. The grader still
accounted for the first receipt and reported 83 missing and zero scored
cases across the 84-case planned partition. No model or native Windows
case ran in the fixture.

Separate controller tests injected source changes during build and
changed each executable independently. In each case the runner stopped
before the UI and preserved the seed and build stages. A matched pair
completed both simulated UI stages. All 10 focused Python tests and 184
of 204 tools tests passed, with 20 skipped. The download fixtures used a
temporary volume with the required disk reserve. The frozen preflight
and intake verified all 102 cases and 102 opening archives, with the
original corpus and summary digests.
[Controller regression tests](../../tools/tests/test_preparation_panel.py) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/f005f95853b78364ce1129e8c77aa50e695abc6e)

Inspect documents keeping the same selection when retrying an incomplete
evaluation shard. MLflow records code versions with runs. The runner
applies both principles to its existing ordered, independent attempts.
Crawl4AI captured both references on 4 December 2026. Its first MLflow
endpoint was unreachable, and the canonical documentation returned HTTP 200.
[Inspect evaluation sets](https://inspect.aisi.org.uk/eval-sets.html) · [MLflow tracking](https://mlflow.org/docs/latest/ml/tracking/)

| Evidence | SHA-256 |
| --- | --- |
| Paired segment fixture | `9b29ad7307edf1213e9ddd48380ee71d75f2b22e31cc53ebbbe600a92e9c7133` |
| Earlier focused failures | `29948d5bf51ccd897e8f2b09c26f4d78b0a728220ea1ad27ec7dd23e3b815f14` |
| Focused suite | `2b1687a91109b5eaa57865db78d4c72d0e1f8b578cd7e4251072df829ac35585` |
| Tools suite | `abf9b932a289a6862e06ac1f18da0f7ea8895b59a2d17dc575707f3b2984b7d6` |
| Frozen input bindings | `af5ade2763ee0beced6134e956b648a8ee4aa58f4f0b6b77f0a743608298c111` |
| Held-out intake summary | `1af11badfd5346e021313a44d4c3fc44d7ec094f8d5e4925e0ec3114a7618eaf` |
| Inspect reference capture | `6b7375139a1caf550ed90541fab4cdbf41c7a5c744cc6d17d8b52116f6ddfd4f` |
| MLflow reference capture | `50357ed983227a1b930e3efc6499720b2775ba46e59feb1e767c86dac9d1c0c6` |

## Keeping assessment fixtures isolated during server shutdown

4 December 2026 · R08

The Windows workspace test job at `0db5ac37` failed when an assessment
retry returned “Assessment not found” after its competing profile edit
committed. The email-worker server fixture finished immediately before
that failure. Five other assessment tests then received a poisoned
fixture lock. The separate Windows coverage job passed 1,723 tests,
including the assessment retry, and the browser job passed its 145
selected cases.
[Windows test failure](https://github.com/strmt7/smart-job-seeker/actions/runs/47410281031/job/145311638762) · [Windows workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47410280963)

The in-process fixtures used the same assessment task slot. The
server's shutdown routine could clear a task while an unrelated test
still owned it. A reduced Rust fixture executed the exact shutdown bodies
against a held task. The earlier body cancelled the task and removed it.
The revised body waited on the existing assessment fixture lock and left
the task available until the test released it. The guard compiles only
in tests.
[Assessment owner](../../apps/web_app/src/fit_task.rs) · [Rust test parallelism](https://doc.rust-lang.org/book/ch11-02-running-tests.html) · [Mutex poisoning](https://doc.rust-lang.org/stable/std/sync/struct.Mutex.html#poisoning)

The assessment regression now starts shutdown while it has a busy
workspace transaction. It confirms the task is still available, commits
the competing profile edit, confirms the retry reports stale inputs and
saves no assessment, then releases the fixture so shutdown can finish.
The old Linux binary passed all 36 ordinary repeats of the assessment
and server tests together. Windows exposed the race in the full workspace
run, and the reduced fixture reproduced it with controlled timing.
The updated optimized Linux app passed 991 tests with 166 ignored under
parallel execution, and the selected assessment and server tests passed
12 further parallel replays. At `398ff86c`, Windows coverage passed
1,723 tests, including the updated assessment regression, and the
separate browser job passed 145 cases. All five Windows CI jobs passed.
The release build passed 358 layout checks, recovered 14 encrypted
workspace files and reopened the nine-file packet with five restored
PDFs. The tracker export matched.
[Test isolation checkpoint](https://github.com/strmt7/smart-job-seeker/commit/74dd656952b46f1faac3b2b0fa851c31157f15a0)
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47414856364) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47414856156) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47414856364/job/145327756011)

| Evidence | SHA-256 |
| --- | --- |
| Controlled shutdown comparison | `8acedf987d2acc63ac4fc8207ec8eda2633523baecf3fb4ec1acb81183fb0455` |
| Parallel Linux app tests | `c68c89097be0bab2b059455d2c23ffba203f703ea8ad94e51c202f3432a1dac3` |
| Parallel assessment and server replays | `39feaf2e6dbd6ec691b33cf164fbddd7efa54e7f5d87806718ba227013ac0951` |
| Rust test parallelism capture | `ebbcca864b123c03714f4c47bf902ff70bf35138880dbc292ec5d66b6221fce0` |
| Rust mutex poisoning capture | `061f4bf99ef99f7cfb3da038841b524502cd7fccfb9f17b1fcd55f794db816f6` |

## Resuming qualification from a finalized receipt

4 December 2026 · R02

`--after-receipt` verifies the last allocated case against the earlier
segment and the frozen corpus. It uses the receipt's source, tool, app and
browser identities to continue the next segment. An interrupted UI run
retains the executable hashes in its published receipt. The launcher
requires evidence of worker teardown for an interruption and rejects a
successful receipt from inside a segment that could still be running.
The scorer and launcher share the segment manifest and case-order check.
[Launcher](../../tools/qualify_preparation_ui.py) · [Grader](../../tools/summarize_form_panel.py) · [Continuation procedure](../FORM_EVALUATION.md#sequential-native-panel-runs)

A CPU fixture used the exact 102-case frozen corpus and a simulated
interrupted receipt with confirmed worker teardown. It started the next
planned case, carried the same app and browser hashes and left the
original receipt byte-for-byte intact. The scorer accounted for two
separate receipts, one interruption and 82 missing receipts. It scored
zero of the 84 held-out cases. A different partition, a later allocated
case, changed source inputs and an unconfirmed worker stop each prevented
continuation before preflight.

The focused preparation and corpus suites passed 68 tests. The full tools
suite passed 189 of 209 tests with 20 skipped. The download fixtures
used a temporary volume with the required disk reserve. No native model
or Windows preparation case ran in this CPU check.
[Regression tests](../../tools/tests/test_preparation_panel.py) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/91a7fc9f3ee9d6929202870e87e3ea90fb5ae9e4)

The hosted Windows tools job at `b126a67c` ran all four receipt-resume tests
and the executable identity test for an interrupted UI run. The tools
suite passed 207 tests with two skipped. The separate browser job passed
145 tests with four filtered out. Windows coverage passed 1,723 Rust
workspace tests with 468 ignored and uploaded artifact 15886453043.
[Windows tools job](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246419/job/145339594083) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246419/job/145339593678) · [Workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246465/job/145339594657)

The optimized Windows build passed 358 compiled layout and zoom checks.
The encrypted workspace restore recovered 14 files totaling 36,082,312
bytes, including five PDFs. It verified all nine packet files and the
14,346,385-byte draft. The tracker matched after restore, and the original,
relocated and missing-key listeners closed. All five CI jobs passed.
[Windows release build](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246419/job/145339594123)

Inspect uses retained evaluation logs to reproduce the original run
configuration. GitHub reruns workflows with the original commit and
ref. The receipt option applies those identity checks to a new segment
while the independent grader retains the previous attempt. Crawl4AI
captured both sources on 4 December 2026.
[Inspect evaluation logs](https://inspect.aisi.org.uk/eval-logs.html) · [GitHub workflow reruns](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs)

| Evidence | SHA-256 |
| --- | --- |
| Frozen-panel continuation fixture | `1d94b3827402ad6a0952e3d0db26184d5fb664ffb4931bc261cf84048ee67e70` |
| Earlier focused failures | `fafa3fb2af67a35e30b91e77a9f929563fc4de358157cd00bdcedddacccacb3b` |
| Focused suite | `a2ef72fd78db2e29958e60870c22985b63c32342ceae5a57b3485267c8fb6533` |
| Tools suite | `210b47e58643d69866fef7daaaa9fc0b38ed7b021cc164c9f1d557798c0f5f9b` |
| Inspect reference capture | `cc5155d7f66dbe894b3b969ea0d62d8be35821625993988527ade8cdbc306e2f` |
| GitHub reference capture | `e6b87736f0f4bdd4de2425e443e2e6180d9758363d6c4b558796394817109b77` |

## Keeping the current manual assessment through delayed replies

4 December 2026 · R08

Opening Pay and match details starts a saved-assessment read. Starting
an assessment retires that read's right to update the result. A delayed
saved result can no longer replace the newly collected score. The
controller keeps a job and task together in tab storage and clears a
receipt only when it still refers to the task it is collecting or
discarding. An unusable receipt is cleared before a pending lookup.
[Manual assessment controller](../../apps/web_app/web/app.js)

The start handler asks the local owner for the active task if the start
reply is interrupted or incomplete. It checks the recovered job before
polling and never sends another start as part of recovery. The collector
keeps its exact task for retry when it receives an incomplete status or
a score without confirmation that it was saved. The separate automatic
and selected flows retain their own receipts and admission rules.
[Assessment HTTP owner](../../apps/web_app/src/fit_routes.rs) · [Assessment recovery regressions](../../apps/web_app/tests/fit-stop-ui.test.js)

The paired compiled browser fixture displayed a new score while a
saved read was held. Releasing the old read replaced the result in the
earlier build. Its embedded assessment script matched `b126a67c`.
The candidate kept the new score at 1280 and 412 pixels. An incomplete start
made the earlier build send a status request without a task ID. The
candidate looked up the admitted task, retained it across an incomplete
terminal reply, and collected the exact result on retry. Both widths
kept the receipt when the reply carried a score without save confirmation.
Each trial started one fictional assessment and closed its listener.

The automatic and selected fit admission fixture also passed at both
widths on the same executable. It made two simulated automatic starts and
one explicit selection, and closed both view listeners and its seeder.
The tests started no local model and used no external requests. Linux
passed 250 JavaScript tests, the 12 focused checks with CRLF browser
source, and 358 compiled layout checks.

The optimized Windows build at `a54064bf` passed 358 compiled layout
and zoom checks. The encrypted restore recovered 14 files totaling
36,082,312 bytes, including five PDFs. It verified all nine packet
entries and the 14,346,385-byte draft. The tracker matched and all
three listeners closed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47421429307/job/145350676952)

Crawl4AI captured the browser API references for JSON body parsing and
missing tab-storage keys. The HTTP retry guidance also applies when a
start request may have been accepted before its reply was interrupted.
[Response JSON parsing](https://developer.mozilla.org/en-US/docs/Web/API/Response/json) · [Storage keys](https://developer.mozilla.org/en-US/docs/Web/API/Storage/getItem) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

[Assessment recovery checkpoint](https://github.com/strmt7/smart-job-seeker/commit/3130c84f1156ceaa87a1bb16e812cf5701dbd965)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `86bf9df47f3970dd3c9feb807f07d70b8a04c66fe4d3da720a8bfdb88acb1f14` |
| Earlier browser replay | `4b96d7c36ac16ad8ff51bbcf170c74c383687ef44929a1c1de6040db74078224` |
| Updated browser replay | `6015937bc3634291cf092bfd13b34bfb05e26b756ddd40c8b2e1f8d31e8acc79` |
| Automatic and selected admission replay | `045a9f11ad1b174746781ff28f76f93c6bfa2addfb8550c77424d7731d0f7af8` |
| Compiled layout matrix | `9d2316597541a0129fa87b5a479a499d653f946e46f7b37071d6c8b57e4c1d75` |
| Earlier focused failures | `4ffcc33d3ed752d5c4f6409c80415c64cdefa318d7cb046f576deaa518b3a54c` |
| JavaScript suite | `6393b12f36f95e637535cdeccc8404b40d857e4234b541a365b4ab66781ff4da` |
| CRLF-source recovery tests | `5377e555f0a05344c6337b480404abca56d89f3aeb2c5037ab5e6dbaedfd61b2` |
| Response JSON capture | `31920a8929527ecb5c0c7ae743da8b650cacec142dba6c6437eaa972ad024beb` |
| Storage keys capture | `1f9eeeb2d402c136691c36da3c5b904df0f575e8b8ded907143f80e6c6759466` |

## Confirming Stop and Discard for the current assessment

4 December 2026 · R08

An incomplete Stop reply re-enables the button while the app awaits
evidence of cancellation. A poll in the stopping phase supplies that
evidence for the current task even if the direct reply arrives later.
Discard keeps the exact receipt until the owner returns a confirmation.
It pauses new assessment actions in the card while the request is pending.
[Assessment controller](../../apps/web_app/web/app.js) · [Owner reply contracts](../../apps/web_app/src/fit_routes.rs) · [Control regression tests](../../apps/web_app/tests/fit-stop-ui.test.js)

In the earlier compiled app, an empty Stop reply disabled the control,
and an empty Discard reply cleared the receipt. At 1280 and 412 pixels,
the updated build retried both with Enter and sent the original job and
task IDs. Each scenario started one fictional assessment and closed its
listener. The earlier saved-read and partial-save checks passed four
replays on the same build at both widths. Their listeners also closed.
Three focused checks failed before the change. The Linux candidate passed
all 254 JavaScript tests, 16 focused checks with CRLF source and 358
compiled layout and zoom checks. The browser trials made no model or
external requests.

The Windows browser job at `a54064bf` passed 143 cases and failed two,
with four filtered out. A fixture socket failed to connect and one
navigation reply timed out. Both cases passed at `b7020ceb`, which
passed all 145 selected cases and uploaded artifact 15889323650.
The coverage job passed 1,723 Rust workspace tests with 468 ignored
and uploaded artifact 15891105169.
[Earlier Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47421429307/job/145350676930) · [Passing Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47422716163/job/145355145585) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47422716043/job/145355194263)

The optimized Windows build at `b7020ceb` passed 358 compiled layout
and zoom checks. The encrypted restore recovered 14 files totaling
36,082,312 bytes, including five PDFs. It verified nine packet files
and the 14,346,385-byte draft. The tracker matched after restore and
all three listeners closed. All five CI jobs passed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47422716163/job/145355145716)

The W3C button guidance documents Enter and Space for activation and
disabled state for an unavailable action. The fixture used the native
button and exercised Enter through the interrupted and confirmed replies.
[W3C button pattern](https://www.w3.org/WAI/ARIA/apg/patterns/button/) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/d2aad862102cdc980248d69c7281c5e42cb06282)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `292f70346460b440b53f6a46f44f696b3b948e4ba0428ae38cfbed871958c14c` |
| Earlier browser replay | `1fc7130683d78b642960c10c34408ff9c6cff0fe429e1b642c9d3c20cca5c0eb` |
| Updated browser replay | `43a69541560eef91a05efe0be3e360004fdb7f8a3c3fc77fb20a15822da08223` |
| Saved-read and partial-save replay | `21e8afb77af5ceadc546f583571420b48a537f3fab65eecbd5796dcea7a09f8d` |
| Compiled layout matrix | `85c62f793c09945c77bd3913c081ade61f06f95b96335cd0426a17a57f65ec77` |
| Earlier focused failures | `d7e53defc383706e44627a98d68b483f6730df59dd8c1af35fd928f33d648efd` |
| JavaScript suite | `77825d39d512655e3b8fc32e9f9fdbdd6b48f9b515f22a79b24cbea798b88b9b` |
| CRLF-source recovery tests | `ace5cd8cbc201ff863251137079cefb1cd6f051ff949d2bbd06b03d00fd9bbd6` |
| W3C button reference capture | `6b74ac01722a9c4083a08b51f102f80ad8b824223888d30a3e2ab9335a194b96` |

## Checking the build recorded by interrupted qualification

4 December 2026 · R02

The compiled preparation grader now validates the app and browser
hashes on every receipt that carries them. It retains the pair on an
unscored interruption row and refuses a combined report when pairs
disagree. Older interruption receipts without either executable hash
can still account for their cases.
[Independent grader](../../tools/summarize_form_panel.py) · [Run and regrade procedure](../FORM_EVALUATION.md#sequential-native-panel-runs)

The CPU replay reverified all 102 frozen inputs, then ran the original
and updated grading commands on two fictional segments. The earlier
command accepted two interruptions that carried different browser
hashes. The updated command refused that pair in both orders and
refused a malformed or incomplete pair. With matching hashes it
retained the original receipt bytes, accounted for both interruptions
and reported 82 missing receipts and zero native scores out of 84.
The fixture started no model. The focused suites passed 69 tests.
The Python 3.13 tools suite passed 190 tests with 20 skipped. Its
download fixtures used a temporary volume with the required disk
reserve after the checkout volume fell below that reserve.

MLflow associates parameters and artifacts with their individual run.
This replay applied the same run-level attribution to app and browser
identity before combining independently retained outcomes.
[MLflow tracking documentation](https://mlflow.org/docs/latest/ml/tracking/) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/8380e265bf9a4affe578bf175641ef8b2f970de8)

| Evidence | SHA-256 |
| --- | --- |
| Paired CLI replay | `4cdcf59d9e0cafc468b92275bebcf590ca9d9c2c570d2a6ec31cccdc26981f94` |
| Earlier focused failure | `06ca103607dbf9b5cd5f56a529c35ed485203d1ca2aa709df1c194b6caa00e5f` |
| Focused suite | `12baa5c9f82c8d233367555e44dab55acf9c4b352c6bb8ce7fc4b345e4cf9e62` |
| Tools suite | `8995f0140a1bf394a7f77fa136bfd4105fa8c1a63cc11645bc7aecf995fae907` |
| MLflow reference capture | `af36bf2126dc0ffb1b796ee3088459a3c1ba3758d40770760066c33abdbda877` |

## Publishing a complete qualification summary

4 December 2026 · R02

The grader writes and flushes the complete JSON in a sibling staging
directory before it publishes the requested report. Publication
requires an unused output path. Windows uses a rename that refuses
an existing file. POSIX uses a same-filesystem hard link to give the
publication the same behavior.
[Grader command](../../tools/summarize_form_panel.py) · [Output procedure](../FORM_EVALUATION.md#sequential-native-panel-runs) · [Python file operations](https://docs.python.org/3.13/library/os.html#os.rename)

A controlled process exit during real CLI serialization left a
10-byte partial report at the earlier command's final path. Its retry
failed because the path already existed. The updated command left the
partial bytes in staging and could retry at the original destination.
Successful outputs matched byte for byte. A further attempt to use the
same path left the published report unchanged. All 84 planned cases
remained unscored in the fixture, which started no model.

The two publication regressions checked recovery after a failed write
and preservation of a report published while another run was staging.
Two separate CLI processes also staged reports for the same path.
One published its complete report. The other returned an existing
destination error and both staging directories were cleaned up.
The focused suite passed 71 tests. Python 3.13 passed 192 tools tests
with 20 skipped using an isolated volume for the download fixtures.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/cd8e2a3a859ca8ca9251f5a90356f9a00e3adbf5)

The grader's argument and result contracts were expanded at
`4299a4bf`. The executable Python syntax tree matched the prior
revision. The CLI then verified all 102 opening archives, produced
the same release intake report bytes and recorded zero native scores.
[Grader contract checkpoint](https://github.com/strmt7/smart-job-seeker/commit/4299a4bf3c2d1de61a1cc928774d013128980f47)

The Windows tools job at `b7c5dc16` passed 210 tests with two skipped.
It passed both publication regressions and the interrupted receipt
identity regression.
[Windows tools job](https://github.com/strmt7/smart-job-seeker/actions/runs/47425631809/job/145365272770)

| Evidence | SHA-256 |
| --- | --- |
| Paired CLI replay | `32b48653d704c6730b203ddf1e3f32324363a552aea57cd06a374ca55c081262` |
| Concurrent CLI publication | `68db9721460c36a13f2443e11a60b0983a0695d9f6d7fdf59824858806db8f94` |
| Published report | `a66429de6071a35a9e688c384ee1218dcbb63284f8c08e61b2d9ea34a7962757` |
| Release intake report | `1af11badfd5346e021313a44d4c3fc44d7ec094f8d5e4925e0ec3114a7618eaf` |
| Grader syntax comparison | `49d16d9719bdeec9ec03f9bb7aa08b8b5bcd6602675b19d84b11e7881edeefd0` |
| Earlier focused failures | `0137adcbfaa059aca0dc96e6e30c0a05cc04370d7f0abadc677a97ebe7d1e2c9` |
| Focused suite | `70ad88a0e0afe7eae4d9fede545bbd546f335eadf6a375a9a97ab0ecbead21c4` |
| Tools suite | `d8cabaca761b7604aa144dc519b87fedd83cc250d838e692869f61135bf44852` |
| Python file operations capture | `de93175a65670a60e22afecbb4f0e911fbb7c5f2b974e7216a56f721c43797a8` |

## Keeping one runtime package through qualification

4 December 2026 · R02

The controller binds the SHA-256 of the selected package manifest at
the start of a panel segment. It checks the manifest before allocating
another case and verifies the exact bytes it reads for runtime staging.
The receipt records the package identity after staging succeeds. The
resume command checks any recorded identity against the selected
package, and the grader compares the retained identities when it joins
segments. Earlier receipts can still be read when they have no package
digest.
[Preparation launcher](../../tools/qualify_preparation_ui.py) · [Independent grader](../../tools/summarize_form_panel.py) · [Panel procedure](../FORM_EVALUATION.md#sequential-native-panel-runs)

A controlled CPU fixture reverified all 102 frozen inputs. After the
first simulated case, it replaced the selected package manifest. The
earlier runner allocated and launched the second case. The updated
runner stopped before allocation. It refused to resume with the
replacement, resumed with the original package and preserved the
first receipt byte for byte. The grader refused the mismatched pair
and accounted for two matching receipts, 82 missing receipts and
zero native scores. The verified release-intake report matched its
previous bytes. The fixture started no model.

The focused suite passed 74 tests. The Python 3.13 tools suite passed
195 tests with 20 skipped, using an isolated volume for download
fixtures. Inspect's evaluation set procedure separately documents
continuation from earlier runs while retaining the planned sample
selection.
[Inspect evaluation sets](https://inspect.aisi.org.uk/eval-sets.html) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/8a5318d8c8a6c3dd68b5916e38b31770e571e1e9)

The hosted Windows tools job at `79eab0c2` passed 213 tests with two
skipped. The suite passed the case allocation, resume, staging and
grading checks for package identity.
[Windows tools job](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772876/job/145376198490)

| Evidence | SHA-256 |
| --- | --- |
| Controlled panel replay | `2112773e5563b22c43442fdf2fecaea58bac4e3d00bb40eff3af9ef067645339` |
| Focused suite | `3b40b081dc542ebf4758eaafe77d38a8c15f07423b7239fc70ed5dedae53349e` |
| Tools suite | `d58666d3e03af35a7e67af6f0a080918583425b2844ce0a40bf95b084b18751e` |
| Release intake report | `1af11badfd5346e021313a44d4c3fc44d7ec094f8d5e4925e0ec3114a7618eaf` |
| Inspect reference capture | `57b4032e9e9ef76bab7a6a8a04ae58c00af6484b5773c946ab2751c2b21cf487` |

## Opening the static section-label fixture locally

4 December 2026 · R03

The Windows browser job at `b7c5dc16` passed 144 cases, with one
failure and four filtered out. The section-label budget test timed
out waiting for the navigation reply before reaching its assertions.
Windows coverage passed 1,723 tests with 468 ignored.
[Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47425631809/job/145365273273) · [Windows coverage job](https://github.com/strmt7/smart-job-seeker/actions/runs/47425631923/job/145365274449)

The separate release build at `b7c5dc16` passed 358 layout and zoom
checks. Its encrypted restore recovered 14 files totaling 36,082,312
bytes, including five PDFs. It verified nine packet entries and the
14,346,385-byte draft. The tracker matched and all three listeners closed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47425631809/job/145365273186)

The test now opens its generated HTML from a temporary file.
It still sees twelve fields, resolves the first ten groups, reports
the last two for review and checks the same schema and notices across
three rescans. The previous HTTP fixture passed once on pinned Chrome
for Testing 156.0.8078.4. The file fixture passed four times on the
same executable, and the adjacent ambiguous-label case also passed.
The Cloud system browser blocked local file navigation, including
in an existing file fixture. The cause of the earlier Windows timeout
remains open.
[Browser regression fixture](../../crates/waypoint_browser/tests/cdp_live.rs) · [Rust file URL API](https://docs.rs/url/latest/url/struct.Url.html#method.from_file_path) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/90ca7c1823c3e8ed043716659d8e5ae2e33f08fa)

At `79eab0c2` the file fixture passed in the Windows browser job.
The job passed all 145 selected cases with four filtered out and
published artifact 15891682639. Windows coverage passed 1,723 Rust
tests with 468 ignored and published artifact 15892868576.
[Windows file fixture result](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772876/job/145376198786) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772900/job/145376198883)

The optimized Windows build at `79eab0c2` passed 358 compiled layout
and zoom checks. The encrypted restore recovered 14 files totaling
36,082,312 bytes, including five PDFs. It verified nine packet files
and the 14,346,385-byte draft. The tracker matched after restore and
all three listeners closed. All five CI jobs passed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772876/job/145376198676)

| Evidence | SHA-256 |
| --- | --- |
| Pinned Chromium HTTP trial | `a184b816c875e25b367df0369ad9f009ff9fbe2f50c01bb029500e9a1cb6b8cf` |
| Pinned Chromium file trial | `361c6a292831b02603f861d1c012534e6722f417d2076f6e2f03a289b569a967` |
| File fixture repeats | `9b400f0e787999c26107601f1eb480089b5617ccd08c6ebd70c563ecbb60b20f` |
| Rust file URL reference capture | `9b9eaa000f6c70fb28b5be5095431cb091f687104d3550300f9803c4d7c77932` |

## Keeping workspace folder edits during status reads

4 December 2026 · R12

The workspace folder control separates the active folder reported at
startup, the folder confirmed for the next restart and the text still
being edited. A delayed startup response updates the active status
without replacing a newer edit or an accepted save. An incomplete
save reply leaves the requested path available to retry. A process
override continues to display the temporary folder and locks saving.
[Storage control](../../apps/web_app/web/app.js) · [Persistent setting](../../apps/web_app/src/storage_settings.rs)

The earlier compiled app overwrote a folder typed during a held read.
It also reported a forced status error after the real save route had
already written the setting. The updated app preserved the typed
folder, confirmed the real save with one status request, and kept
newer input while both replies were pending. Both widths verified
the temporary override and cold restart into the exact selected
folder. The original workspace marker remained in its original
location. All ten app listeners closed. No model or external
request ran in the paired browsers.

Linux passed 259 JavaScript tests, including all six focused cases
with CRLF browser source. The optimized build passed 358 layout
and zoom checks. The browser's input event provides the edit signal
separately from programmatic assignment of a server value.
[Browser input event](https://developer.mozilla.org/en-US/docs/Web/API/Element/input_event) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/c46707eab452c05a974767eefd46e5420471f0bf)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `92110008447f4cc189ef0a253655051b2785d9d2823af4bb9589c5bd01e9ae3a` |
| Earlier browser replay | `d9037e3c6340e01240b067db2459427564fcacff1391d2a8584455efe3d009e5` |
| Updated browser replay | `b46c67b3ab6cc72754ae10528d8c450e40c3154aca13b087380a0657cffbbc76` |
| Compiled layout matrix | `875257584f942974107d94cdb6695be39749e5d9f951656bed81403ec11d26a9` |
| Earlier focused failures | `c803bb139d038540be1dc04c0376e0b41d0b90cd6fb5360db93055abc9741bbe` |
| JavaScript suite | `c15fa5132f807c719d578803da4faf9db755bf9315157dae62bcdc4b1da88c29` |
| CRLF-source tests | `d668a7e513a363b9138081039d3d48a979d5c42c27a684150cc477715382307c` |
| Input event reference | `ecfe0e8df4376af9689faeaefcad4ccfccae0889552ad647680dcc60dcf567fd` |

## Resuming the opening screen after page restoration

4 December 2026 · R12

When an opening page returns from browser history with its state
preserved, the controller starts a fresh status read. A prior request
can finish after restoration. Its version keeps that reply from
changing the current status or scheduling another poll. Only the
Try again control issues a workspace retry.
[Opening controller](../../apps/web_app/web/workspace-opening.js) · [Workspace startup routes](../../apps/web_app/src/workspace_start.rs) · [Page restoration event](https://developer.mozilla.org/en-US/docs/Web/API/Window/pageshow_event)

The paired compiled browsers opened the native recovery page against
an invalid setting in a disposable profile. The fixture simulated
the browser's departure and restoration events with a poll still
pending. The earlier page stayed in its opening state. The updated
page requested fresh status and ignored a delayed ready reply. At
both tested widths, the fixture corrected the setting and opened the
exact workspace through one actual retry. Both listeners closed.
The runs started no model and sent no external requests.

The JavaScript suite passed 263 tests. Four focused checks passed
with CRLF source. Three of those checks reproduced failures in the
earlier controller. The same optimized build passed all 358 layout
and zoom checks. The eight workspace folder replays passed on this
executable as well, including two cold restarts. The independent CPU
preflight reverified 102 frozen form inputs for the release panel.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/d73d8d2481ce6e33ee1e8a6f620ae1b3eaf4169b)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `bd14f7b4237a1693093a03278942d6aa0128a48b48c3c118e208372c666dfd6c` |
| Earlier browser replay | `ca0f585df4790e0ef769e2c621799237c1ddbad067ca0d9b081d5c66e2892bd2` |
| Updated browser replay | `ff839b00f28c9b9623c733ed7d6fa49cb2784a5c713bca15dfbfe888c2be8daf` |
| Workspace folder replay on the same build | `8b7e664554e7e7bc4fae82cab2fca79f8f23b5b1b89d6ccc9ea66793a32cf9ac` |
| Compiled layout matrix | `471df7e53f7754b58c737e01d1fa6439df7a99472a2bfb9aabee2c153c1df463` |
| Earlier focused failures | `41ee925ff45d81360dfa984c37abd191eb47ea7857633e9584e039023f46a346` |
| JavaScript suite | `825db3a269ed5281a3a132869f8dd4f45ca29d6f2a975c012e85a462fa0aec7c` |
| CRLF-source tests | `e89f7c993f3a159f8dd665afa77f4d38c896c3a92f1e5e1d323f33a3dd00ca4b` |
| Page restoration reference | `55e4e918d1c27c5b445a3d00a76cbd728caab48fb730f9e2c626b56988dd0f83` |

## Recovering a form navigation task after incomplete replies

4 December 2026 · R03

The application links, current-page rescan and active review resume
share a start controller. The controller records a task only after
the route returns its ID. When collection receives an incomplete
reply, it keeps the known task available for another status read.
A completed review must carry its session, origin and field
observations before the client attempts to open it.
[Browser navigation controller](../../apps/web_app/web/app.js) · [Form navigation routes](../../apps/web_app/src/form_navigation_routes.rs)

The compiled replay returned an incomplete navigation response and
then interrupted the session lookup. The earlier app erased the task
ID. The updated app retained it and collected the exact result after
the user retried the lookup. With an incomplete start response, the
earlier app sent a status request without an ID. The updated app
waited for the owner to identify the task. Both candidate widths
used one start per trial. All four candidate listeners closed. The
replay simulated local form worker replies and started no model or
external request.

The Linux JavaScript suite passed 268 tests, including the 19 focused
checks with CRLF browser source. The successful HTTP responses in the
fixture carried valid JSON with incomplete task data.
[JSON response parsing](https://developer.mozilla.org/en-US/docs/Web/API/Response/json) · [Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/8046b2a58f243f727133c6cb2858810fb8c93d9d)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `fe63414b0f511fe57ef9d010e08feaf858a074f2ed9579bb74de818a9e0f1a72` |
| Earlier browser replay | `b6084f6ab7b0e0d02ef44330efcedee3b024fe2b9193327e5be4687a53de2b7f` |
| Updated browser replay | `51c19346cae24519b2036ee1c702f6e88c753320f4228cf473ddfbab6613f876` |
| Earlier focused failures | `5b3cb7bb2b969e78ac82a483643c10f8cfa8c392989a1a6ce86120156ab09b77` |
| JavaScript suite | `59262d98db2665b343449677143aae8126d34086d857e345b7e43a699ca8d68c` |
| CRLF-source tests | `abbe9b9b7db75096da29bbbf2fe893dab35044eed86b95602eea21b488e31b1e` |
| JSON parsing reference | `fa15a988b8029f52b6f437230c4420f0821fbe97bcd04733b358d102bee4ef97` |

## Recovering an admitted form inspection

4 December 2026 · R03

A queued inspection keeps its task ID when a status reply is incomplete.
Inspection and navigation share the status validation. A complete reply
includes a session, an origin and the arrays needed for field review.
The queue advances after the exact resulting review opens.
[Browser form collection](../../apps/web_app/web/app.js)

At `520b943d`, the compiled fixture returned an incomplete status reply,
then reloaded the tab. The previous build lost its saved task and made
no further status read. At both candidate widths, the browser polled the
same task twice and read its review context once. It made zero inspection
start requests. All 269 JavaScript tests, 20 CRLF-source checks, four
navigation rechecks and 358 compiled layout and zoom checks passed.
[Status recovery checkpoint](https://github.com/strmt7/smart-job-seeker/commit/520b943d46e4f8644b6583521d25245162f5f1a2)

At `720a1cdd`, the saved-job, source-page, queued and visible-browser
inspection starts share the navigation admission check. The fixture
shortlisted two fictional jobs in the compiled app, opened the first
from the queue, withheld the start ID and interrupted the first session
lookup. The earlier build wrote an invalid receipt and sent one poll
without a task ID. At 1,280 and 412 pixels, the candidate made no such
poll and left both roles in the queue while waiting for recovery.
After retrying the lookup, it resumed the owner-held task, opened its
review and advanced the first role once. Each candidate trial made one
start attempt, one status read and one review-context read. Both listeners
closed. All 270 JavaScript tests, 23 CRLF-source checks and 358 compiled
layout and zoom checks passed. The same executable also passed four
navigation recovery trials and two inspection reload trials.
[Admission checkpoint](https://github.com/strmt7/smart-job-seeker/commit/720a1cddf2c81f270743d2cc03f093547df3f2aa)

The compiled replays used controlled form worker replies. They recorded
zero model starts and zero external requests.

| Evidence | SHA-256 |
| --- | --- |
| Status recovery executable | `d08311f3f329beea58d3b5036ee7901cdedfb651587a5f148a8a3625407b08f4` |
| Status recovery baseline | `f72ace80da6a49fa43af0c8c028b16a3f87cfc489fd0cb143a268399acc38b48` |
| Status recovery candidate | `44b549a4c5f82fa87b100d7b2f769c2810549621717d30e1d965ee1b4bbf914c` |
| Status recovery layout matrix | `cf4004f46c23ec921a2f2840d36da922e0ff4cbd1c0977a94ae258e6b48d6be8` |
| Admission recovery executable | `1184bc2d71075b5fc87d7b0d569149cbf482ab2b808759b3b665ec637b6328f6` |
| Admission recovery baseline | `40c6b16e52b5ff15f837526ff5cacc65ca67eacbee6c5ead63fca9c11329ea03` |
| Admission recovery candidate | `04e826a5272f955c640e84f61137c2f297757605fe817b6c6e70561bb77e85d1` |
| Admission JavaScript suite | `c0973769f65ce3b54b5bf0d06df00a89c6bded80edfbab7d7e2c598d199c8059` |
| Admission CRLF-source tests | `c765b854f248b7c3248ee62c772076c8383f89eaddcaa49a66b4598c749f6080` |
| Admission layout matrix | `8981b54313c3e4b1e056da73ab4d9155d7c4aec609c3d83b7520447c95e1be57` |
| Same executable, navigation recovery | `35f2ea3e9a4a06a6e51c538ebb4c369e21652190901ccf83663897f5dca72a03` |
| Same executable, inspection reload | `b9b7c54c2f13e9e52a9eef1cff5d00d46d561f61dc8905c79220ff54374bb94e` |

## Windows build and restore after workspace recovery

4 December 2026 · `68a82423`

All five hosted CI jobs passed. The browser job ran 145 selected
cases, with four filtered. The optimized Windows executable passed
358 layout and browser zoom cases. The encrypted restore verified
14 workspace files totaling 36,082,312 bytes, five PDFs and nine
packet files. The restored draft measured 14,346,385 bytes. A missing
key blocked reads and writes, and restoring the key reopened the draft.
The original, relocated and missing-key app listeners closed. Windows
coverage passed 1,723 Rust tests with 468 ignored.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47431869195) · [Hosted browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47431869009/job/145386945179) · [Windows build and restore job](https://github.com/strmt7/smart-job-seeker/actions/runs/47431869009/job/145386945311)

| Evidence | Identifier |
| --- | --- |
| Windows executable SHA-256 | `cb006c09029e5baba8ae40ac9ad5fd570a759dbdeffba5ba733343cc792ee9d8` |
| Layout matrix SHA-256 | `45f2a0435a89f464c8c8ded2bcc0744c3d651df36bad6e8417707fdb1effb3b2` |
| Restored manifest SHA-256 | `1393dd3a4c0a2a5c9f64fcf8b37d6d7af47d861f60e890deb22363de69410309` |
| Browser qualification artifact | `15893910360` |
| Layout qualification artifact | `15894033125` |
| Rust coverage artifact | `15895068098` (958,144 archive bytes) |

## Retrying the session check before opening the next role

4 December 2026 · R03

An incomplete session response keeps the review queue disabled. The
browser requires a Boolean active state and the identifiers for the
returned branch. If the lookup fails, retry uses the same Applications
panel. OpenAPI 3.2 distinguishes a branch discriminator from validation
of its contents. JSON Schema documents the required properties for each
conditional branch.
[Session owner](../../apps/web_app/src/form_inspection_routes.rs) · [OpenAPI 3.2](https://spec.openapis.org/oas/v3.2.0.html#discriminator-object) · [JSON Schema conditional validation](https://json-schema.org/understanding-json-schema/reference/conditionals)

The earlier compiled app enabled inspection after an empty session
response. The updated app kept it disabled after an empty response and
after an active response without a session ID at both widths. Retrying
identified one fictional existing review. Closing its exact session
enabled inspection for the same waiting role. Each candidate trial made
two status reads and one close request. The four listeners closed and
the fixture made zero inspection starts, model starts or external
requests. The owner replies were controlled.

Linux passed 270 JavaScript tests, 23 focused checks with CRLF source,
and 358 layout and zoom checks. The separate frozen corpus preflight
verified 18 development and 84 held-out inputs. It produced zero native
scores.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/4dbbfa3ff18e5e9278db8ff1cd901d06420534cf)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `f37f443db24e7800ae3f6b662e646bccfd726fd0dc09826737a2e8efc5201a7c` |
| Earlier browser trial | `7fe414108651df7bcc7e61489363f128e4d5b18670500a4794f4e8cb5a835ed4` |
| Candidate browser trials | `81832590979cd9e9b8012b7acab2a57717805abc483452b896ee603dc7279ca0` |
| Earlier focused failure | `eb5617d57125cb97de868fcb588a43b44687ab192a634d8314a2dcc867ec6a4b` |
| JavaScript suite | `7d01b0c6f17d868cc8d40cfb50f9e5701c404332a5b1f32e556a6c424adced31` |
| CRLF-source tests | `f72fb519417b1fed690619d49a938761058b8ece8fe43f7c92371813eff10a97` |
| Compiled layout matrix | `75eab0edca5d6c5afca352df6368b170940aa0c474f9a5833ef6c96ace03aa44` |
| Frozen corpus preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |
| OpenAPI 3.2 capture | `126c1301a50f0f5f008762c28332b493c61a03b3ecad2dee366fb4617387f9bc` |
| JSON Schema capture | `ac15b1917886b723be88e9d8736a608c43c6aa81966002a75101ec8d8796f1ad` |

## Keeping the next inspection behind pending navigation

4 December 2026 · R03

The next queued inspection waits while the current navigation is pending.
A terminal failure or a missing navigation task during startup triggers
a fresh session check. A malformed pending inspection or navigation
receipt also leaves the queue disabled until a complete reply arrives.
[Browser controller](../../apps/web_app/web/app.js) · [Inspection owner](../../apps/web_app/src/form_inspection_routes.rs)

The earlier compiled app offered the next inspection when the server
identified a navigation task and when the tab already held its receipt.
It left a stale recovery control after the tab's task disappeared. In
the updated app, both widths waited through the exact task's running
reply. One scenario supplied a recorded failure and the other reported
the saved task missing. A fresh lookup then cleared the recovery control
and enabled the same queued role. Each candidate trial made two session
reads and two reads for the exact navigation task. All four listeners
closed. The trials used controlled local replies and recorded zero
inspection starts, model starts or external requests.

Linux passed 271 JavaScript tests, 24 CRLF-source checks, and 358 layout
and zoom checks. The same executable also passed four navigation reply
recovery trials and two inspection admission trials. In two further
trials, the actual Rust idle session reply enabled the queue without
a model start.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/606c7da919032d5b498d2a7f14f1cc5c2425b312)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `5ec339a8a354257c253d286430fb4202c32c618b85646c9600a126a0bf3ec5a8` |
| Earlier browser trials | `dc65fd217420ac6e934620dd35669dd02a0e6b4b9eeb769c5c38af686c9a07c7` |
| Candidate browser trials | `1fd17570e4acfb6c5780b34f0d1edc0d80a39a061b914847c3de2776418df40b` |
| Earlier focused failures | `a69291ede432f77c7cbadd3aadbd7bf297e3e88ae00933b1e8a60a7e6df70a91` |
| JavaScript suite | `2c5af5209ee88295c8bec53af9e8370e3b7cff7c1448368bfbc6247ef3b3f3b4` |
| CRLF-source tests | `b9daee86e14c756e440b44478807509b765a75b5a60a8192154687331432390e` |
| Compiled layout matrix | `11b2158c1c09e7ba04bda355e5df6ce29f9d04f2b50a19dc4de2a830a197dceb` |
| Same executable, navigation reply recovery | `1bfc991eeb1a806b556757bc5bf0988152a257e135380969917824a87adcbcb8` |
| Same executable, inspection admission recovery | `ca780f73c6c8a40f590f6c02141bddb64647bc87bf4150e1ac1fca97fb60eccb` |
| Same executable, idle Rust session | `9db385a73cf70530d157412a34551ff9ba9a9e7e9f988fecb834a767f45e4e5b` |

## Checking what happened after an incomplete form close reply

4 December 2026 · R03

The client checks the close acknowledgement for the exact review before
clearing its state or starting a visible handoff. When the reply is
incomplete, it reads the owner again. This follows HTTP guidance to
establish what happened before retrying a state-changing request.
[Close owner](../../apps/web_app/src/form_inspection_routes.rs) · [HTTP idempotent methods and retries](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

The earlier compiled app treated an empty reply as a close. It unlocked
the queue without checking the owner and attempted a visible inspection
after an unacknowledged close. The updated app kept the queue disabled
when the owner still held the review. An explicit second close received
a valid acknowledgement. In a separate trial, the first status lookup
failed and **Retry session check** confirmed the idle owner. That result
cleared the exact recovered inspection receipt and kept its queue entry.

The preview close also checked the owner after the incomplete reply.
When the owner confirmed the session had ended, the preview kept the
answers visible with its controls disabled. The visible handoff made no
inspection request after the incomplete reply and left the still-active
review open. Eight candidate trials passed across 1,280 and 412 pixels.
They used controlled worker replies and made zero automatic close retries,
model starts or external requests. All eight listeners closed.

Linux passed 271 JavaScript tests, 24 CRLF-source checks, and 358 layout
and zoom checks.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/24e18342d8e81fbc3b5f7af9f36d8a693c18815e)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `10e683a30d5e8f49042888a9a6b293138143384786d19b2f2a841df89ab31453` |
| Earlier browser trials | `71cbd5adc1e622749ff1d79b84064490991c6687340099707a175865993e1e5b` |
| Candidate browser trials | `7d08c985f22aafafd98134a1151e5772c79b4d74ec9bd02e239020102d06367c` |
| Earlier focused failures | `a95eae4b116eec2a3acb87e164cdb1b07a8a2ff58baa8cd0fa807077d0f49a07` |
| JavaScript suite | `36d53cbddf8c380cd7ff6f413ec2d6bad250655a61676d144f718e60b0dbb155` |
| CRLF-source tests | `96534c57854edbb15444f1ced7c7f8f3a967099aa1c6ff0bbeea02c3f33b7a34` |
| Compiled layout matrix | `adc06751f8a8383e9ce7b85537e458596a8dbe169f02cd23e4acf3c83117e961` |
| RFC 9110 capture | `90b4521371ec996cd469f7d89a245106ec69bf52ddf30adcd0be936b9eb1dede` |

## Windows build and restore after form receipt recovery

4 December 2026 · `6facbf9f`

All five hosted CI jobs passed. Windows passed 145 selected browser
checks and 1,723 coverage tests with 468 ignored. The optimized build
passed 358 layout and zoom cases. The encrypted restore verified
14 files totaling 36,082,312 bytes, five PDFs and nine packet files.
The restored draft measured 14,346,385 bytes. All three listeners closed.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47435145611/job/145398278684) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47435145493)

| Evidence | Identifier |
| --- | --- |
| Windows executable SHA-256 | `f41eece6cf8c29d7c9973e969c8f504c8c4f515c24751641c1ce650c66442b55` |
| Layout matrix SHA-256 | `ecf7e1b8e2c80bbdc3afa9d4fb9f69af0241f86b4a44f56e0575d51bc92200ec` |
| Restored manifest SHA-256 | `06ac3e386d9610aa0b7bc2b00b510132e9bfe342b83002ca959eaf765a6b1c5c` |
| Layout artifact | `15895444695` |
| Coverage artifact | `15895148930` |

## Rechecking the owner after a failed startup inspection

4 December 2026 · R03

A saved inspection may disappear or end before the browser restores it.
The startup collector now checks the current owner before releasing the
queue. A newer active review keeps the next role disabled. An unavailable
lookup leaves the same role waiting and offers **Retry session check**.
[Browser controller](../../apps/web_app/web/app.js)

The earlier optimized app left a stale **Resume pending form inspection**
control and enabled the queue after the saved task failed. The updated
app requested the same task once in each trial. In one scenario the
owner reported a newer review, and closing that exact session reopened
the queue. In the other, a failed owner lookup left the queue disabled
until retry confirmed idle. Both variants passed at 1,280 and 412
pixels. Each used the same waiting role, made zero new inspection
requests and cleared its stale recovery control. All four listeners
closed. The controlled trials made zero model starts or external requests.

Linux passed 272 JavaScript tests, 25 CRLF-source checks and 358 layout
and zoom checks. The same executable also passed eight close-recovery
browser trials.
[Code checkpoint](https://github.com/strmt7/smart-job-seeker/commit/4dee17ad18b4dd46672a831df0e763b6211598ec)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `b8e8e2ffd8b4284353fb619d370a3add82937139aa9c6f7bcd122c168abec269` |
| Earlier browser trials | `bd76f0ed0f36cb394e5759fc1c4a57a53bf98c83368b44f292e46ac955fdb9fe` |
| Candidate browser trials | `33e87470f1476fa57001e8dcc779a60a8465e85b9941a9ad95a849639fc60df6` |
| Earlier focused failure | `93d20be2fa606ea9244e003d121154f35ac531d8362ff935a60e525c4720b287` |
| JavaScript suite | `6adb85fcecd9c3230fd6da15432374a56a15468c75c019a6aba5b5b2371d2364` |
| CRLF-source tests | `6cb6b3fca0a40f6fbcaf282717dbf12fc2de313e9cef09134cf6be9b25f28948` |
| Compiled layout matrix | `32a3a58c34e75f831bf537991885fa8f51e14b75fda43b9160406b999528bf7d` |
| Same executable, close recovery | `07188f1a65d1671fde2eee50339b5376c216507a6aa21f25e8216765a7464c23` |

## Testing the package reserve with fictional files

4 December 2026 · CPU tools

The Linux checkout's available disk space was below the worker's
2 GiB reserve. Four package transfer fixture assertions failed and four
tests raised reserve errors before reaching the behavior under test.
The updated fixtures supply the exact capacity required for the two
fictional files and the reserve. The low-capacity case supplies one byte
less and verifies that the worker makes zero network requests. Transfer,
resume, copy, and digest assertions run on the same checkout. The full
Python 3.13 suite passed 195 tests with 20 skipped. A separate intake
preflight reverified all 102 frozen cases and produced zero native scores.
[Package transfer fixture](../../tools/tests/test_native_model_download.py) · [Test checkpoint](https://github.com/strmt7/smart-job-seeker/commit/737ba5d4bf739d2d4c35db2498a91504e15602e2)

| Evidence | SHA-256 |
| --- | --- |
| Earlier tools suite | `930782cf03473eb4d128371e21cb9826219ab7ad789aae669b360939e41424d1` |
| Updated tools suite | `0a4dd98d71d7961e212b305537c381760727ed387161101a868442c40a50702d` |
| Intake preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |

## Recovering a page capture after an incomplete reply

4 December 2026 · R03

The capture button and startup recovery collect the same owner-held
task. The browser records a receipt with both the task and its review
session. An incomplete result keeps that receipt available. A restored
tab provides a status retry and presents capture status in a polite live
region.
[Capture owner](../../apps/web_app/src/form_capture_task.rs) · [WCAG status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

The earlier executable sent one status request without a task ID after
an incomplete start reply. The updated app made one start and zero
taskless status requests at both widths. The capture button then
recovered the exact task and displayed its result. In the separate
startup trial, the earlier app marked an incomplete result as seen
and erased its receipt. The updated app kept the receipt and collected
the same result with the status retry. No new capture started in the
startup trials. All four listeners closed. The paired browser tests
used controlled capture replies and made zero model or external
requests.

Linux passed 280 JavaScript tests, 34 focused checks with CRLF source
and 358 compiled layout and zoom checks. A separate test in the
previously built Rust test executable passed the stable page, profile
change and unstable page scenarios. Its first run hit Chromium's
Unix socket path limit. Chromium reproduced the error with the long
temporary directory, and the same native test passed with a short
private temporary directory.
[Page capture checkpoint](https://github.com/strmt7/smart-job-seeker/commit/63faa1674e35b4a5ad0ea87b957e2194b984f39e) · [Cloud browser checks](../CLOUD_DEVELOPMENT.md#check-the-compiled-linux-workspace-in-chromium)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `6454b2473d68c00dc2b39611b33c91bff72703ff27e5792900e9805592fd4238` |
| Earlier browser trials | `1e96fd7d499bfe4fef74387e0380fd7a0a66234cf1f909ba9595acbdf8b4a1f5` |
| Candidate browser trials | `7930b474647a619dc2a87d2559579ae1c36e2e01c0df4fce9ebe86d0ba2835cb` |
| Earlier focused failures | `e72628ef0c34312fba9e9afb2c48e8895596a9fcfd2bd30e8bf6f113d3e27782` |
| JavaScript suite | `0ee5a94dcbd8b81af3feae64594ea352f6f802197d9058c864aaeac66161f84f` |
| CRLF-source tests | `12281129d2d41191130194657854d01c9c55d3580d7af21dfd65f9b6f57481b4` |
| Compiled layout matrix | `555eb566c7f86eb10482664aff352bf1147ede8f5bb96af32bd621c01cd2fd4c` |
| WCAG status message capture | `1c3273b3464c53318cda916f83ee2624334d4abd76461df281b8bf59b036a1d9` |
| Existing native fixture with short temporary directory | `295134185796b33430bd94ef426733ae2c4d953d97a6365139923ab6d32aa955` |
| Chromium temporary path comparison | `18e5b87190626fcdd177fa35d1e0adcd7d0809978f93eaf509264552687f26b7` |

## Preserving the exact answer draft through incomplete replies

4 December 2026 · R04

Checkbox advice, live text drafts and browser recovery share the
answer collector. A live receipt identifies the review and field.
A complete reply must match that binding and carry an answer and
sources. Restored older receipts remain available for reference.
[Answer worker](../../apps/web_app/src/answer_task.rs) · [Browser collector](../../apps/web_app/web/app.js)

In the earlier executable, an incomplete checkbox status erased the
receipt. Using the same action again attempted a second start. The
updated app made one start and read the same task twice. In the text
trial, the earlier app offered a draft for another field. The updated
app waited for the matching reply. The field stayed untouched until
the user explicitly chose **Use this draft**. In the startup trial,
a legacy receipt survived an incomplete response and **Retry answer
status** recovered the same answer for reference without a new start.

All six controlled candidate trials passed at 1,280 and 412 pixels.
They used no automatic field writes, model starts or external requests.
Linux passed 284 JavaScript tests, 39 CRLF-source checks and 358
compiled layout and zoom checks. Four page capture recovery trials
also passed on the same executable. At this checkpoint, admission
recovery remained a separate acceptance case.
[Answer recovery checkpoint](https://github.com/strmt7/smart-job-seeker/commit/9151bbcbdc5e855ed27123b92184818656bcc54c)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `8c49221aa7b84282ac7d21c0507c51347f4ea36384ada3843d491d622f8b58a2` |
| Earlier browser trials | `32bd25a1665b5d38e21f1213f3a36b04a2f86dff5598fcc2c27a54cc4c6d5f10` |
| Candidate browser trials | `89705a1c480bd770d707ae49c0b4f6c11d9b67df3b3ef140563b8993d81a45de` |
| Earlier focused failures | `b9cb96310a1814c4a5beb24330905ad4880595459a6ed2a976745eafe1cce263` |
| JavaScript suite | `e82895a81834e46ab7bbd111492357afb306abf123b9eab5e5e7094aba88d2fa` |
| CRLF-source tests | `68bc5bfa986e17b802674e954d575c9db5539bdd99db22ca6e5e34e0e84f862e` |
| Compiled layout matrix | `a6b48f9b05886581774aac641c36d7fc663cf6683991e41bf20bc27d1df50568` |
| Same executable, page capture recovery | `17c44eb0146f63f33b494c06d3c966861b309e33a1c9ede7229666ff01f5e54f` |

## Recovering an answer after its start reply is lost

4 December 2026 · R04

The browser saves the answer task ID and review binding before sending
one start request. An interrupted or malformed acknowledgement leads
to a status read for the saved task. A definitive application refusal
clears the receipt. The Rust worker can reuse a live or last recently
collected admission within its retention period when the request's
purpose, session, field and input digest match.
[Answer worker](../../apps/web_app/src/answer_task.rs) · [Google AIP-155 request identification](https://google.aip.dev/155)

The earlier app lost the task after an empty or interrupted start reply.
When a reply contained the wrong ID, it polled that unrelated ID. In the
updated app, eight trials across 1,280 and 412 pixels made one start
and one exact status read each. The restored tab recovered the same
answer for reference after reloading before the first poll. The controlled
browser scenarios made zero model starts, external requests or field
writes. Each of the eight browser listeners closed.

Five separate requests went to the actual compiled Rust owner. It
refused an invalid admission ID, a review that had expired, and a
browser-assigned task without its review and field. The scoped lookup
and legacy task-only lookup both reported when their task was absent.
The same executable passed six earlier answer-status recovery trials
and all 358 layout and zoom checks. Linux passed 286 JavaScript tests
and 41 CRLF-source checks. The exact optimized Rust test executable
passed all 21 answer tests, then passed 992 app tests with 166 ignored.
The new replay test kept the same response before and after collection.
It refused changed review, field, evidence and task purpose. The same
test executable passed the native Chromium recapture fixture across
a stable page, a profile change and an unstable page. Intake preflight
verified all 102 frozen inputs and produced zero native scores.
[Answer admission checkpoint](https://github.com/strmt7/smart-job-seeker/commit/6fe2ab4285d75598d398cc5a0e8b651989d33e31)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `d2a6e3d88f2d70356a5f701e674686b3c9b71e6ac1ec0a3fddd61767a505f9ca` |
| Earlier browser trials | `b38dadc3b70b5f26ff41b01ac83caae16164eb07c19c64688daf974bdd1e4a48` |
| Candidate browser and HTTP trials | `0ce3dd1632f81f874dd647730ebf493e2d79263b1f6b329322459529f21a8696` |
| Earlier focused failure | `f5447f670fac7ea2a42bda1d9d0b088f6a6c615126a735caae9b5e1edf660fd5` |
| JavaScript suite | `4d233467fb20c4270570270165356c26634de7429c822424ae16d4930e0117b2` |
| CRLF-source tests | `59addfa81ffb78a0fc64a55507fc5806b3fc26c6326b362b5a01431ea5dd63da` |
| Compiled layout matrix | `cdc48e186fd87e289e58367a910e9d23884eab458df964c76140d17f24660738` |
| Same executable, answer status recovery | `4419256466fcd4412df68500f1833d6ba4169e0ac7697fca766e99e73b71cb07` |
| Request identification reference | `9f46656648b72974d70510d8f1a9e29daef0f166a8853ccb6398ab2f43e0059d` |
| Frozen intake preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |
| Optimized Rust test executable | `60131f346ff792fbc5d13079c4349405783cb754ce63e38943eecbfc5fc3af50` |
| Focused answer Rust tests | `21bd0c0efcdc9a41c581c335ec074a4a277a4296531585f580542a75dc95da82` |
| Complete Rust app tests | `4619693f3a92d37bb4580839dcc8b9b03b7f5b2c1616c749a61037bbbde6307a` |
| Native Chromium recapture fixture | `5d03ba1cdc7c931d067e11ca98a2ed7e78bc7a1bce9119875454f410c32dc3da` |

## Recovering link suggestions for the reviewed page

4 December 2026 · R04

The browser saves a request ID and the review session before sending the
ranking start. Its shared collector uses that receipt after a missing,
interrupted or unrelated acknowledgement. An incomplete or unrelated
status response leaves the receipt available for retry. The server reuses
a live or recently collected admission only when its session and page
snapshot match and resolves the model only for new work. The snapshot
covers the URL, form schema and eligible links. Completed rankings are
rechecked against the live page before collection.
[Ranking worker](../../apps/web_app/src/link_rank.rs) · [Google AIP-155 request identification](https://google.aip.dev/155)

Six controlled desktop trials reproduced the earlier behavior. Two sent
a status request with a missing or unrelated task ID. The browser lost an
accepted ranking after a transport failure or reload, retired the receipt
after an incomplete result and annotated a row using a result with a
different session.

Twelve trials of the updated executable covered those six cases at 1,280
and 412 pixels. Each started once. Four cases used one bound status read
at each width. The incomplete and unrelated status cases used two reads
of the original task after the user reached **Retry link suggestion status**.
A live result marked only the row with the exact label and URL. Reload
recovery displayed the older suggestions as reference text. The trials
sent zero open-link requests and started zero models. Twelve browser
listeners and the separate HTTP contract listener closed.
[W3C link purpose in context](https://www.w3.org/WAI/WCAG22/Understanding/link-purpose-in-context.html)

Five requests exercised the actual Rust endpoints outside the mocked
browser flow. They covered invalid and valid request IDs, missing review
scope, an absent bound task and an absent legacy task. The Rust tests
exercised retained admissions, session and digest changes, orphaned
workers, stale snapshots and partial coverage. The exact source passed
10 focused Rust tests, 993 app tests with 166 ignored and the opt-in
three-scenario Chromium recapture fixture. The compiled app passed all
358 layout and zoom checks and eight earlier answer-admission browser
trials. JavaScript passed 290 tests with 23 focused CRLF-source checks.
Preflight reverified all 102 frozen inputs. This checkpoint produced zero
native scores.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/4fc48f9bf6757194332a1580f10bf8a106e4de37)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `329ef953b354b01c04f157af9698b27aecbceded7922b9a61be730fba4c4214a` |
| Earlier browser trials | `173b420dc08a0df5c83d1000cdcf7dd171d8ac0b4b8dd58a41f0141515139ec6` |
| Candidate browser and HTTP trials | `ee30a178be973b127a48cc544dd42dec8aa4c4a5b0d1678b50a79064d2ed5653` |
| JavaScript suite | `76a325668f716b77bb3ba5f3be27fd83e5f36b6e7270daecbdb2ee072a76133b` |
| CRLF-source tests | `73d2e9a1380884dfb2c04da7e4cdf6f8dbb7c476f9b4ec976c9b7babbca92c23` |
| Optimized Rust test executable | `6dbbe3acb616fcade8233ec84871a2cfa21bc86a186d1e16b10aa82fe4e82c76` |
| Focused ranking tests | `2e26037a253bd2e6cfb76c64d07287ad4e3a3b59d0a43aed0b7d1f43eddec852` |
| Rust app suite | `c8e733343872264ceb4b76de0ff151b58080c9f2e95c15cea20491712f5c89d1` |
| Chromium recapture | `c0501916f44639d7be6e4581f9dd2d0106ef988fe309135b5be73bc9e24fc00e` |
| Compiled layout matrix | `e55ef463fe782e274a8a7b558a7347463bab72fb4dc3ebaf71f508b727dd2a78` |
| Answer admission regression | `21486f1853b16b07e64a44993c2ef2550d75252dee5180487b20dd928d30fd18` |
| Frozen intake preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |

## Recovering control advice without a second ranking

4 December 2026 · R04

The control advice collector checks the original task and session,
validates the inventory and verifies that each nominated index is
present and enabled before showing control actions. After interrupted
admission, it finds the task through the existing pending route. An
incomplete or unrelated response keeps the receipt and offers **Retry
control advice status**. It also reuses a ranking from an active
focused review.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/f64641fe18cd287d294f19a53b20f2b2eb9e9fca) · [W3C disclosure pattern](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/)

Three desktop trials on the earlier executable confirmed that an
interrupted start recovered on a second click, an incomplete completion
could cause another start and a result from another session could
expose controls. Twelve updated trials across 1,280 and 412 pixels
covered interrupted and empty start replies, incomplete and foreign
status, a supplied restored receipt, and an unconfirmed owner. At
each width, the interrupted and empty starts recovered with one start
each. The malformed and foreign status cases kept the receipt and
exposed control actions only after a matching result. A restored
receipt used status alone. An unconfirmed owner started no task.
Twelve trial listeners closed. The trials made zero control actions,
external requests and inference calls.

The executable passed all 358 layout and zoom checks, plus the 12
earlier link-ranking browser trials and five real link HTTP checks.
Linux passed 297 JavaScript tests and 30 focused CRLF-source checks.
The control advice change touched the browser and its tests.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `df6c8a1445dac59f5d7dbb0fde1ce403ca9b4dd64975530e4cd7237c52513717` |
| Earlier browser trials | `6cb1f973250a5583a6c87910230c3d9112c9d5a52a0e022e6358f5699fd11099` |
| Candidate browser trials | `e20f622f8aa400d3173291c318aa4c03e36d0649342cd27a3436606920188f0f` |
| Link ranking regression | `239cc90142b7f621293d0771c53112b3086e99a086b29f0af6d94ff3f0a4517f` |
| JavaScript suite | `8681d94845b8ac4645327f64b0008ddca8f9c53b8a5b5d9af637889f8cebea66` |
| CRLF-source tests | `1ce4ad6fe2f6b89c5064db8aff939098b7661a060bd86427b030af39efd21657` |
| Compiled layout and zoom | `e6f570259d5576450e69467831442f1786341ae4faf3fc48f23702e4cc0cae3a` |

## Hosted coverage for answer admission

4 December 2026 · `711d6947`

The completed Windows coverage job ran 1,724 workspace tests with zero
failures and 468 ignored. GitHub retained the 958,564-byte report archive.
The archive's aggregate coverage percentage remains unverified.
[Hosted Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47446141758/job/145435967247)

## Hosted Windows checks for answer admission

4 December 2026 · `711d6947`

All five CI jobs passed. The browser job passed 145 tests with four
filtered out. The compiled app passed 358 layout and zoom checks.
Its closed-workspace restore recovered 14 workspace files, five PDFs
and nine verified packet files. Three workspace listeners closed.
The CI artifact links identify the executable and browser observations.
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47446141784)

## Recovering a focused control check

4 December 2026 · R04

The focused control panel saves the task, review, rank and control index.
After an interrupted or empty start reply, it checks the same pending
owner. Status must match the live control before the panel displays a
crop or observation. Incomplete and unrelated results keep the receipt
and offer **Retry control visual status**. A custom choice or radio
review remains owned by its field workflow.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/6611773feaec2b8cfaa1ae2c7da9079ead2b78a3) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) · [Chrome page lifecycle](https://developer.chrome.com/docs/web-platform/page-lifecycle-api)

Five baseline desktop trials reproduced a missing task ID after an empty
start acknowledgement and a second task after the first reply named a
different control. The baseline also displayed a crop affordance for an
incomplete result and for a result flagged as form-choice evidence.

Fourteen updated trials at 1,280 and 412 pixels covered interrupted and
empty starts, incomplete status, the wrong control or task kind, a
restored receipt and a pending form-choice review. The interrupted starts
recovered one task each. The invalid result cases kept the receipt until
the matching result arrived. Restored receipts made no starts. A pending
form-choice review made no focused start or status calls. The trials
made zero external requests, control actions and inference calls.
The 14 listeners closed.

The same executable passed 12 earlier control ranking trials, five
real focused-control HTTP requests and all 358 compiled layout and
zoom checks. Linux passed 302 JavaScript tests and 36 focused
CRLF-source checks. The exact Rust test executable passed seven
control-vision tests, 993 app tests with 166 ignored, and three
fictional recapture scenarios. Both executables used the reviewed
browser code. The focused-control change touched browser code and tests.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `d408d1136614ea9106c9c6c7a77e9248626d9951fdd12f6c20b646e51ffe9e64` |
| Earlier browser trials | `d5c32dafca9eb531711d9f19c4a7ee3f67f07b53290946020b89fb5dcd21ede2` |
| Candidate browser trials | `5838d09138278bc960e5d1e84ed06fd4d4cc97495da7ee5191ad7599e2d5ea50` |
| Control ranking regression | `bb50dbcbec2478e28901009d2cf80be7dff0377a7fe66e30a2b6af57aacfdbd7` |
| Real HTTP checks | `1086298f7b185bdbe6091a59b123d22b80be96bbe2e15e04fe9c4b19d29c69ba` |
| JavaScript suite | `dbde9c5bf0dcba6d5f38f7b2d9eb4bd058350af5494aa95ebe555255a2bd0de8` |
| CRLF-source tests | `218e3c999c967fe5bd706df9bce14185bdbb66f43e71e1786b776636503a5c8b` |
| Optimized Rust test executable | `ccdfaa7082ae74e32a726451d57ea9c5ec1f33833d7ff6da2139fcd523e9b52d` |
| Focused Rust tests | `f91d5d6ca355dee3846800db9d523ca3a821dcf78e8a79f6d66724c50e0d5085` |
| Rust app suite | `fe8f066f93c3437091eb90b32522146c1dca5e0b9d62056021546f572fcb4660` |
| Chromium recapture | `05ea08414c97da456f5d53e11e9109afe92ad1ff62c2f814e59a7906d5dab7f1` |
| Layout and zoom | `35e0d865444ace86f773a30481e00a6f491fdb119719d84ac114205083142082` |

The next selected-value check has a separate field-binding gap. A
controlled browser-source fixture supplied a completed review for one
selector with the same visible option as another selector in its
session. The current browser displayed success for the requested
selector. This exercised the response consumer with modeled replies.
The next qualification needs the compiled producer and consumer to
exercise the same case together.
[Selected-value implementation steps](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md#architecture-work-that-can-proceed-on-cpu)

## Verifying the selected value on the exact field

5 December 2026 · R04

Selected-value status now binds the task to the review, check kind and
field selector. The producer checks that scope for both active and
retained tasks before collecting the result. The status response omits
the internal selector. When the current capture changes, the producer
clears its earlier proof. Confirmation requires a current observation
of the expected value. Incomplete replies keep the scoped receipt for
**Retry selected value status**.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/bb8578e863380e87d067779b54f574e01c2a3951) · [W3C guidance on names and descriptions](https://www.w3.org/WAI/ARIA/apg/practices/names-and-descriptions/)

Three baseline desktop trials reproduced confirmation for a different
field with the same value, another start after malformed status and
display of stale proof. Fourteen candidate trials at 1,280 and 412
pixels covered those cases, interrupted and empty starts, a restored
receipt and a changed value. The restored receipts and foreign
field cases started no check. Incomplete status recovered by checking
the original task. The changed or stale values received manual-review
guidance. The listeners closed with zero model calls, control actions
and external requests.

The same compiled app passed 14 focused-control regression trials,
five real status-owner HTTP requests and 358 layout and zoom checks.
The JavaScript suite passed 302 tests and 37 CRLF-source checks.
The exact Rust app suite passed 993 tests with 166 ignored. Two
headless Chromium fixtures used the real status route and a fictional
combobox. Each rejected a different field and review before collection,
collected and replayed the exact proof, and retired it after the
selection changed. The fixtures used preloaded transcriptions and
started no model.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `1568ad5046c7f3cda649fe57c0c64423bc0fc7621570914ff753bf22292373bb` |
| Baseline browser trials | `a37d24c39dedbf0eabad066e2c0bdba4c065bb722ed79ec9dccd5dc503a3ac34` |
| Candidate browser trials | `db05455da84e1b536168cb62d6eea51f862cefd30bc4670918e905cd67e160b3` |
| Focused-control regression | `329eb177570ffec354f6536935effda35b8945ab1baa0a942be49a98aaf22f9b` |
| Compiled HTTP checks | `f781afd6c269deb64dbdb5fe57e2829d3dc5e86ced334dce2563f3d29526c584` |
| JavaScript tests | `a92938ec0fd7e2b87d112031598a246cd11b6680e0d2283f74ad69af788b3e48` |
| CRLF-source tests | `9f8bdc68ff9ed377f943368c43b899d528a814f87a2b6df4a4cb4b45b0ef6fb1` |
| Rust test executable | `2af5a2cb29fbc30f3d5352f030fdc48e15722bff660a2a0f00e476db7a769a8f` |
| Focused Rust tests | `2db555a140bea5ee8f26834b40183046fa5d30ea9e064dfcae7124939cfab737` |
| Rust app suite | `8d483a8653dce0461a863d16a0bbc5970eb0529760df758c2ca42fd5916326b3` |
| Native Chromium choice fixtures | `11cf46b784ea2458cddf1b3025ea59691c50cf1382b75572980680c192f09312` |
| Compiled layout and zoom | `6a3116ca260cfd6f177377604de646ca8e50266dc34c7b8cabcbc95790d0b7e7` |

The earlier focused-control checkpoint passed 1,599 full Linux workspace
tests with 332 ignored. Its preflight reverified all 102 frozen inputs.
The product's native holdout remains at zero scored cases.

## Hosted Windows coverage for link and control recovery

5 December 2026 · `f73685b6`

Windows coverage passed 1,725 tests across 28 result summaries with zero
failures and 468 ignored. The report archive is 964,627 bytes. The
aggregate coverage percentage remains unverified. All five CI jobs
passed, including 145 browser tests with four filtered and 358
compiled layout and zoom cases. The workspace restore recovered 14
files, five PDFs and nine verified packet files.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47449295067) · [Hosted coverage artifact run](https://github.com/strmt7/smart-job-seeker/actions/runs/47449294990/job/145446662952)

## Recovering the exact rendered option review

5 December 2026 · R04

The option review and subsequent selection approval now identify
the review, field and exact rendered option. The status owner checks
all three and the review kind before collecting a result. The
browser can recover that check from its pending owner after an
interrupted start. It keeps the receipt through incomplete status.
A new check clears the earlier selection control until the current
option has saved, current evidence.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/a0d2b7d6d159649eaeb57fe4c4eee5b489b457d0) · [W3C combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/)

Three baseline trials reproduced an unnecessary restart after a
recoverable option check, a second start after malformed status and
an earlier Select button remaining visible after a failed recheck.
Sixteen updated trials at 1,280 and 412 pixels covered those cases
along with a foreign field with the same option text, interrupted
and empty starts, a restored receipt and stale evidence. The
compiled browser retried matching status, rejected foreign evidence
and withheld selection while evidence was incomplete or stale.
All listeners closed with zero inference calls, external requests
and field actions in those browser trials.

The same executable passed 14 selected-value regression trials,
seven real HTTP requests and 358 layout and zoom checks. Linux
passed 302 JavaScript tests, 37 focused CRLF-source checks and
993 Rust app tests with 166 ignored. Two headless Chromium
fixtures confirmed scoped review and approval, refused a different
field or option, then used the correct evidence once on a fictional
form. Both used preloaded transcriptions.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `96be0499c4a2fbcb096ee6ce0fd1c6ad76aabef28f6845ac3d223f05f5af8038` |
| Baseline browser trials | `16a706bd766860cabb5e3d799d4eb9a2a00496c3fd4be1a4a4cb0529b68beb9c` |
| Candidate browser trials | `3b2bbe64bbc2a87c5b53e69f452e98efef8f87df45139d564b9b6af6a7051a72` |
| Selected-value regression | `b136e29a2c84a74cf146da90c5fd85171ced76ada64e2e16ee2e9d3b568127f6` |
| Compiled HTTP checks | `171a005b8616d7a9a5bad3f94a877607903e16e4fcb4688e80cd79c3057d6472` |
| JavaScript suite | `7f1b50e54be9077a3704d5d64f1816d3c1cc759355f1d791ce98b4663cdb499e` |
| CRLF-source tests | `e471dbc35ff749d3bbda9e621166b5e30b6e05bdd2fe3c7c5bc9a64327bc6d7f` |
| Optimized Rust test executable | `3f0988d66f23e3f6f571277392083bdbb6bdb883f97b41998864d28abefa5e9f` |
| Focused Rust tests | `50c6101d7be85dcc852a2c69d4ba00d9db48d2bddd5a635dd0e86eb5c9aa5cb6` |
| Rust app suite | `6360aa742949ab4ed607840b11a7f1e2c55da27bf7e00d5629fc379024d6e27c` |
| Native Chromium fixtures | `4aa04f756e8e6f5352ab80107d06903e3ea20059c869c2e1e0825b71eda647b2` |
| Layout and zoom | `34cdc02bc42702666c0723b86323dacbb6de23318337124cd5022b4e14abeb52` |

## Recovering a confirmed choice selection

5 December 2026 · R04

The action owner retains the review, field and option with the
running task and its terminal result. A scoped status read checks
that binding before collecting the worker's result. The browser
keeps the action receipt through incomplete replies, including
after a tab restore. A lost start reply checks the existing owner.
The user's destination confirmation, one-use evidence and field
and attachment readback still apply.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/2cebfcb80c9533c6c32a513be40a9872038df3fe) · [RFC 9110 on retrying requests](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

Two baseline desktop trials reproduced a selection indication
from another field with the same option text and an incomplete
result that left the action without a retry. Twelve updated
trials at 1,280 and 412 pixels covered a wrong-field action,
incomplete status, interrupted and empty starts, a restored
receipt and an uncertain attachment readback. Both widths
withheld confirmation for another field and surfaced uncertain
readback for manual review. Retrying status kept the original
action ID. The restored receipt used status only. The fixtures
closed all listeners with zero inference calls, external requests
or real field actions.

The same compiled app passed 16 option-review regression trials,
five real action HTTP checks and 358 layout and zoom checks.
Linux passed 302 JavaScript tests, 37 focused CRLF-source checks,
and 1,599 Rust workspace tests with 332 ignored. The workspace
run includes 993 app tests. Two native Chromium
fixtures used the exact route to reject mismatched active and
retained tasks, collect the approved selection, and replay its
result without repeating the action. They used fictional forms
and preloaded transcriptions. Frozen intake preflight verified
all 102 inputs. Native holdout scoring remains at zero.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `53ae91625d575232616adc646a39a7c2bb162264792dd4111a21721fbf48dbf3` |
| Baseline browser trials | `777aab01b4439f016720713f7651e9ae25141a0854b4c00ea1aa63150042be93` |
| Candidate browser trials | `4570f0ed46326fcf62596ecf9f5027b412f884b7202aa11f4366d2354551492a` |
| Option regression | `fe5f86627b7a68b9cb821c4fb7bfae606e1b04d3f67dea39001716ae0eeccc5b` |
| Real HTTP checks | `d4859e442be686914777812c123f657d40efbf3dbc09b4457c98ee86aad52b36` |
| JavaScript tests | `dbf33aa3d834d388c8f3cd5f0b1cc6f7bf8f31e31c117362e6229ffd775bd127` |
| CRLF-source tests | `afd81d133409570a114618844be460e81a20320e90bb470f1189dfe91c938f99` |
| Rust test executable | `fb2c55005bfb4012a3fe70ea4aeb8cfd5fdcd6ddcb9fdc858734d51a5c6cf851` |
| Focused Rust tests | `52debbdd57542dae9c3b2e24faa1ead909fdafcc6c254b5513abbf9231cfafe5` |
| Rust app suite | `7b9894c9e64b065f7965763aa84de6dba2ac131804e5a5eb2ab66281bf52c1ce` |
| Rust workspace suite | `b12d5da144d186658e66a4ec1653cec5f35ff043ae6ba695362c07dba79c9064` |
| Native Chromium fixtures | `767c78656d5a32cb7c035f425e2b7af6b6c9625acda34593dd58443ffafc1178` |
| Layout and zoom | `ab64c0051e5ae9336e4ddc6dfa72572d5b33ebc5eed38304bba1cb4be2cc9138` |
| Frozen intake preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |

## Hosted Windows coverage for exact field recovery

5 December 2026 · `720e8f83`

Windows coverage passed 1,725 tests across 28 result summaries
with zero failures and 468 ignored. GitHub retained the
965,099-byte report archive. The aggregate coverage percentage
remains unverified.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47452766601/job/145458499003)

## Recovering choice opening and scrolling

5 December 2026 · R04

Choice-label review checks the exact field and review before
collecting evidence. Opening and scrolling also check the action
kind, and scroll results keep their direction. Incomplete replies
leave the receipt available for status retry.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/6b87e629f7167049465b06a8682d3a7abe3f41c5) · [W3C listbox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/)

Three baseline desktop trials reproduced evidence from a different
field with the same label, a later-options result from an
earlier-options action and incomplete opening status that could
not be retried from the panel. Sixteen updated trials at 1,280 and
412 pixels exercised same-label fields, mismatched directions,
interruptions, a restored receipt and malformed status. The
browser kept matching receipts, withheld mismatched results and
recovered without repeating the action. The trials used no
inference, external requests or live field actions.

The compiled app also passed 12 selection-action regression trials,
eight real HTTP checks and 358 layout and zoom checks. Linux passed
302 JavaScript tests, 37 focused CRLF-source checks and 993 Rust
app tests with 166 ignored. Three headless Chromium fixtures
checked opening, scrolling and attachment readback on fictional
forms. They used preloaded observations.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `984bf4cae6e78399221b32f9f2b1a5655948d7b516842f3cc4b4a24996cffd75` |
| Baseline browser trials | `860e87301daae40e9f7b14f718ab30b3246d75507ceb80013cccd97d93211302` |
| Candidate browser trials | `f81f96740c60e56208318ac07fd12198a682ba94cf2719565321995665709758` |
| Selection action regression | `c58be4aa58dc2cb94d079c16dc8b71c955739e2ac3385672ad83775af96d4117` |
| Real HTTP checks | `f173b6a856bfff7ff08d4dcd9ef9ddc582ede42bf2bc634740690a869d2cc11b` |
| JavaScript suite | `9a242a6b0a82f80be98782f244d554e93d0e17c820d0d8dcd769bb0fbd7db4f1` |
| CRLF-source checks | `bda443e05b3041a9576b70ff7051bed99280d19387eae89118f08f49e2657caf` |
| Rust test executable | `3b891ec747c31e25569edf4cbed38a7f39866905d76c6c4059701e03eb2849ff` |
| Focused Rust tests | `bcdd7068ab50f31cc95c60b9638461dc0d8c31b1a3c267665c9540d59b988eae` |
| Rust app suite | `bfa5cacf80d8a8cf614ae743584e0a84839a1a1cbcd7af0e13fe6c1e6283b4f5` |
| Native Chromium fixtures | `02d02f6e7f97d1d92f4b0a32f1894d4e19e28d67b16f3145ed86b7b535c05019` |
| Layout and zoom | `97deca896817b2d2510bf0affbf315097861546a8ee1ede74939981e77753e2a` |

## Hosted Windows checks for exact field recovery

5 December 2026 · `720e8f83`

All five CI jobs passed. The browser job passed 145 tests with
four filtered out. The build passed 358 layout and zoom cases.
A closed-workspace restore recovered 14 files, five PDFs and
nine verified packet files.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47452766539)

## Recovering choice advice for the exact answer

5 December 2026 · R04

Dropdowns and radio groups share one advice collector. Its receipt
keeps the review, exact field, control kind and SHA-256 of the
submitted answer. The app checks the binding on both running and
retained tasks. The browser keeps the digest in the receipt and
sends the answer itself only to start advice. Results for another field
or answer stay out of the current review. A deterministic exact match
still returns directly from the start request without starting inference.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/2322163c9fbca72b1472d640c964644e78d41dc0)

Two desktop baseline trials sent unnecessary start requests after
recovering known advice or retrying a malformed status. In their paired
updated trials, the browser sent zero starts instead of one to recover
known advice, and one instead of two after a malformed reply. The
16 updated trials at 1,280 and 412 pixels also covered interrupted and
empty starts, a restored receipt, another field or answer, and a
deterministic match. They recorded eight start requests and 16 scoped
status reads. The fixtures made no model calls and performed no field
actions. They measure request counts, with model token use still
unmeasured.

The compiled app passed the previous 16 opening and scrolling
trials, seven real HTTP checks and 358 layout and zoom checks.
Linux passed 302 JavaScript tests, 38 focused CRLF-source checks and
1,599 Rust workspace tests, with 332 ignored. The workspace run included
993 app tests. Two headless Chromium fixtures repeated additional native
choice regressions. Frozen intake preflight verified all 102 inputs.
Native holdout scoring remains due.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `8aa65f7818d98bed44e6ad3ee99565a37924236a00753ea4d3d86b4f00717811` |
| Baseline browser trials | `431bd14f1c645b5a89528bdf72172e154d3d6fa1ee7967bd87fd6c86f6fdc29d` |
| Candidate browser trials | `8d6c3ae3327e9a07334fec0905b6a9bfa62bd41c2a26bced60744b7c15952b5e` |
| Opening and scrolling regression | `d3cfb173257179e03476c25c7df8946d87c3f5bf4334da84ee8de63e791c6557` |
| Real HTTP checks | `ecca1de77ef0f030c04d10549342f2a6952924556e04a04f8e34570ccfcc01ce` |
| JavaScript suite | `684d5ec86aab917b81d22b4b1e814b94063bf9455fe6f181505d8909bc0fd037` |
| CRLF-source checks | `19ccf421f8ca4a4890b17d5e95408d7d26e75c514821c5227317a65ebb858830` |
| Rust test executable | `aca5f43789b907c55ff28e8ffdca9a730c7c5cf3343e70e599039f4916b4c51e` |
| Focused Rust tests | `167467bc8cfca064782f0f69839397100cccc5562b1865939037b01c85e9e9d5` |
| Rust workspace suite | `90a0491a4dbf35afdde4b1c9f3f0404487ba21f266b25d2067b94b5190d0da20` |
| Native Chromium regression | `b2354bede8cddea9310d167f2d24553839af05a3d8c17013a061bea6534828e7` |
| Layout and zoom | `918eaf640bcd55c8051bde736aa4b47ad65d2e6e36de039f5a828183b789c812` |
| Frozen intake preflight | `a36cf1dcee5a164a80e8d51d725df6b0afa4539b544457fdf76f09d891cf0264` |

## Hosted Windows checks for confirmed choice recovery

5 December 2026 · `37aeabc1`

All five CI jobs passed. The browser job passed 145 tests with
four filtered out. The build passed 358 layout and zoom cases.
A closed-workspace restore recovered 14 files, five PDFs and
nine verified packet files. The separate coverage job passed
1,725 tests across 28 summaries with 468 ignored. Its retained
report archive is 965,551 bytes. The aggregate coverage percentage
remains unverified.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47455150918) · [Hosted Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47455150906/job/145466611205)

## Recovering a radio question or option check

5 December 2026 · R04

Radio questions and displayed options reuse the visual check collector.
Status matches the review and group, and an option check also matches the
visible option. A completed response still goes through the live inventory
and crop comparison. If the observed state changed, the app requires
manual review. The visual check leaves selection to the job seeker.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/e6d25bdea25331181326779189e342c735edba94) · [W3C radio group pattern](https://www.w3.org/WAI/ARIA/apg/patterns/radio/) · [Playwright locators](https://playwright.dev/docs/locators)

Four desktop baseline trials covered same-label options in separate
groups, incomplete status, interrupted start and empty start. The old
panel displayed a result from the wrong group, sent a second start after
incomplete status and failed to collect the two admitted starts. Eighteen
updated trials at 1,280 and 412 pixels covered those cases plus the wrong
check kind, stale evidence, a restored receipt, an existing task and a
question check. They sent eight starts and 18 scoped status checks. They
used no model or real field actions.

The same executable passed 16 choice-advice regression trials, 10 real
HTTP checks and 358 layout and zoom checks. Linux passed 302 JavaScript
tests, 38 CRLF-source checks and 1,599 Rust workspace tests with 332
ignored, including 993 passing app tests. One native Chromium fixture
checked the live question crop, active and retained option scope, and
stale status after changing the fictional page. It used preloaded
transcriptions.

The separate mixed radio inventory fixture failed on both matched builds.
A native radio group without custom option roles made the custom inventory
incomplete and blocked advice on the separate custom group. A subsequent
checkpoint corrected that inventory.
[Mixed radio qualification](#inspecting-native-and-custom-radio-groups-on-one-page)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `6b5634531c5c97f1c7a512feeb5966807faf18419884cef376601fda57f20973` |
| Baseline browser trials | `61587f630dfe56959298fc931ea4262908345568a8bc0341a6064d24b9e4f9d4` |
| Candidate browser trials | `85ab40782eb07a86d9d2d3584a027f924953a6eaad92d3229f0947f37237db7c` |
| Choice advice regression | `449f2221e5ad3be898fce227094bae3aef9f8a7cf4692f2db4505a4da0991536` |
| Real HTTP checks | `4ca06eb3295aad4e9bd32857d1aa392e108697a0d10fef4b3fc087870b512561` |
| JavaScript suite | `e9ae0e7f26fd134c6a6e247f83a6f75761fb030b636c760b7c442522acd1318b` |
| CRLF-source checks | `d9e9287cd38d275b7653db87b944042e6023ddc84a7b3c286f7d8e9c06304e1f` |
| Rust test executable | `8e81f9e64f645f19ef00fd6e62e3ee0bdb3defa39871ff6e10add4aad3b1f622` |
| Rust workspace suite | `579a7734e0b17dc9f6b5a64242ec04e5cd522916be5eaedd4647efb7332c602c` |
| Native Chromium fixture | `c5f3f037e8b4ec6931ff53b2239303a8da6ddacd6ecd3efd6954905665599218` |
| Layout and zoom | `e831ee73858163b17346d31f87f906c519fe59e75a8ce87b88022b0c17d180b6` |
| W3C radio group pattern | `8a201da4af377f31e0141a23f3964fbee3c93bb04838795e41e3f0bcecb100d9` |
| Playwright locator guide | `2e32c318cd394c7c67c025e823b5d304fdac0abb1dbba9691291c10c81e72d09` |

## Inspecting native and custom radio groups on one page

5 December 2026 · R04

A visible group of native radio inputs is handled by ordinary form
inspection. It no longer marks the separate custom radio catalog
incomplete. The custom inspector still requires manual review when an
individual group combines visible native inputs and custom radio options.
It also preserves the incomplete result for unresolved groups and
groups whose external ownership could not be established. The browser
does not expose a native input as a custom option.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/58617a33f16fdd2f24d4a6b7c3663a2043d4783c) · [W3C ARIA in HTML, August 2026](https://www.w3.org/TR/2026/REC-html-aria-20260811/) · [Mixed native and custom fixture](../../crates/waypoint_browser/tests/fixtures/form_custom_radio_required.html)

Twelve paired Chromium probes exercised native-only groups, redundant
radio roles, custom-only groups, same-group mixtures, hidden inputs and
external ownership. Eight compiled fixtures passed. The endpoint fixture
that failed on the two earlier builds now reports the separate custom
group, returns deterministic exact advice, and preserves manual review
for a stale snapshot or an already selected group. The paired app
fixtures use preloaded observations or deterministic advice on fictional
pages. The full Linux workspace passed 1,599 Rust tests, including 993
app tests, with 332 ignored.

| Evidence | SHA-256 |
| --- | --- |
| Earlier compiled fixture | `5d833759a51365a02b69f8860fc95b84b14a24faff018677722d0a62e6d2ec57` |
| Scoped visual build fixture | `8e2166b37de91215a76ea165737beef5ec9596876b857922646d1d50a3102bfd` |
| Paired Chromium DOM probes | `ac71d25fcfec4b83f0c36936e3cee54a557aacc9e5c7e85dd94a77a61ac36d19` |
| Rust app test executable | `4fd3aa9dbed0ac40391623282e02b52b34df80c9994774d321510c4e460e9e1b` |
| Chromium integration test executable | `7d652304d9743af96bfa4e13c857ed2b0c745043f959fa4ee05e093edcfaa8e0` |
| Compiled native and HTTP fixtures | `71c90abe4f3ddcfc7ecbc5bdc9452538535eedce78d149deafc89efbee207b7b` |
| Rust workspace suite | `c2368d2e9bb2e596afe47ea8a0e8242dfa9994168785fa01eb23491eac37f66e` |
| ARIA in HTML recommendation | `262700e86fb2bfeaf116244996886a2361cf9540ead345d2d89e27b5d160143f` |

## Hosted Windows checks for choice advice recovery

5 December 2026 · `48181fa1`

All five CI jobs passed. The browser job passed 145 tests with
four filtered out. The build passed 358 layout and zoom cases.
A closed-workspace restore recovered 14 files, five PDFs and nine
verified packet files.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47458070396)

## Visual status route ownership

5 December 2026 · R13

The visual pending and status endpoints now have a dedicated HTTP
owner. It validates the scope, compares current page evidence and
records the result before replying. The main dispatcher forwards
requests for those two endpoints to that owner. The refactor preserves
task-only status for older clients and keeps scoped checks ahead of
status collection. The normalized Rust comparison found matching
scope and qualification logic.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/8fdd9d7f4c1750cc9d5ca2bb125fa47a0fda2901) · [Visual status owner](../../apps/web_app/src/control_vision_routes.rs)

The compiled before-and-after comparison matched all 25 HTTP replies,
including pending status, malformed and conflicting scopes, older task-only
requests, and nearby start routes. The new build passed 18 radio and 16
choice recovery trials at 1,280 and 412 pixels and 358 layout and zoom
checks. Two native radio and three native choice fixtures exercised the
production route with preloaded observations on fictional pages. The
full Linux Rust workspace passed 1,599 tests with 332 ignored, including
993 passing app tests.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `b9dc4b23c5272f3731a2631698809cbdd5d469f90a57f61627e669b0d2576b3b` |
| Baseline HTTP replies | `c58caaf6b4c19c952846531cdf4cc452172633d56fa58e64bf7ae3efa86068e3` |
| Candidate HTTP replies | `84ba0820d0f3c5d273f303c2b2d7eedb7237187046df9c83403cd245041b63a9` |
| Normalized Rust comparison | `ee20effb8666a3783f3a8510e314755c2a1b352c1678052cc1f85fa04a5b8303` |
| Radio recovery browser trials | `36a518a1b88f93c2db846777e428af3cb083da2c1b80f3ed24d3e2d55a372217` |
| Choice recovery browser trials | `0eb2b51bf23e332930a09808a15ff63bec134a8dfaad7a5b6fc06a28e9e8966d` |
| Layout and zoom | `07a0834b76d1e4f09bd6f25a197acc3e852fa3b1f90694a6a33af435d6760020` |
| Native radio fixtures | `2f22a046dfbe09dd8e0c8a5d795a1b068c1592c6d3e8e6563d86bc0e4fd2ff25` |
| Native choice fixtures | `bf11621a6da1bef74bb6aa643974dc3f97099dc9a24625b65beaf551f9f4305d` |
| Rust workspace suite | `d219c7ee76306636ee2100db16c2995dee287ab410bb9f22767798b7054fc2cd` |

## Hosted Windows checks for radio visual recovery

5 December 2026 · `57e0b644`

All five CI jobs passed. The browser job passed 145 tests with four
filtered out. The build passed 358 layout and zoom checks and restored
14 files, five PDFs and nine verified packet files. Windows coverage
passed 1,725 tests across 28 result summaries with 468 ignored. GitHub
retained the 966,403-byte report archive. The aggregate coverage
percentage remains unverified.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47459491675) · [Hosted Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47459491379/job/145481267542)

## Returning control during a long visual review

5 December 2026 · R04

A visual check follows its task for up to 126 polling intervals, with a
one-second pause between requests. If the check is still running,
the button becomes available and the receipt remains bound to the
original field or option. The next check can collect the same task.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/76bee76662e2cf8b60d15ee7cce761571c35b229)

The simulated clock previously followed 145 running intervals without
returning control. The updated collector returned at 126 intervals.
Two real-browser trials at 1,280 and 412 pixels used accelerated
timers and recovered the original task after the 126th status reply.
Both received the terminal reply on the next click with one start
request in total. The fixtures made no inference calls. The measured
interval count excludes transport delays.

Eighteen radio recovery and 16 choice recovery regression trials passed.
The optimized Linux app passed 358 layout and zoom cases. The JavaScript
suite passed 302 tests and the CRLF-source check passed 38 tests.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `e15706b5cadfcf1edb03f4e3b5257c2e8804f47ad33ed9366eec604dd6078f01` |
| Simulated baseline polling | `582eca3c6a11bdc861446257e4e00a17dd75888fcb4b313cd49c79cac5b5177d` |
| Simulated bounded polling | `96c9218a4f5a89990ef16115e05a957b37bff88e555e3e657c2e35ec45cce477` |
| Baseline compiled browser | `64e818d98cac0e378e8c0a84f7640f080475731d77e8d6676e2b1eefcd5cd718` |
| Candidate compiled browser | `472c73478b8a7ed73ff6e9883684ffa147927c402363528022848d094cbcf0da` |
| Radio recovery regression | `01a466936bc2f5fa61c0689b7bb45365e13c7adad4b564ce398684aac2e898f2` |
| Choice recovery regression | `6dff33c72d38987418c70fe1289909ae5aff5fff31999120bcd4daa73f36a10b` |
| JavaScript suite | `5b28a3b1d7feb8587096a657cb61d2d7a0e5d184850fe4bfb35555e93e0e630b` |
| CRLF source checks | `74b717b9ec08ce9a80f809850535d4d3af4d9e522ae4194d5b3ad359f163ac7e` |
| Layout and zoom | `ff857fbfe001c2cd2e78998a8e6e152df4c1d73ec177d3b11d5207f887fac9ff` |

## Hosted Windows checks for visual status ownership

5 December 2026 · `e6a28321`

All five CI jobs passed. The browser job passed 145 tests with four
filtered out. The build passed 358 layout and zoom checks and restored
14 files, five PDFs and nine verified packet files. Coverage passed
1,725 tests with 468 ignored. GitHub retained the 966,400-byte archive.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47462090830) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47462090954)

An earlier Windows job for `0214b540` failed when the discovery stopping
fixture exceeded its three-second completion deadline. The later
complete run passed. The earlier failure remains a reproducible
test condition to investigate.
[Earlier failed job](https://github.com/strmt7/smart-job-seeker/actions/runs/47461662798/job/145488457502)

## Watching discovery fixture progress under load

5 December 2026 · R13

The hosted Windows build for `0214b540` failed in the discovery
cancellation fixture at its three-second completion assertion.
The subsequent hosted run passed. The old fixture also passed ten
consecutive Linux repetitions.
[Failed hosted job](https://github.com/strmt7/smart-job-seeker/actions/runs/47461662798/job/145488457502)

A separate harness extracted both versions of the test helper.
When the first poll returned a committed report after 3,250 milliseconds,
the baseline rejected the result and the candidate finished on the
second poll. A 31-second poll that reported no progress triggered the
candidate watchdog. The updated fixture resets the watchdog after a
new report and uses the existing 30-second production delivery
limit. It now requires a timeout while the queued response is blocked
and disconnection after the task completes. Both saved reports and
the absence of a later fetch remain required.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/b8ad861aceaeca2554e99445b23275e1182e8545) · [Rust receive timeout](https://doc.rust-lang.org/std/sync/mpsc/struct.Receiver.html#method.recv_timeout) · [Rust Instant](https://doc.rust-lang.org/std/time/struct.Instant.html)

Linux passed 8 focused discovery fixtures, ten repetitions of
the cancellation fixture and 1,599 Rust workspace tests. The full suite
had 332 ignored. Production report delivery retains its original
30-second bound. Hosted verification of this exact change is due.

| Evidence | SHA-256 |
| --- | --- |
| Earlier Linux repeats | `6ce70e9ff70c314c759d49210330e473b003b312345aec10f2bef9cb44c2fe22` |
| Focused Rust fixtures | `e94cf114fee09b013121dd8864b7070f5e1767bf177a9d111aa1d0952ac8c1e3` |
| Updated cancellation repeats | `9530a73c501794e78ee233b47ab6058a55c98e18dba8a33fb3d1c82a86d17d36` |
| Delayed progress harness | `6392b9da89a711a91b70a18d605cf30042726dfab3e4e8815bec081a6cf8bbbc` |
| Stalled task harness | `57acbb5503cdccac29ff0eb99a7b51889342307b9ef9cc82029fa8dd46c41de1` |
| Rust workspace suite | `1ff3de9e4b54234087ba1fbb5c20027f0add1d6d879b3daaa15932a6fadf8290` |
| Rust receiver reference | `b1322e5bff350ea24590bd1dc17459e0ea79e119c3f1abc3b0cb93d6ad494835` |
| Rust monotonic clock reference | `cab2d8de2a77af9e68da1072c9c20a4484e1a0e771736bcc787aa9cfb44a70f2` |

## Sharing the visual review admission lifecycle

5 December 2026 · R13

The generic control, choice and radio admission routes now use the
visual review HTTP owner. Each performs its existing eligibility and
capture checks. They share the steps that save the screenshot, record
the pending reason, start the worker and update the review. Failed
worker startup clears its pending reason. The normalized eligibility
comparison matched all three kinds and their route-specific event types.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/b6b21411cd30643dfe3df4237b01f6a3c9a97463) · [Visual review owner](../../apps/web_app/src/control_vision_routes.rs)

The optimized Linux executable matched 59 earlier HTTP responses for
admission and status requests, including expired sessions, invalid
inputs and wrong methods. It passed 18 radio and 16 choice recovery
trials and 358 layout and zoom checks. Three native form fixtures and
three choice-action fixtures passed on fictional pages. On Linux the
radio fixture starts question and option checks through the actual
admission routes, verifies their pending reasons, and collects the
expected unavailable-native-worker failure. Scoped replay returns the
same recorded failure and the pending reason has cleared. No model
inference is executed. The full Rust workspace passed 1,599 tests
with 332 ignored.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `7a5683c8e5775772b2f417f1be17a5bcb55e893c9c6a8e961928d08cd9b83549` |
| Compiled baseline replies | `822d990595c62c8960a3cad44306b4386684fdf7eccd12263f46ac2412fc4c63` |
| Compiled candidate replies | `293e88b0b1e49adf3915b4929eae067df92fc7e5f892094709bdf36d9e685489` |
| Normalized eligibility and admission ordering | `f87ebced6ea5a1e8431e6688454917ddd2d48246f7f7621c64027ee27111ae6b` |
| Radio recovery trials | `be721637069281f644286c8a3181fb83b949180a2b2b51d6295a42e5d71b0ae4` |
| Choice recovery trials | `9ec6ffc53849c7e17f1c234a77cf0a8f60db3a38c40952811b9c5721e6a4e643` |
| Rust test executable | `462a1f7af323d3b6e7bba01d2708d5e64c71e48559a55450877b97d0a847e60b` |
| Native form fixtures | `74ab68164ef60fa784b96116428b7c823ced3de7155fc62fda3d6480ab064f05` |
| Native choice action fixtures | `4b476e28fc1ee67e33384aecb42f88e1a65f65b30a4311365e94be1fba1c08fd` |
| Rust workspace suite | `68c8a8703e5adc1ce470605b08904b1024a8a76724bb4de8c84fa584e32c9887` |
| Layout and zoom | `4f69fe236434e46a6308e9e893f2de9eb2e6097a4961566641249b7eb2f5604f` |

## Sharing radio and dropdown advice admission

5 December 2026 · R13

Dropdown and radio advice use one HTTP owner. Its admission checks the
request, current snapshot and exact control. The two inventory helpers
move the observed question and available options into the shared
admission path. A unique exact answer returns before model configuration
or worker startup. The scoped status and model prompt source match
the earlier code.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/778fae30bbabb8e007dcba60837f8a140c1321df) · [Advice HTTP owner](../../apps/web_app/src/choice_advice_routes.rs)

The compiled comparison matched 32 HTTP replies, including malformed
and missing scopes, expired sessions, the 600-byte answer limit and
wrong methods. The same executable passed 16 choice-advice and 18
radio recovery browser trials at 1,280 and 412 pixels, and 358 layout
and zoom checks. Six native form and choice-action fixtures passed.
Both exact dropdown and radio results left the model worker idle.
The full Linux Rust workspace passed 1,599 tests with 332 ignored.
These checks preserve the worker source; native inference quality and
token counts remain unmeasured.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `7d82ec95bbcddfd6fd5ac3fbb96439baff5f6845fb826ac8c139ebbcbd1011b7` |
| Baseline HTTP replies | `61e321e0037e2b3dd774385fe505f3ef030c931ce1927a44bc5e576078ba14b4` |
| Candidate HTTP replies | `14fbec47e704187d083417998ad8597dcb3297abc6737ecc0076cbe6de54e1eb` |
| Worker and status equivalence | `62eda8d13436d4e96102dceb6f9aad99cea68ddc654a273e5d1687f6848f27e3` |
| Choice advice trials | `ed3aec293d6ede1076f833e5a9b131bb2a8e9e6c6c2b9e61a81b3ac0acc723a4` |
| Radio recovery regression | `9ac77926fde9ec86c42b3a8fb489e082583d79777fff3969009839e3baf940cb` |
| Rust test executable | `3308d36b77ad9e913039b7c9d470eae509e4a2a346e254c487746f7d23370a7f` |
| Native form fixtures | `bfbebeca54f5ca5bb4209baf1dbb17130e1e232999ce50b542cd110bbc495178` |
| Native choice-action fixtures | `3dc4d6c907b38a29ded2ffc1683cfebeaf2e1f2cd22f41d787066a75cbc62d6e` |
| Rust workspace suite | `4036d03bfef0ead220cdaa4d31db64a3867d4282dacec53f72675bd7750be577` |
| Layout and zoom | `2a34956891c8e5a1019f818bff90fa65cb861433de14292212f21a14940a1011` |

## Hosted Windows checks for foreground visual polling

5 December 2026 · `a0c783e0`

All five CI jobs passed. The browser job passed 145 tests with four
filtered out. The build passed 358 layout and zoom checks and recovered
14 files, five PDFs and nine verified packet files. The separate
coverage run passed 1,725 tests with 468 ignored.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47490826051) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47490826064)

## Owning the reviewed choice action lifecycle

5 December 2026 · R13

Opening, scrolling, selection, pending status and action status use
one HTTP owner. The normalized Rust comparison matched the admission
and status logic. The owner preserves explicit review, page and
attachment checks, the one-use visual result, pending recording and
session restoration.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/b0a4402a32d75a16272a2b695915e346dd769055) · [Choice action owner](../../apps/web_app/src/custom_choice_action_routes.rs)

The optimized Linux executable matched 41 earlier HTTP replies.
Sixteen opening and scrolling trials, 12 confirmed-selection trials,
three native choice fixtures and 358 layout and zoom checks passed.
The native tests exercised approved actions only on fictional forms.
Linux passed 1,599 Rust workspace tests with 332 ignored.

Across the visual, advice and choice-action owner changes, the
structural range of `serve_request` fell from 4,210 lines at
`2322163c` to 3,099 lines. The branch count within that function
fell from 537 to 410. The route inventory still has the same 245 server
addresses. The separate modules carry the extracted logic.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `afa8d31bc6f12cef459fb8b8af35cec572b9c4aabb8cc2fa81a1fcda25a71241` |
| Baseline HTTP responses | `2364175ca2d6ac74902663ba37ee624b573a8b211993ee34285b565828d2d90c` |
| Candidate HTTP responses | `bf1ce8e08766ffe3d2ae02c56be844d552aa1f5301a6900fb7b53944a82ded14` |
| Normalized Rust route comparison | `d81db13cc8e896101803c1b74a6650bc13e8af24f05a59a450f9a068d3520404` |
| Opening and scrolling trials | `26ddfbb93d0277b3d8bffda368778c89010d544c0a98b33956ebea23daab6e3a` |
| Selection recovery trials | `717e0846fc276f032dba37afdec5f6ffb9390cda2bd93978461dffa091ac04e1` |
| Rust test executable | `19920afd1eb14fb6efaf5c7528112dd742ae4d40bbcbca308cfa49e928c98bbd` |
| Native choice fixtures | `cd36133f4610eb6156656d9da7714789310ecbe2aad3b4e1db3a14db8846e66e` |
| Rust workspace suite | `c78bcacce092d19d637411972aadc03977afdc5532fe484da244109f7bb1b258` |
| Layout and zoom | `e78bb078afb40af1abfe603b27c59b80129115a062be6cd5d10cb071a60acd5b` |

## Bounded foreground waits across form review tasks

5 December 2026 · R04

The remaining control advice, focused visual check, reviewed choice action
and link ranking collectors now return control while their tasks run.
The one-second loops follow up to 126 status intervals. The 700-millisecond
choice collectors follow up to 180. Each keeps its existing task receipt
and the original retry entry point.

The earlier clock simulations followed 145 polling intervals for the
three one-second collectors and 200 for the reviewed action. All four
updated collectors returned after 126 seconds of simulated wait time
and collected the terminal status on retry. Eight compiled browser
trials used accelerated timers at 1,280 and 412 pixels. Each serial
workflow had one initial start and no additional start when it resumed.
The fixtures made no inference calls or real external actions.
[Source checkpoint](https://github.com/strmt7/smart-job-seeker/commit/0728b62a9810182f098e6dfd560d2afd04004b02)

The same executable passed 18 radio and 16 choice-advice recovery trials,
and 358 layout and zoom cases. The full JavaScript suite passed 305 tests
and the focused CRLF-source suite passed 41. Transport time is additional
to the interval count.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `c7c2eaf8c4f1dfc82976011ff5dd729674811bfef1bc5bd09a49d8012f3aa93a` |
| Earlier collector clock simulation | `c5edbfe76af771703ff736fb0d5c08dec592d7befc51af8ba66496ee838c9306` |
| Bounded collector clock simulation | `e70a1f886485953120bd8da8200e86a9e54370468cf6b4768d65340783ff14c0` |
| Control advice browser trials | `0481e5f2b67985d73134271bbbbedd120243693a8dc5765c04cbed24ee849bea` |
| Focused visual browser trials | `15299da6c029189a72db5b738baf4ceca0343ee0d41ff89938191d8eebf6e0c8` |
| Link ranking browser trials | `3e5a39d1e7e3b5e85b1f3b28d49add65686fab3a01613e6eaf07374a4be3f982` |
| Reviewed action browser trials | `29bc296e9e25677b772732332c2e38f74c27d775182fa340364769c004c944db` |
| Radio recovery regression | `b52aa37533fc4073575cd5d8f3b93172cc22cb3dd6e1ee063fd957a125bc71ab` |
| Choice advice regression | `c12e20b58d6352df439d67716b6c9df67f6b063cbdfcce585102efc78ffd7104` |
| JavaScript suite | `f596930d1a55da3475e177d872d06665888257fcd0f2d0b9935642977927235d` |
| CRLF source checks | `02fd8d947c5068156860d56969ac7add5cf741a45e6606216fcb186adf2ae168` |
| Layout and zoom | `2b81648b1da2c7d824349819517d93ab8bfb9863351ef691e97cb4dc784f22e6` |

## Hosted Windows verification of discovery and visual admission

5 December 2026 · `269c15cd`

All five CI jobs passed, including 145 browser tests, 358 layout
cases and restore of 14 files, five PDFs and nine verified packet files.
Coverage passed 1,725 tests with 468 ignored. The discovery stopping
fixture passed both hosted suites. The CI test runner reported that
fixture running for over 60 seconds before its successful result.
The installed-package qualification under the same source remained
in progress when these results were collected.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47492472059) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47492472068) · [Installed qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47492472215)

## Binding focused visual status to the reviewed control

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/57457ae340969a0d3bc8ecfa294faded91bbfc13)

The focused visual collector sends the saved review session, rank task
and control index along with its visual task ID. The server checks those
identifiers against the active or retained task before it qualifies or
collects any result. A radio or dropdown task cannot stand in for a
focused review. The earlier task-only status contract remains available.
A known mismatched receipt is retired; the next retry can find the
matching pending owner without starting a second check.

Twelve baseline and twelve candidate HTTP checks exercised legacy,
missing, malformed and mixed-scope requests. Sixteen compiled browser
recovery trials at 1,280 and 412 pixels included wrong-receipt recovery
without another start. Two accelerated long-running trials kept their
126 one-second interval bound and recovered on status read 127. Eighteen
radio recovery trials and 358 compiled layout cases also passed.

The native form fixture rejected mismatched review, rank and control
index against both the active and retained focused check. The exact
request collected the result and cleared the pending state; scoped and
legacy replay matched. All six native form and choice action fixtures,
306 JavaScript tests, 42 CRLF checks and 1,599 Linux Rust workspace tests
passed. The workspace suite kept 332 tests ignored. These fictional
controls and prepared results do not measure native model accuracy.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `7089aa279e0bd40f523d6d733a967a9e8a164de3abcfcaeb0485b0fc5615c5ae` |
| Earlier HTTP contract | `0cc444048d8328ab63890bb1167051b3709baa9042d2efc10087a95c890ba349` |
| Scoped HTTP contract | `d2db35a64418ae44cb8a5bb9dc4eb5f7c450d1c446690fdaffd7edaec7fe84be` |
| Focused check recovery | `509d4de953662b2a1c8c33ae4dd6e3af0fb015ae395e5385f9eab90cb0d34054` |
| Long-running focused checks | `a85e859575608ca6f80095ee70329574127982cf43d4ec819bae697c6e5fcc14` |
| Radio recovery regression | `5b38b0e8f57480463ab3863f36496770e6b7a021186ac798cf06fcfee76b7466` |
| JavaScript suite | `59f46ed368efa8bac4a87071025c0502ec3b4b665b0ea46d80055253bc4b802f` |
| CRLF source checks | `64b87653f5d5ee0e18be886c692461d5d764a77048566326c319399ed69be353` |
| Native form fixtures | `fc9b91b8c1118fb58d37c437e2c35a6d22962490dff6016b3a804137545d6ce7` |
| Native choice actions | `46c380f998bc6a935e51451d9b29ca8ecb060a4c87695b96e15cdee1f38c564d` |
| Linux workspace suite | `2758905f91ba4e02605fc8fe1b7015608b44b4c318639ef5160afffc45ffa9a8` |
| Layout and zoom | `294705f542e4995fa8d631c3a597df37d78c728264478db59359289460e93d3f` |

## Fresh Windows standard-user installation

5 December 2026 · [Hosted qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47492472215) · `269c15cd`

All five jobs passed. The reviewed prefill fixture passed with its screenshot.
The installed bundle ran under a disposable standard account without
administrator rights, launched using the default shortcut, restored 14
files including five PDFs and nine verified packet files, and reopened
the profile. Bundled document conversion, normal/layout extraction,
preview replay, browser and PDF setup, and reviewed DOCX and PDF template
edits passed. Ninety installed viewport cases passed. Repair, interrupted
repair recovery, uninstall and disposable-account cleanup passed.

The run used a fresh CPU bundle, not upgrade from a previous bundle or
offline PDF setup. These remain distinct qualification cases. No release
was published.

| Artifact | Identity |
| --- | --- |
| Package SHA-256 | `6517b01ee422d42d5292014bb9183fa82ed6fe6d20ef0ef2465f317d6d69940a` |
| Executable SHA-256 | `573247e52f058c45ce4e6d0f8464dcd4db7fd10e8cab5dc9f0a879f3cbaa7e5b` |
| Installed viewport results SHA-256 | `24967cf323e94626336de9d4146857beb40e3ff918a14a7f5f42b6a95afff08b` |
| Hosted layout artifact | 15922506302 |
| Hosted browser artifact | 15921881379 |

## Control ranking and location ownership

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/d0bb00bca9155558f4bfaea221b6ccba6350e153)

The four control-rank and focus POST routes now belong to
[one HTTP owner](../../apps/web_app/src/control_rank_routes.rs). The
start and location bodies match the earlier normalized Rust tokens.
The status body also matches outside the intentional session-scope check.
Control status includes the immutable review binding before collecting a
task; the retained result keeps its original session even after replay.
Legacy task-only reads remain compatible. The scope uses the saved
review, not the currently visible review, so an earlier result can be
collected without rendering its controls in a different review.

Sixteen baseline and sixteen candidate direct HTTP cases exercised
the four endpoints, including malformed scope. Fourteen compiled
browser recovery trials included mismatched saved rankings at 1,280
and 412 pixels. Both retired the bad receipt and recovered the matching
pending owner without starting a new ranking. Two accelerated trials
returned after the existing 126 one-second polling intervals and
collected the same task. Sixteen focused visual regression trials and
358 layout cases also passed.

The native rank fixture checked an exact running task, rejected
different sessions, passed the existing scroll-only capture, refused
the changed page and retained its failure. Mismatched active and
retained reads could not consume the matching task; exact and legacy
replays matched. Three additional native form fixtures, 307 JavaScript
tests and 43 CRLF checks passed. The Linux workspace run stopped at the
discovery cancellation fixture after 1,516 passed tests: both reports
were processed, but only one job appeared in the expected workspace.
This is a separate fixture-isolation investigation, not a complete
workspace qualification for this checkpoint.

The source dispatcher now spans 2,890 lines and 388 branch nodes,
compared with 3,099 lines and 410 branch nodes in the preceding map.
All 245 server addresses remain. This measures ownership extraction,
not a reduction in the whole repository's physical lines.

[Microsoft's Azure REST API guidelines](https://github.com/microsoft/api-guidelines/blob/vNext/azure/Guidelines.md#long-running-operations)
describe correlating a long-running operation monitor with its identity
and distinguishing identical retries from conflicting requests. The
5 December capture includes the 22 October 2026 change-history entry.
The next admission change should use the same preallocated request
identity already used for link ranking, without changing public legacy
response shapes or reusing it for a different snapshot. The current
checkpoint only binds status and extracts ownership.

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `e44b59c5102fafd2b9bd9d2018c374520af9a4e7a302bde5fccc5cb5133f788e` |
| Earlier HTTP contract | `2a43ea2264c19c2e5aa89cf03d860ea518536d455c8c70d390fa4b1bb9c0ba3b` |
| Scoped HTTP contract | `e123ae4857e271854906951c2206fff89f6186e1910d9f56dc1c5c72b36d758c` |
| Normalized owner body comparison | `774c7720d25ec902f36a78161a908e75ab3fe0d3cf24125a2429a6d3192c13bd` |
| Control ranking browser trials | `0b116bcc407842bd47f01402dcb2465ccb13ce29562458d9b2096bb1f50a3780` |
| Long-running ranking trials | `0f5d762fc8ba9083f3fde5dc4d082aafccb23c0e636d1d886bb65a3537c76fca` |
| Focused visual recovery | `8f0228e3da97de2543748ec6b0e2693ed91d4b38384bb9d7212a5a7baab4d512` |
| JavaScript suite | `0cd9e5fada6ea4f8eb47980d2471869071ed5ec87f830f24a0fd961c47ee3d34` |
| CRLF source checks | `9608ed87a3c73dbee69c2038343ded3326ce9061a65cffbbd220eb854f15b0bf` |
| Native rank and location fixture | `a63de7591535cd87fc38cb7b89c98d11d0dbb9d6c35dcf45f5b25eab9cf47ea4` |
| Native form fixtures | `f06e4315d0b3d315a13cc14a615895f26c8942ea395a1b52dc8d1462a92c4789` |
| Linux workspace suite | `863e1d518ccb78c0c82b38e82e3fab3680e6e33f0f44deed62872fe89292369b` |
| Layout and zoom | `41a6e476fe07c07c948f8366d01508791d5486bfe71f79cfbcb15cfd400bb680` |
| Microsoft Azure operation monitor guidance | `10083c22956c54bb9eda11b95142bbcbda3354f68ee02e4bfb3e380f6d9999e1` |

## Isolating reports and joining assessment fixtures

5 December 2026 · R01, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/e103e7a9d33825fdb49ce7824577a51e2aa7787e)

The hosted Windows test job at `0861cdf0` timed out waiting for the
assessment shutdown thread after the test released its shared fixture
lock. It had already verified the declined write, the retained assessment
and the stale result after the profile edit committed. Other server and
assessment fixtures can acquire the same mutex first. A controlled
scheduler harness held the competing owner for 3.25 seconds: the
former three-second completion receive reported timeout; joining the
thread and then reading its completion signal succeeded. The existing
assertion that shutdown does not finish while the fixture owns the
slot remains in place. Production assessment shutdown is unchanged.
[Hosted failing job](https://github.com/strmt7/smart-job-seeker/actions/runs/47494633449/job/145594848179) · [Rust JoinHandle::join](https://doc.rust-lang.org/std/thread/struct.JoinHandle.html#method.join)

The full Linux run at `d0bb00bc` separately processed both board
reports yet saved only one job in its fixture workspace. The new
deterministic reproduction called an unrelated in-process server's
background collector while the first report was queued. The earlier
implementation imported one job into that unrelated workspace. With
the test-only fixture guard, no report is removed by an unrelated
collector: both expected jobs are saved and reopen with their reports.
The dedicated background fixture continues to exercise the same
collection function while holding its own lock. Production collection,
the report delivery timeout and cancellation behavior are unchanged.

All eight discovery fixtures and the fit assessment fixture passed.
Each corrected fixture passed ten additional isolated repetitions.
The first candidate workspace run stopped at an unrelated temporary
directory write because the cloud overlay was out of space. After
moving forty verified, generated layout evidence directories while
retaining their original paths, the unchanged source passed all 1,599
Linux workspace tests, with 332 ignored. The optimized build succeeded, and all 16 direct control-ranking HTTP
responses matched the preceding compiled build. These tests do not
measure model accuracy.

The earlier `ec484984` hosted coverage run passed 1,725 tests and
retained 468 ignored, including both original fixtures.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47495608021)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `4760d9f422701749b527eb8caeb37356c774265a4eababc5b4c6efc618897532` |
| Unrelated-workspace baseline | `f052d2e7cce84b24481c63487a3bca0c2e11811cc17e80e505adcdf354070a66` |
| Discovery lifecycle suite | `317b855a3f2f35532291ca5870dbe8f49dad163fc869d2455b19bdbee2a7350c` |
| Controlled scheduler comparison | `971e854085e60f40a5910d805a45288267f31e1fcb85f96be998ef5687f78d90` |
| Fit assessment fixture | `1c45b40d2a46a31aa074f89b72f47e8fe997762e666ee9920c8866a931f43475` |
| Twenty isolated repetitions | `17504bee2c032d4539de6901a7e3a8d4cf54bab1327d4393f24a85617b387af7` |
| Earlier workspace run (disk capacity) | `0f6f8c65513b5804fda2e032ef23766c2da835036f74a899785ca315bf23da12` |
| Complete Linux workspace retry | `4d495da288678c471286c9bf3c9e973c74abb866066f3c4c90ae508d6ae371e8` |
| Rust JoinHandle contract | `f79ff6997897055d403286b5ed8360edde7275f53c30784cee618e2ad188ec47` |
| Compiled HTTP matches | `f812170fbca737a3d6b2db186afb764e34e7932e5ad17082d921192b4e01701f` |

## Preallocating the control ranking admission

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/73f68b695173fae2415eb16f091be9a328dfdd21)

Control-ranking admission now derives a task ID from the browser's
request nonce and saves the receipt before the first request. After
a lost, empty or unrelated acknowledgement, collection reads that exact
ID and session rather than looking up an arbitrary pending task again.
Known refusals retire only their saved receipt. The existing pending
lookup continues to recover legacy and focused-review owners before
starting anything new. The same receipt survives a replaced destination.

The active and retained rankings share one state lock and one immutable
review/snapshot binding. An identical admission replay does not reserve
a worker or resolve model preferences again. Changing the session or
captured snapshot refuses the reused ID. New prefixed task IDs require
their review on HTTP status reads; legacy task-only reads still work.
The terminal result's reduced public payload cannot lose its binding.

Sixteen direct HTTP checks on each executable covered request nonce
validation and both status contracts. Eighteen compiled browser trials
at 1,280 and 412 pixels included six uncertain acknowledgement cases:
each had one initial start, one pre-admission pending lookup, no
additional pending lookup, and status for its own ID. Two accelerated
long-running trials and 16 focused visual regressions passed.
The native fixture reused a prepared active admission through the
HTTP route, refused a changed page and review, and reused the retained
failure without invoking model setup. It also verified scoped status,
legacy replay and scroll-only capture. Three additional native form
fixtures, 310 JavaScript tests, 46 CRLF checks, 358 layout cases and
1,599 Rust workspace tests passed (332 ignored). No native inference or
external form actions were performed.

The previous `ec484984` Windows CI passed all five jobs, 145 browser
tests, 358 compiled layout cases and restoration of 14 files, five PDFs
and nine verified packet files. Both then-existing discovery and fit
fixtures passed in the hosted run; the later deterministic isolation
changes are qualified separately.
[Hosted Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47495607943)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `5dde0d93751d725e0aaee2e87f35d7a9c906d9d4c9a72f0759fe45538460eead` |
| Earlier HTTP contract | `11052dfeb54957c7a7ec76f55443cba6a35fda46a166596e1964d7cf13a36a88` |
| Preallocated admission HTTP contract | `2db646b59caa3822e2722b2c0ce097e7b66c3952d48b7816068a9ca7ffa727ea` |
| Control ranking recovery | `dafd15546123045a3abde2fec8aabc942a211699f810271a2515571ebd535648` |
| Long-running ranking trials | `a294e0ef51f833fdd16908e398e28eb6dffbf766f623848a1aa650a5c584bd06` |
| Focused visual recovery | `02727fd268ce08a2393b8bd9bc989456ddd880c847b54fcebdf750fe3c02df05` |
| JavaScript suite | `5e43f1a56bc74200136100005a07c511bab1fe1d818b9b0383166db59ad556a9` |
| CRLF source checks | `1dffc7385b57be72450991a052dbfc28e2774e31a91e91751e52b748c06b4296` |
| Native rank, replay and location fixture | `e3d98b0be1a62867183ed75c1ac26517a21deb6cd52f0079e8c70ec3cd9dd949` |
| Native form fixtures | `5b515aacb740adf932f323b7145c1315cf0b150e7343ad5470ec4e6b71fc514c` |
| Linux workspace suite | `4317fb22af12c485ca732e0ec4e9df63c9b892f218d50ea9c16ef2c58db784b8` |
| Layout and zoom | `4da7ad14a9dbaa7814fb2d0691118c98482a94dc9d73bebd0457015c27487d7e` |

## Binding board discovery to its durable request

5 December 2026 · R07 · [Source](https://github.com/strmt7/smart-job-seeker/commit/81dbc825fb92d39a68fbcf8d90fd254d0f7c0a60)

The browser saves a request ID before starting a board run. A lost,
empty or unrelated acknowledgement follows that ID instead of asking
for the latest owner. A known refusal clears only the saved receipt
and does not collect another run. A previous receipt must be recovered
before another start. The ordinary no-receipt recovery still checks
the local owner. Stop and the existing incremental dashboard refresh
retain their task identity.

The durable version-three checkpoint stores a digest of the ordered
board targets, optional search-plan binding and selected listing's
identity and URL. Identical current or retained admissions return the
same task ID before reserving another provider fetch. Different inputs
are refused. The store's atomic report/board import and Jobicy
reservation remain unchanged. Version-one and version-two checkpoints
and task starts without a request nonce remain readable and usable.
A malformed retained checkpoint is reported rather than silently
reused. The older version-two-only reader does not understand a
version-three receipt. The current owner retains only the latest
durable checkpoint and one in-process completed receipt; this does
not establish indefinite history or replay.

Fifteen direct HTTP cases passed on each executable. The 16 paired
browser trials at 1,280 and 412 pixels deliberately supplied unrelated
pending owners and acknowledgement IDs. The earlier build followed an
unrelated run in 12 trials and made ten post-start pending lookups.
The updated build followed no unrelated run and made no post-start
pending lookup. Both prior-receipt trials recovered the earlier task
without a new start. Known refusals did not poll; duplicate clicks
and interrupted status still collected their exact tasks.

Nine native discovery fixtures passed. The exact admission fixture
made one fictional board fetch across active, retained and reopened
replays, and recovered an independently interrupted checkpoint without
fetching again. Changed targets, order, plan binding or listing identity
produced a different digest. A malformed binding was rejected. The
Jobicy fixture replayed its permitted synthetic result without spending
another reservation, and a genuinely new request remained rate-limited.
Eighteen control-ranking regression trials, 310 JavaScript tests, 49
CRLF checks, 358 compiled layout cases and 1,600 Linux Rust tests
passed (332 ignored). These fixtures made no live provider requests
or inference calls.

The previous `4d7c391e` Windows CI and coverage both passed, including
the two corrected shared-slot fixtures. CI exercised 145 browser
tests, 358 compiled layout cases and restoration of 14 files, five PDFs
and nine verified packet files. Coverage passed 1,725 tests with 468
ignored.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47497331236) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47497331237)

| Evidence | SHA-256 |
| --- | --- |
| Optimized Linux executable | `b922bb8f1eade39fc42c8a0d6f240746e84aa73771c877d24b99673890aa528d` |
| Earlier HTTP contract | `6d614f3872fa2de12ca76b15815b4efdc427d9fdd3a3217fdf5aadc2ce3ec34e` |
| Preallocated board HTTP contract | `872ac59eef2dda83a910b819142ab240fe2198f8682f7b4d2f4ccd732166a3fc` |
| Earlier board admission browser trials | `be86b0ba1202bdf96217db2590d849edd7759d0c3072afd4fd87579cb656cd46` |
| Exact board admission browser trials | `27770eed50e3584c0071fecb25a38832e2b400ce2def6518ca889994416d47cd` |
| Control ranking recovery regression | `797b5cd62f9880dfc0d8e379f8531f7bc0e1fd3526d747e5993d03a828b28e2d` |
| JavaScript suite | `2bc844baa9808534a81a3c732a4ca38c04ca6fd6a046fffce44543582c63e2c2` |
| CRLF source checks | `2d1234c0f461e7c0e16c127f89e47bd542f1e3b46fc483db3530602e0461b15d` |
| Discovery lifecycle fixtures | `14763e9d22fe6ed78b125e533f710ac840010589e6fed85bb244790a628300fb` |
| Linux workspace suite | `e3a74386b5bc8d78f50d438ef7e4d1428d8e4b763889e51225c5b28c124d3d01` |
| Layout and zoom | `89d05316f7c4cbb5bd545046df5a5c522112e348d75fc83e623647d522a99aa6` |

## Preallocating choice advice including exact answers

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/a98c74fdbb25ba00910f0f4823519fbb15a28ba3)

Dropdown and radio advice save their original request ID before
sending. Model-backed and deterministic exact advice can both be
recovered by their exact scope after a missing acknowledgement. The
model worker's active and retained result and the separately retained
direct exact result share one state lock. The immutable binding covers
the review, field or group, exact answer hash, control kind and live
snapshot. Identical admission replays neither reserve another worker
nor resolve model settings again. Known refusals clear only the exact
receipt. New prefixed IDs require the full scope on status; legacy
task-only collection and direct exact replies remain compatible.

The exact-label path still returns its existing direct result and
does not occupy the model slot. Its retained result is independently
rechecked against the live review and snapshot, even if it originally
required no inference. This owner retains one model result and one
direct exact result for the existing ten-minute replay window; it
does not claim indefinite history.

Fifteen direct HTTP cases passed on each executable. Twenty baseline
browser trials and 44 candidate trials exercised both dropdown and
radio collectors at 1,280 and 412 pixels. The earlier build could not
recover eight lost or empty direct exact responses. The updated build
recovered all eight. Twenty uncertain admission trials each had one
initial start and no post-start pending rediscovery. The earlier
paired cases made 16 post-start pending lookups. The candidate's
16 known-owner, scope-mismatch and restored cases preserved their
previous status-only behavior.

The native fixture initially reused one nonce between two different
fictional pages and incorrectly assumed a selection always changed its
option inventory. The corrected fixtures derive distinct test identities,
check an ended original review and explicitly change the radio page's
URL before testing its stale snapshot. Only test modules changed
between the two builds; their production prefixes matched, but the
rebuilt optimized executable had a different identity. All compiled
HTTP, browser and layout cases were therefore rerun on that final
executable. The six native fixtures then passed, including
direct replay without a worker, active and retained model-result replay
with prepared results, a changed answer, an ended review and a changed
page. Sixteen board admission regression trials, 316 JavaScript tests,
55 CRLF checks, 358 compiled layout cases and 1,600 Rust workspace tests
passed (332 ignored). No native inference or external actions occurred.

The previous `f60caa6d` Windows CI and coverage passed. CI had 145
browser tests, 358 layout cases and restoration of 14 files, five
PDFs and nine verified packet files. Coverage passed 1,725 tests with
468 ignored.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47498830576) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47498830572)

| Evidence | SHA-256 |
| --- | --- |
| Initial optimized executable | `5e05db52d6191b01f5134ed38a0ef75b8d3b796c05032125d1e10f2e875a9954` |
| Optimized build after fixture correction | `b1967ec75d0a92e0378bd2dc47a2500732ec4f4c529a0887dd89341656facae8` |
| Unchanged production source prefixes | `09491adf1607f76103d2816fc8682c5c037415969a709d0465b5abf1fdec93d5` |
| Earlier HTTP contract | `ffe6cbc355fce75d12b0867f3cda07dfbc9ad5cd4d72562638f06aad02996dc4` |
| Preallocated advice HTTP contract | `7c92ce0757a9469160e4f1abb0a940b98a15939f552542bd02ca4211b6ed3ef2` |
| Earlier advice admission browser trials | `6ab7669dfe185a81504c01a1af5694f8835b38f8f09adeab270afe2b466c4126` |
| Exact advice admission browser trials | `d3f6453b4981c7196d18845794820ab060d93ba89792a0814076959d678a4d2e` |
| Board admission recovery regression | `b610f84f0e13862071860d3f8cc69d1a0b922b517f87b3360b7e2cb708455753` |
| JavaScript suite | `5df3e2c2a6c0c4207d2502f5021816b4544c00916d9b77b04e43010352648bda` |
| CRLF source checks | `d76b2291e12c583f77ee8aeaae882eace78b4320abac93d457c7b1fb892384f0` |
| Earlier native fixture assertion failures | `16623bbf9e2f9f1f0fed4ea9efd8fe7faccf26dff32867d0520e2289c1698986` |
| Native choice action fixtures | `62f2f52bea94ce2cf3633a097d1891a8f11f4362be08fb0192cdc53fcb5a063a` |
| Native form fixtures | `c067a9ebf388c66e9c2937180c71afa1d97ed601c399ead648d61555dbe015bc` |
| Linux workspace suite | `0ed6344b1818f4c423ec65ba2835f7afeacd3cfc927bf08294c7a02e5db8e272` |
| Layout and zoom | `af55c82259d10bfa3038b271c8c6fdf13d9ba8106cc3f64bd434ce4e6ab1b27a` |

## Preallocating focused and choice visual reviews

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/416e27e557541ab90480f33e80233309c9c1ffe5)

Focused ranked controls, custom choice fields, rendered options,
selected values, radio groups and radio options reserve the receipt
before admission. The server binds the optional request nonce to
the route and actual request scope. An exact active or retained
admission replay returns the original screenshot and capture-save
result without taking a second screenshot or starting another worker.
The latest completed task retains its original image for these
stable admissions (bounded at 4 MiB); the status route requires
the original scope and continues to recheck the live crop hash and
snapshot. An exact admission receipt is not proof of current evidence.

Seventeen direct HTTP cases passed on each executable. Thirty-six
paired browser trials exercised the six paths at 1,280 and 412 pixels
with lost, empty and unrelated start acknowledgements. The earlier
build made 24 post-start pending lookups and collected 24 results;
the updated build made none and collected all 36 by their preallocated
IDs. Each trial started exactly once, collected exactly once, and
made no model calls or field interactions. Forty-four choice advice
recovery regression trials also passed.

Six native browser fixtures passed. The Linux radio fixture used two
real admission endpoints with a disk-backed record; both active and
retained identical start replays returned the original capture, kept
one capture event, did not change the pending revision, and rejected
a different request or unscoped status. The fixture collected a
non-model failure and verified that replay did not recreate pending
work. The other native fixtures use prepared observations to verify
live scope and unchanged evidence. All 326 JavaScript tests, 65 CRLF
checks, 358 compiled layout cases and 1,600 Rust workspace tests passed
(332 ignored). No native inference or external application interaction
was performed.

The earlier board discovery checkpoint's Windows coverage run passed
1,726 tests (468 ignored), including the exact active, retained and
interrupted board checkpoint fixture.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47500367362)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `b0e2908ff72fa7850c4744cb154624d7b7df95b68faf82e20beeceea4cf5d7e8` |
| Earlier HTTP contract | `7c8e3546bce2e5915b599a9b13750e1aa0f7bde5af6531185ac2adc0c8145cb6` |
| Exact visual admission HTTP contract | `4c2e1cc58fd439eeb1a36d39e129c423f45dcf5b64eb39e257c63b491d6f5f0e` |
| Earlier visual admission browser trials | `cc1134e7c8fe8a9d143f42b24d719dc297fbebebd6b304f8836536fc3e954725` |
| Exact visual admission browser trials | `5855c05c07c15f64a1b8b3d380a5fed6ecd8ac92a64d0e48af89bba558674593` |
| Choice advice admission regression | `b2300a1f9455f32a8e658eb3a646b646ad7a7a9601bf48c35ba98d86a1ff040d` |
| JavaScript suite | `dbf3ce7d93376febc7060de49fd24b88142454dc14c98ebe3cf66cce4a6d77f6` |
| CRLF source checks | `64166dd1a63c8133c90cd8a18d100337d557cb5f21eb152650eb5898bca53da9` |
| Native choice action fixtures | `db78f30ec1551993b7120f7cb57388cd0a99be95a4635f1264c0851b35bf5c5b` |
| Native form fixtures | `85acee5f687ea44c1203bb6d93820c6ef8434799b8de4c0865c7db6308fbc643` |
| Linux workspace suite | `14d552db85ab8495eac79e5973a4aece755cf90084a9cf3cba880cd416875b0f` |
| Layout and zoom | `6ee283f3e064ff41e10d3978952b0822c5df707383c0278ebbb617041555531d` |

## Preallocating reviewed choice actions

5 December 2026 · R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/dac321b70f6dd6c23ac1d0165f11ba7c5f722869)

Open, select and both scroll directions save the exact action ID before
sending the reviewed request. The server binds the route, original
review, selector, option or direction and one-use visual task to the
admission. Both confirmations still have to be true. An identical
active or last completed receipt returns before consuming another
visual observation or recording another action grant. Scoped status
collects the existing result, including uncertainty; neither transport
failure nor an incomplete acknowledgement repeats the interaction.
If the original outcome is no longer available, inspect the live form
and review new evidence. This is not an indefinite idempotency ledger.

[Stripe's API idempotency documentation](https://docs.stripe.com/api/idempotent_requests)
was read through the bounded Crawl4AI adapter on 5 December 2026.
It distinguishes endpoint execution from validation, compares repeated
request parameters and describes finite retention. Smart Jobseeker's
reviewed browser actions deliberately use status-only retry, not
automatic repetition of failed or partially completed work. The native
capture receipt is retained privately.

Sixteen direct compiled HTTP checks passed on each executable.
Twenty-four paired browser trials at 1,280 and 412 pixels exercised
all four operations with lost, empty and unrelated acknowledgements.
The earlier build made 16 post-start pending lookups and collected 16
results. The updated build made none and collected all 24 through the
original preallocated task ID. Every trial started and collected once;
no external action occurred. Eight dedicated JavaScript cases also
cover closure, known rejection and missing original status.

Three real native browser fixtures passed on fictional local forms.
Active and completed action admission replay returned the same task
ID for open, select and scroll, did not change the pending revision,
and refused a different visual task and unscoped status. A new legacy
start with already-consumed evidence was still refused. The existing
opening fixture's browser click count remained unchanged after replay.
The upload-cleared fixture preserved its manual review stop.
All 334 JavaScript tests, 73 CRLF checks, 358 compiled layout cases and
1,600 Rust workspace tests passed (332 ignored). No native inference or
external application interaction was performed.

The board discovery checkpoint's full Windows CI passed (145 browser
tests, 358 compiled layout cases, 14 restored files, five PDFs and
nine verified packet files). The later choice advice checkpoint's
Windows coverage passed 1,726 tests with 468 ignored.
[Board CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47500367401) · [Choice advice coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47501778868)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `27b001e9cd1eb6d4d0ba300fcb6c62c735d59ec286bfc20440787c8d208c6982` |
| Earlier HTTP contract | `04474e0d4055f045a90f8896ed4a653d80cb80f81ca44563e5aecac03928ee64` |
| Exact action admission HTTP contract | `9ced3b5ec539590656fb7ca8a843c7c32d7e8bb713696e9712bbeb0f5445d059` |
| Earlier action admission browser trials | `5b6f45339d96868f130bea2c94d6c67db9f5018c4d2e207efe6942084e2997e7` |
| Exact action admission browser trials | `f59697b1fe2c34f018dbd5beb22a6e1bfa0fd0cb611b66d644e132314e208173` |
| JavaScript suite | `58cc341a03ae6343ed6280cb69ae513510b61b11f8423cafe36d2dc97034dee0` |
| CRLF source checks | `4a38779c4632d9e33cd5055359ed58caa93862a3d56b44c41d31cf4ed7a91f22` |
| Native reviewed choice action fixtures | `4f5722c0ef1063ad16ac87a4695a8c026341673950ae8c6875d59d1218561835` |
| Linux workspace suite | `7232c66129c40f850481319d0deeb5cf7f0d6d6a55e133e90cb81e294fa5ea2a` |
| Layout and zoom | `3c40f9832f25598fa3beb96c33af6275d0d52ccb412bc42b6244354098b2db4b` |
| Primary API guidance, native capture | `1e1bd1ef0ad5ea1a9861cc6855153b2a2a52e06259330a5300b60d125c0e65ac` |

## Scoping and bounding whole-form visual recovery

5 December 2026 · R01, R04 · [Source](https://github.com/strmt7/smart-job-seeker/commit/ab12b54553155766e4a59d831ab5258500bb3694)

The foreground segment and close-up collector, final segment recheck
and recovered receipt share the same status function. The HTTP
owner checks the original review, segment, half and targeted field
before consuming an active or retained result. Older task-only
requests remain supported; older browser receipts may omit the
target field and identify it from the returned observation. Running
and failed responses include the capture scope. The browser
validates the returned scope and result arrays before retiring the
receipt. An interrupted or malformed response leaves it available.

Thirteen direct HTTP cases passed on each executable. Fourteen
paired browser trials at 1,280 and 412 pixels exercised full and half
capture labels, legacy field receipts, missing or unrelated results,
interrupted transport, stale pages and a long-running observation.
The old build rendered two unrelated-review results and discarded
two malformed receipts. The updated build rendered neither unrelated
result and retained both malformed receipts. Both long-running
candidate trials returned control after 240 status reads and recovered
the exact result after the user retried. The earlier browser remained
in the collector until its 246th response. The test accelerates only
the 1,500 ms timer, so it measures reads rather than real elapsed
latency. None of the 28 browser cases started a new review.

Two native Rust fixtures passed: one binds active, retained and
failed captures; the other drives the actual HTTP entry point and
checks that a foreign segment leaves the pending manual review
revision untouched. Three prior visual UI fixtures were updated to
return the actual capture metadata, then the complete 340-test suite
passed, with 32 CRLF checks. The compiled candidate passed 358 layout
cases and the 70-case visual follow-up qualification including 19
viewport captures, with no model calls or external forms. The full
Linux workspace passed 1,601 tests (332 ignored). The Windows-only
sealed prefill fixture does not run on Linux and is not counted here.

[MDN's timer documentation](https://developer.mozilla.org/en-US/docs/Web/API/Window/setTimeout),
updated 26 October 2026, explains that actual delays can exceed the
requested delay and inactive tabs are throttled. The first native
capture returned HTTP 200 but failed an incorrect expected-content
marker; a second capture verified the actual heading.
[MDN's monotonic clock documentation](https://developer.mozilla.org/en-US/docs/Web/API/Performance/now)
was also read. The current bound is 240 reads and six nominal minutes
of scheduled waits, not a guaranteed elapsed deadline. A later
control-plane change should add elapsed-time checking without
replacing the bounded read count.

The preceding choice advice checkpoint's hosted Windows CI passed
all five jobs: 145 browser tests, 358 compiled layout cases, 14
restored files, five PDFs and nine verified packet files.
[Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47501778835)

| Evidence | SHA-256 |
| --- | --- |
| Optimized executable | `8f31d1a0282a276c9756a9248f2ea47b8ff614571ec31a34a8e74be4eae0da15` |
| Earlier HTTP contract | `9e0877f438fe7eba322f5bd6d165dde6ec8b2b29f96cf3be196ba87cdad1ffc3` |
| Scoped status HTTP contract | `ff4189450946cd58e79192b43ee3dfa98bb65e7ea2f5717c212e23ec3199acfc` |
| Earlier recovery browser trials | `091843bd9e43a367fe838ee8148c87e6d904432042d07b6980b38f4355b6a100` |
| Scoped recovery browser trials | `676e2d3143c200ece3837fd993d443d13c2a750db57d4db5ef3eff5ab0438524` |
| JavaScript suite | `9163502853637793aabf6c7c90040ced062383be2e11b5355a60c70769611074` |
| CRLF source checks | `d7665b70f61863d99c60d25bcd33fca8b8370f16003c825ff8bae8728049a069` |
| Native scope and HTTP pending fixtures | `b47104c73b123161810a6d2bd9379569d8321aa2967592d51902dff06b210096` |
| Linux workspace suite | `10980c67be9afcac3d8c88cde307c02d69c9e64f3eee721e5d254ade85dedc0e` |
| Layout and zoom | `ef6b365dbb7f3253bb02aaa15c9947c0fc521a0f55c7ee046f3d64a6e5911195` |
| Compiled visual follow-up qualification | `6879a16bd52cf55de2d6287124c3cdca737d1d00b9d04306eb701912126960f5` |
| Source-asset preflight | `310868b1029df4157cfe2486d7e7b1018e3a81c34092b91fd0f09fac038f0c9c` |
| MDN timer behavior, verified native capture | `0029597b5e45193066137c858f812eb16b263a8db8183638d54b37690bdcc773` |
| Initial capture with unmatched marker | `a8e865cc9a56e956a5500705dfb7bb9d27d1d90d27c36b913375037288988283` |
| MDN monotonic clock, native capture | `b8472d6d8c648e543cd96574adc44326b3011142096e64dd8700e85577a145c8` |

## Preallocating whole-form captures and retaining their archive

5 December 2026 · R01, R04, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/b45d76a9bb6fc2784b3cbd6280c38559edac1f1b)

The page and targeted visual HTTP endpoints now have a dedicated
owner. Dispatcher function span decreased from 2,928 to 2,527 lines;
its branch count decreased from 396 to 343. All 245 server addresses
remain in the method ledger. The collection/freshness body matches
the earlier implementation after normalizing whitespace, one
trailing comma and a closure block around the same expression.

The browser reserves the exact capture ID before transmission. The
server binds the review, segment, half and target to the request,
and retains one original start image (up to the existing 4 MiB
limit) apart from the 18 retained observation results. Identical
active or latest retained admission returns the original receipt.
Once an earlier start image has been replaced, its retained result
can still be collected: another start is refused. This is a bounded
in-memory receipt, not an indefinite history. Manual pending reasons
and archive writes retain their existing meaning. The full scope is
required for new stable-ID status; older requests remain compatible.

The archive path, screenshot context and browser viewer now accept
the new exact capture ID as well as legacy 32-hex IDs. Older app
versions do not recognize the new archived result identity, so
downgrading is not a reliable way to view newly saved transcriptions.
No schema migration is needed for existing records.

Twenty-four direct HTTP cases passed on each executable. Ten paired
browser trials at 1,280 and 412 pixels exercised normal, lost, empty,
unrelated and known-refusal acknowledgements. The earlier build
recovered none of six lost/empty/unrelated responses. The updated
build recovered all six by the original receipt, one start each,
without presenting unknown coverage as a current complete verdict.
Two known refusals retired their receipt without polling. Fourteen
compiled scoped-recovery regression trials passed. The monotonic
elapsed check now stops admitting new status reads after six elapsed
minutes in addition to the 240-read ceiling; suspended tabs can
resume later, and an in-flight read may return after that deadline.
The UI retry is not offered until the preceding refresh ends.

Three native browser fixtures passed, including a file-backed Linux
fixture with two real half-segment admissions. Identical active and
retained replay preserved one capture event and the pending revision;
a changed request and unscoped status were refused. Both unsupported
native inference outcomes were archived independently, and the earlier
start image was replaced without losing its scoped result. Two focused
archive/scope tests, 342 JavaScript tests, 35 CRLF checks, 358 compiled
layout cases, 70 visual follow-up cases including 19 viewports and
1,601 Rust workspace tests passed (332 ignored). The initial optimized
candidate had an unused import; the final build removed it, changed
the executable identity, and repeated the compiled admission, scope,
layout and follow-up trials. No native inference or external form
interaction occurred.

The preceding choice action checkpoint's Windows coverage passed
1,726 tests (468 ignored). All five Windows CI jobs passed, including
145 browser tests, 358 layout cases, 14 restored files, five PDFs and
nine verified packet files.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47503423041) · [Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47503423067)

The next R08 research round verified
[Google JobPosting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
(last updated 8 September 2026) and [Schema.org JobPosting](https://schema.org/JobPosting).
Publication date, hiring-organization identifier and expiration are
distinct fields; a provider's stored date is not independent proof
of vacancy identity or current availability. Use these as separate
review evidence rather than silently merging a repost.

| Evidence | SHA-256 |
| --- | --- |
| Final optimized executable | `cec4e00f2b13f105d2f057e7381a6de0cab0d10433c120722cd67ab6d3b61c88` |
| Initial optimized executable | `5d5003667679b4016cbc37086510265bee3263f21113e0bb926922ae776ba971` |
| Earlier HTTP contract | `c3c60e32e0ef2e16cc69f608eda9b5a7c385495ff2689bccf8441ce143821aeb` |
| Exact admission HTTP contract | `4afeec6a3c545c5a74704d262c6696896624429d4a9ab5bb4d2531a2cbd9809c` |
| Earlier admission browser trials | `4366aa8028112a52fcd22e9d095b286b8fdf55b0ff2bb493c6a86894b4b607a4` |
| Exact admission browser trials | `f8b1883b2c806ffdf508a3db5d0133191d0ecd0c70c20854943378a6745259b9` |
| Scoped recovery regression | `e06a2526eac9cf2ca3cf68b16800c973827cd125212f87b44081f838c375ebde` |
| JavaScript suite | `0ec741e34eccfc207c47ac9390da537dacb585adea549559457c370a2e28a692` |
| CRLF source checks | `b7631d0a2b289f3c3d5d4050a17ad3502156740f75af8e18fd27fb5d474f8119` |
| Final native admission and archive fixtures | `e2e25d362796bba5ad9ee0a826e1e90adcd48cf6a050cbc04b8d4965a4b16b30` |
| Linux workspace suite | `fb1fc81f086a8e1354c81f67ec7ede95229095a1a5e1f821e4dd6766640d6e53` |
| Layout and zoom | `254a98f23071f36725c74ceb1c9c7707426b3427852cfea00b05a190be84de72` |
| Compiled visual follow-up qualification | `5c1f564ed5e7eacfaf3ae62135b5057d25d844db555c96c0a4750bd780bd8518` |
| Normalized collection and freshness body | `b16930b31da484b1cf2bf6e59cfbc85dc0c9eaa328a5a40e6773d5bef74f0066` |
| Google JobPosting guidance, native capture | `4708109c6ee8214a53c41158ab688d6c36253ff80be27060e11e081096380ef1` |
| Schema.org JobPosting, native capture | `01db94f8c4ccc4931ed607eae8c6297a7d17b48344dd2dc35535048122cdaf18` |

## Binding duplicate comparisons to the reviewed pair

5 December 2026 · R08, R01 · [Source](https://github.com/strmt7/smart-job-seeker/commit/76d5d788eae35c139b8e2aa713fbf488352b37f7)

The original ordered saved-job identities and pending pair revision
now bind one comparison admission. Exact active or retained replay
returns the prior task ID before model configuration or another input
read. The input digest includes the complete listings, source identity
and pair revision, but the model prompt is unchanged. A decided pair
or a reopened revision invalidates earlier advice, even when the
description is restored to its original text. Status is checked
against the original scope before collection; failure and running
results retain the binding. Older task-only status remains supported.

The browser reserves the receipt before transmission and follows the
exact task for at most 240 reads or four elapsed minutes, whichever
comes first. A suspended tab may return later, and a read already
in flight can finish after the deadline. Another pair cannot overwrite
the receipt. The user may explicitly collect the earlier status
without showing its advice in the new pair; an outdated recovery
button cannot start anything or substitute a replacement receipt.

Sixteen direct HTTP checks passed on each executable. Twenty paired
browser trials at 1,280 and 412 pixels exercised normal, lost, empty,
unrelated, malformed, refused, other-pair and long-running responses.
All six uncertain admission acknowledgements were recovered by the
original ID (none before). The earlier clients rendered two unrelated
results and discarded the malformed receipts; the updated clients
retained both categories without displaying advice. Two earlier
receipts were preserved, and two explicit earlier-status recoveries
settled without a new start or unrelated advice. The long-running
candidate trials returned control after 240 reads and recovered the
remaining six responses on retry. No external forms or model calls
occurred.

The normal duplicate review now presents source-reported posting
dates separately from workspace first/last observation. Four
independently authored synthetic recycled-identifier, syndicated,
cross-board collision and date-correction cases retained their
metadata, explicitly reviewed decisions and alias holds across a
workspace reopen. These are not an independently labeled public
corpus. The frozen 104-pair qualification matched every proposal,
reason and case membership across the two binaries; all five misses
were manually compared and seven decisions reopened. Both runs
preserved their own 1,165-byte unsent email draft; the two generated
draft hashes need not match across separately created runs.

Four native prepared comparison tests and the four-case metadata
fixture passed, including a changed then restored listing whose
new pair revision invalidated the old result. All 350 JavaScript
tests, 12 CRLF checks, 358 compiled layout cases and 1,602 Rust
workspace tests passed (332 ignored). The final browser build
includes the explicit earlier-status recovery control and matches
the final compiled HTTP, browser, cohort and layout receipts.

The previous whole-form scoped checkpoint's hosted Windows coverage
passed 1,727 tests with 468 ignored; the active/retained capture
and failed HTTP pending-revision fixtures both passed. All five CI
jobs passed, including 145 browser tests, 358 compiled layout cases,
14 restored files, five PDFs and nine verified packet files.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47505397166) · [Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47505397153)

| Evidence | SHA-256 |
| --- | --- |
| Final optimized executable | `2397d63bffdbc07a9caf04c172fdd8ece37b6391d4caab12c38685f766c15eea` |
| Earlier optimized executable before earlier-recovery control | `d8b7be5942f89a3e28c40040c9d3791403a284bcac44fb4ebb7659e9e91a09a4` |
| Earlier HTTP contract | `ffa0fdf9cb5fe39069ae773b8998e915103e79202d28535f7559ce1ae8540d6b` |
| Exact pair admission HTTP contract | `5e9d8ec99296670cc3f59563ddc902eec12361b888a60cded03b801c41c39941` |
| Earlier comparison browser trials | `2b3ec529cb46eb81dc909ab219fd5dc82238565ffa5902182b2f694f38a8cb8e` |
| Exact comparison browser trials | `b3a9be8d58f1392711d3568d96e65602fc45be6e79c5bb31226187b07d991728` |
| Earlier 104-pair comparison cohort | `5d65d17b9d0f1b53254ae27348e23a8a7fc3af6443c658c6c6c5bf19c0fa8a13` |
| Final 104-pair comparison cohort | `9c183a59cef37a4b2624f7e47876c15702443e4da1ae9c2621d84f395979e64d` |
| JavaScript suite | `b7ff7faecfcc4f0d08feb93e8d33bae34fa6fe106a1910367fd88f52611082d6` |
| CRLF source checks | `494c84763b383aa157ac296e2f717679d70375829ee89595561cf55e38b9b307` |
| Native prepared comparison and date-evidence fixtures | `d49ce7ff75c3c3f61769be94a3ba37961237b81cc7ee417c88d59ad19bcb803f` |
| Linux workspace suite | `6dc0247e4f3b2f6b194edfd1451624fc34c2acf7f2af3fd293de57e7cc93b942` |
| Layout and zoom | `38037013ee8751f2b0f83a3a2c4419d2c0d9ec064de9bd5e61f495b5a6cca44c` |

## Binding duplicate search to the original page

5 December 2026 · R08, R01, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/178925f7d2e78a4f93056e155e14d459ec82753b)

One active and one retained duplicate search now share a state owner.
A stable browser admission identifies the original saved job, normalized
cursor (including the distinction between an unpaged search and the empty
first page), and related or all-jobs scope. Replay checks that identity
before rebuilding candidate inputs or configuring a model. Scoped status
and cancellation reject mismatches before publishing or stopping work.
The full original input digest is checked again before saving the candidates;
a confirmed missing or changed target invalidates the result, while a
transient workspace read failure leaves the result available. The older
task-only status and job-only browser receipt can still be collected.

The browser stores its receipt before transmitting the start request.
A shared collector preserves it through ambiguous admission and invalid
status, checking the actual page even when the user presses a different
search button. It advances the cursor only from a saved, accounted result
and does not retire a replacement receipt. Partial groups keep their page.
A pending worker returns control after 240 reads or four monotonic elapsed
minutes, whichever comes first; a suspended tab or in-flight request may
settle later. Native inference deadlines and prompts are unchanged.

Twenty-two direct HTTP cases passed on each binary. Forty-two paired compiled
browser trials covered three search scopes at 1,280 and 412 pixels. Eighteen
lost, empty or foreign start acknowledgements recovered the original result
(all failed before). Twelve wrong-scope or unsaved terminal responses that
the earlier clients accepted are now rejected with their receipt and cursor
retained. All six long-running candidate cases returned control after 240
reads and settled the remaining six on retry without another start.
Six partial-group cases retained the correct progress. The 20 compiled
comparison trials also passed. Neither browser qualification invoked a model.

The 104-pair frozen cohort reproduced every proposal and reason, including
all five missed pairs manually reviewed and all seven reopened decisions.
Both runs retained their own 1,165-byte unsent draft. This remains a
fictional cohort, not the required independently labeled public corpus.

Thirteen native search tests passed (one resource-gated test ignored),
including exact active/retained replay, scoped cancellation, stale input
and retryable saving. All 356 JavaScript tests, 18 CRLF checks, 358 compiled
layout cases and 1,602 Linux Rust workspace tests passed (332 ignored).
The prior whole-form admission checkpoint passed hosted coverage with
1,727 tests and 468 ignored; all five CI jobs passed.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47506996520) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47506996485)

The duplicate comparison result region now announces updates politely
without moving focus, following [WCAG 2.2 status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)
(captured 5 December). The workspace already has a status region for search
notifications. This checks the markup, not a screen-reader qualification.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `8fed39310cfa3803caba59d8fe626fc8077470b334a9b437adc89f9c597fc7ce` |
| Earlier HTTP contract | `260c20b04e96c58b2dcaf794e442b9a20ec14ca2efbc47fbac24012e719c05c7` |
| Scoped HTTP contract | `9dec0aeaf9ee57bf4738b13aa49715f5736cdca779c0c9a342217af67112549a` |
| Earlier browser trials | `56708b1fe5e8b664af018285072e5d63d81f904ed6f4f34a897652b711a8fcd1` |
| Scoped browser trials | `499716fd33faeb65362cdabdae2885ca403ab21c628f45514820288e6f9dfc25` |
| Comparison browser regression | `f051777d5e962b099a23bfb5ba86a35aea7d7179544908525989131e61d3b934` |
| Earlier 104-pair cohort | `9c183a59cef37a4b2624f7e47876c15702443e4da1ae9c2621d84f395979e64d` |
| Candidate 104-pair cohort | `f6ea9982e1f0689753d9307c1b770cf9af8201ea8fe7d9a52c64b3b3535eb4c3` |
| JavaScript suite | `025c758d0e9c89621d32a8f1148ef6b3ce2f6095e3a3918c7c6feed9b7548cef` |
| CRLF checks | `a3c902dd752a5f4e18680507ac3ba8a2c654a9b1f05aabcc6abb346bc8bbd175` |
| Native prepared search and cancellation tests | `d81f8c4aa57e2db8a3bbafc78d438e36ddc91f3b141fb0bf604c33313c0da633` |
| Linux workspace suite | `477083335a94777c111b784b4f04e02d2a65053299173351d9395047718b9126` |
| Compiled layout and zoom | `2c0786a1d036d927260fe79ee67d24a47d9e700aa5c65e79a70143c44eac9519` |
| WCAG status-message primary-source capture | `bc8510e3b90ac8ce89d7e39ce77a2fb9536a252cd529ebcae92e4f64f87caff8` |

## Binding application checks to their original route and queue

5 December 2026 · R07, R01, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/41a5038a47a3c13265abf0068ab54f40158d2b71)

The active and last collected application checks now share one state owner.
A stable admission binds the saved job, original listing versus source
application route, explicit external-destination preference and standalone
versus queued caller. Exact replay returns the earlier task ID before
model configuration, browser admission or a new listing read. Status
validates those choices before reading or publishing results. The existing
saved-listing revision still governs whether contact and route evidence is
current. The older task-only and job-only status forms remain supported.
The last result is retained in the current process, not across restart.

The browser stores its receipt before transmitting either standalone or
queued requests and follows the original scope using one collector.
A pending standalone receipt is not replaced by the active queue. A
queued check with no local queue is shown as **Recover earlier queued
application check**; only an explicit action collects that exact result,
with no new check and no advancement of another tab's inspection queue.
A different route request cannot silently reinterpret an earlier listing
check as a verified source application link. Uncertain or malformed
status preserves its original receipt. Collection returns control after
240 status reads or four monotonic elapsed minutes, whichever comes
first; suspended tabs and an in-flight request may settle later.

Fifteen direct HTTP checks passed against each executable. Forty-two
paired compiled trials exercised listing, source application and queued
checks at 1,280 and 412 pixels with fictional replies. All 18 ambiguous
start acknowledgements followed the exact original task in one status
read, including the two empty queued responses that previously paused.
The previous clients accepted six foreign-task acknowledgements and six
unrelated stale results; the candidate instead followed the original task
for the former and rejected the latter. All six malformed and six
wrong-scope results left their receipt available. The six long-running
candidate trials returned control after 240 reads and settled the final
six on retry with no new start. Two additional paired recovery trials
changed from automatic adoption of another queued check to explicit
collection of the original result.

Twenty-three enabled native application-check tests passed (23 ignored),
including the prepared stable-admission case, stale listings and source
route changes. Four separately selected native browser cases inspected
fictional local pages: contacts through listing and application routes,
field discovery without submission, disappearing fields and incomplete
scope. All passed. The compiled-reply trials made no actual browser
inspection or model calls; the native local-page checks did not open real
employer pages. All 363 JavaScript tests, 25 CRLF checks, 358 layout cases
and 1,603 Linux Rust workspace tests passed (332 ignored). The first
prepared-state run failed because its test harness treated the direct
dispatcher error as a framed HTTP response; the corrected harness passed
and the separate compiled HTTP tests verified the actual error responses.

[Google AIP-155](https://google.aip.dev/155) recommends returning the
original result for duplicate request IDs after an ambiguous network
response. [Microsoft's asynchronous operation guidance](https://learn.microsoft.com/en-us/azure/azure-resource-manager/management/async-operations)
(updated 27 February 2026) separates operation admission from checking
one exact operation's status and its polling interval. Both were read on
5 December 2026. This local implementation uses a bounded active and
last-result slot, not a durable general idempotency guarantee.

The previous comparison checkpoint passed hosted Windows coverage with
1,728 tests and 468 ignored. All five CI jobs passed, including 145
browser tests with four filtered out.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47508684121) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47508684069)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `32237b40b7a155317805ea24368d8851c9ae6f7e18ae85e7450413e3378ea724` |
| Earlier HTTP contract | `b60d3b041dac917bc58ce891c4489d9be5f706457870271f0dba651df598d81a` |
| Exact HTTP contract | `6c746bf70904af099f0672caeed504a2b8ee348c8878b276c4421551aa63f023` |
| Earlier compiled browser trials | `3b06bba97d2357bce81a34f0456a07d23567cb0beb30a2c9003b7d5dea40b64c` |
| Exact compiled browser trials | `115d81b4c27cf8917af62a64596c83a0171b5c2aca17367623913a3c25638e57` |
| Earlier queued recovery | `2cd61150b1e6582273a1e20e7380505dae7ce380dc5d75016f1e5472f743d34a` |
| Explicit queued recovery | `873fe29412b07c1e4b61d3996e39a3bcf9877c684fa9a136df1c3446a269eeac` |
| JavaScript suite | `1cc1cf4f4a21f2fc02e0f3c189633ab32689dfd6ed6f4f6b4c5489a074815321` |
| CRLF checks | `f8cb06427644e915d5977a600fcca9a0b8fe5f76014fe1934dad07b631de2870` |
| Native prepared checks | `af13838431465c5f9f40ff9a2c31836415d7cab131d05b865751b5cd769a2060` |
| Native fictional browser checks | `f0b5387473db4437b94ffdadc1263fd1c38048bb37ba782782352a7fa75c9e2f` |
| Linux workspace suite | `6ccbe98f50dd6b0174dc05b4cd47fede500e0f1a8ef3a06816e714d22df03a80` |
| Compiled layout and zoom | `81c1f7a5d6a8bd7eba2ecb452cc40d2fd787d8dd0e59109212486dfae86b7084` |
| Google request identification source | `7b6d4eea7bade8e6d6a2f38ae42c80e74d216b8b93e763a457486fb62689b0a6` |
| Microsoft async operation source | `a83163ebc80b153c60ec7dee709eb5e435bde77fedcfa4290512f7a262d9ffcc` |

## Binding listing inspections to their original URL and caller

5 December 2026 · R07, R01, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/6abcfb5de9f5326774a0a6d099746f8aa179b614)

Listing inspection now retains the active and last collected result under
one owner. An admission binds the normalized requested URL, validated
search attribution, and standalone, saved reinspection or queued caller.
For a saved reinspection, the original saved job ID and URL are checked
before starting and before publishing a new inspection result. An
unchanged stable admission returns the earlier task ID before model
configuration or extraction. Changing the search context or the caller
cannot reuse that admission. The original attribution belongs to the
task; status and discard transmit its task ID, URL and caller rather than
repeatedly transmitting the search metadata. The earlier reviewed
description replacement and capture rules remain intact.

The standalone search card, saved reinspection, selected other role and
selected-listings queue all store their original receipt before admission.
The earlier task-only tab pointer remains readable; an older application
build cannot interpret new structured pointers after a downgrade. These
are current-process receipts, not restart-durable jobs. Collection checks
scope before displaying or advancing a saved result and returns control
after 240 reads or four monotonic elapsed minutes, whichever comes first.
Suspended tabs and in-flight requests may settle later. The recovery
panel can explicitly collect an earlier queued result without replacing
a different standalone pointer, discarding it or advancing another
queue. The exact queue task remains with its local owner when available.

Nineteen direct HTTP checks passed for each executable. Forty-two paired
compiled trials exercised saved reinspection, standalone search results
and queued listing inspection at 1,280 and 412 pixels. All 18 uncertain
acknowledgements recovered the original result in one status read. The
baseline followed six foreign task IDs; two saved-reinspection controls
noticed the unrelated saved job only after receiving that result. The
new client follows no foreign task ID and rejects all six wrong-scope
and six incomplete results without retiring their original pointers.
All six long-running candidate cases returned control at 240 reads and
settled the final six responses on retry. The two explicit earlier-queue
trials retained the unrelated standalone pointer (neither before),
made one status read and started no work. The 42 application-check
regression trials also passed. These compiled-reply tests do not inspect
external pages or invoke models.

Fifty-eight enabled native listing tests passed (14 ignored), including
the prepared exact admission/attribution and stale-reinspection case.
The latter verifies that a changed saved URL cannot publish another
listing. Four separately selected native browser checks passed on
fictional local pages: structured data, requested/reached redirect
provenance, contact excerpts and an embedded application form without
interaction. No real employer pages or model calls were needed.
All 369 JavaScript tests, 33 CRLF checks, 358 compiled layout cases
and 1,604 Linux Rust workspace tests passed (332 ignored).

The [WHATWG URL Living Standard](https://url.spec.whatwg.org/#concept-url-serializer),
updated 19 November 2026 and read on 5 December, defines the normalized
parse/serialize cycle. The browser and Rust parser normalize the original
requested URL; the retained capture continues to distinguish requested
and reached URLs. Normalization and source attribution are not proof
that two vacancies have the same identity.

The earlier duplicate-search checkpoint passed hosted Windows coverage
with 1,728 tests and 468 ignored and all five CI jobs, including 145
browser tests with four filtered.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47510205685) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47510205673)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `12ab5a081fd257719dc4152e2c6ab22cc496dc73e4d357dba700d1e738b83405` |
| Earlier HTTP contract | `3960b3b5386417f13feef34c7e601f0e7deadc0ed367afb9e835fade1df76c2a` |
| Exact HTTP contract | `403e741a66f2fa4c85e38e8f0d003b7f9986911a2dfba89fe64f95e201617f98` |
| Earlier compiled browser trials | `742a60b85a897a03e52a86d5832424cbb9acbdc25688c5197a5929bb0fd7c76a` |
| Exact compiled browser trials | `48f1d497ed9dfc0c8ebe34c6b8235fff8b1cea07e32c1ae37c9e9739165c3c5a` |
| Earlier queued recovery | `744494e5c5af8a42dfdeb459736970d1557b8f73eada31758fcfcfb3346790ed` |
| Explicit queued recovery | `0e99f51a6767d1a2a233c149d055af577a066c26c825ecd853f7de4d00c8f6a4` |
| Application-check regression | `b0f7d151593b2960bab698a19170ae07c59da25b29c5386fb5f947a4d61ba1d3` |
| JavaScript suite | `fa4dfe07dc71c3fabbca4f1c771190c702bbf72aa4e76557f1a3f15765ebb444` |
| CRLF checks | `a917bb832d3d495e4c0a3d9c07ea7a7fe43ac0804e0c31ce0c4f750bca59d9c9` |
| Native prepared listing checks | `20cc667cded01d9f178faa06d5f8d2bb57e27136c8b1428fdd4a21c6bba300e2` |
| Native fictional browser checks | `eec6454286d25ccbaed6e5fa0ae7c544ee0cd16943e4a0c5661bf5daf2f22ee6` |
| Linux workspace suite | `1bba372ba80f3008b0259cf8f858ec3117a004d1bab8b8db0bb594f27f04c0f3` |
| Compiled layout and zoom | `b93e87c03472738d96f9cd81a73c68e8124195755626e8d81fafcc050bf05993` |
| WHATWG URL Living Standard capture | `6517802383ba451f612c438f13e4596023533f2985cc3681f3d9471c23fe68b2` |

## Binding quick search to the original query and provider

5 December 2026 · R07, R01, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/fff06c50e928c5e2253a2bb7f74e1c73dd523fe3)

One active and one last actual quick-search result share a state owner.
A separate last deferred admission preserves its provider pause without
evicting the earlier actual result. Exact admission binds normalized
provider URL, trimmed query, freshness preference and optional reviewed
plan attachment. Replay of an existing exact request precedes checking
a now-changed generated plan; a new request still checks the current
plan. Scoped status validates all four choices before reading a worker
result or marking background results collected. The task-only legacy
contract remains readable. Retention is bounded to the current process,
not a durable quick-search history.

The browser preallocates and saves the original receipt before sending.
A local receipt takes precedence over unrelated global pending work.
A changed query cannot replace an unfinished receipt. Successful
results remain replayable; a known refusal, exact deferred admission
or unavailable new admission restores the earlier settled reference
without another search. Wrong or incomplete status leaves the original
receipt available, and a replacement pointer cannot receive old
results or errors. Foreground collection returns control after 240
reads or four monotonic elapsed minutes, whichever comes first; a
suspended tab or in-flight request may settle later.

Fourteen direct HTTP cases passed on each executable. Forty-eight
paired compiled trials exercised ordinary and freshness-preferred
queries at 1,280 and 412 pixels. All 12 lost, empty or foreign start
acknowledgements recovered the original result in one status read.
The baseline displayed eight unrelated results (four foreign start
receipts and four wrong-scope status replies); the updated clients
displayed none. Eight incomplete or wrong-scope responses retained
the matching receipt. All four long-running candidate trials returned
control at 240 reads and settled the last six on retry. Eight lost
deferred responses recovered their exact pause (none before).
All 12 cases with an earlier settled result and a refused or deferred
new start retained that earlier reference. Two additional paired
startup trials preserved the earlier result rather than substituting
the global pending query. No live provider was contacted in these
compiled-reply trials.

Twenty enabled native quick-search tests passed (two ignored),
including prepared exact active, background, retained and deferred
receipts and the existing fictional loopback provider test. The
prepared deferred fixture verifies separate retained state and no
new provider call, not Windows DPAPI pause persistence across restart.
All 375 JavaScript tests, 14 CRLF checks, 358 compiled layout cases
and 1,605 Linux Rust workspace tests passed (332 ignored).

[MDN Retry-After](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Retry-After)
(updated 21 November 2025; read on 5 December 2026) distinguishes
HTTP 429 and 503 retry guidance from successful responses. The
existing provider retry schedule remains authoritative; a lost
acknowledgement does not trigger another provider request or imply
that a paused provider is available.

The earlier application-check checkpoint passed hosted Windows
coverage with 1,729 tests and 468 ignored and all five CI jobs,
including 145 browser tests with four filtered.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47511865888) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47511865973)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `cd1d595a69b0dcebe6ac3a5db5e4aa74c6b45c9e1233d07b2a05a700379d10cb` |
| Earlier HTTP contract | `5f2da69dc294a7f8524b8480cd8f9f4b5b63a58bc520f4b3ff01c119c1353132` |
| Exact HTTP contract | `72a95f8e39fc34558720e73267579796b4e11ee1b8b5b5d0dea76461dbcca229` |
| Earlier compiled browser trials | `14fb5a87c7fb242deec382792e771622c3c503dd7fa94fe39f142f86192c9fed` |
| Exact compiled browser trials | `cd953fe5f0d79e12efb45952864767dd6847c30139184295c7fffdee53d56c6d` |
| Earlier saved-receipt precedence | `c0502713a7d08f11b1a054cb4d36f06e07c5f228a2a100fa1b34fba457b2b83e` |
| Exact saved-receipt precedence | `b8ad420df4daa6626050fdec4b27f48de9269dfe969699110835b93707b522a2` |
| JavaScript suite | `26d0e34f7c59a9e3a9a490cf22400e2bf9ffa457716f472a8f0195eba075da44` |
| CRLF checks | `d6a47f8223d4cd322c13ebc1d86025776f2f76c04073837699989f7eb6129b7d` |
| Native quick-search checks | `f455bdf48ffef5c3e59acc3bcfc564608b7c9ea60323d2f7906d92ec2651101b` |
| Final Linux workspace suite | `acc89fd381cd9021b08282e7331876eefce1d461af51c27ee2345ba567a3e654` |
| Compiled layout and zoom | `c6c80db9927efa226a343e2c40590af3b98cc8981f483016d97bf53bcfa41388` |
| MDN Retry-After primary reference | `b8fde0dd7dd74a89c2aae5bf1a811c9b56b62b83e4ac4f56d36c3b8d03b6cb05` |

## Binding paged search admission to the ordered plan

5 December 2026 · R07, R10, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/004df04bac428105a99f39c1e30b259601274bc3)

A preallocated receipt binds the normalized provider URL, ordered
query/page pairs, freshness preference, optional generated-plan digest
and prior retry source. The browser and server independently compute
SHA-256 on the same versioned UTF-8 JSON array. The worker verifies its
constructed plan as well. Status and cancellation carry only the task
and small digest, not the full input repeatedly. Scope is checked
before acknowledging pages or changing cancellation. The active task,
last actual result and last provider deferral share a single owner;
deferral does not displace the last actual result.

The existing sealed run header accepts optional request and generated
plan digests; old headers still deserialize. Exact replay checks the
matching stored header without opening unrelated records or reading
all pages, then reconstructs only matching history for collection.
The worker budget, provider pause policy and explicit selected-page
retry remain unchanged. The browser stores the exact reference before
POST, validates status and delivered page order before acknowledgement,
and returns control after 240 reads or four monotonic minutes. A
separate explicit resume preserves the delivered cursor. An unrelated
pending receipt cannot substitute for the saved one. Terminal
settlement and an exact provider pause retire only their own pointer.

Nineteen HTTP checks passed per executable. Forty-four paired compiled
trials covered both widths (1,280 and 412 pixels), ordinary and
freshness-preferred search, and restart. All 12 lost, empty and foreign
start acknowledgements collected the original two pages, with
acknowledgements 0 then 1; none recovered the original result before.
Four foreign results were displayed before and none after. Eight
wrong-scope or incomplete terminal replies previously displayed partial
or unrelated history and cleared recovery; the new clients refused
those replies and kept the receipt. Four long-running trials returned
control at 240 reads and settled after six further reads. Four lost
deferral acknowledgements recovered the provider pause (zero before);
the earlier actual result remained visible. Four matching restart
cases reused the delivered page without rereading it (acknowledgement
1 instead of 0); four unrelated pending replies did not advance the
saved cursor. No provider was contacted in these compiled trials.

Twenty-two enabled focused native batch tests passed (three ignored).
Mixed-language digest parity, exact active/retained/deferred replay,
wrong-scope acknowledgement and cancellation and backward-compatible
header validation are covered by the native suite. The final Linux
workspace suite passed 1,607 tests (332 ignored), all 382 JavaScript
tests, 21 CRLF checks and 358 compiled layout cases passed. The 48 earlier quick-search
compiled trials also passed unchanged on this candidate. The
Windows-only existing interrupted sealed-run and selected-page retry
fixture now verifies exact stable replay after reopen. Its updated
DPAPI behavior awaits hosted Windows qualification; Linux does not
establish it.

[MDN SubtleCrypto digest](https://developer.mozilla.org/en-US/docs/Web/API/SubtleCrypto/digest)
(updated 28 December 2025; read 5 December 2026) describes whole-buffer
digest input. The existing bounded ordered plan is small enough for
that API; the versioned array preserves query order without repeating
the plan on each read. [MDN setTimeout](https://developer.mozilla.org/en-US/docs/Web/API/Window/setTimeout)
(updated 26 October 2026; read 5 December 2026) documents background
timer throttling and delayed execution. Elapsed and read bounds return
control when the view is scheduled; they do not claim a suspended tab
or an in-flight call settles exactly on the foreground deadline.

The prior listing-inspection checkpoint passed hosted Windows coverage
(1,730 tests, 468 ignored) and all five CI jobs.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47513589986) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47513589959)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `9dee984fdd9eba9bc798706c8650f4891c603a47d8e7e81b309f7acdbd01c328` |
| Earlier HTTP contract | `65ddf4b4b936f27f0fb18e948ed22d42e60c93f7ec82f845c999dee1c8e951f8` |
| Exact HTTP contract | `d66147f22a15297259b4896ccf48c1265b9249dbe4b59647a3aa427ed99821c9` |
| Earlier compiled browser trials | `56a64043e4a7818459a662b7b28430994deaff4ad5b8b1cd5a0d75dd561029fb` |
| Exact compiled browser trials | `42ce54aba2aed6e5de2b16ec4277663a42cfed37ce8dd4e1de79cdb6827a434c` |
| JavaScript suite | `f75e5305b701fa4d3d93b2ca2be9629f93f4d6581a1c678a47cc255cc2433311` |
| CRLF checks | `62e24d96f209d708816ad12d4ea8c3700a4dce0766719340971bcb8e0405683d` |
| Focused native batch tests | `be965c53a6f73be74e945ab20a7ebddad1540f062b6e5c4895c09f184e2f622f` |
| Final Linux workspace suite | `7693a1bbeba115c9a6c0142947a95f5fcc14f4c6e7e9453932f9ed9124a42b70` |
| Compiled layout and zoom | `0068b295deed235b7f90c81772d8a194b0f7e6fa6db84fc605b367ce4f48547d` |
| MDN SubtleCrypto digest reference | `551d6f697d8dffc50726d494b3a10f47b903c22cc1eb1759d7db75e4e485a05a` |
| MDN timeout scheduling reference | `bbd3e85c06bb1f082d56686cb9254a87def4215ef25405ba26811ca1e61ebec7` |
| Quick-search compiled regression | `04f3d1fa5ea8cb85cbcc2e4dd760ce70619a22f40d147a9790dc20bcc1fa4bc8` |

## Binding history advice to the original review and fields

5 December 2026 · R02, R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/a9f72ce7e1e94c6aa880e7bf3155458e54b826f7)

Career-history recommendations bind a preallocated task to the original
review session, selected entry and ordered field selectors. The client
and server independently compute the compact versioned digest. Exact
active or retained replay does not acquire the model lease again or
extend the form session. The backend's richer current job, destination,
profile, history, schema and month validation remains authoritative.
Status and cancellation check the original scope before collecting or
mutating work, with the legacy task-only contract retained.

The view saves only the original task, session ID and digest. A lost
start follows that exact request instead of substituting pending work
from the same review. It validates progress and proposal shape before
display, returns control after 600 reads or ten monotonic minutes,
and keeps an explicit check-pending action. Status does not repeat
selector or candidate history data. Recovered nonempty editors remain
protected. Copying a reviewed suggestion requires a fresh exact
proposal (field, label, proposed value/type and source triple);
changed suggestions, detached reviews, and changed editor values or
options do not overwrite the user's work. Nothing is copied without
an explicit gesture; no employer page is touched here.

Nineteen direct HTTP cases passed on each executable. Eighteen paired
compiled trials exercised exact and uncertain start acknowledgements,
mismatched and incomplete status, a changed source on copy, running
work and original receipt recovery at 1,280 and 412 pixels.
All six lost, empty and foreign starts recovered the original advice
in a single status read (none before). Six unrelated results appeared
before (foreign acknowledgement, wrong scope and unrelated pending
on restart), none after. Four wrong or malformed replies preserved the
exact receipt. Two changed-source copy attempts previously wrote the
old proposed value; the new clients preserved the empty original
editor. Two matching reloads bypassed unrelated pending work and two
long-running trials returned control at 600 reads, then settled after
six more. These route fixtures did not invoke a native model.

Prepared native tests verified exact running and retained slot scope,
mismatched cancellation, replay before stale session or model selection,
and the mixed-language digest. Final Linux workspace tests passed
1,609 (332 ignored), all 389 JavaScript tests, nine CRLF checks and
358 compiled layout cases passed. The 19 earlier paged-search HTTP
and 44 compiled browser trials also passed on the final executable.
The existing fictional native history source, reviewed-fill and archive
fixture passed separately without model calls or an external form.
The broader career-history UI qualification passed 53 profile,
advice, source review and actual browser zoom cases after updating
the qualifier to use the workspace's current Profile navigation.

[MDN setTimeout](https://developer.mozilla.org/en-US/docs/Web/API/Window/setTimeout)
(updated 26 October 2026; read 5 December 2026) explains background
timer throttling. The elapsed bound supplements the existing count
and model budget; it does not promise that a suspended tab settles
by a wall-clock deadline. [AWS Builders' Library: Making retries safe
with idempotent APIs](https://aws.amazon.com/builders-library/making-retries-safe-with-idempotent-APIs/)
(read 5 December 2026) distinguishes caller-supplied intent IDs,
different parameters under the same ID, and finite retention.
Existing local advice retention remains ten minutes.

### Hosted qualification follow-up

The prior quick-search checkpoint passed Windows coverage (1,731
tests, 468 ignored) and all five CI jobs.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47515320822) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47515320814).
The paged-search checkpoint passed Windows coverage (1,733 tests, 468
ignored), including the extended sealed interrupted batch/retry and
exact scope replay fixtures. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47516963367).
Its separate CI run passed four of five jobs; build-and-test failed
Clippy because the selected-page and worker admission functions had
eight arguments. [CI failure](https://github.com/strmt7/smart-job-seeker/actions/runs/47516963361).
The [typed retry-context correction](https://github.com/strmt7/smart-job-seeker/commit/679e50fc9d9a0e68972250c673f6211bcbc04635)
groups earlier pages and their originating task, without lint
suppression or changing the external request contract. Local Linux
Clippy completed with the existing platform-specific unused-code
warnings and no Clippy diagnostics, and the combined native and
compiled regressions passed. Hosted Windows Clippy requalification
of the correction remains open until the next CI receipt.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `511b063dd4ed87d586597196a6d70782e39615f3afbe56cd21e6cbeb8f6c57ef` |
| Earlier HTTP contract | `92c1f46a53de9cb9a9cc7aa9de89379125469ae273f4ae41b8ec53bfca70715c` |
| Exact HTTP contract | `ad1e65967d9157517b3b18a1541aa4e21d31f6668ce9a3ec9013c0d2e050029a` |
| Earlier compiled browser trials | `974216ce2ad496a79c58400091f58e84594d94508d9cf0641d858c7e6a3b3622` |
| Exact compiled browser trials | `1df2b6d4bcce28ae0b6b19ecba311d8f3fd93f539d47d0f3529a72a8970e038d` |
| JavaScript suite | `23ff9bb03ecdca00fd30b63e641e773a7d9e72af0760e2711fe4e4e9eeb7bee9` |
| CRLF checks | `3af37c13d1818b2ff568db4dd44583108f9f6cfc7d140678db21d8c6f77ab409` |
| Final Linux workspace suite | `c8b1bb596ee26d1982f41bf4c27b34ec66d0dc3b9b4a0f1e6c12ea3abb3a7b32` |
| Linux Clippy analysis | `cb8a6f7a77ca84f0b0debbe8458862d6629f98e06aedc4f75a6a09c78e61d0e0` |
| Fictional native history source and archive regression | `92aa3613d1c75c85e525f8641c113cdcb3a3e26061d985f0a7c698303dbec6b6` |
| Career-history UI and browser zoom qualification | `e651e7a156b69d506fd3ec126229cceb1c462f3bf846593613ddc57eff764a16` |
| Compiled layout and zoom | `5aa8773d0f474fb74e35b7498b56e47b572b5dfe3f205bc5ac52505a436e4902` |
| Paged-search direct HTTP regression | `d3f15815d4915cb83eb626b3dc75279b10c5de3fd7e13925925b8682d8c7c3ad` |
| Paged-search compiled regression | `db8bb5afee1ead733b3a28d9e6134130f9d9289692c49d9bc49a303c852073e8` |
| MDN timeout scheduling reference | `bbd3e85c06bb1f082d56686cb9254a87def4215ef25405ba26811ca1e61ebec7` |
| AWS idempotent API reference | `8acd84326c452329c9cc5e0917fb0a591f68524f56cdaab96f6821e0c774406b` |

## Binding template advice to its original document and passage

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/6ed1a574a5cc5f8c49d025c4eb3568c0f437e679)

Planning and passage suggestions use separate caller-provided task
identities and one versioned ordered admission digest. It covers
the exact document, job, literal passage and optional previously
verified job excerpt (quote, byte offset, listing and request digests).
The server independently recomputes it before workspace/model lookup,
replays only matching work, and checks status before collecting an
active or retained result. The full current document, job, supporting
facts and evidence digests and existing model limits are unchanged.
Passage retention remains at most 16 results and ten minutes,
now measured from actual completion rather than first collection.

The browser saves a small task, document, job, kind and digest receipt,
without passage or excerpt text. An uncertain start checks that exact
task. A four-minute or 240-read foreground bound preserves a pending
receipt for explicit resume. The separate single-passage controller
checks its document view, original passage and unchanged replacement
editor before allowing an explicit copy. The batch controller keeps
its completed cards and in-memory cursor when a passage is uncertain.
It collects that same passage before any subsequent work and stops
if the reviewed queue changed. After reload a saved passage receipt
recovers that one suggestion, not a guessed replacement batch.
Nothing is added to the edit queue or saved without user review.

Twenty-four direct HTTP cases passed per executable. Twenty-six
paired compiled trials at 1,280 and 412 pixels exercised both modes,
including a lost automatic plan. Eight lost, empty or foreign
starts recovered the original advice (none before). Eight unrelated
suggestions appeared before and none after. Four wrong or incomplete
status replies retained their exact receipts. Two edited replacement
fields previously received the earlier suggestion; the new controller
preserved both edits. Two running cases returned control after 240
reads and settled with six more. Two partial batches kept the first
card, recovered the second and drafted the third without repeating
a start. In two changed-queue cases the recovered second suggestion
did not start a third. Four single/batch reload cases recovered the
original receipt without another start; batch reload recovered one
passage only. No native inference or template-edit request was made
in these synthetic compiled trials.

Thirty-two focused native template tests passed (one ignored),
including prepared exact replay, scope before collection, completion
age retention and mixed-language digest parity. Final Linux workspace
tests passed 1,612 (332 ignored), all 397 JavaScript tests, 11 CRLF
checks and 358 compiled layout cases passed, as did the 53 earlier
career-history interaction and browser-zoom cases. Linux Clippy reported
existing platform-specific unused-code warnings only, with no Clippy
diagnostics.

[AWS Builders' Library: Making retries safe with idempotent APIs](https://aws.amazon.com/builders-library/making-retries-safe-with-idempotent-APIs/)
(read 5 December 2026) distinguishes caller-supplied intent,
different parameters under a reused identifier, and finite retention.
The template workflow implements those distinctions without adding
model calls. [MDN status role](https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Roles/status_role)
(updated 23 June 2025; read 5 December 2026) describes polite,
atomic advisory status without automatic focus changes. Apply this
to the next document qualification-review collector.

The previous career-history and paged-search correction checkpoint
passed hosted Windows coverage (1,735 tests, 468 ignored) and all
five CI jobs, including zero-warning Clippy and 145 native browser
tests (four filtered). The earlier paged-search Clippy failure is
closed for this corrected source.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47519795071) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47519795035)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `9bbc1df5bd7a84fef656d1293d602714e1894c28c371e2121cfc992472f0b925` |
| Earlier HTTP contract | `729742e8c18b976908709c5caab3388c2bf172fa3a0119d3841e0df420319fb4` |
| Exact HTTP contract | `bf167a756bac8608e05354496c76461c74861382b6ad3cf930baf40c6a3ef424` |
| Earlier compiled browser trials | `78cbaf60c7c3d31c69dc2b1af7efb1ab7a356d706131402579418a74f95a4a57` |
| Exact compiled browser trials | `0ede2d644ad5a336e35de105252a738659a1b34a094a282ce94373e10f12de7a` |
| JavaScript suite | `ec670ac72d9e62771a800e89c18902555e0bb9edbadd15328a8e9a4db027f65e` |
| CRLF checks | `94a0613ffc97dc6191869e045e757471b28f21acf772aa5249097d0839816111` |
| Focused native template tests | `748833ef41e0c284cca769b3249f4e247083e151c06c128aef1085aafd358d18` |
| Final Linux workspace suite | `20f90409efa6316b8208bdfc6e8cc54e65a8cfd883b18beb7eb5d84d18daa437` |
| Linux Clippy analysis | `621e7d4a9303bd49736e962daedb99015c7e1a1e4077963a72e9cdd7e9257c56` |
| Compiled layout and zoom | `37099ef597187170f7a854f65c6b6d382ce1883fa3f2b0248456f743851c917b` |
| Career history interaction and zoom regression | `ebb615c51a913f59958c065c164ccf0807cd1288b750c8e212c28556bab0528f` |
| AWS idempotent API reference | `8acd84326c452329c9cc5e0917fb0a591f68524f56cdaab96f6821e0c774406b` |
| MDN advisory status role reference | `be4a3db7a4a88409ca0fe4da3f7abb8ba85287b37cb54e2e2a25364376a6c761` |

## Binding document qualification review to its original source

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/68e2671a0dec92f06c9c28ffd78b043c694f292c)

Document qualification review uses one active and one last actual
result under one state owner. A preallocated task binds its exact stored
document before model admission. The source bytes are hashed once
on admission; completed excerpts retain that same source digest.
Exact replay precedes reading document bytes or model configuration.
Status and cancellation check the original document before consuming
an outcome or updating cancellation. Complete stable replies also
check that the saved document still exists, using metadata rather
than rereading the complete source. Existing coverage, model limits
and legacy task-only receipts remain unchanged.

The browser retains only the task, document, display name and source
hash learned from a verified reply, with runtime recovery when session
storage is unavailable. It validates exact identity, source digest,
accounted byte/section counts and excerpt shape before rendering or
retiring a stable receipt. Foreground collection returns control after
240 reads or four monotonic minutes. The original exact stop action
does not affect other work. Replacing a document view keeps the receipt
for explicit retry. Startup recovery offers a separate pending control
instead of replacing a current document's preview; legacy task-only
receipts are still recoverable. No qualification is saved unless the
user explicitly checks and adds it.

Fourteen direct HTTP checks passed per executable. Twenty-six paired
compiled trials at 1,280 and 412 pixels recovered six lost, empty or
foreign start acknowledgements (none before). Six unrelated excerpts
appeared before and none after. Six wrong-document, changed-source or
malformed progress replies retained the exact original receipt. Two
running trials returned control at 240 reads and settled after six
more. Two replaced-view trials previously retired the pointer without
showing the result; the new controllers preserved it. Four stable or
legacy startup trials recovered only after an explicit gesture, without
another model admission. Both stop trials used exact document scope;
the two explicit synthetic fact selections sent one fictional add each,
and no other case added a qualification. No native model ran.

A prepared native test exercised wrong-document replay, status and
cancellation before mutation, exact replay before workspace lookup,
partial stopped coverage, and refusal of a mismatched source digest.
All 1,613 Linux workspace tests (332 ignored), 404 JavaScript tests,
eight CRLF checks and 358 compiled layout cases passed. The
26 earlier template-advice compiled trials also passed unchanged. Linux Clippy
reported existing platform-specific unused-code warnings only, with
no Clippy diagnostics.

[MDN status role](https://developer.mozilla.org/en-US/docs/Web/Accessibility/ARIA/Reference/Roles/status_role)
(updated 23 June 2025; read 5 December 2026) describes advisory
polite/atomic announcements without automatic focus changes. The
review now reports bounded progress and explicit retry in such a
status region. [W3C WCAG 2.2 PDF3](https://www.w3.org/WAI/WCAG22/Techniques/pdf/PDF3)
(updated 15 July 2025; read 5 December 2026) distinguishes visual
column order and document reading order, especially in complex
layouts. Keep the exact page and region image beside unverified
transcription text in the next CPU slice.

The previous template-advice checkpoint passed hosted Windows
coverage (1,738 tests, 468 ignored) and four completed CI jobs.
The Windows zero-warning Clippy step passed; build-and-test was
still running at this checkpoint.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47522064528) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47522064607)

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `78dddb3012bddb59b8e69218dc12cde39e7fe3bfea9c7c630a44a55b6eab3982` |
| Earlier HTTP contract | `711fdf7d3bc7ecc88cb3249f1846de2e6c0b62646bb25984158c185013a553fb` |
| Exact HTTP contract | `18beb274fcd31d5204c2cc476efe530ef773135f1f01487ccd850868f7cbcd70` |
| Earlier compiled browser trials | `4bb595d37640b5f7cd1493199f80f1cbf1e9c26769f9a223c5664df2f623b420` |
| Exact compiled browser trials | `80b71bb9a36980d3dc7df424ed3de844b52a36531f71ae9d6643f56a8c1f22b6` |
| JavaScript suite | `fa885acb281093480d45b348bb14f9c876c4c1113e952203e34dbc0caebfcddf` |
| CRLF checks | `47acf89b91d389983371ec6dfb038de2283a2d309a6d593d0fda36b526c14911` |
| Final Linux workspace suite | `b213d0936037601576696dd897238110731c5dcfacbed1d8b43cc2d37b1871c2` |
| Linux Clippy analysis | `508a90aafe9b436703cf4f5b3639fdb676c7e907605dd5f3fec4c780bfd3215a` |
| Compiled layout and zoom | `bfb628a187663ef44a2a282bb3b6793bf3a3f9abe6a9c83a58385d3c5b439978` |
| Template advice compiled regression | `e2cd33901f2b0b92116884fbfa894ba7184b7da16e1ff595a9df7c8d0231cf12` |
| MDN advisory status role reference | `be4a3db7a4a88409ca0fe4da3f7abb8ba85287b37cb54e2e2a25364376a6c761` |
| W3C PDF reading order reference | `7bec7ec768c982effbe3f2b59205059d17d879ac1896d27df19aa74a79ece73a` |

## Binding PDF transcription to the original page and region

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/4e9e85aa2b2cc5135e70efde4c34e9b742ed0c21)

PDF transcription now reserves the task for the saved document,
zero-based page and one of five regions before local model admission.
A matching replay returns the original receipt before reading the PDF
or model configuration. Status checks scope before collecting the
active or last retained result. Legacy task-only status remains
supported. The server also checks the inner result's page and region
against the admitted scope.

The browser retains a small pointer before the first POST, including
when session storage is unavailable. A saved receipt takes precedence
over server pending discovery; discovery accepts only the current page
and region. Checked results retain the exact page image, source hash and
uncertainty indicator. Invalid scope, page, region, image shape or
transcription data leaves the pointer available for retry rather than
showing unrelated text. Foreground collection returns control after
240 reads or four monotonic minutes. Reopening the original page and
region retrieves that work, and a detached preview cannot transfer
stale text to the qualification editor. Transcription is unverified
advice; transfer to the editor is explicit and never adds a fact.

Sixteen direct HTTP checks passed per executable. Thirty-six paired
compiled trials at 1,280 and 412 pixels recovered all six lost, empty
or foreign start acknowledgements (none before), including all five
ordinary region selections. Six unrelated transcriptions appeared
before and zero after. Six wrong-scope, wrong-inner-page or malformed
image replies now retain the original pointer without displaying text.
Both running trials returned control at 240 reads and settled after
six more. Detached pointers remained available in both builds.
Four matching saved/pending trials and two legacy trials recovered
without a new admission; two unrelated pending trials made no status
or start request. Explicit transfer to the fictional qualification
editor made no fact-add requests. No native model ran.

The prepared native test checks replay before document/model lookup,
wrong document/page/region before collection, and refusal of a
mismatched inner payload. All 1,614 Linux workspace tests (332 ignored),
410 JavaScript tests, seven CRLF checks, 358 compiled layout cases,
and 26 compiled document-review regression trials passed. Linux
Clippy reported existing platform-specific unused warnings only.

[W3C WCAG 2.2 PDF3](https://www.w3.org/WAI/WCAG22/Techniques/pdf/PDF3)
(updated 15 July 2025; read 5 December 2026) explains the importance of
logical reading order in complex PDF layouts. The page and region
image remain necessary for manual interpretation and uncertainty
review. [NIST AI 600-1 publication record](https://www.nist.gov/publications/artificial-intelligence-risk-management-framework-generative-artificial-intelligence)
(2024; publication abstract read 5 December 2026) describes
trustworthiness across design, development, use and evaluation.
The next CPU slice binds visual document review to its original
document, job, and archived attempt; these synthetic tests do not
establish model correctness or certification.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `9b23b1f249ac278400527f90aee2140bd175da9aa51e68ad18abfcb2b827d243` |
| Earlier HTTP checks | `28b9222f4126915ca1bc63b8f3b59d7473030ab38d34a251d88bb05245e12900` |
| Exact HTTP checks | `5b603869ec3da9fd73227da80443d98e866e6b1419994abba59239bbcd731604` |
| Earlier browser trials | `1c181af04742564bd26d81eb6d26c9da29e44d3b570939adf7d54ff7a4460c25` |
| Exact browser trials | `6f2d457729d06c0c1bf9b05d1c0f71e6d573623149d1cf280cc94e66ec586340` |
| JavaScript suite | `18e88d5956d3c9228d0de08d8b0c712bcdc63f5cecb54b90cd5cbba614689186` |
| CRLF checks | `8b1aff5161b56a75135da861ae701d1cd25629a7d3d0399251f9697960a7ebfe` |
| Linux workspace suite | `b9a53a7e41a10bd1d841de11b33345009b59ff6279802411e1cf410f5b2b59ac` |
| Linux Clippy analysis | `020c4b501d4c457c3d1f6d56ae27b6f907d5693b56a0701b30d630d58d458875` |
| Compiled layout and zoom | `733573e5491cfbd761c0871c33bcbe860fc687d8e2e748a293fd68a182028386` |
| Document-review browser regression | `c5d5123426930ac9422b651fd3bf3abfc201ccb14515fc22ba020f8aed97a6d9` |
| W3C PDF reading-order capture | `7bec7ec768c982effbe3f2b59205059d17d879ac1896d27df19aa74a79ece73a` |
| NIST GenAI publication record capture | `ede9379da386996f46c85e96f9a6e165d6579632f0ac8757e5313233c874ac97` |

## Binding visual document review to the original archived attempt

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/5b47a2ff4af1ab108ad72c4ad41bf42fd1c3f27b)

Visual inspection reserves an exact saved document and job before
local-model admission. The browser task nonce's 32-character suffix
remains the archive identity used by existing saved-report readers.
The server matches the original task, document and job before
collecting a result or requesting cancellation, and returns the source
PDF and context SHA-256 digests. Exact replay precedes reading the PDF,
constructing model context, or creating an application record. If an
archive already exists after process restart, the same request does
not create another. The manual-review flag, original PDF, page images,
model observations, partial/failure report and saved receipt remain
distinct from approval or submission.

The browser keeps a small task/document/job receipt before starting
work and learns the immutable source and context digests from matching
replies. It checks the attempt, scope, document hash and page accounting
before displaying or retiring a report. Stop uses the selected original
document and job. Storage failure retains a runtime receipt; changing
the document view preserves the older request. The foreground returns
control after 240 reads or four monotonic minutes. Resume is explicit.
If the original task is no longer available, inspect the job’s
application records; the app does not automatically start again.

Fifteen direct HTTP checks passed per executable. Thirty-eight paired
compiled trials at 1,280 and 412 pixels recovered all six uncertain
start acknowledgements (none before) and prevented twelve unrelated
observations shown by the earlier build. Twelve wrong-source, wrong-job,
wrong-context, wrong-attempt, mismatched-report and malformed-result
trials retained their exact receipt. Both long-running trials returned
control at 240 reads and settled after six more. Two detached trials
kept their receipt (none before); four saved stable/legacy receipts
recovered without starting again. Four cancellation trials were scoped,
including two rejected mismatched responses; two wrong-job selections
started no work. Two missing task trials directed review to saved
application records without automatic re-admission. No native model ran.

The prepared native test exercises legacy and stable progress, partial
completion, exact replay and stop, wrong document/job before mutation,
wrong inner PDF hash, and a prior archive whose report remains readable
through the unchanged 32-character saved-report contract after a
simulated process restart. All 1,614 Linux workspace tests (332 ignored),
414 JavaScript tests, twelve CRLF checks, 358 compiled layout cases,
and 36 earlier PDF transcription browser trials passed.

The earlier document-review checkpoint passed hosted Windows
coverage (1,739 tests, 468 ignored) and all five CI jobs, including
zero-warning Windows Clippy. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47523717043)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47523717130).
The previous template-advice CI also completed all five jobs.

The [Rust Book: Separating Modules into Different Files](https://doc.rust-lang.org/book/ch07-05-separating-modules-into-different-files.html)
(read 5 December 2026) describes moving large module definitions into
separate files to improve navigation, including binary crates. The next
CPU slice extracts the 13 document-model HTTP routes into an owner
using the same dispatch pattern as document reads and reviewed edits.
This is a behavior-neutral refactor with frozen receipt comparisons.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `2e6aca484baa6a0d7fbf97ab5ff29ac49333bf5fc7f90a44fc40099c227d6382` |
| Earlier HTTP checks | `dd2d594daea411043f4f361fbbd6340c4ba92455cf1c489cabceab5e6ff70ec9` |
| Exact HTTP checks | `7dfd03d628762262d143dacca5aa52f8b5155bed0e88c57cb255d33c3170a869` |
| Earlier browser trials | `ca3b3bbc9f5dfd1a5bbbcbfbd9df61b29e5a03c72fd773457fc4e8b15f60721b` |
| Exact browser trials | `8cc1c443bc1fe88f2504dae738227454b39c8cc3ab9eb3137bc8df7122e6ec72` |
| JavaScript suite | `8e07408e8d290748a026fc737398710bab2996558c9a88cf9641fa7678af2592` |
| CRLF checks | `bffdd50c848690a254d6de0d03ce0eefa0513f5a8652fb738d14daf02fe33fea` |
| Linux workspace suite | `838f04d19462b13c3197738d2ac980de383faf532987ef538e0ad5d5ce599c73` |
| Linux Clippy analysis | `ca7e5ce0e5ce96e556fdd3ca4630ebbf0c7dbb55f324283187a2badbf6838094` |
| Compiled layout and zoom | `aa4b13caa14129800d4cffa5b9dfe92d5ea612821d5bb60d33ce163eb3f8ddaf` |
| PDF transcription browser regression | `29cdb4d64648a1e2b9890098aea55be439e0dc9cbbace5fd3301e5b6d7d4751d` |
| NIST GenAI publication record capture | `ede9379da386996f46c85e96f9a6e165d6579632f0ac8757e5313233c874ac97` |
| Rust Book module organization capture | `2dcb00d294771f4fb5fffc0ce7eb92eea2620da1c9e2c4d220eaf21910c39500` |

## Separating the document model HTTP owner

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/550a793f15374a7a5e3cda5876a4d95a9e57ef22)

The 13 advisory document model routes now live in
[`document_model_routes`](../../apps/web_app/src/document_model_routes.rs).
Template plan and passage advice, PDF transcription, visual review
and qualification review each retain their existing worker and task
contracts. The new route owner owns the four route-only scope/admission
decoders and writes JSON once per matched request. The dispatcher and
existing CPU document-read and reviewed-edit owners remain separate.
The shared template and visual context builders retain their existing
callers and bindings. The leaf contracts name their inputs, outputs,
worker and archive side effects, and failure or retry conditions.

The dispatcher decreased from 2,688 to 2,425 lines and from
366 to 330 branches. The ledger's 245 server addresses
and their method sets, 208 explicit browser route/method pairs and
257 calls remained unchanged, as did browser assets and JavaScript
tests. The contextual request trace still records 41 indirect requests
and three computed POST paths (36 distinct route/method pairs).

Ninety-five paired HTTP checks returned identical statuses and
responses: 26 method/empty-body cases across all 13 addresses and
69 frozen template, transcription, visual and qualification-review
checks. Each optimized executable also passed 126 fictional compiled
browser trials (26 template, 36 transcription, 38 visual and
26 qualification review). Their observation signatures matched:
admission/status counts, retained receipt presence, exact or unrelated
display, explicit cancellation/fact controls and unchanged user
edits. In the two interactive cancellation trials, the number of
progress reads before clicking Stop varied from eight in both earlier
trials to ten and eleven; both requested one exact cancellation and
returned the same terminal observations. All other request counts
matched exactly. Each run asserted its own random request and saved file
identities independently. No native model ran. All 1,614 Linux
workspace tests (332 ignored), 414 JavaScript tests and 358 compiled
layout/zoom cases passed. Linux Clippy reported existing
platform-specific unused warnings only.

The [Rust Book](https://doc.rust-lang.org/book/ch07-05-separating-modules-into-different-files.html)
(read 5 December 2026) describes separating growing module definitions
into files while preserving the module tree and calls. This extraction
uses the existing route-owner pattern rather than introducing another
runtime or framework.

The previous PDF transcription checkpoint passed hosted Windows
coverage (1,740 tests, 468 ignored) and all five CI jobs, including
Windows zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47525711221)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47525711244).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `4019e5a045f9495251af22527fe760adeac7c69a60f28a65a53d7afb98755d08` |
| Previous optimized candidate | `2e6aca484baa6a0d7fbf97ab5ff29ac49333bf5fc7f90a44fc40099c227d6382` |
| Earlier route method checks | `f27012ffa502f14a20d38ff41c5c109d22484e4c3a65c861bd98a4799f344623` |
| Extracted route method checks | `fb00310288e4b1c7daa302d9e883c86da558f13456bca939313c9dbce0f27bb0` |
| JavaScript suite | `e5644f62207fb6a16ddd54031d508d1a7d75c6fc86b237f24be910db668c1576` |
| Linux workspace suite | `5df8af01f802e7d4ea76c103016695be9363541cdbeff06a373d1f30304a7fbf` |
| Linux Clippy analysis | `8adc16eef9d30e2c0fd3726acf778181ac50ce7aa3a96657abe460193bc531fa` |
| Compiled layout and zoom | `afec5edecae1ebdcc4db24b2c0a07b3185561860e7e2a753ffe39ec357f66ee9` |
| Rust Book module organization capture | `2dcb00d294771f4fb5fffc0ce7eb92eea2620da1c9e2c4d220eaf21910c39500` |
| template-advice before HTTP checks | `a0b4366821d43493ec77f38303e0186598607bdd1c4d326af13a9e1b6061332a` |
| template-advice before browser checks | `4fc89727c222601ea5921b6a3bb83a5abf8c61f1230dd85bc07a5a0668c6e44b` |
| template-advice after HTTP checks | `c083e433b581ee848929344e9bddba3c71057ce5c0202c22ccaf07b806930053` |
| template-advice after browser checks | `b31239ab9c82ea6b55aca377318c1f22db3c702b9f9015f7d71051a48b3bd9d3` |
| pdf-transcription before HTTP checks | `0e7fd9e67469315e4f209df7737c54aa2bc40307edc0cd2879c4d27b70884cd7` |
| pdf-transcription before browser checks | `29cdb4d64648a1e2b9890098aea55be439e0dc9cbbace5fd3301e5b6d7d4751d` |
| pdf-transcription after HTTP checks | `1b873779090ec72e376b97f074f66faf0d96a67326ef0327b98a941b0cb831a4` |
| pdf-transcription after browser checks | `582f78a88700a0ff4b952cd44286e3abc56875d00ba78367f6daefbd45fa994b` |
| document-visual before HTTP checks | `7dfd03d628762262d143dacca5aa52f8b5155bed0e88c57cb255d33c3170a869` |
| document-visual before browser checks | `8cc1c443bc1fe88f2504dae738227454b39c8cc3ab9eb3137bc8df7122e6ec72` |
| document-visual after HTTP checks | `f8dd6f80afea60e7159a7f3a9ec96bdb0e9b129fc909846fa45cc779fbb2671a` |
| document-visual after browser checks | `2e7c11c6f65ac9b7289a251627655d91b0f3fc6270dfc4ea163ddec889ca71f8` |
| document-review before HTTP checks | `20cc80fc8c9e8635eed1511c31a43511916edee6122da5c133c48b25dd6520a7` |
| document-review before browser checks | `b7f7e0a0241df7c1186c617810cb4ebb2adf8c4206527d5100749820d938c0aa` |
| document-review after HTTP checks | `608e9cfc09931362b29695c610773774b1998c762f520418cd87a693b92384ca` |
| document-review after browser checks | `be56ac50cc2490484b9cd13f3eddb88d1b9f801a220511749e58f21f657df578` |

## Publishing and recovering the exact converted PDF

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/f776f391ceb9d3899b541aad98b5c5b8c5af0985)

Schema 75 adds a conversion publication receipt tied to the original
source ID and newly saved PDF. The task reserves a stable browser ID
and original source hash before the CPU worker starts. Replaying the
same request checks active, retained or published evidence before
reading the original file or starting conversion. Status checks source
scope before collecting or saving. A stable successful result saves
the PDF and its typed receipt in one existing workspace transaction;
a failed publication retains the rendered bytes for explicit retry.
The receipt stores source and output identity/digests and text
comparison, not duplicate source text. Published stable results
are recovered from the database after reopen and verify the saved
PDF bytes. Legacy task-only results and failures retain the previous
eight-result process-local limit.

The browser saves a small reference before POST, uses an in-memory
fallback when tab storage is unavailable, and validates exact source
and output identity before clearing the reference or offering preview.
A saved receipt takes precedence over server pending discovery.
Startup offers an explicit Resume pending PDF conversion control;
it does not automatically collect/save. Foreground returns control
after 240 reads or four monotonic minutes. The original source
comparison, accepted DOCX revision view and manual layout guidance
remain visible. If a tab receipt is lost, previously saved PDFs remain
in Documents; an unrecoverable task is not automatically repeated.

Both actual fictional CPU conversions preserved the blue source
marker rather than a second green file. The earlier executable
lost its task after process reopen; the new one recovered the
identical result, text comparison and saved PDF ID without another
worker or extra PDF. Wrong source status was refused before saving.
The compiled previous schema workspace retained three original
documents during upgrade, saved one new conversion, then recovered
all four and the exact new receipt from a cold backup restored to
a different directory. The earlier PDF also remained readable.

Thirty paired compiled controlled-reply trials (1,280 and 412 pixels)
recovered six uncertain starts instead of four, prevented ten unrelated
PDF displays, and kept ten malformed or mismatched receipts available
for retry. Both running trials returned control at 240 reads and
settled after six further reads. Four stable/legacy saved receipts
took precedence over global discovery; two matching pending trials
required an explicit gesture. Two malformed pending replies were
refused. Two missing tasks did not launch additional conversions.

Six paired real LibreOffice/browser trials saved four PDFs before
and six after: both foreign start acknowledgements previously left
the actual conversion uncollected, while all six new trials saved
exactly one output each. Both lost-save-response trials recovered
one original PDF in each build. The actual restored PDF source
marker and text comparison were checked. No native model ran.

Three new CPU tests qualify schema migration, atomic rollback and
scoped publication/reopen. All 1,617 Linux workspace tests (332 ignored),
418 JavaScript tests, six CRLF checks, 358 compiled layout/zoom cases
and 36 earlier PDF transcription browser trials passed. Linux Clippy
reported existing platform-specific unused warnings only.

[SQLite atomic commit](https://www.sqlite.org/atomiccommit.html)
explains that all changes in a transaction occur or none occur
(its specific implementation description is rollback-journal mode).
[Azure API Guidelines](https://github.com/microsoft/api-guidelines/blob/vNext/azure/Guidelines.md)
describe client operation identifiers and matching retries.
[MDN sessionStorage](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage)
documents tab/origin scope. These existing native captures were
rechecked on 5 December 2026. The local database receipt and browser
pointer have distinct lifetimes; a changed tab or origin may lose
the pointer but does not delete the saved PDF. This is not native
model or final Windows package qualification.

The earlier visual-review checkpoint passed hosted Windows coverage
(1,740 tests, 468 ignored), all five CI jobs and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47527477697)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47527477689).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `6673918a5db56d5d8a737641258846e0fa36aaf9d3f0cbdfe2482b49abf5e880` |
| Previous optimized candidate | `4019e5a045f9495251af22527fe760adeac7c69a60f28a65a53d7afb98755d08` |
| Earlier actual conversion and reopen | `564b10d73a77d981e323e88daf89ae6fd816b8f1d8ff973b5e3fe5ffdc585423` |
| Durable actual conversion and reopen | `382cd296c2b02c4269659b368ae6d229320dc92b7c6308f4dd3210d86ff50497` |
| Earlier compiled controlled-reply trials | `a7f64ae2aa4508ae328725a5b9d8490da9f0390dfedd70f0c5c908f9566d85a9` |
| Durable compiled controlled-reply trials | `0a76a77e69d00ae1699ba16b16f1e9e16f506f105963c4022eaabcfc2ae6ae57` |
| Earlier real CPU browser trials | `1b2530ddb9c98ca5d1eef0d36ab1e72c3556f4eef77b4e3983d0fc93cd68d562` |
| Durable real CPU browser trials | `2af15db9369110312a083ef6486727b788046af29d95189044e70a4d511eccd6` |
| Previous schema upgrade and restored conversion receipt | `acbbfe47b9ef801bfd98b0f7682b2917c3cc276d7e32e0dd3e35330f7b17d61f` |
| JavaScript suite | `6796a1d6e41536e1ec537f7d918d742b81f7d3ab7d392fc3e66cfe0b22293234` |
| CRLF checks | `c4966953daa61605d94da81211180c48647c683bee3c4fdf63b2f7affd90a6a3` |
| Linux workspace suite | `d02f9c7b9f12c46789fe957a27be8780f3fb071c6a8920724d0c41871ad82ee9` |
| Linux Clippy analysis | `d06a4c2bb5812169beacc09a8096cc9099ffc2de8df39358c2e4dabb52e53016` |
| Compiled layout and zoom | `f728a9f29c18ff0d45473d072b9bce17897de22be1d631bbaad5ca000478f718` |
| Earlier PDF transcription compiled regression | `65c86369f034fad50efbcc35975b3eec0029859927036e79be4e59ec06fa507d` |
| SQLite atomic commit reference | `c5dabacd5cbdb9d6d5bd055e906501e2787c7cfca4ce0512a67dfd39be018c0a` |
| MDN tab storage reference | `22e5459ebc9bbfc0c7bb68837e93b583dfa4b4f5511e304a3ace3c426fc500ea` |
| Azure operation monitor reference | `10083c22956c54bb9eda11b95142bbcbda3354f68ee02e4bfb3e380f6d9999e1` |

## Recovering the original text extraction and PDF preview

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/2c31af57ec6715c88ab19c22227df944f20dd169)

CPU extraction and preview reserve their exact stored document and
normalized extraction mode or zero-based PDF page before background
admission. Stable replay occurs before reading document bytes;
status checks scope before marking extraction collected or returning
a preview. Both carry the source digest. Preview checks the inner
page and page count before returning the result. Legacy task-only
readers and synchronous extraction remain supported. Extraction
keeps the existing 60-second completed-result lifetime, and the
latest preview remains replayable until replaced. Neither read
creates a new document or qualification.

The browser uses a shared small, bounded read-receipt map (up to four
per operation kind), with runtime fallback when tab storage is
unavailable. It validates exact document, selection, source digest,
text/coverage shape or PNG shape before rendering. It retains the
original pointer when a start response is interrupted or mismatched,
the view changes, or the foreground returns control. Collection
retains the existing two consecutive transport retries and adds
a 240-read/four-monotonic-minute foreground bound. A failed newer
extraction does not replace an accepted prior view; an accepted
newer view still wins over late earlier replies. A matching user
retry reads the original task. If a replaced or expired task is no
longer available, a new user read is required.

Seven actual CPU cases per executable returned identical evidence:
three rendered PNG hashes, three selectable text/coverage results
(normal, layout and legacy normal) and one explicit no-selectable-text
OCR failure from the scanned/blank PDF. Five stable cases checked
wrong document and page/mode before collection and exact replay
before rereading their source. The two legacy cases retained their
existing output. No new file or qualification was saved.

Fifty-six paired controlled-reply trials at 1,280 and 412 pixels
recovered all twelve uncertain admissions (none before), withheld
eighteen unrelated text/image references previously presented, and
retained twenty malformed or mismatched read receipts. Four running
trials returned control at 240 reads and settled after six additional
reads; four detached views retained their pointers (none before).
Four saved matching receipts recovered without another admission.
All eight real CPU/browser trials (two kinds, lost or foreign start
reply, two widths) displayed the original text or matching PNG in
the new executable versus none in the earlier UI. The original
CPU result existed in both builds and was verified separately in
the baseline. No native model ran.

Two prepared native tests cover replay before source lookup,
wrong scope before consumption and mismatched inner preview page.
All 1,619 Linux workspace tests (332 ignored), 424 JavaScript
tests, eleven CRLF checks and 358 compiled layout/zoom cases
passed. The initial layout run stopped at the PDF frame because its
mock still returned a legacy task-only preview. Updating that fixture
to assert and return stable scope yielded all 358 cases on the same
compiled app. The 36 PDF transcription trials also passed with the
updated scoped preview route fixture. Linux Clippy reported
existing platform-specific unused warnings only.

[pypdf: Extract Text from a PDF](https://pypdf.readthedocs.io/en/latest/user/extract-text.html)
(read 5 December 2026) distinguishes positioned text and image-only
scanned pages, notes that text extraction is not OCR, and explains
why columns/tables can be difficult to reconstruct. The app
continues to show layout/coverage warnings and an original-page
preview instead of claiming that extraction verifies every visible
word.

The preceding route-owner checkpoint passed hosted Windows
coverage (1,740 tests, 468 ignored), all five CI jobs and zero-warning
Clippy. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47528931390)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47528931366).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `f4bce208d4980f6ef0c517207eeb081c04928324a78c286dce2791ca90ab1d14` |
| Previous optimized candidate | `6673918a5db56d5d8a737641258846e0fa36aaf9d3f0cbdfe2482b49abf5e880` |
| Earlier actual CPU reads | `647b947813d06af412ceba420372392dbd55012d879f41fcac606b7e1d635398` |
| Exact actual CPU reads | `40999f1712b4d5a5f4148262648ad59e8e139d67c5f3c4e8bf6a8ffdf4c93be1` |
| Earlier compiled controlled-reply trials | `c03af7910b16d5b1fe1999eb9ff24430b719e3b5c23143f8e8f467d168da247b` |
| Exact compiled controlled-reply trials | `e60a058ee41a2a57560996307c6a5d8789ca94f913c8e1c9017d3c4246f05c45` |
| Earlier actual CPU browser trials | `2f5b0488f4f8d2602049bd48e85a29a3cd116e014e8e744626a8a84cbb0700b7` |
| Exact actual CPU browser trials | `3265eb96b4d2aa359b2ef037ad296a7f2f75143972205b9a96924a3e0676683c` |
| JavaScript suite | `7745831f26846f871abb25f2d51b5d15c9b1bd2c55b715764a532d5f00edc296` |
| CRLF checks | `050fda22011ad857367e18cd7d3dd77206594de835359aff775cc2d4c94516c1` |
| Linux workspace suite | `5323288577525bd4271254a889276e8ab869fd270aec1dbfe09ed1a0dda8f1ea` |
| Linux Clippy analysis | `e03995dad66b13a70cb15ccd95bb36a44b82504e3a0cfe33703f0fe8bd23a9fd` |
| Compiled layout and zoom | `27e2023b30af63188d6c9ed2c0683ed6219840a9447f2dd275bab714906fc8f7` |
| Initial obsolete layout fixture failure | `826dc124d1dfa0841c714b3f5a22efef42e0b213b9d8079045030d269e3b8649` |
| PDF transcription with scoped preview | `085e090c60c13b7cc57fad131a727358fe046ea9552a88349f3756b7db9b2466` |
| pypdf extraction reference | `63418757e59bd74cce6f79861b3a672b37fd7f54d2376327b7db2338683341d9` |

## Recovering the exact reviewed template edit

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/6acc669d8a1a9fd2dd71a5b2979a5989142ac336)

Stable edit admission binds a browser nonce and a versioned SHA-256 of
the exact source document, optional saved job, explicit review and
ordered one-to-five changes including their suggestion and excerpt
evidence. Exact replay precedes source preparation. Active, failed
and durable saved receipts carry the same scope; collection checks
it before saving the output or retrying its job record. Archive
attempt directories retain their original 32-character identity.
Legacy clients and stored task-only receipts remain compatible.
The current template and job context must still match before
publication or archive recovery.

The browser reserves a compact pointer before starting, without
retaining the private edit text in tab storage. Interruptions
and unrelated replies do not create another task or clear the
original queue. Collection has a 240-read/four-minute foreground
bound. Documents offers explicit recovery and separately scoped
job-record retry; a newer editor or archive selection is not
overwritten by a late earlier reply. Saved partial archive
outcomes remain retryable without another file edit.

Three actual CPU checks per executable used fictional editable DOCX
and PDF sources. The DOCX/PDF extracted text matched and the original
bytes were unchanged; a simulated unavailable archive directory left
both edited files intact. Exact status after app reopen recovered
the job record with unchanged file IDs; the new archive attempt kept
its 32-hex suffix. The final PDF-only edit preserved the source and
the same terminal receipt was replayed without duplicate files.
The new scope was tested before collection and archive retry.

Twenty-eight controlled replies per executable at 1,280 and 412
pixels recovered six interrupted/empty/foreign admissions (none
before), withheld 6 previously presented foreign results and
held six malformed or mismatched receipts. Four running trials
settled in 240 plus six reads; two changed-job trials refused
retry with different choices and kept the two newer queued changes
after global recovery. Two detached editor trials left the newer
view intact. Four stable/legacy saved pointers recovered without a
new admission; two archive trials recovered their original record,
and two missing-task trials did not create replacement work.
Actual browser editing
at both widths used six fictional PDF trials per executable: lost
start reply, foreign start reply and lost save reply. All preserved
the original and created exactly one edited file with the expected
replacement. The earlier editor cleared its queue in two trials;
the new exact editor cleared it in all six. No native model ran.

Two prepared native tests cover canonical Unicode/order parity and
scope checking before save and durable archive recovery. Linux
workspace passed 1,621 tests (332 ignored); 426 JavaScript tests,
nine CRLF checks, 358 compiled layout/zoom cases and 26 adjacent
template advice trials passed. Linux Clippy retained existing
platform-specific unused warnings only.

[Microsoft Learn: Structure of a WordprocessingML document](https://learn.microsoft.com/en-us/office/open-xml/word/structure-of-a-wordprocessingml-document)
(read 5 December 2026) describes the document/body, paragraph and
run structure; runs can carry differing properties. The edit tools
continue to preserve the original and validate selectable text,
rather than equating text equality with layout verification.

The CPU extraction and preview checkpoint passed hosted Windows
coverage (1,745 tests, 468 ignored), all five CI jobs and zero-warning
Clippy. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47532579938)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47532579947).

The prior durable conversion checkpoint passed hosted Windows
coverage (1,743 tests, 468 ignored), all five CI jobs and zero-warning
Clippy. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47530744479)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47530744496).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `6bf75aa53f7fb1068e68d5b0fcf04d3dad2eae29e55f5d5006a1c4db7c907b59` |
| Previous optimized candidate | `f4bce208d4980f6ef0c517207eeb081c04928324a78c286dce2791ca90ab1d14` |
| Earlier actual CPU edit checks | `a32df4ae8e36ffdba0235623fedb78efc9e68a305d06023fcdecfc5f44e7d676` |
| Exact actual CPU edit checks | `11b92e7bceaf3746904ec520cd70d0fa4010c741fe777f47564e2bc23aff225c` |
| Earlier compiled controlled replies | `2cbd9082ba87eb06e6a759e9b426f3ab805ef14899ffa7a22dacbebc26f13cd6` |
| Exact compiled controlled replies | `793e619d9a0de6052c6afadca0fd83b33c4dafb715e4ac9b9d179666699cb22b` |
| Earlier actual CPU browser edits | `597fce3e29b2439fd3c56f603fee39edc2bb92fc4b41a775e32626390eb92f49` |
| Exact actual CPU browser edits | `6dc49798aa9d6a9b52943a42bf8680d6bd9d590e211b5845d5de763d5884e567` |
| JavaScript suite | `20eeebd7a4556d4b7b987a08d342125eab85405ce17652194c2fe41bcc8f4423` |
| CRLF checks | `f6c567c403330064de8e8d776f98736cf595db23b1933628228ba48228f9c11b` |
| Linux workspace suite | `bfed0f0b63ba9d947f651d17f3c986b7e1acec77d6f089db62e6b1b0570c3cf6` |
| Linux Clippy analysis | `fbd88aad5af587ecb8d8503e2dbcca5dd4756ec8b260f2a7681649215744dc38` |
| Compiled layout and zoom | `5aea63556331166f4f47a5c7d0fd649451d60173ec2d9a27f199b8a0e82b6881` |
| Template advice browser regression | `c0cb91fd5d4e9674beb0ea38b5c6e666162d7afbab5d541600ed88f8894fa3ae` |
| Microsoft Learn WordprocessingML reference | `30bbcb62ab8efc96be5a29649e82a18e8d39918e210689ea2f532983e262a899` |

## Shared document context and ambiguous edit replies

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/82b75d3604b7bb5ba38131ac47ba8bcb156b6d22)

One document context owner now assembles planning, selected-passage
suggestion and visual review evidence and verifies the current saved
review. Its callers explicitly use the same module across document
routes, reviewed editing, history, records, email and candidate
preparation. The dispatcher no longer owns these inputs. Its seven
moved functions and two associated methods have exactly identical
Rust body-token sequences; only ownership, visibility, call paths
and documentation changed. Existing digests, prompt and archive
semantics remain unchanged.

Reviewed edit admission also treats timeout (408) and server replies
as uncertain, rather than abandoning its reserved identity. A
definitive client refusal releases the reservation. If an exact
status lookup says the edit was never admitted, the original queue
and refusal message remain available and no replacement work starts.

Four actual CPU browser trials per build (503 and 408 replies
injected after real admission at two widths) verified exactly one
edited PDF, expected text and the original bytes. The earlier editor
required reopening Documents and explicitly recovering the task; the
new editor recovered and cleared its exact queue inline in all four.
Four additional refusal trials per build created no new document:
the new app checked exact status on two service-unavailable replies
and did not poll either definitive client refusal.

Ninety-five paired HTTP cases matched exact responses. All 126
adjacent compiled document browser cases passed; three actual
CPU edit checks retained the selected source and archive behavior.
All 1,621 Linux workspace tests (332 ignored), 427 JavaScript tests,
ten CRLF checks and 358 compiled layout/zoom cases passed.
Linux Clippy retained existing platform-specific unused warnings.
The initial transcription regression used an obsolete task-only
preview mock; rerunning the already-qualified scoped preview
fixture passed on the same executable.

[The Rust Programming Language: Control Scope and Privacy with Modules](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)
(read 5 December 2026) describes organizing related code and exposing
only needed items. [RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html)
describes request timeout and temporary service unavailability; exact
task lookup is preferable to assuming that an uncertain admission did
not occur. [SQLite: Transaction](https://www.sqlite.org/lang_transaction.html)
describes the historic view retained by a read transaction. The next
step is to combine related saved template context reads in one snapshot
without nesting transactions, while preserving existing prompt and
digest evidence.

The reviewed edit checkpoint passed hosted Windows coverage
(1,747 tests, 468 ignored), all five CI jobs and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47534729099)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47534729047).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `37a01ee4317ef5cf59448b3fca08d1bc7b8bfe2846e147cfdcb157fc4c4c74a2` |
| Previous optimized candidate | `6bf75aa53f7fb1068e68d5b0fcf04d3dad2eae29e55f5d5006a1c4db7c907b59` |
| Exact function body token parity | `938690d3dd6e817c96d69e330cb1a0d74394a1dcb13898fbc356e8403643c415` |
| JavaScript suite | `b0f48352788a231765eaf10989687d551e149a51d7e2d65cc6d370f1b14021a7` |
| CRLF checks | `243add3b463d228275d9c57958da7a28bb04dc3a0ab3cbfc85ac6ec0da27e5e7` |
| Linux workspace suite | `ca4a4616ff27767737818f3e0856a16a6e4311d88d60e29421228bcbcc83840e` |
| Linux Clippy analysis | `e862493bda821fde9b2437085b81953e67e543169324cb7534351ecb2c44c5fd` |
| Compiled layout and zoom | `5780f8d905f4e5c223490248089041aa44e3f394671baa7a659c1ac84df09d85` |
| Rust modules reference | `3176ed1ffd787f9ce9c5dd74d6388c0e36a1f285d3f4e333947812662df4629c` |
| SQLite transaction reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| HTTP semantics RFC 9110 reference | `7d715c232999aee1cdee3a69b30b45f93c2193bb37ee71be35e1e001041ed6b2` |
| methods HTTP before | `247820a29031eb4e30bf065aa346813c00147f8dd19b9ed6757b65b001b62eca` |
| methods HTTP after | `2e9c545d4991d108326f860d0c87bd98f068939628178e51e74fdc601715ebda` |
| document-review HTTP before | `c2649eb6922ad1e9330e567a09cad5e05189fb974fb8d0dfaae474c8107d1231` |
| document-review HTTP after | `afe726d341ec2a25a3f19ef67d5a164c4958c780a596bbfe5b2bb1124ee039d1` |
| document-visual HTTP before | `18172e405b879dd2c273ea1db6bc9fed8a4bec5e94555a29106122abedf62fad` |
| document-visual HTTP after | `fb48d857f4ccbfaac1967f41922c8a3074a1fdd52e9329a5fc0fa75a19b42eb4` |
| pdf-transcription HTTP before | `31e216bd4b8157f86b724767f3e7c9837ae95dc8ff65883ae54a5810c8959f75` |
| pdf-transcription HTTP after | `243522efa354ac26ec30a8c0e323bec86a00d8d4fb5ae9d416e638683bb48a3f` |
| template-advice HTTP before | `7415edd08be4cd4f5881863d8acd0424725f9ac302b7425ef066da2c06e6e6ad` |
| template-advice HTTP after | `4bc29406022ad04fbc4f6c182633e9613306add785aaea008c4b653d5321db5f` |
| Actual CPU ambiguous reply or refused start: ambiguity-real before | `383e2a974f91513ab6660320ce12ddfc7dfbad5ba803ce9a13fbbf74577ce9a3` |
| Actual CPU ambiguous reply or refused start: ambiguity-real after | `6664020ead3ab4f5ba46b4b2346ccf18c8d31356a18a273140eeea7c0ae14749` |
| Actual CPU ambiguous reply or refused start: refusal before | `f5e111fafac79bc7c0d723797ec2f6318814f14e8f020be279ef37a620161977` |
| Actual CPU ambiguous reply or refused start: refusal after | `1e213b1b610565a088b5e9f003cf030a607b8153a9d4240236ace7fe0666b6be` |
| Actual CPU edit regression | `532b6d24e8f5d02ca769fa11485ba8326edc7fc1af3497457ba0bb76340b5d22` |
| document-review compiled browser regression | `107ee47fcb124f2ba3237e6a91a55d137e397acf64f6a23e0ab51d6a0b2a00f1` |
| document-visual compiled browser regression | `e0ccd074316d3883bb47b575278fa45784cb93ed9a5452ca6fe4ffce9ad32dcc` |
| pdf-transcription compiled browser regression | `5bc514f164a609a133c0f0470bad531a693c3979c82f9b354a4af7227d2840a5` |
| template-advice compiled browser regression | `b00394cd492b3d72e9f2142ed55dd897d866b9cc9a45c82d27a7328335438820` |

## Capturing template evidence once in the original snapshot

5 December 2026 · R06, R12 · [Source](https://github.com/strmt7/smart-job-seeker/commit/e8dcf379775b7dc68d83e0ab2a03aa682b704829)

The selected template name/content, full saved listing, candidate
inputs and current job binding for planning now come from one read
snapshot. Passage advice captures its common immutable context from
one read snapshot as well, and constructs the original passage
digest and model inputs from that capture. The selected document
source reader has a projection that can use an existing snapshot;
the regular document tools still own their own snapshot. The reviewed
edit route uses its already-open preparation snapshot, not a nested
transaction.

An ordered queue of suggested and manual changes now reads the
common suggestion context once, only if a suggestion requires it.
Each passage retains its original v2 digest and exact excerpt
binding. The existing context recheck and original-source
publication check still apply; prompt wording, text limits,
qualification evidence and digest versions are unchanged.

A fictional Unicode fixture produced one planning and two
passage-specific digest values before refactoring and reproduced all
three exactly afterwards. A mixed queue with two suggestions and
one manual change invoked the common projection once, kept the
original order, and rejected a changed passage. A manual-only queue
did not request any common suggestion evidence. A Linux SQLite
fixture enabled WAL on a second connection, changed the saved
role title during a read snapshot, confirmed that both projections
inside that transaction retained the old listing and digest, and
confirmed that the next snapshot saw the changed context.

Ninety-five paired HTTP cases remained identical. Twelve actual
CPU checks per build (seven text/image reads, three PDF/DOCX edit
and archive checks, two conversion and reopen checks) preserved
the original text, original file bytes, correct scope and saved
output behavior. Sixty-eight compiled browser regressions
(template advice, controlled/actual edits and actual reads)
passed, as did 358 layout/zoom cases and 427 JavaScript tests.
All 1,624 Linux workspace tests passed (332 ignored), including
the three new native context tests. Linux Clippy retained only
existing platform-specific unused warnings.

[SQLite: Transaction](https://www.sqlite.org/lang_transaction.html)
(read 5 December 2026) explains that a read transaction sees its
historic snapshot while another connection writes. The explicit
no-nested-transaction owner and actual second-connection fixture
apply that contract without changing persisted content.

The shared document-context checkpoint passed hosted Windows
coverage (1,747 tests, 468 ignored), all five CI jobs and zero-warning
Clippy. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47536637265)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47536637285).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `f9351e0e23be002e351f63a18cd35f12c1d379ab235b01dd4faf619b93e8c698` |
| Previous optimized candidate | `37a01ee4317ef5cf59448b3fca08d1bc7b8bfe2846e147cfdcb157fc4c4c74a2` |
| Frozen pre-refactor digest fixture | `41690aba5cd41a1af61acc18b7c8e4b6cc3962cc0c75f8da19e8d15b4851f42b` |
| JavaScript suite | `e99e8e9346c1a7da06ffe5ad3a354aeb585fc0d6466acca06fcef98a48097a96` |
| Linux workspace suite | `8baf8a7dfe79cdcb587f581e7ea318560c0f13dfc53cabfecdf5d4a80e4417a2` |
| Linux Clippy analysis | `9acba88d8a6ac8f21820e2c138bab0549d5c3f2af76d33b9f461c3b8c46fcd3d` |
| Compiled layout and zoom | `69e4f2264535c6c46999f7e0e28b013eff67c606af0ac09499ef23ab3db5a85f` |
| SQLite transaction reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| methods HTTP before | `54089be3dd026362184005691494ba242faf8e504e729e6a796c32f66ea9633c` |
| methods HTTP after | `aa6dc67eaffb838d6f384a63ea7ec803d1c7e7039c05d2d3299d4f4f00353a69` |
| document-review HTTP before | `85a3a6d7999b758d8a925069f2518396dc7558745ac9cb3b669cec5ebb7e77b9` |
| document-review HTTP after | `5d09bcb92e967520ad5448736a6a1759845e411ef25b6e67c8f8c9a7255f03b8` |
| document-visual HTTP before | `00a0bc3fd00bde9ce687bec9052a383c4ee68928ecb4cc9a67dd2e6a4177102e` |
| document-visual HTTP after | `f266900a4f29c3f537653802f32d429090418c2b37415f487971365bc692066f` |
| pdf-transcription HTTP before | `70bb70976ec782d66991c006db87c02419d9672e61f6b6d95897243b7b73dfca` |
| pdf-transcription HTTP after | `a72a828cc318e8a6a0f4a5c26c718620bb278f85b5ae5c5ef7d0e3765c57e170` |
| template-advice HTTP before | `1a2e856d200ad7998ad8573f4977269cea34ee63eb0f884853a4cb8949513db7` |
| template-advice HTTP after | `add365381077b7cfda64bd328e9806ef45b8e29ec571bfe0ce557aff4a389431` |
| Actual CPU read before | `46757133395f992f9ae8e871ae7494bfadeb2d497200b2f2b310d53a26680b3d` |
| Actual CPU read after | `8d59d7032305b60ddfa20d9d5658946814342e4a67a1237ae62f6524e5128b09` |
| Actual CPU edit before | `c616ad2b2fcd7504d63aa7f2dffff5e00b1c5d06663ff0729bcde557252679f0` |
| Actual CPU edit after | `b4d60e621f55c56bb1d32674b0d881de726f26f3427e557851157fb5fe39b2cc` |
| Actual CPU conversion before | `5444a42d2f740f873fbde1c5d7305a9026e6977c4bb35b5199957af9ebb356c0` |
| Actual CPU conversion after | `f6b01dd38d8854046f0cee08669203bea5c8ff94d3716484628eb33df9cd0d0c` |
| template-advice compiled browser regression | `341a28de4d83464ee746faa5eb53bec0aabe9ad2152911d1625135ec4ce6f888` |
| edit compiled browser regression | `14ae0b6418f28c2fda8a8cf5ea2442e3d7c7c4ded124b7d5a95c271a010319b4` |
| edit-real compiled browser regression | `eb91207e11d04bc46bf5f642a0cb83a45f0aeb4196d442ece4a3c54b5ce6f254` |
| read-real compiled browser regression | `28cdca7b5b55ff7d5447cf434664a26b63b11627367f1e5197bfdce02e839cd1` |

## Keeping historical verification out of the active context

5 December 2026 · R12 · [Source before the archive](https://github.com/strmt7/smart-job-seeker/commit/b14f7188b64d0fc6f2d507a27e502c125f1690b6)

The active task record was 554,965 UTF-8 bytes and 7,638 physical
lines, largely because completed CPU checkpoints accumulated in
`latest_cpu_verification`. Move only the older measured records to
the [historical CPU verification archive](CPU_VERIFICATION_ARCHIVE_2026-12-05.json).
The active plan retains twelve recent records; 322 older records
retain their exact original keys and values. The active plan is now
181,150 bytes and 2,175 lines, a 67.4% byte reduction.
This is a measured context-size reduction, not an estimate of a
specific model's tokenization.

The move was checked by reconstructing all 334 records in their
original order and comparing every JSON value. All other top-level
fields, including the next task, dependency semantics, acceptance
criteria and the fourteen task records, are identical. The active
plan's `cpu_verification_archive` identifies the file, count and
SHA-256. To look up an older record, read the archive's `records`
object by its exact key. Keep measured history intact when rotating
recent records, and keep instruction and task lookups scoped.

[Codex project guidance: AGENTS.md](https://developers.openai.com/codex/guides/agents-md)
(read 5 December 2026) documents instruction discovery and its
combined instruction-file size budget. The plan is not itself an
auto-loaded instruction file; the relevant design principle is to
keep frequently read guidance concise and load detailed evidence
only when needed.

| Evidence | SHA-256 |
| --- | --- |
| Initial historical archive at [ca37e39d](https://github.com/strmt7/smart-job-seeker/commit/ca37e39d) | `a908f39d834b698b0e0d1c2abbe3b701681f7aa198bb9a59cc5c6a56c2bc2b22` |
| Lossless archive comparison | `0c96cec6a9b2e74a92d3cd5619c24d8c19a3732c1784b3c96d679b7d2b5f8ca4` |
| Codex project guidance reference | `81488c9af80478d9660091b2ad76f9ba135948a09d20a002805089b631135011` |

### Scoped verification maintenance

5 December 2026 · [Source](https://github.com/strmt7/smart-job-seeker/commit/f441f92b40a476e32f1c663748355f084ee0d74d)

The standard-library [verification helper](../../tools/plan_verification.py)
checks the archive digest, count, disjoint keys and recent limit;
it can return exactly one record without changing tracked files.
Rotation preserves record order, values and unrelated plan fields,
checks for changed source files before writing, and restores the
previous archive if the second document write fails. Git explicitly
keeps both verification JSON files LF so the byte digest is
checkout-independent. The active archive's current exact lookup
and no-op rotation passed.

Five isolated tests cover lookup, rotation/idempotence, invalid
digest and overlap, CRLF input and second-write rollback. The full
supported Python 3.13 tool suite ran 220 tests with 20 skipped and
no failures. The initial host Python 3.12 run had five existing
backup-test errors because `ntpath.isreserved` requires Python 3.13;
rerunning the same suite using the CI Python version passed.

| Evidence | SHA-256 |
| --- | --- |
| Supported Python tool suite | `0bcab9e9e3f925713689e8e591af663269e8775edb5e191f7ac7f0586a6e805c` |
| Initial unsupported Python run | `441b174e52791050b526e266cbc3caf8d82f2ae66e9603823641e713a3d111de` |

## Reusing saved role and candidate context for template tools

5 December 2026 · R06, R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/3a7a3354f57699508bee8dc7d1b96877e531788f)

Planning, passage advice and the edit/archived-record binding now
reuse one captured role, optional description, structured remote
status, reviewed facts, profile and revision. The saved job digest
belongs to the document context owner, and its production callers
retain their existing read or write transaction. The legacy
criteria-v1 fit projection is a pure function of captured listing,
facts and bounded instructions, distinct from current assessment
scoring. The full listing and full planning instructions remain
available; advice and the original job binding still use the
2,000-character document-instruction bound. An absent description
and an empty saved description remain distinct in the binding.

The source call trace reduces logical workspace read method
invocations per common projection from 18 to six for passage
advice, 13 to six for planning, and nine to six for edit binding.
These counts are not SQL query counts or a measured latency gain.
No model prompt or persisted digest version was changed.

The three previously frozen Unicode digests still match. Two new
native tests independently reconstruct the prior saved job digest,
verify empty versus absent description, full versus bounded
instructions and existing validation precedence for missing source,
missing role, invalid profile and invalid passage. The historic
snapshot and one-projection-per-queue tests also passed.

Ninety-five paired HTTP cases remained identical. Three actual
CPU edit/archival checks per executable preserved the original
source, extracted text and durable record recovery. Sixty compiled
browser cases (template advice, controlled and actual edits) passed,
as did 358 layout/zoom checks and 427 JavaScript tests. All 1,626
Linux workspace tests passed (332 ignored), and Linux Clippy
retained its existing platform-specific unused warnings.

The next preparation optimization can reuse the captured exact
job binding from suggestion validation rather than capture it again
inside the same reviewed-edit snapshot. A manual-only queue must
still capture a selected job when it needs an archived record, and
the publication and archive recovery rechecks must remain independent.

The template snapshot/plan maintenance checkpoint passed hosted
Windows coverage (1,749 tests, 468 ignored), all five CI jobs
including release build/layout, and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47538749680)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47538749700).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `fb2a29196a7c213220ee0e35128e5c4bd6364b610ed94d22337f612b0388a582` |
| Previous optimized candidate | `f9351e0e23be002e351f63a18cd35f12c1d379ab235b01dd4faf619b93e8c698` |
| JavaScript suite | `7259920806986b729a95b7cc2271fdd62dc296d3e02dd72a9c91e9e642330aca` |
| Linux workspace suite | `7c666acdc22ffdb05e0fbec5d2277130c1d45d56d4c9f67dc04023e7bed06be5` |
| Linux Clippy analysis | `2363fec918f337fb5473e4bd36f7a2ea59d51fd1daa89051515b669ce8a09478` |
| Compiled layout and zoom | `4177b604beb55ce910cb0d716852f68188d6873f4a6e48ab60b21bff890105ca` |
| SQLite transaction reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| Windows installation context reference for next gate | `05b1d79d88daec1d58010cc1306871c785abc0048d9b46f703faa19c0317f5c2` |
| methods HTTP before | `287fa97723ea0fbb4740d6880c0ff1c6a8ad6c323a2f762e4e4bf6afe95cd8f4` |
| methods HTTP after | `b1e84aeb111721bd01676837677a1e3196f3d33c9d953e81b7747b5e2fd12abd` |
| document-review HTTP before | `06ae952fb514a9f903d667a021c71c5a05a213427e0b6332b6e677182520f9b0` |
| document-review HTTP after | `4b4fd3efd5a3e00f038f97f5e74eb530cd3fd56770eebbb2cab929633b0fd232` |
| document-visual HTTP before | `3c2a258ac5f9b7eb13da28b61eed6db6996af187e1b0336830a503c1cca124fc` |
| document-visual HTTP after | `3702b1709f9b2a790083c731a6b5ad976cfd83e2ca32c9359361cff9d1508abd` |
| pdf-transcription HTTP before | `ccddde709a3e01d79e71712d5d181723a8be5c8265cb8c4dd114509b6702b888` |
| pdf-transcription HTTP after | `805ea025a6d6a85c3f8be3d8a0ba2a3dff019e4949d2048dc9fb69d3662acd67` |
| template-advice HTTP before | `cc829541913e333650ed7f18f845414569654a635377dbcea1131cdd94073347` |
| template-advice HTTP after | `a4d18627c9613bf00d35a10bdd738f35a8b44ff016d3589159dfe136a57b1777` |
| Actual CPU edit before | `0d33a001c58b701594d4f087321a7eaef48316336842df0270f6725f5161bd44` |
| Actual CPU edit after | `888bd0f95af944b25d17317320d52d07aaa05c779de374f527dca70be38ef108` |
| template-advice compiled browser regression | `c6ff4410c5e0ca77a9b9d1e07fd57365257aa84876847972ad586d0b0433183d` |
| edit compiled browser regression | `12ad9f4569d322f2d4261ac1e0cb1e1cee3d4e379038f4a2c0627d33d5f0ad1a` |
| edit-real compiled browser regression | `96249496397b1f9d5ed21e93085984e18cecf9fc3d465258f6f44baa7174825b` |

## Reusing the captured binding during reviewed edit preparation

5 December 2026 · R06, R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/9e95cf716b5a2397ac4f2e17fb85e7646ac108af)

The reviewed-edit route already owns the selected document, its
validated bytes and the preparation snapshot. Linked suggestion
validation now uses those source bytes instead of loading a second
copy, and its common basis contains only the source digest and
the saved evidence needed for passage checks. The owned advice
worker still receives its original document bytes. The original
plan-digest formula uses the already captured source SHA-256.

After checking the ordered queue, linked suggestions return an
internal typed job binding for the same document ID, source hash
and selected job. Preparation checks all three before reusing the
captured job digest. A manual-only queue linked to a job still
loads its context once, and an unlinked manual edit loads none.
The source SHA-256 is prepared before entering the task mutex
and carried into the worker receipt. Publication and archived job
record recovery continue to read and check current source and job
context independently.

The prepared native test verifies that a matching capture invokes
no fallback job read, four different document/source/job bindings
are refused without a fallback, a manual selected job invokes one
read, and an unlinked manual change invokes none. The prepared
batch retains the exact original source and job digests. The mixed
queue, frozen digests, error/absence semantics and historic
snapshot tests continue to pass.

Ninety-five paired HTTP cases remained identical. Three actual CPU
edit and archive checks per executable preserved the source, the
expected replacement text and durable recovery. Sixty compiled
browser cases (template advice and controlled/actual edits), 358
layout/zoom checks and 427 JavaScript tests passed. The full Linux
workspace suite passed 1,627 tests (332 ignored); Linux Clippy
retained existing platform-specific unused warnings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `66193b065b0cada4f2506020d43b187c3d326c12cf2d6af62ba99c25f9b018c6` |
| Previous optimized candidate | `fb2a29196a7c213220ee0e35128e5c4bd6364b610ed94d22337f612b0388a582` |
| JavaScript suite | `368a7ce06b839e7b1d41db290f7f32d97a37ccd56371db848d70fbfe1967a670` |
| Linux workspace suite | `9db480b15d50e937a64524083b88921060876b22949f2f417b2c1b59b7c54f60` |
| Linux Clippy analysis | `330cdb340f03e8c6c048725b2fa538d9a876c06ba509f6b37d29d4c7590b7a34` |
| Compiled layout and zoom | `6c148ad89f7bb09c82adb5604f4bfa90a254e7f2d91a945466ce1d4861dfb7a9` |
| SQLite transaction reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| NIST AI RMF Playbook reference for next owner | `f6c5adf36818b43ec638b89595d6eb4c083bd12f47ee9addb02ae91ffa3fbd81` |
| methods HTTP before | `9e9bebe98b24d25504a267dbf8546005a2addc9b81142c845b4dae2e9e66bd62` |
| methods HTTP after | `23df83aa1488d6be53e52519963b90399e200d11c41b433ca7120f49451f4182` |
| document-review HTTP before | `47b89f86ecc77eeae4761dcac94f0c12c8ec58597918deafb39c364dba09048e` |
| document-review HTTP after | `216f9d1326be78d1dbc0d8b8222adb0dcbbe3428da645b5d56205f7db1f0cfe8` |
| document-visual HTTP before | `88070d238bb361f2a9aff4847b20866fd22d7aadd2beacbc4fd04cede6498fef` |
| document-visual HTTP after | `bbb579d046b05caef863f4468872a62021a50b0ec756b813727214e3a59340e4` |
| pdf-transcription HTTP before | `414cca7206f2f5b1c9879fec7a0d536309dffcff0599f3bd3eb31b4b20914f4b` |
| pdf-transcription HTTP after | `ff08f67be56e98c0706f2385a1ff38242d3d8370cc6861650f85685c07429288` |
| template-advice HTTP before | `afdc3ccf7c6042646bfeb9b66e4fd5a0f73cd3211e73e0f8d4ad3900d5d1db53` |
| template-advice HTTP after | `08a120b5e5e1546401efb35cd060d8eea2cfa7617fec89bcd9da9895303116ba` |
| Actual CPU edit before | `34b81ea32a9a9e2f841bd4d10b8e9058f1a9fc90921aaf8c2474ea1782e3aa12` |
| Actual CPU edit after | `2b1a417a122a3f3a75db0976eb5da869881e990731a86d6d250196c1c218a965` |
| template-advice compiled browser regression | `faf0f504c62f76af91e671840cefb1641105ca19972deab4925dd3dc7e3df428` |
| edit compiled browser regression | `0395c48ce2663fcf55983b172a5ff4cc49dbfa02e839c33fad1f0e45d3657cb7` |
| edit-real compiled browser regression | `009ad6ff88a6f34c5c75e481937e495e95a3268ef5c422f530dec56fe5652ad3` |

## One owner for reviewed form-experience routes

5 December 2026 · R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/5c31780dc428f4d6ad9e77f2d2e25781b840c3d8)

The eight reviewed observation routes (list, related, save, revoke,
correct outcome/context/expiry and enable/disable) now share one HTTP
owner. The shared mutation identity check retains the original order:
an active form worker or unexpired review blocks changes, explicit
operation-specific confirmation precedes the ID and expected revision,
and each operation then validates its own fields. Save retains its
original explicit review and server-owned observation metadata.
The workspace's sealed storage, revision checks, note-use permission
and related-observation semantics are unchanged.

The central dispatcher decreased from 2,425 to
2,271 lines and 330 to
308 branches. The route ledger retains
all 245 addresses. Forty actual loopback HTTP cases per executable
matched after normalizing the list reference clock, including wrong methods, empty lists, invalid categories,
missing mutation records and a valid save refused because the
Linux production host has no sealing backend. The initial fixture
expected a successful save and instead observed that refusal; the
final comparison retains the refusal and confirms no observation
was saved. It does not bypass sealing. The successful sealed
observation lifecycle remains covered by the existing Windows-only
native route test and requires hosted Windows evidence on this
checkpoint.

At 1,280 and 412 pixels, two paired compiled browser trials used
controlled fictional lesson replies. Both preserved explicit
review and note permission, refused an active-review mutation
without advancing the revision, corrected outcome/context/expiry,
disabled, re-enabled and removed the original observation. Exact
request sequences and browser accessibility snapshots matched.
The initial browser locator was too strict for a wrapped label;
the accessible combobox name was confirmed as "Stage" and the
final fixture used the existing named control. No model or
employer page was requested.

The new native test checks the guard/confirmation/identity/revision
precedence. All 1,628 Linux workspace tests (332 ignored), 427
JavaScript tests and 358 compiled layout/zoom checks passed.
Linux Clippy retained existing platform-specific unused warnings.

[NIST AI RMF Playbook](https://airc.nist.gov/airmf-resources/playbook/)
(read 5 December 2026), Govern 5.2 and Measure 3.3, discusses
adjudicated feedback and processes for reporting and appealing
outcomes. The app retains explicitly reviewed observations as
hints, distinct from actionable instructions. The PAIR guidebook
capture returned insufficient content and the Microsoft HAX
guidelines navigation timed out; neither was treated as evidence.

The preceding shared job-context checkpoint passed hosted Windows
coverage (1,751 tests, 468 ignored), all five CI jobs including
release build/layout, and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47540936855)
· [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47540936879).

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `64fc8e199b633fca9dca8d1bcbcbdeda224031865164a4f6c5ab30cf4391ab4b` |
| Previous optimized candidate | `66193b065b0cada4f2506020d43b187c3d326c12cf2d6af62ba99c25f9b018c6` |
| JavaScript suite | `7c48377211cf8e9fd80c68a701f3d2047d5b32e5e29d9655b33f6e3291021bbd` |
| Linux workspace suite | `72b722f3d7ca08f7a5e1518ba09a88d4d749eb884aabce9a073b4af2401a2009` |
| Linux Clippy analysis | `48a3a0707bb5bc8d0e551baf9ff3c19a16dd5bf0f4e3e305ac6fb33e37572690` |
| Compiled layout and zoom | `6a04df79481b97b546f3235aa1f9c743fe6b0b0e9983dfa0abf25890243f429c` |
| NIST AI RMF Playbook reference | `f6c5adf36818b43ec638b89595d6eb4c083bd12f47ee9addb02ae91ffa3fbd81` |
| PAIR guidebook insufficient-content capture | `0ab0ca6dbfe8a7a34b393571c5ba7e2d84472fa092a51be58d3d70f18587a029` |
| Microsoft HAX navigation timeout capture | `505e335efa6d03151bc42cee55ee5acfd63cf0e8fd262ba0034fa65e87f18f28` |
| Initial actual Linux save refusal | `1e424fd9d6bbfca7baca4eee3922e53fc40e5f807e7412b98ac293a19aed77d2` |
| Initial overly strict browser locator | `7e5a1475b0e269e7a17bf45b2ba91d58199a801a1024d59e79356d32c555fe90` |
| Compiled http before | `e57c868ec3d2d6201573df677d2865563ef3e79e45010caf573802d9a4854674` |
| Compiled http after | `1686a5d7e0ce8f82e5c1a5df8b120338364d20939f32c1e826ca46ac83f4947f` |
| Compiled browser before | `2b758572174b7cb168dbd512b8bdc185210920919fdf264413f513e89b9ceabd` |
| Compiled browser after | `6c575d4e52aa344231cead2c73de153b67cf60cc9866c8ea4c017d09e2a3348f` |

## One owner for saved-job mutations and review reasons

5 December 2026 · R01, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/bfb86229ba023bc84a3cc20ceacaaf326fa792ed)

Manual add, saved-job visibility, single/batch shortlist and the
three manual-review routes now share one HTTP owner. The owner
retains the exact HTTP conflict status and application-level error
codes, the observed archive/review revisions, the original order
and per-job outcome of each selected-ID batch, and the protected
reasons from an active form review. The central dispatcher decreased
from 2,271 to 2,139 lines and from
308 to 287 branches. All 245 server
addresses remain registered.

Forty-eight paired actual loopback HTTP cases matched after
normalizing time-dependent fields. The fictional saved jobs were
created, archived, restored and shortlisted; a stale archive choice
was refused, and the ordered batch returned already shortlisted,
archived, shortlisted and missing outcomes. The manual-review
path kept stale revisions from clearing a reason or the full
review, then accepted the matching current revision. Wrong methods
and malformed IDs/counts retained their existing replies.

Two paired actual compiled browser trials at 1,280 and 412
pixels selected four discovered fictional jobs. Just before the
single browser batch reached the server, a separate local request
shortlisted one job and archived another. The original ordered
batch returned already shortlisted, archived and two shortlisted
outcomes, and the browser cleared the handled selection. Request
and result sequences matched exactly. The initial fixture
archived/shortlisted jobs before opening the UI; startup
reconciliation correctly reduced that selection to two. Subsequent
fixtures opened the existing batch-tool disclosures before the
action. No native model or external employer site was used.

All 1,628 Linux workspace tests (332 ignored), 427 JavaScript
tests and 358 compiled layout/zoom checks passed. Linux Clippy
retained existing platform-specific unused warnings.

[RFC 9110: HTTP Semantics](https://www.rfc-editor.org/rfc/rfc9110.html#name-if-match)
(read 5 December 2026) describes conditional requests as a means
of preventing lost updates. The app uses its own explicit
workspace revisions rather than HTTP entity tags; the paired
tests preserve their existing conflict and stale-write semantics.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `a63db83def83a04f0ba4463b5d241c541fe4fcd577c6888e4e3821970c628403` |
| Previous optimized candidate | `64fc8e199b633fca9dca8d1bcbcbdeda224031865164a4f6c5ab30cf4391ab4b` |
| JavaScript suite | `ee881961336233fb493ab5b5f8f8aa8cf41370d726179a16c221e637dead9f96` |
| Linux workspace suite | `e8b3dbbfac8ff3205594368b607746a57f44f5ee177e4de00ff40a5db050d7c2` |
| Linux Clippy analysis | `335db7333159b50b0cecf8959aa66e030486cca810c18246c5651ad297fd2950` |
| Compiled layout and zoom | `7a152396f1e9b6b6e8dec2f5214c0ffdc2055867eed30f3014d644d0de5e0181` |
| HTTP conditional request reference | `7d715c232999aee1cdee3a69b30b45f93c2193bb37ee71be35e1e001041ed6b2` |
| Initial browser selection reconciliation observation | `66ee713bd0d8f5b0b9ef49c663696385744cbc44b0416a08943fb438a945490e` |
| Initial unopened batch controls | `b8b69693adbf44b8468b09856bd5134b75987c5ca02316ff74c5b3c05ba91843` |
| Compiled http before | `ea204096403a5632b774e969b5e454f7c2529def3d425902db7a6a612eecd5f7` |
| Compiled http after | `7131f66181a31731906cd4182df6945507eb06dbdcecd577019ac094e36c0df4` |
| Compiled browser before | `1ea171826feb957af2885902de9c8a23dc2fb5f20c14ae8e003ea221e807dd5a` |
| Compiled browser after | `3ea0654453be1637f0544d4c06e3c284e8b15665aaa44d88bff17e7249875e19` |

## Reading the deterministic packet and readiness together

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/ab2f50616449f63d19b8a8f57af46f06e83a3723)

The draft HTTP owner now also owns deterministic first-packet
creation and readback. The regular generated-draft owner keeps
its read-only workspace signature; first-packet preparation
continues to use its original atomic write and never replaces
an existing draft. Both retain the original success, existing
draft and inactive-role status/code responses.

Packet readback now captures the saved packet and its current
evidence readiness in one workspace read snapshot. It passes the
captured packet to the existing readiness calculation instead of
loading it again. A missing draft retains its original absence
message; the separate-read race in which the packet disappeared
before readiness lookup no longer exists. The original body is
not reconstructed from the corrected facts.

Twenty-one paired actual loopback HTTP cases matched after
normalizing generated claim identities and invalidation time.
The discovered job could not create a packet until shortlisted;
the first packet read back exactly, a repeated preparation was
refused without replacing it, and the archived role retained
its conflict response. Correcting the cited fact invalidated
that exact saved job packet, and the subsequent read retained
the original body while exposing unsupported evidence.

Four actual compiled browser trials per executable (normal and
lost reply at both 1,280 and 412 pixels) matched. In the two lost
reply trials, the actual first creation finished before the reply
was interrupted. Retrying reached the existing-packet response
and the UI read the original saved body. After a fact correction
and reload, all four trials displayed the same body with an
explicit stale warning. Automatic fit admission was blocked by
the fictional fixture; no native model or employer page ran.
Initial browser attempts had to navigate through the existing
application preparation action; the final fixture uses that
actual route and the saved job detail on reload.

The new native test verifies missing packet, current readiness,
fact correction, original body/profile revision and blocked
approval. The initial test compile compared a string job ID to
a typed job ID; correcting the test assertion allowed the full
suite to pass. All 1,629 Linux workspace tests (332 ignored),
427 JavaScript tests and 358 compiled layout/zoom checks passed.
Linux Clippy retained existing platform-specific unused warnings.

[SQLite: Transaction](https://www.sqlite.org/lang_transaction.html)
(read 5 December 2026) describes the consistent read snapshot
used here. The existing first-packet write transaction remains
separate and authoritative.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `a581b14e8f220aa2bb3869765c01d3e98ae70d393b180030768a7bcf39738b09` |
| Previous optimized candidate | `a63db83def83a04f0ba4463b5d241c541fe4fcd577c6888e4e3821970c628403` |
| JavaScript suite | `ee8b53fb2f3dfbf7675e45e4c576130e58192c0d90f89b6c72037e34913b8278` |
| Linux workspace suite | `900b58f4d914cba6e71f9dc0cb53fb14baad3109d30366c800bb97aa06466b64` |
| Initial test-only type mismatch | `501422e7a0e8a587884a8e346b60b162debdf96b23beebadce12d76c1e706e8a` |
| Linux Clippy analysis | `9a795b12385a3e3473b296551e128c1cf33a984b117d7475a484bd5d73ad3f1e` |
| Compiled layout and zoom | `abba1714328a16c623b377ea73a00eef4b7679bf16f8e614b1c54cb1f9e8421f` |
| SQLite transaction reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| Initial browser preparation navigation | `9fa91183d9f6c2521b0e5905180bb10a93fecbc81c3830783cca4b8025a43a44` |
| Initial browser reload navigation | `004ab81ac4dc9ca4bef239d631b841721e7a671e7157e22611b6f42421982e43` |
| Compiled http before | `c868601c39487fb7e1da5483c5a64e742c12f17f6d53420428faad001d3fc4c5` |
| Compiled http after | `fcfce2bf8cc36f6e6bce3bb544edd7ababa7335641c9e691b6de530f36cf6ac7` |
| Compiled browser before | `2700f2036dc84293bc1b77c7d6ab338ebb699857ead93019cca8cd650fcdcb78` |
| Compiled browser after | `122c449d720c91173a575b07b2ad4bee2876b9b1bb30629ed40c745e4595ee86` |

The earlier prepared-binding and form-experience checkpoint `7479e208`
passed hosted Windows coverage with 1,753 tests and 468 ignored. All
five CI jobs, including the build/layout job and zero-warning Clippy,
completed successfully. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47542857055) · [CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47542857103).

## Hosted previous-schema upgrade and fresh install

5 December 2026 · R11, R12 · [Run 47539867795](https://github.com/strmt7/smart-job-seeker/actions/runs/47539867795)

The explicit CPU-only Windows qualification of `1118e5bf` completed
all five jobs, including zero-warning Clippy and the fictional reviewed
form journey. The previous source was `42302dc67db961e62cd080c86040907f7aa8ffff`.
The hosted run restored an actual previous-schema fictional workspace,
then upgraded the installed package as a standard user. It separately
exercised a new standard-user installation, default shortcut,
repair and interrupted repair, and uninstalled both packages. The
disposable accounts and profiles were removed.

Both installed workflows verified 14 restored files, 5 PDFs,
9 packet files, the unchanged tracker export and reopened profile.
Bundled Chromium, LibreOffice conversion, PDF extraction/preview
and reviewed PDF/DOCX template edits passed; the original documents
were unchanged and terminal receipts replayed. Both installed
viewport matrices passed 90 cases (180 total, no browser zoom).
Key-unavailable recovery was exercised by the existing fixture;
no real workspace was used. Offline PDF setup was not requested,
and no native model, live provider or external employer page ran.
The separate qualification step named “with bundled CPU tools”
was skipped because the combined standard-user installed workflows
performed those checks. This is evidence for the exact older source,
not a release or a qualification of later changes.

| Evidence | SHA-256 |
| --- | --- |
| Previous executable | `56d032c731864ec937122821d77d799f8ba74ddc62622ebd7bd25a904b896027` |
| Candidate executable | `477106cff688bbb94c7441fa88158ea53909a8ea9a586b9ba2a6316e26000320` |
| Previous bundle | `474a3d4fd6c3870f27d51d4dd55f2ea902a2583c2e46a0855a1b243c7ca3b239` |
| Upgrade bundle | `20c75fb4a58cb73bc15d12ba41ed242a8510c7549eed5e3a7f9979bed53bd913` |
| Fresh bundle | `8fb5ce39278764343b74736af06ad8b3e8faf7d2692287d337ecdfadb5e36318` |
| Upgrade installed viewport result | `888b68dd7f948b5cf41eb04f8643e8b78ee23aec330584962ec11e85dc46c908` |
| Fresh installed viewport result | `645fcbe009eb4a403c5b2835cfd93eda6405aa3c10e7670f0502f33b1e31640d` |
| Hosted job log | `b288387c0e11cb991874c559e91574868bdd876f0698e3c0192bf6b999d9e792` |

[Layout artifact 15943258105](https://github.com/strmt7/smart-job-seeker/actions/runs/47539867795/artifacts/15943258105) · [Browser artifact 15940399774](https://github.com/strmt7/smart-job-seeker/actions/runs/47539867795/artifacts/15940399774).

## Local runtime, model and workspace Settings owner


5 December 2026 · R01, R11, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/2b0c2711da3e3aee3e4c419f7be99c3aa3c2d1a1)

Four Settings GET methods and nine Settings POST methods share one
HTTP owner (12 distinct addresses). It retains the current runtime
status, active task queries, worker admission, status and cancellation,
reviewed native-selection revision and saved workspace pointer.
The process override still wins before any persisted-folder validation.
The dispatcher decreased from 2,096 to 1,989 lines and
282 to 265 branches, with all 245 server addresses retained.

Thirty-five paired actual loopback HTTP cases matched after normalizing
isolated fixture paths. GET results, method refusal, malformed runtime
selection, native preference reset refusal on Linux, invalid local model
pairs, absent tasks and the process override retained their results.
The initial fixture assumed all Settings GETs were forbidden; the
expanded fixture records the existing GET/POST distinction and verifies
current runtime and active-task readback. No native inference or model
installation was admitted.

Eight paired browser trials per executable at 1,280 and 412 pixels
covered a delayed status response after an edit, a durable save with
no redundant status request, overlapping status/save with a further edit,
and an explicit process override that prevents saving. The actual chosen
folder becomes active only after restart; the old workspace marker
remains untouched. Two actual restarts per executable were checked.
No native model starts or external requests occurred.
Eight storage functions now document parameters, empty and nonempty
readback, side effects and error conditions using the shared Rust format.

[Microsoft Known Folder identifiers](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid)
(read 5 December 2026) identifies roaming `%APPDATA%` and local application
data as separate per-user folders. This refactor intentionally leaves the
existing APPDATA/USERPROFILE fallback unchanged; it neither moves user data
nor silently changes the active path. A folder change is a pointer for the
next process, not an implicit migration.

All 1,629 Linux workspace tests (332 ignored), 427 JavaScript tests and
358 compiled layout/zoom cases passed. Linux Clippy retained the existing
platform-specific unused warnings. Windows-native model settings and full
installed-package qualification remain separate release gates.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `564cd0c9084417ec4183e5e46ff895f08cefdebe546eea01cc1957d92009e81e` |
| Previous optimized candidate | `a581b14e8f220aa2bb3869765c01d3e98ae70d393b180030768a7bcf39738b09` |
| JavaScript suite | `d559260faecf1ee21fb11b9081a70aeece2dda13af93e662ccf597f7dbfb9db2` |
| Linux workspace suite | `a787edc7ce0ab1db1ad46e2c05420ad91836d8d25e2f3261c21383f9ade46a2f` |
| Linux Clippy analysis | `d5e6df8c73e7aecb3c1f525e6a543b025f63dcd0142f306a15ee771db6ff7ea0` |
| Compiled layout and zoom | `02a7b48fb6159df58ab372066eced3dec33e65b190f100021860db7aaf411798` |
| Microsoft known-folder reference | `89a15bc621235ae65a9506f71c90025ff766f7ad7e87c8793ea513c6c17bbddb` |
| Initial method baseline | `03bb1bfd722fa3e2bb1732be9fefdc062e71b616d4cbc3ccd9da114228c51d44` |
| Compiled http before | `6ac6eac3cc99a078bff890b595f27fa85eaee2a289996ff5d20040167d69777d` |
| Compiled http after | `64f2ae2e7e669d7547ce2d35a70cd7f9b42a9215a8679bbe9dd736533dbe2f13` |
| Compiled browser before | `7b913270536fbbfccfb9a2ac4a36bdf2a116c69347b3d098ad8057e851b014a0` |
| Compiled browser after | `fe5c933a5f742203b981013fd8c2840043be3a32a967e421cc33096f2639f306` |

The preceding saved-job mutation checkpoint `3eb42d56` passed hosted
Windows coverage (1,753 tests, 468 ignored) and all five CI jobs,
including the final build/layout job and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47544712055) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47544712036).

## One owner for reviewed history advice and values

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/62910db34510541d00cebd88c4188c5676d8a783)

The five history value/advice POST routes now share the same HTTP owner
as their context and receipt helpers. The scope, original stable admission
replay before session expiry, exact value lineage, cancellation and status
shape are retained. The moved input/digest/scope/status helpers matched
before and after when stripping comments, visibility and whitespace.
No snapshot or prompt semantics changed yet. The dispatcher decreased
from 1,989 to 1,850 lines and from 265 to 252 branches;
all 245 addresses remain registered.

Thirty-five paired actual loopback cases matched exactly: wrong method,
missing history component, malformed selector/request, Unicode original
scope, stale/missing session and missing task. The valid request scope
was constructed for an absent fictional review, so no model was admitted.
The native prepared-task test verified exact stable receipt replay,
wrong scope refusal, failed terminal readback and retained receipt.

The existing cross-platform ignored native fictional history-source test
passed on both source checkpoints. It opens the local fixture and exercises
actual exact-value readback, field compatibility, stale advice, reviewed
fill and archived evidence lineage. It does not submit or use a model.
The separate non-cross-platform history browser test remains Windows-only;
it was not counted as a local pass (the initial exact filter ran zero).

Ten controlled compiled browser trials per executable at 1,280 and 412
pixels matched after normalizing generated request IDs. The replies are
fictional: normal completion, lost start reply recovery, wrong scope,
advice changed before applying and saved-receipt restart. These qualify
browser recovery, not model suggestion accuracy. No native inference ran.

All 1,629 Linux workspace tests (332 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform-specific unused warnings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `59196e39ce2726b6f10e250b156eb794e3530abee1796402d7af574e210f75f3` |
| Previous optimized candidate | `564cd0c9084417ec4183e5e46ff895f08cefdebe546eea01cc1957d92009e81e` |
| JavaScript suite | `b35588b229027b4b01be4dcd72e470324805a132847fb2bf41e615d52460a7be` |
| Linux workspace suite | `0c13106a162eec19df6450abdc925ab2d56e8a15ce964447e6084d918508f00c` |
| Linux Clippy analysis | `d5df0ef4729bfe77861458c50e7e12488d8aa420f2a3fa685fbbabec95ce4112` |
| Compiled layout and zoom | `bb93e7643a14a6a39c16441efd33398c8fdb98c7af04cdb4c7699b40a4034a3f` |
| Native fictional review/source lineage before | `500ba7a689675653ce37934e725b2364e85c0b814aa40aa2864bbe0f70bd8b9f` |
| Native fictional review/source lineage after | `61e6b807fcddb50416d7e06aa69eece725c63de8f4902496e1b674291f5062ce` |
| Compiled http before | `a9c6f497c60e3782c6c82af045fdf60dbe0f87cb15c8f486e5e832a80656f641` |
| Compiled http after | `5b0d26fe35663d242fa5ba25aa902e37adcf730cadb69e68680ec2f523f014bf` |
| Compiled browser before | `ba5c4686735457bd3ee5e9d8c0b831d761fc2eba6eaab1f7f20cdb1cce873447` |
| Compiled browser after | `b86f71a1fdbe2ba5f8223c50ecb8d2f3740701890d0a83b275009f8ea83b770e` |

## One snapshot for reviewed history context

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/8f62c62045108c0533a3e8e3dfc89972382273d7)

The history advice owner now captures the selected job, its current
saved destination evidence and the raw candidate profile on the same
workspace read snapshot. The owned job and profile bytes are returned
before JSON decoding or constructing the selected field/source input.
The original job/destination check precedes profile decoding; selection
limits, order, profile digest and the version-2 input digest are unchanged.
Initial admission and later publication still revalidate their context
separately; a read snapshot is not permission to apply stale advice.

The real fictional native source-lineage fixture now independently
reconstructs the original version-2 selected-entry JSON binding from
its actual stored job, inspected schema, ordered selector and selected
history source, and compares both the source and digest. The same test
still verifies batch stale advice, exact value readback, field compatibility,
reviewed fill and archived source evidence. No external form or model ran.

Thirty-five paired actual HTTP refusal/status cases and ten controlled
compiled browser recovery trials per executable matched. No valid model
admission occurred. The actual native fixture above qualifies the
history-context read path, whereas the controlled replies qualify UI
recovery. All 1,629 Linux workspace tests (332 ignored), 427 JavaScript
tests and 358 compiled layout/zoom cases passed. The dispatcher remains
1,850 lines and 252 branches with all 245 addresses.

[SQLite transaction semantics](https://www.sqlite.org/lang_transaction.html)
(read 5 December 2026) explain the existing consistent read snapshot;
no long-running worker or browser operation is added to that transaction.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `df8603a9c8968c6a45657fce916cf1d687975b225442f62ddb2b69268f61467d` |
| Previous optimized candidate | `59196e39ce2726b6f10e250b156eb794e3530abee1796402d7af574e210f75f3` |
| JavaScript suite | `66cf035ed650628c311a6b3f8cfe8673ab2f943b43aa6cc02d134fe507e5a57d` |
| Linux workspace suite | `527086717a28388121f65d642be2e889d4a5e2d7818173bc15a3a203bb3696f4` |
| Linux Clippy analysis | `306d07f34cf7c1d7f0a6206c7d6649888cae8757569001fcf14759f5647a5b3b` |
| Compiled layout and zoom | `c56a1c661f0892dafe6afa75e488fd4e849e3cb2e31d25f5b15a6a8274ae4382` |
| Native fictional review/source lineage before | `61e6b807fcddb50416d7e06aa69eece725c63de8f4902496e1b674291f5062ce` |
| Native fictional review/source lineage and digest oracle after | `650f0aadd7dbb1d29ddb7b90ab76b83ed2e3b6a0decbba2e3bb2d3cddf6d2bff` |
| SQLite read snapshot reference | `5c8a525aba2389c8879747e8515898bf4e6e33e080599e5e90b358efd909c7f7` |
| Compiled http before | `ccb6b379f904b024da2ce82ac55502d69795b2264cb5a5dc58748cd6f5e3ce4b` |
| Compiled http after | `5f9f5990a7809354cfb6457b1784487c154932bfa5a5098b8845ed9009f072b6` |
| Compiled browser before | `5b7e00bc22d1110a7a2e05d5fc4aba80fa628fdc450bbdedcddc857821c993dd` |
| Compiled browser after | `1e926caed6f573006be4e576de5081a0b09a66c7a45375a7ff5b87b38bc7680b` |

The preceding packet and Settings checkpoint `a84bbffa` passed hosted
Windows coverage (1,754 tests, 468 ignored) and all five CI jobs,
including the final build/layout job and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47546549288) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47546549287).

## Workspace and store function contracts

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/a7084a322a2ae7bc94db2f2166567ee145ae1bd5)

The facts/packet owner, workspace root projection APIs and store work/model
settings owners have 77 reviewed function-contract edits: 69 formerly
undocumented visible functions and eight strengthened descriptions. The
contracts name exact IDs, revisions, byte/time units, ordering, empty and
missing cases, read/write ownership, transaction effects and failure
conditions. None of the non-documentation lines in the four files changed.
The legacy library approval path is explicitly distinguished from the
supported web draft workflow; no execution or submit route was added.

The structural inventory at the preceding history owner counted 1,913
visible functions, 874 documented. It now counts the same 1,913,
with 943 documented and 970 without attached documentation. All visible
functions in the two work owners and the store model-settings owner have
comments. The Result-type structural metric increased from
672 to 737 documented items, and from
232 to 305 with an Errors section. This is not a claim that
all remaining source or documentation is semantically reviewed.

The [Rust API Guidelines documentation section](https://rust-lang.github.io/api-guidelines/documentation.html#function-docs-include-error-panic-and-safety-considerations-c-failure)
(read 5 December 2026) distinguishes error, panic and safety conditions;
these comments describe the actual contract rather than mechanically
adding headings. All 1,629 Linux workspace tests (332 ignored) passed,
including the normal doc-test phase. Rustdoc generated the workspace and
store references with broken intra-doc links denied. Linux Clippy retained
existing platform-specific warnings. The source and method inventory
has the same 245 server addresses and dispatcher shape. No fresh model,
external provider or release artifact was run or created in this documentation-only slice.

The separate historical-link repair pinned 60 source line references across
eight dated documents to their checked commits. The referenced lines exist
and all target commits are ancestors of pushed main. Current path links
remain available for current ownership.

| Evidence | SHA-256 |
| --- | --- |
| Non-documentation source equivalence | `04b9fe0a9d9772679805b4388bfb910ed124fbd03f30a758fb6fadfbfc2d12e9` |
| Linux workspace suite | `6a8eca09a1529321bafdf1e367ee96a24ef8127c116ac615d9b9a2af40ac77d7` |
| Linux Clippy analysis | `69a7022f46bd34103bde8719a7ae28bab2940ef13de2289c4b987e09926507dd` |
| Rustdoc, broken intra-doc links denied | `95b1b42d72cc9255bbfb258a6cae3c52e40d6702f94d2717e4dba9f1438e69ab` |
| Rust API Guidelines documentation reference | `e252f90b3e48a0fc001c71ca9fb080b1a7df3c4813c3724234d17c71a7d4d322` |
| Historical source/link verification | `43c5e15308cec56ad69247163d7f2e73f5599ea74f345067c41d5668a7eaef4f` |
| Earlier structural documentation inventory | `ad68962eeb49768a6134985f10aff98582b39dee81c027da9205d61c30ecec00` |
| Updated structural documentation inventory | `9ab38ceba583617508db8df297cea0a3cc1fa5fb37708e1e647942271c129425` |

## One evidence projector for packet preparation and readback

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/5f5ba1341dbe39becdb682f34e5a28c6f68c2811)

Deterministic packet preparation and later readback now use one ordered
readiness projector. It counts supported outcomes and formats unsupported
reasons in one pass. The packet constructor collects each exact cited ID
when its semantic span is created, in the original active-claim order.
The previous construction traversed the full tree once per active claim
just to rediscover its citation. That repeated logical traversal is removed;
this is a source-complexity improvement, not a measured latency claim.
The stored semantic document, original body, citation order, hash and
atomic first-packet write contract are unchanged for valid inputs.

Two native tests verify the original citation-scan and packet-hash oracle,
including two attested facts and one inferred fact with the same readiness
report, and a fictional legacy store with an unreadable claim identity.
The latter returns an ordinary typed error before creating a packet or
advancing the job; the profile revision and Shortlisted state are preserved.
No approval or submission route was added.

Twenty-one paired actual loopback HTTP cases matched after normalizing
created identities and time. The optimized baseline is `8f62c620`; the
intervening four-file source change was documentation-only with exact
non-documentation lines verified. Four actual compiled browser trials per
executable (normal and lost first creation at both 1,280 and 412 pixels)
retained the original saved body, refused replacement and surfaced the
stale evidence after a fact correction. No native model or external site ran.

All 1,631 Linux workspace tests (332 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform-specific warnings. The dispatcher shape and all 245 server
addresses are unchanged.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `d8046c8d9f224521b5315a150ae720265beaee147a793923b18bfd5e37192581` |
| Previous optimized candidate | `df8603a9c8968c6a45657fce916cf1d687975b225442f62ddb2b69268f61467d` |
| JavaScript suite | `db425b37af9dcdccaeb9b1aa59dc8c851e6ebde4363944de27328c4da620c3e1` |
| Linux workspace suite | `8f5ccf86d590e1723ab878b3219871228c3a4337a426c15098fafd5635876874` |
| Linux Clippy analysis | `6baf0ad962444c21888a7d9901d1555b6dfefc39629cdd716d2b57bf3164a00d` |
| Compiled layout and zoom | `dbc40e278a45b7727c204304b1383e5b3c2307f0baf310d012fae1ca5a18d7b3` |
| Intervening documentation-only source equivalence | `04b9fe0a9d9772679805b4388bfb910ed124fbd03f30a758fb6fadfbfc2d12e9` |
| Compiled http before | `119fc2cdd5f73a641f90a3155cabd550533169bc0962c4d1befceb564053d706` |
| Compiled http after | `145722ffa28a94d2eded0201f62ff101edba487b07ef492039fdffa7e0950008` |
| Compiled browser before | `8d7cf9c1f166b04d306613f3653a79b0c487d5dd70fd3ccea4a91ae443a56966` |
| Compiled browser after | `c5bad15dca93aeb98228a26d10823a2b30e802a87fb3f745f492844fb50c8eb2` |

The preceding reviewed-history checkpoint `19ac4691` passed hosted
Windows coverage (1,754 tests, 468 ignored) and all five CI jobs,
including the final build/layout job and zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47548358281) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47548358223).

## One owner for live form answers and exact provenance

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/562e137d93cf1ac9baaed10fa069c8f9328f3d8d)

The two live form answer routes now share an owner with the field
eligibility, bounded evidence input, exact answer/history/letter provenance
and live page checks they use. All five moved helper bodies match the
previous source byte-for-byte. The form-fill and navigation callers use
that owner rather than an HTTP-dispatcher helper. Task scope, current
page/evidence revalidation, checkbox/text distinction and the 20 retained
text-draft cap are unchanged. All 245 server addresses remain, with the
dispatcher reduced from 1,850 to 1,756 lines and 252 to
242 branches.

Eighteen paired actual loopback HTTP method/scope/refusal cases matched.
The new native prepared-task route test verifies that a different field
cannot collect or consume the result, then a closed fictional review
returns a stale terminal failure and replays exactly on the original
scope. No model is invoked. The actual local wizard test also passed
before and after, including the exact current answer input and a changed
evidence digest after correcting a fact.

Fourteen controlled compiled browser trials per executable covered empty,
lost, mismatched and reloaded start replies, plus text, checkbox and
restored-receipt status replies at 1,280 and 412 pixels. All retained the
original receipt; no mismatched answer was offered and no field was
written automatically. The admission fixture also checked five overlapping
actual HTTP refusal cases. Browser replies are fictional, not native model
quality evidence. No external site was accessed.

All 1,632 Linux workspace tests (332 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform-specific warnings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `2b0575c07f9edf4c21c2ca0ac3ca9079d58214cd631daa6943e53378065e1a32` |
| Previous optimized candidate | `d8046c8d9f224521b5315a150ae720265beaee147a793923b18bfd5e37192581` |
| JavaScript suite | `0ee8dc8feec379b9b8760d2b475b88300b7385510b73955f2907215026bc50b6` |
| Linux workspace suite | `be6508a8e769e22a5b855e564b1fca9e5d84afaa6158fcc95970fd5a7ed4080c` |
| Linux Clippy analysis | `0e28c2edf4e04b9114349036e7a796be5a13d3ddbc057fddd80badf6e57d7792` |
| Compiled layout and zoom | `0dfb2de4336c2fc087a5efd9aeef4915b816392ec3e9864d125a46d65858f70e` |
| Native fictional wizard and input context before | `dd5233494fc9f28c3819e3ab0ad5944c015ff5db05202580f2a4a42adddc4caf` |
| Native fictional wizard and input context after | `8098e8490d70dd65b043c596df703a6ccaf2aeed353f5d76b5ad3a401f50cb2b` |
| Five exact helper-body matches | `a3f3ac74c79d8c263a70ebdbe1f48119522cd39ca849a77fb014cc32537ab499` |
| Compiled form-answer-owner before | `f91ec5ab4d3de45844cfc9aa505fd7e9735e42c2b2ec88554562bf2b86849e5e` |
| Compiled form-answer-owner after | `5a833fc1baaf20931ffbf4fd47af1bcb9903c35d860c5a8936cf05f151d50cde` |
| Compiled form-answer-owner-admission before | `cb21282901881b3902a71284b6841101c303c8c61bd0e6b087b6ee7ffe627a07` |
| Compiled form-answer-owner-admission after | `479dc8c57c707f2cee0d4b722cfa5c78cb17c3e2465569bb3e20e0bd02db6a8d` |
| Compiled form-answer-owner-cross-status before | `58fe8374d2873e09f50a8f902d7e94859168fd8aead84d5b842932cc5d64d8b0` |
| Compiled form-answer-owner-cross-status after | `50a184e77788787d8e43ffb629e93a625b97a9b13dbc6b279f2bee53e301b9b8` |

The preceding packet projection and function-contract checkpoint
`eef78768` passed hosted Windows coverage (1,756 tests, 468 ignored) and
all five CI jobs, including zero-warning Clippy and the build/layout job.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47550271832) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47550271860).

## One owner for existing-value snapshots

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/7ce9beaf422c7eee33eb2429d09c2ab03fa46ca8)

Selection, text and choice snapshot requests share one session/field/page
check with an explicit dispatch to their original native readers. The
existing digest stays bound to the same reviewed field and prefill ID.
No field is changed by these readbacks. The new native dispatch test covers
all 13 field kinds, including the file field that cannot use these readers.
The dispatcher decreased from 1,756 to 1,643 lines and
242 to 233 branches. All 245 addresses remain registered.

Twenty-one paired actual loopback method/refusal cases matched exactly.
The previous full existing-value replacement fixture requires a sealed
lesson save: an attempted Linux run refused unavailable storage before
reaching the value reader. Its Windows qualification remains intact and
its ignored-test description now names the prerequisite. A separate
read-only native fixture was added and first run against the old route
owner, then against the new one. Both passed the real local form's text,
select, checkbox, multi-select and radio readbacks and their original
reader/digest oracles, incompatible/manual/missing field refusal and
filled-session refusal. It neither fills a field nor submits anything.

Two controlled compiled browser trials per executable at 1,280 and 412
pixels matched: a cleared review stayed clear after a delayed response,
a late earlier field did not replace the current field, editing expired
approval and an explicit new review enabled it again. These controlled
replies do not qualify native model work; no fill, draft or attachment
request was sent by the fixture.

All 1,633 Linux workspace tests (333 ignored, including the new explicit
read-only fixture), 427 JavaScript tests and 358 compiled layout/zoom
checks passed. Linux Clippy retained the existing platform warnings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `b7f7ccb5333dbbb462a3320f0006522979f9602bfdee6a02538f56e1cac38ce9` |
| Previous optimized candidate | `2b0575c07f9edf4c21c2ca0ac3ca9079d58214cd631daa6943e53378065e1a32` |
| JavaScript suite | `f48b5b8ed28afcd40287bdfde028a4cc1da8834a427492cd3ecf9536943f8cda` |
| Linux workspace suite | `08e16acb09f2ca67ed468a15f299c9241d85ea519efb5d322d5340ecbb4e7663` |
| Linux Clippy analysis | `71fa2793ed938986b626ee1a3fb7a990b3b03b2d8be28420074f691db389cca2` |
| Compiled layout and zoom | `6b6ac01195bda2a6198e93c8c55a448d3a87fdf2f98fc1c36fbf605ef5c5002e` |
| Actual read-only fictional form before | `a50e460c411f8162a513d50906444eb24e156c14db98e819aea1324e9ca1d37b` |
| Actual read-only fictional form after | `63efdb1cd1f477b8b02c8005656ca5a8ea628333b9b90a1275fe0da4e647253a` |
| Initial full fixture unavailable sealed lesson on Linux | `9d10bd04b8319c955765f8c8bcfa65f31b98ed97c340aec3201942d9c698eeb6` |
| Remaining dispatcher arm inventory at preceding source | `d4eb7c40885b0c844f2e1eceb4fd3fd29d669a1c2427e282745a80679bb00976` |
| Compiled http before | `4cce650f65d537f87a0c3bc761c6b0cbcfb93e8012294ce6aec8b3dd9cce9026` |
| Compiled http after | `7492fb6d160cb4a4d7fcf8ed32152d190d1c70d505900409aa78b05725b5d5cc` |
| Compiled browser before | `db73a6cec34635a4cad10eed29af2ee0adfad6908512615ec3f85164eb9e6b3f` |
| Compiled browser after | `e3285ca01068af05426093ce46e08ce1bb082f40b436a18cde9755745456c9a6` |

## One owner for the reviewed-fill request

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/e1728739c26387e5235aa79c8c12e0f6327bec6e)

The existing explicitly reviewed fill request now belongs to its own HTTP
owner. Its confirmation requirements, field scope, partial outcomes,
attempt evidence and session restoration remain in their original order.
The token comparison found two redundant reference borrows removed, an
explicit final success return and formatting-only punctuation/block
changes. No action admission or outcome policy changed. The dispatcher
fell from 1,643 to 1,135 lines and from 233 to
164 branches. All 245 addresses remain registered.

Eleven paired actual HTTP method/refusal cases matched exactly. Four
controlled browser cases per executable at desktop and narrow widths
also matched: the reviewed request body was identical, a successful
reply with non-read network observation paused visual review, and a
known-no-fields refusal required an explicit retry. Controlled replies
made no field writes or model requests. Two separate real local fictional
native fixtures per build passed: historical answer provenance through
reviewed fill and archive, and phone-country hold preserving other fields
for retry. No external employer interaction or submission occurred.

All 1,633 Linux workspace tests (333 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform warnings without new lint findings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `00f59dbf128be4e8f00beed190fa1a9cb58e9f2196b262a3d5740291d2422be8` |
| Previous optimized candidate | `b7f7ccb5333dbbb462a3320f0006522979f9602bfdee6a02538f56e1cac38ce9` |
| JavaScript suite | `6b939ff604426d3b20a7aad5d2df2cc6adc1502111105be8f92e122c36c4ddc2` |
| Linux workspace suite | `d62e23e7e1becdaa696e7978f5ae2965fdb9360eae5420ff618f52763449e4ee` |
| Linux Clippy analysis | `2b811c699533ede5053a67bc3e93884a427f08f34440bb4f3e8b0aca4dcabfaa` |
| Compiled layout and zoom | `b6697f77136e32290fb4ff6a5f3eb8fb6f0f90d8d59c39d1cbc9a3ac5dab46b9` |
| Token-level moved body review | `184cacdf3ea84272dfbbb98bb2afd15968a1b6ae110af6f93b0992fbb6afc6cf` |
| Compiled http before | `62c709d24d6bc37bc9e0605024737a1c75f3c58194fc7bdfd6c092ee4d3614b8` |
| Compiled http after | `a2e9f6a6fb986e1a3578b79e8f0109b24ca6a135f940281727693f064d4751ed` |
| Compiled browser before | `72a1c0e38a75cae0006efbd422160afb54998657fcbb62b1113c86029202860a` |
| Compiled browser after | `44a6d681d5b630fec9c0a8af606d5e64ef8bd648bebc9964cd4f7de4f142b6c8` |
| Actual fictional history before | `5157759a93cfd1b3f3e9ca66580506cb6a892fe63191f8d14b92db5b03bcdf55` |
| Actual fictional history after | `35f472d7752a16cc8230102cce7c74acf0d467d6bbe509b8be014428393fa6db` |
| Actual fictional phone before | `ccb6f1a5d760dbc364dddd456ad67e0a147b3dec1d338dd5193e247a9c974c11` |
| Actual fictional phone after | `341c10b063152416eb97dec2e991c966473a5ffa723eb9bf64b3c62a960b5d19` |

The preceding live-answer owner checkpoint `e75c15b6` passed hosted
Windows coverage (1,757 tests, 468 ignored) and all five CI jobs,
including zero-warning Clippy and the build/layout job.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47552134536) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47552134517).

## One owner for the reviewed attachment request

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/e0a54128bd532b317af5749888ec2dd9e67d4337)

The existing reviewed attachment request now has its own HTTP owner. The
same named saved document, current review, destination, selected attachment
identity, attempt record, network observation and file readback checks are
retained in their original order. A token-level source comparison found
only the explicit final success return and formatting-only punctuation or
block changes. The first compilation found a missing trait import for the
original native inspect call; restoring that import fixed compilation.
No action policy or route was added. The dispatcher fell from 1,135 to
732 lines and from 164 to 113 branches.
All 245 addresses remain registered.

Twelve paired actual HTTP method and refusal cases matched exactly. Four
controlled compiled browser cases per executable at 1,280 and 412 pixels
also matched: attachment filename, distinct review identity and explicit
acknowledgement stayed bound to the selected document, a failed request
required a fresh explicit selection/acknowledgement, and historical or
incomplete evidence remained visible. The controlled replies performed no
file attachment, external interaction or native model work.

Two existing actual fictional loopback attachment route fixtures passed
before and after. One confirmed the selected-file readback and observed
local non-read request; the other confirmed that an attachment failure
retained the observed local request and manual-review outcome. Both use
only fictional local inputs and no application submission. They do not
qualify the separate sealed-document/installed Windows journey.

All 1,633 Linux workspace tests (333 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform warnings without new lint findings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `23564243b5ab79d0603259a21e4b8b6b731f21ac8f60ef70f2ed86ca97b3c883` |
| Previous optimized candidate | `00f59dbf128be4e8f00beed190fa1a9cb58e9f2196b262a3d5740291d2422be8` |
| JavaScript suite | `21e35f18263d834fafedac6968c06f74c1d2bda4d1293517e097b86cf3be1c9f` |
| Linux workspace suite | `39772d9f3702ea8c58ce3f9b9a2a9877216df9c8881bc6b23de8e0af29e804f1` |
| Linux Clippy analysis | `a159f798894f64855a7f804d558210f1f958cbee0d418c92d86bc7465f21e78c` |
| Compiled layout and zoom | `5214fa738ebbda4d6c6edb5e50e27e01d9703dc08d06bf6390682f8756f8ad3c` |
| Token-level moved body review | `91b3e2767ff5beaadd959f758c7ce8fa2db0555a264c6746ead3df8803058186` |
| Initial missing native driver trait import | `09f250910be63fcfe8a719bced01b5043f3326a531f5335f4d5adce5d0194586` |
| Compiled http before | `4a06604b61f439f91346a83e5f9686e83e1515e8c081d404a2461929325c4fb5` |
| Compiled http after | `1bdb9f60e0901aa296142d39580c3d6a77ccc1eaeaab42a83afdb4aa7ced4eed` |
| Compiled browser before | `419ccbc755dd9463aa1d1892f184dcc099348c1f0f443ec00d50825816ad804f` |
| Compiled browser after | `f0dba6457da3e9edcc5946ef2750f20b441c59a0731d8108314c2b53f4f6b435` |
| Actual fictional observed before | `9249b6a9b17b2437083edcf208a46c36b2a22c47297531c2787ae4d8b579398a` |
| Actual fictional observed after | `11ce32f1583628db5b4ce928c489b72907c9f842d444a383f65067f1db8d84a2` |
| Actual fictional failed before | `6e288e4b612293c6aedd43d689b83d20f61e3d13663174c745bcb24aef0740c0` |
| Actual fictional failed after | `858da2cf1c3b80efa89e2680fdb8a81bd5b65ff87ed1d8642aed215105b67c66` |

## Visual focus, recapture and link-ranking owners

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/1ee7af2c054de062150fa68aaea707703cf2e4e1)

The completed-field visual-focus request joins the existing visual review
owner. Recapture pending, start and status share a separate route owner,
including one settlement function used both by HTTP collection and the
background reconciliation loop. Link ranking start/status share their
own advisory owner. The recapture settlement body is byte-identical to
its original body. Four other moved bodies had the original JSON reply
adapted to the owner response and only formatting or a redundant borrow
changed. The first compilation identified six missing recapture module
imports; they were restored, and the now test-only root state import was
scoped accordingly. No new focus, action, navigation or model path was
added. The dispatcher fell from 732 to 457 lines and
from 113 to 83 branches. All 245 addresses remain registered.

Nineteen actual visual-focus/recapture method and refusal cases matched,
along with five actual link-ranking method/scope cases. Four controlled
recapture cases and twelve controlled link-ranking cases per executable
at desktop and narrow widths preserved recovery and exact task scope.
For the link trials the independently generated admission ID was
normalized per trial after checking its format, identity and reuse;
all other recorded values matched. No link was opened or model started.
The actual local fictional focus and recapture fixtures also passed
before and after, including completed-field-only admission, field-value
retention, stable/changed capture status and record context. One initial
candidate recapture conservatively refused an image change on its
expected-stable fixture; two isolated retries passed. The failure is
retained and the image-equality check was not changed.

All 1,633 Linux workspace tests (333 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. Linux Clippy retained existing
platform warnings without new lint findings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `9a595c581aa863814da32e79e6427baf46350cc783f0604fb67ffac3163d6616` |
| Previous optimized candidate | `23564243b5ab79d0603259a21e4b8b6b731f21ac8f60ef70f2ed86ca97b3c883` |
| JavaScript suite | `2b4d9e47311bcac6c57e96b682e776729dbfaae7a9f74c828063f7b9a7b89e81` |
| Linux workspace suite | `e76735b8e70884ab258fa4279e13f78fc5023527485889fdc3c0d3920414cfa1` |
| Linux Clippy analysis | `dab45f4cceee102b84f190234fde0e09531e0c4c2867bcb6788039246d474322` |
| Compiled layout and zoom | `df81bd18656eedcd9a67f31ee14930cd5190a1ea0243ba99df11acc28978d49d` |
| Token-level moved body review | `4b3ae87d435fa4132e64e99655763d4c677ff1e5b7028d215fb6453646ec7a5f` |
| Initial missing recapture module imports | `c205e8553e90b212dccd768a15dba3f1a5bb45f1ddfabd26fd60a77a069fc6b8` |
| form-visual-recapture-owner before | `8f68bf54dc980329ef0587304b1211c13021e866f80da5a1345cb8f996e5ccf2` |
| form-visual-recapture-owner after | `4a9c08333271ee90694c44bb1bce495293b19ba95b745c8b4abbb8fd4d80eb54` |
| form-recapture-owner before | `14aa3a06789b2773fd866edc3e07a03cd3a135b250cfc4ef79e9e5ffa707efa9` |
| form-recapture-owner after | `946362e18e1b0d7d34817954cdddec0ac57fe8ab3ba11ca39587397e710fdb0b` |
| form-link-rank-owner before | `a6745fee2d6a96384bde7d41bf3b6c15781293080df81789a271cd51f2060996` |
| form-link-rank-owner after | `dca7bde3968b89108cfad519175748ad6854d322fc769b0d8652136dadcbd001` |
| Actual fictional focus before | `dc80a15d7b356253c0a280b8e81f077b3c72ec6c7ab8204f089f9ca08972f4db` |
| Actual fictional focus after | `666b6c69254a9a5e5100bd00524dd80aa1dac65dfe9fd6009fead902749b2aa2` |
| Actual fictional recapture before | `1bf6582377e3d1d0a3149a01ebcca646f9b7eec85f76bc6c6ce260805d70923a` |
| Actual fictional recapture after | `f4076a238099e617feaf51a840fa7eaff30e2b7768756a0fb4ecf35cf7e634f6` |
| Initial conservative recapture image drift | `cce082dbaf63aaa88130f9cda256e469ee56e37752e7a48eac50400dc544d1d2` |
| Idle recapture retry 1 | `3dbbeb7e3d02173d20afafbb9401699f13aae412f265a07d38ae7987bec0a4ad` |
| Idle recapture retry 2 | `f4076a238099e617feaf51a840fa7eaff30e2b7768756a0fb4ecf35cf7e634f6` |

The preceding existing-value snapshot checkpoint `d176b7f1` passed
hosted Windows coverage (1,758 tests, 469 ignored) and all five CI
jobs, including zero-warning Clippy and the build/layout job.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47554023384) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47554023335).

## Adaptive first-match claim validation

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/63c557e4e375de7c03e2187563bd86d1b8e005eb)

The packet readiness validator previously scanned the active claims for each
citation, including on later packet readback. It now performs the exact
first-match scans until their cumulative comparisons cover one claim slice's
worth of work. A subsequent citation then builds one borrowed index. The
index preserves the first supplied duplicate identity, using the documented
non-replacing insertion semantics of [Rust Entry::or_insert](https://doc.rust-lang.org/std/collections/hash_map/enum.Entry.html#method.or_insert)
and the standard [HashMap](https://doc.rust-lang.org/std/collections/struct.HashMap.html).
Neither the map nor its iteration order determines output order: the existing
span traversal and citation order still do. No citation means no index;
no additional claim text is copied into it. The scan/index transition and
first duplicate ordering are covered by two new native tests.

**CPU microbenchmark, not workflow latency.** A private optimized Rust
harness called the original and proposed functions on the same synthetic
immutable claim/document inputs and checked their complete ordered debug
outcomes for equality. Five alternating-order batches per case used the
listed repeats and median elapsed time per validation call. Both functions
used the same toolchain and underlying domain/tree types. On an otherwise
idle cloud host, the adaptive candidate measured:

| Claims | Spans | Citations/span | Repeats/batch | Original ns | Adaptive ns | Original/adaptive |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10 | 10 | 1 | 20,000 | 1,003 | 1,241 | 0.809 |
| 100 | 100 | 2 | 2,000 | 50,953 | 18,129 | 2.811 |
| 1,000 | 500 | 3 | 100 | 2,833,543 | 106,431 | 26.623 |
| 5,000 | 2,000 | 3 | 10 | 55,024,683 | 659,582 | 83.424 |
| 5,000 | 2,000 | 0 | 100 | 405,090 | 345,275 | 1.173 |
| 5,000 | 1 | 1 | 1,000 | 75 | 78 | 0.951 |

The small 10-claim case added about 0.24 microseconds; larger repeated
scans benefited substantially, while sparse single-first-match input stayed
close to baseline. The initial eager alternative was rejected: the same
5,000-claim single-first-match case took about 107 microseconds instead of
72 nanoseconds, and no-citation input also regressed. The adaptive result
is not a full-packet performance claim; real readiness also reads storage,
converts claims and traverses the document. No native model was used.

Twenty-one paired actual packet HTTP creation/read/correction and refusal
cases matched after only the established generated-identity and clock
normalization. Four actual compiled browser trials per build preserved
first creation, lost-reply recovery and the exact original packet body
following a fact correction. No native model started. All 1,635 Linux
workspace tests (333 ignored), 427 JavaScript tests and 358 compiled layout
and zoom checks passed. Materials Clippy including tests was clean; app
Clippy retained the existing platform warnings.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `818457a3f5fbfe0518311a3089b9a69f683a08798976e1c57a6fb2446838fa8a` |
| Previous optimized candidate | `9a595c581aa863814da32e79e6427baf46350cc783f0604fb67ffac3163d6616` |
| JavaScript suite | `26d20a55ce161639f91774f580211071b8ae031f237673de40862d1fdec70b21` |
| Linux workspace suite | `0c276a18ccbf98491385beb26f67b776d5a6b0bf32be25804463251d0a239a0f` |
| Linux Clippy analysis | `17383e2c84d45bbd53e6ea94eb3619d154cf61db4ce4e8c605466b98bcd7b860` |
| Compiled layout and zoom | `e60ea053524af03a5aba4e429bb266d45ad6192e36a27460df70f372eaf3a7ef` |
| Materials crate Clippy including tests | `cecf423935f455f868f382d46c04a40515523585b8bf4e0b29fbf010cba55744` |
| Rejected eager-index idle microbenchmark | `fa64a2318bf22845881165651c47ee6d818fe97846385c7456b63c6124c1a527` |
| Adaptive-index idle microbenchmark | `c39a2c6fb366454edf63726e3dbd232c2e1b310b3e9582ef33f57c8d195cf7dc` |
| Private matched-source microbenchmark harness | `406629d63ac3e914c7d5dd14f92bb9a56aa5151bccef7a5a81a53c57692b8d3d` |
| Exact original validation source | `0b8b1f8142758f778c08e868436f19765d95324935545d06f9dec4333312a31e` |
| Adaptive validation source measured before comment additions | `bfee39fddd3c2be874055902c419e3957d22dceae7ef8ec4ea69384425507a53` |
| Private optimized microbenchmark executable | `57e98a85d0e93fe241309a1c3839a77b2bff0b01a44473cf5db92d53f434795f` |
| Direct source fixture tests | `0111e23cbd570ef7d1079445526f5fec2163fcf35b2a47433b04e6f9d5010563` |
| Rust Entry API capture | `8f03348806e1580bf327022df5388c6b0b635603d1a9ef4898f42e2eac171839` |
| Rust HashMap API capture | `c7d9e420cd5d7c29cb80bb70dc9f2698548f76aa8da565d154988b2d6c3dc503` |
| Compiled http before | `936f7cc3850df90b7eb74c6685c77c4f8a89f4e7a5a1383c46cf8c3efaf97a88` |
| Compiled http after | `3cbfb2281a8a9671cced7974c81071d313d81a10fefe222c7b8182387970e12f` |
| Compiled browser before | `307516478dcd7065e26582fa70e823a5f72ae4a299b2106e5f969c5c2bf7399a` |
| Compiled browser after | `8f3b406c48ebb9df86adde686be0a3772ef5a907f205850dcc53dc98a135a001` |

## Domain, materials and inference function contracts

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/eddc9e2299496bbf73f6a92927ac30ca607ff056)

Ninety-seven targeted documentation edits across eleven source files describe the
actual input, return or mutation contract and relevant errors. Domain
contracts distinguish syntax and structural checks from verified evidence;
materials contracts describe character units, claim citation identity,
answer reuse and validation-only limitations. Inference contracts distinguish
counted admission from actual host reservations, retained exact advice from
fresh inference, stub success from native qualification, and parsed tool
proposals from authorization or execution. Captured-frame contracts
distinguish observed image/identity from current verification and describe
existing recorded scope ownership and errors without enabling new actions. Existing code and comments not
in scope were preserved; the exact non-comment lines of all eleven files match.
The standard [Rust API documentation guidelines](https://rust-lang.github.io/api-guidelines/documentation.html)
provide the convention for failures and caller contracts.

The structural inventory now counts 1,035 documented of
1,925 visible Rust function items, from 956. All
visible items in the three scoped crates and the captured-frame module have documentation under this
presence-only measure; 890 remain across other
crates and the app. Result-returning documented items increased from
748 to 771; explicit
Errors headings increased from 316 to
348. Presence does not prove semantic
completeness. Macro-generated public contracts were reviewed in source.

Strict Rustdoc (broken intra-doc links denied) generated the four crates;
Clippy for all four crates and their test targets was clean.
Windows-only recorded function bodies were not newly exercised by this comment-only change. All 1,635
Linux workspace tests (333 ignored) passed. No native model, external
provider, UI or runtime behavior was changed or qualified by comments.

| Evidence | SHA-256 |
| --- | --- |
| Exact non-comment source equivalence | `10f968070915a9045bedf0f025da2296577f078ebd1b4deaecebb5ee66241014` |
| Visible function inventory before | `bbb4578557ad0681669ebcf9d02e0c470c3f41cebbcfbd0e96a29fdf52c229ec` |
| Visible function inventory after | `8fc31a34fa2db53c15cfde20a058719e2d1ae9596f706a426001783451d4abb5` |
| Linux workspace suite | `664a0a8a57b5f4ee324eecd584caf6e43be834282367847b2bbebb2bd5e4f9fe` |
| Strict Rustdoc | `3daf61b965e646e7863f75e49b83d49c70ecd79237317ad38a0b8a76821db16a` |
| Clippy for all three crates/tests | `c44ffff45de1f6897c379a2ff0dd024490b43fd6cb356d3b55c33dc420e794d5` |
| Browser crate Clippy and test targets | `41d91d62de814c6b4153af371e49b90dcc18a9902115ee6982e87ba656afe52d` |
| Rust API guidelines reference | `e252f90b3e48a0fc001c71ca9fb080b1a7df3c4813c3724234d17c71a7d4d322` |

The preceding reviewed-fill and attachment checkpoint `c6683ccc` passed
hosted Windows coverage (1,758 tests, 469 ignored) and all five CI jobs,
including zero-warning Clippy and the build/layout job.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47555774583) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47555774566).

## Typed static form-tree inventory

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/4e5513cc60f96c2cd616dbc8d8855c7458a3f9e1)

The largest native inspection method (`read_form_document`, 1,808 lines)
previously interleaved initial structural collection and subsequent native
checks in one function. Its 595-line read-only static DOM walk now returns
one typed inventory of controls, label/reference candidates, frames,
section context and unresolved observations. The caller retains the
original live visibility/identity checks and final form mapping: the
remaining 1,167-line live phase is byte-identical. The original static walk has no CDP call; its token comparison changes only
formatting punctuation or single-expression blocks. The inspection method
is now 1,208 lines with 160 branches, versus 234 before.
No control admission or manual-review rule was removed.

The current [Chrome DevTools DOM protocol reference](https://chromedevtools.github.io/devtools-protocol/tot/DOM/)
describes document-tree retrieval separately from later native geometry
and identity operations. The [W3C Accessible Name and Description
Computation 1.2 working draft, 4 November 2026](https://www.w3.org/TR/2026/WD-accname-1.2-20261104/)
also distinguishes reference-associated naming and hidden content; this
supports keeping a static label candidate distinct from a verified live
field observation. Neither reference is a conformance claim for the
existing browser or proof of complete native accessibility mapping. The
first captures lacked the expected markers; the pinned and settled
retries passed and all original captures remain retained privately.

Eighteen explicit actual local read-only native fixture tests passed
before and after (required controls, labels, sections, repeated/radio
questions, hidden label parts, bounded large inventories and custom
widget review). A separate native oracle compared the complete ordered
schema, walls, independent-entry barriers, reinspection schema/walls and
scope-equality observation across 17 fictional forms, 67 fields and nine
walls; all matched exactly without normalizing any field. No field or
external site was modified. The new pure scanner test exercises static
order, required hidden field, label, step and custom observation without
starting a browser.

All 1,636 Linux workspace tests (333 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed; browser Clippy including tests
was clean, and app analysis retained existing platform warnings. This
is not native model or installed Windows qualification.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `2eac9b16209fbce507d3b582b08c42889bc44d3392c4453e490da2bb4d2d987f` |
| Prior function-equivalent optimized build | `818457a3f5fbfe0518311a3089b9a69f683a08798976e1c57a6fb2446838fa8a` |
| Linux workspace suite | `2cdf63f9fb407e4450b2d81da66c495428d803f793c519b551147061739ca280` |
| Browser crate Clippy/test targets | `bdf75a10d5db2d8fcd01323bce686e76e3492ca8df0a902a1aab559e1a4435ef` |
| App Clippy/test targets | `f35d184db3540442459d71b3ff29ee7dff9ab810611379b07590e8061f8abc72` |
| JavaScript suite | `ae35c3822315f77fa6e4cadea84947a9c0f81b0cf075574dd8a0edbf0c248156` |
| Compiled layout and zoom | `94a81502634d8c88075b3251b8b53045418242c4cf525ef9a2e0d498a7b3d7fb` |
| Token-level static walk and exact remaining live phase comparison | `95486aa774983f85442eb712ac28bfc1371491dd1b726f143dc072a1b5f46133` |
| Actual local read-only fixtures before | `8a6e5c41068ddfb7ec74e59902600a64e5dc6469da162a3e5869031d502726bd` |
| Actual local read-only fixtures after | `88080f43386b0f7db9736cbde2a93ec514b0596d215be7bdbb4f3737d6ccf316` |
| Explicit fixture test names | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| Actual ordered schema/walls oracle before | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Actual ordered schema/walls oracle after | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Matched-source read-only native oracle | `6b0a08b8803da5e0a981af981b6c9aa46211b6168cf64d42bd56d61e56e28d2f` |
| Baseline native oracle executable | `12e06f755e817a1b1956198124191632876b848135bd9396e33c008fc36700f6` |
| Candidate native oracle executable | `05912067a6dc1970d0056a04b1253e651ca8647fd9f38862dc6daa03dae051e1` |
| Exact oracle fixture names | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| W3C November 2026 pinned draft capture | `fb2e54df0873f6f92411bf655f7ffdb5e590b7f50e1d82c0ebacda71dea7c866` |
| Chrome DOM protocol settled capture | `7931d72e80046cefaa73e1d9d6c1353bb2a83b55de114c7bcb8b2184e0e51b03` |
| Initial rejected marker capture | `918f16fb966e7227eb21bb256d161c5cfff68f59507af993a979677cd41dd4f3` |
| Initial rejected unsettled capture | `74540fcae08b1e669faa30abf2d56c918d2119c16f1c7b33e1a70d4b96e26b66` |

The preceding advisory-route and adaptive-claim checkpoint `37a02806`
passed hosted Windows coverage (1,760 tests, 469 ignored) and all five
CI jobs, including zero-warning Clippy and the build/layout job.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47557716104) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47557716124).

## Remaining direct HTTP route owners

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/76068e4e91a8c6c1356f320df2c0ca5c6ef1e262)

The remaining 28 direct operations in the central request match now have
four owners: Gmail connection/mailbox/test status (12), page-copy and
saved source question/detail operations (9), reviewed unsent email and
handoff reconciliation (5), and read-only custom-choice/radio inventory
(2). The entire original gateway and preceding Windows worker dispatch,
as well as the rest of the root module, are byte-identical apart from
module declarations. The original 248-line tail becomes 13 lines; the
central dispatcher spans 222 lines and 51 branches,
down from 457 lines and 83 branches at the previous checkpoint.
The original request method/admission, existing operation owners and
response formats remain in place. Source-copy admission consumes the
decoded JSON once, without cloning. The initial type check caught an
owned-versus-borrowed JSON mismatch; moving the source owner to the
last dispatch position corrected it without cloning or changing the parser.
The current [Rust Book ownership chapter](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html#variables-and-data-interacting-with-move)
distinguishes moving an allocated value from cloning its data. This
supports the existing consuming deserialization contract, not a
measured route latency claim. The first research invocation and marker
check failed; the corrected capture passed and all records remain private.

All 83 actual loopback method, refusal and disconnected-state cases
matched the original executable exactly, with 28 distinct addresses.
A new local native test passes before and after on the same two
fictional pages: a paged custom choice list (45 observed options,
incomplete) and a required custom radio inventory. Each API projection
matches the native inventory and exact snapshot digest, rejects a stale
session, and records no typing, clicks or submission. Existing positive
saved-question and unsent historical email draft regressions also pass.
No live provider, credential, external employer or inference test was
run, and no email was sent. The Windows-specific worker paths are not
qualified by the Linux comparison.

All 1,636 workspace tests (334 ignored), 427 JavaScript tests and
358 compiled layout/zoom checks passed. App Clippy completed with the
existing platform-dependent warnings and no Clippy diagnostic.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `6fbce7048fa762e202b729122acc42ca23196ebfdc11588ca1079d2fb770e3be` |
| Prior optimized baseline | `2eac9b16209fbce507d3b582b08c42889bc44d3392c4453e490da2bb4d2d987f` |
| Direct owner/unchanged gateway source review | `bc2017cf53b00682f87057e477d19f7937b9ff74b3f254df2180fc9329f071b2` |
| Actual loopback baseline | `ddd6fde71688434aa8907bc75fcf5b4f3be489c2af1d47633a35fd3298efdc58` |
| Actual loopback candidate | `f0339962ddfc4af9e757c3f15ddc03556a340d52a200faf6c2ed915565f914dd` |
| Exact loopback case driver | `17fa3ee2437588321e87609ddd23e965937240cd3a16698b622f585810e917aa` |
| Actual native local baseline | `f5bd42dc024962260b3270ed34e242f6decc20b56e80956a7d67910dec7890e0` |
| Actual native local candidate | `eac390ce4163af7673ee031191810ce5dca1bcd504f0839851ae6a2651e092e8` |
| Linux workspace suite | `fc46ff1aa18312a4fde7c7400ee0ba8b2781aba196f6db80f3a2e3564d78c952` |
| Initial ownership mismatch, corrected | `74d3ba60e48b43e5e22d3e2c61672b9153df093662eb72d0bf3f571271039433` |
| App Clippy, including tests | `78591f6fafb66644b5df4d264263b9b1d39799efdcf2555960043097931a8c61` |
| JavaScript suite | `d5c0a963d097df85f0615865a1313b933f0d6824dc0888aa0ba96dee5a0aeb04` |
| Compiled layout and zoom | `187befc3840ad2f8dec6ca1e3ab914caffeb95a9e79a2487f6c2a454edf721f7` |
| Rust Book ownership/move reference | `791ca420f800b3ba8d93af28c9f337fc79aa14f0c35cac60244c1d1ecab009e6` |
| Initial marker-mismatch capture | `40449c91e3d45b13769ad7641d507b74855b51ec3902b80b311e4e82f63c28df` |
| Initial research CLI invocation failure | `f9936f458dd79efb27be5a34a32818d2cd0b6cd1d98c1433186ae30645b07e95` |

The preceding domain/materials/inference contract checkpoint `a2ddde7f`
passed hosted Windows coverage (1,760 tests, 469 ignored; 28 result rows)
and all five CI jobs. The separate CI build job reported 1,763 passed and
469 ignored across 45 result rows, with zero-warning Clippy. These are
separate runs on that exact checkpoint, not qualification of the
subsequent route/native source.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47559466283) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47559466359).

## Small libraries and persisted evidence function contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/da1dd64fd6b7bdecac94ef63889b23ecf733ddfb)

This documentation-only pass makes 140 edits in 42 Rust source files,
adding reviewed descriptions to 131 previously undocumented visible
function items. All exact non-comment lines match. The nine completed
scopes are search, connectors, research, applications, policy, sealed
storage, network, smart_job_core and lifecycle. The earlier core and
lifecycle crates describe their actual behavior without adding a second
active ranking or workflow authority. Search descriptions distinguish
literal criteria from semantic inference; public evidence describes
what is parsed rather than what is verified; the research gate's
declared-candidate-data refusal is explicit.

The workspace/store contracts cover source-run admission, persisted
operation keys and generation bindings, cleanup receipts, listing URL
and timestamp restrictions, Greenhouse posting and request provenance,
bounded discovery checkpoint storage, ranking, reviewed email history,
selection and journal projections, and experience revisions. A stored
receipt describes state; it does not establish external delivery,
worker termination or live listing availability. Descriptions include
input identity, return and mutation meaning, and relevant refusal or
failure cases rather than generic boilerplate. The current [Rust API
Guidelines](https://rust-lang.github.io/api-guidelines/documentation.html)
remain the reference.

The structural inventory now counts 1,172 documented of
1,931 visible Rust function items, versus 1,041;
759 remain, mainly in browser, workspace,
persistence and web app. Documented Result items increased from
775 to 846, and
explicit Errors headings from 352 to
428. This measures documentation presence,
not semantic completeness or private-helper coverage.

Strict Rustdoc with broken intra-doc links denied generated all eleven
affected crates; Clippy including test targets was clean. The full
Linux CPU suite passed 1,636 tests (334 ignored). No UI, native model,
live provider or Windows-only runtime qualification is inferred from
this comment-only pass.

| Evidence | SHA-256 |
| --- | --- |
| Exact non-comment source equivalence | `437b32812a0cb79ff995a2e22b15da0845f222bb428b9ae8a1bad923cdb564f5` |
| Visible function inventory before | `c1ec4e200c7432af8288c4fd5d72d821eb0f589f4f05f7375b5eacb831585979` |
| Visible function inventory after | `468132a04ff599be70667ca548e711506fe6464001d5bad7c71577d7b4e1eb8f` |
| Linux workspace suite | `821163df2358a362d40ac6d2f77b3cf08860a1d46392fed31166f4f9d0d2a7f7` |
| Strict Rustdoc | `bb26f0c5fd6b4c632bdf5a2f683c64188c676cc334bd0491c67673b96999637b` |
| Clippy for all affected crates/tests | `60fd028a7fb733ccc454b608a0ae2cb42c80ee1382c2e11ab9c7f30ac44b338f` |
| Rust API guidelines reference | `e252f90b3e48a0fc001c71ca9fb080b1a7df3c4813c3724234d17c71a7d4d322` |

The preceding static form-tree inventory checkpoint `90fdc2aa` passed
hosted Windows coverage (1,761 tests, 469 ignored across 28 result rows)
and all five CI jobs. The separate CI build job passed 1,764 tests,
469 ignored across 45 result rows, with zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47561134015) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47561134001).
Subsequent source remains separately qualified.

## Typed rendered form inventory

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/3b7f6cc065ce876d46effc181fe0cf2d77fae82b)

The static tree inventory now flows through a separate native rendered
verification owner. Its 353-line phase includes bounded navigation
reference resolution, control eligibility/visibility and selector
observations, required-hidden and custom-control reviews, shadow/frame
barriers and next-step evidence. It returns 22 retained inventory fields.
The moved phase is byte-identical; the original one-second call timeout,
eight-second visibility budget and restoration before propagating errors
are unchanged. The subsequent 846-line final field mapping is also
byte-identical. The remaining read_form_document method is
879 lines with 108 branches, from 1,208
and 160. No new action or relaxed manual-review rule was introduced.

The earlier primary [Chrome DOM protocol](https://chromedevtools.github.io/devtools-protocol/tot/DOM/)
and [W3C Accessible Name and Description Computation 1.2 working draft,
4 November 2026](https://www.w3.org/TR/2026/WD-accname-1.2-20261104/)
captures remain relevant to the distinction between static names and
rendered identity. This remains an implementation ownership change,
not a conformance or performance claim.

Eighteen matched actual native read-only tests passed before and after.
The full oracle across 17 fictional forms (67 fields, nine walls)
matched every ordered schema field, wall, independent entry barrier and
reinspection/scope observation without normalizing values. The exact
baseline also matched the previous completed static scanner oracle.
No external page or control value was modified.

All 1,636 workspace tests (334 ignored), 427 JavaScript tests and 358
compiled layout/zoom checks passed; browser Clippy including test
targets was clean and app Clippy retained only existing platform
warnings. No native model or installed Windows qualification is
inferred from the Linux comparison.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `ae07652a5ddf5f713b86afd69017257f9b34257ce5f137e272f8e8cc6045a710` |
| Linux workspace suite | `22e9421b33e034a3e8e7100d52d75f9186763136d17c66ff090998dda9242555` |
| Browser Clippy and test targets | `259fb27524514e1e9bfac00dc9952e9b930d9113dda264dc5df058e30ed7bf19` |
| App Clippy and test targets | `5019afd837b1eaf59feaa4fa645543eefb4d8367e2eade28d89597a90244a116` |
| JavaScript suite | `e4e25d02d66618d72bd4f957214dea153de7dcd0637a7e1a5df30fbd5ee24168` |
| Compiled layout and zoom | `5a9e67c2fbb9a95a956c6248e17a2ba88320013719adddd3c17671ab91c50d9b` |
| Exact moved and retained phase source comparison | `2691803eaed0f1ec4d39f4bb9bb3de7b80e06fd05f8d3b8688f46b9932edaf6f` |
| Actual local read-only fixtures before | `0a44e5d1082622e58ecafbc5bdcebe8a3707c7cba536782fa92d3af658ae0c52` |
| Actual local read-only fixtures after | `ea174def798935ecc4002c4804a00a96200a2bce31aa3d391a2cba6e80096675` |
| Explicit native fixture test names | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| Actual ordered schema/walls oracle before | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Actual ordered schema/walls oracle after | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Read-only native oracle source | `6b0a08b8803da5e0a981af981b6c9aa46211b6168cf64d42bd56d61e56e28d2f` |
| Baseline oracle executable | `009a0437a97422861b2085c78417167252aa6d4577ed87179128c71c7eb955d8` |
| Candidate oracle executable | `2fd90c62a1d4e3059975d955f523148e8408d838495cce37d084b249dd002f7e` |
| Exact oracle fixture names | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Retained W3C November 2026 draft capture | `fb2e54df0873f6f92411bf655f7ffdb5e590b7f50e1d82c0ebacda71dea7c866` |
| Retained Chrome DOM protocol capture | `7931d72e80046cefaa73e1d9d6c1353bb2a83b55de114c7bcb8b2184e0e51b03` |

The preceding direct-route and small-library contract checkpoint
`760634c5` passed hosted Windows coverage (1,761 tests, 470 ignored,
28 result rows) and all five CI jobs. The separate CI build job passed
1,764 tests, 470 ignored across 45 result rows, with zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47562909521) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47562909549).
This records the exact earlier source, not the subsequent native changes.

## Native field reference and selector context

5 December 2026 · R06, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/507d824cbdfab7d6f3021bdda3e18c91b07ecde7)

Three pure helpers now own bounded label/group reference selection,
validation-message reference selection and selector/radio-owner context.
They preserve the first 160 name references in the original priority
order, the separate 32 invalid-field error-reference limit, and distinct
native radio scopes even where structural selectors overlap. The
98 moved lines match after the slice-iteration and formatting
adjustment. The original radio key closure, timer starts and subsequent
707-line field mapping remain byte-identical where measured. The
remaining inspection method is 795 lines with
92 branches (previously 879 and 108).
No live check or refusal was removed.

Two pure regressions verify direct-label priority, separate error
reference budget and distinct radio owners sharing a selector. The
prior rendered inventory candidate provides the exact-source native
baseline; the same 18 actual local read-only cases pass on the new
candidate. The initial standalone oracle link selected a dependency
compiled under a narrower feature set and was rejected by Rust. Linking
the matching workspace artifacts corrected the harness without changing
product source; both link records remain retained. Across 17 fictional forms (67 fields and nine walls), all
ordered schema fields, review walls, entry barriers and reinspection
scope observations match exactly. The retained [W3C Accessible Name
and Description Computation 1.2 draft](https://www.w3.org/TR/2026/WD-accname-1.2-20261104/)
supports keeping bounded reference candidates separate from confirmed
native labels; this is not a conformance claim.

All 1,638 workspace tests (334 ignored), 427 JavaScript tests and 358
compiled layout/zoom checks passed. Browser Clippy including its tests
was clean; app Clippy retained platform warnings. No external employer
page, native model or installed Windows action was tested.

| Evidence | SHA-256 |
| --- | --- |
| Optimized candidate | `07ac67bbcc395f02cb0919a85693a6228310616bcf7e2692f74cf5ff84d0921e` |
| Prior qualified optimized baseline | `ae07652a5ddf5f713b86afd69017257f9b34257ce5f137e272f8e8cc6045a710` |
| Linux workspace suite | `6be17f393f6bdb7b8d5d7f374728876b3981cdcaf07ba8055a53c7364d0ea418` |
| New pure focused regressions | `7c077cd32eda508d59c411bf6089178db5735fb6198597c1fb598b696f58e03a` |
| Browser Clippy and test targets | `081788b281d8f1357b7b1a23fa58e6da4d49af23481e57c832135b7b04945158` |
| App Clippy and test targets | `38f443bcf9fbf83bdfa8a6f483c36a48804f329db0b4fbaaac2837795603db94` |
| JavaScript suite | `d8ed55fab481a76ae540898b8a2774bd73e9a2676d3f5c0def2c0a944b715819` |
| Compiled layout and zoom | `7dbfbdbd2a592b6a31ed7a7e613bd6814df6b3cdc36d490a8c8b0d3691d3adaa` |
| Adjusted slice-source and exact mapping comparison | `ae05f24a020ee9c1c5c20d2536fbe1d2b342008b7b0fb8a4f4cb3062581cfaef` |
| Prior source actual local read-only fixtures | `ea174def798935ecc4002c4804a00a96200a2bce31aa3d391a2cba6e80096675` |
| Actual local read-only fixtures after | `07398b984e01b0cd16141fb89079ccb1b78b153a761d9ca224878b66aff9436e` |
| Explicit native fixture test names | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| Prior exact-source ordered schema/walls oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Actual ordered schema/walls oracle after | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Read-only native oracle source | `6b0a08b8803da5e0a981af981b6c9aa46211b6168cf64d42bd56d61e56e28d2f` |
| Baseline oracle executable | `2fd90c62a1d4e3059975d955f523148e8408d838495cce37d084b249dd002f7e` |
| Candidate oracle executable | `80e138ce1a3864f5e32cb468d86ad4fe513eeb70a43bf480844001b14901115b` |
| Exact oracle fixture names | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Initial mismatched feature-artifact link error | `754c4ee738e927885aea53122210769e8b3e1c4c38eaabe8219e2f6f8c6f4dc1` |
| Corrected matched workspace artifact link | `bcffc445f108d5cb71338f571593a5e7e96a7c8a8bc92e02640e1b42c95a1f87` |
| Retained W3C November 2026 draft capture | `fb2e54df0873f6f92411bf655f7ffdb5e590b7f50e1d82c0ebacda71dea7c866` |

## Remaining library and core app function contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/c51e621aef493b0463fc1c951cbfef1c3827e503)

The combined documentation pass adds or strengthens 433 contracts
across 47 source files, completing the visible library inventory and
reviewing 222 additional app function contracts. Browser contracts describe retained
native observations versus live checks, input/output and review
boundaries, timeout/cleanup behavior and recorded evidence. The previous
scroll-availability description incorrectly described a scroll action;
the corrected comment states that it is a read-only availability query.
Workspace and store contracts describe exact saved identity, nullable
evidence, pagination and revisions, receipt persistence and protected
storage. They distinguish historical observations and user declarations
from live verification or delivery. The exact non-comment source lines
of all 47 files match the preceding source. Core app contracts cover
attempt records, candidate/source evidence, visual and form review,
reviewed navigation, provider status, native model settings, runtime
startup/setup, PDF extraction and recorded preview. These distinguish
retained and current evidence, admission and execution, task collection,
review and externally verified outcomes.

The structural inventory now counts 1,608 documented of
1,935 visible Rust function items, versus 1,176.
All 15 library crate groups have visible documentation under the
inventory definition; the remaining 327 items are in the web app. This
is documentation presence, not a proof of semantic completeness, private
helper coverage, native qualification or all trait implementations.
Documented Result items increased from 847 to
1164; explicit Errors headings from
429 to 747.
The retained [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/documentation.html)
remain the reference for caller and error contracts.

Strict Rustdoc with broken intra-doc links denied generated all three
affected libraries and the app (including private-item documentation).
Library Clippy including test targets was clean; app Clippy retains the
existing platform-dependent warnings. All 1,638
Linux CPU tests (334 ignored) passed. No product behavior or native
model/installed Windows qualification is inferred from this comment-only
change.

| Evidence | SHA-256 |
| --- | --- |
| Exact non-comment source equivalence | `4525704a7014d535381386dff6469cba76bb13eb9e28dcfadbbadc90d2133b8e` |
| Visible function inventory before | `2cb95ca145f50478d77a7048828e072f74c0b75529e6ef35800ec90ce2461e9f` |
| Visible function inventory after | `548d5b216b966d0649b39513cbd7d9577ad1f8f5694b044af0046f2eb74d02dd` |
| Linux workspace suite | `f83c9b2437fc7b08192e34571e41dd77cc76d6bdec9289feaedbab33d791482d` |
| Strict Rustdoc | `8312141e0ed52f496d79f0b76a68ccaab31936585b7d9fbfbee0b0db7e551bb1` |
| Clippy for affected libraries/tests | `f88f6eee87dc2382263bc3ddd96b9e580bda70d27a2660a33e0658e3c0732982` |
| App Clippy and test targets | `4d24a05001482ad9e778b440ab1e08acb765a28268476ea3c3b6b1d111fad77f` |
| Rust API guidelines reference | `e252f90b3e48a0fc001c71ca9fb080b1a7df3c4813c3724234d17c71a7d4d322` |

The preceding rendered native inventory checkpoint `0afa29a9` passed hosted
Windows coverage (1,761 tests, 470 ignored, 28 result rows) and all five CI
jobs. The separate CI build job passed 1,764 tests, 470 ignored across 45
result rows, with zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47564951392) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47564951343).
The record is for that earlier exact source, not the later field-context changes.

## Native label, section context and application contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/89f5d0e89a430db2695ad866a1aff1c783fde64a)

The field-label resolver owns the 154-line label observation phase and
its 64-check budget; the section resolver owns the 109-line section phase
and 32-heading cache. Both borrow the existing inspection maps. The
native timeout callbacks, shared question budget, required-field
observations, radio leaf labels and conservative review walls are
preserved. The source comparison permits only the recorded context
field names, borrowed counter, callback and formatting changes, with
quoted strings unchanged. The final 395-line
mapping from the password check onward remains byte-identical.
The remaining inspection method is 561 lines with
58 branches (before: 795 and 92).

Two pure regressions verify cache reuse, radio leaf labels, the shared
heading budget and refusal of a selectable partial section path. In
the archive owner, visual evidence sequence allocation now uses checked
addition, consistent with other record methods: the new regression
sets the sequence to its maximum and verifies an error, unchanged
counter and no file write. The retained [Rust reference on integer
overflow](https://doc.rust-lang.org/reference/expressions/operator-expr.html#overflow)
supports making this boundary explicit rather than depending on the
build's overflow-check profile.

A separate comment-only subset adds 222 visible function contracts
across 39 app files. Exact non-comment lines match the preceding
source. The inventory now documents 1,833 of 1,938
visible Rust function items; 105 remain in the app. This measures
presence, not semantic completeness, private helper coverage or native
qualification.

The prior field-context candidate provides 18 actual local read-only
native cases and the exact full oracle baseline. All 18 candidate cases
passed; the ordered schema/walls/entry and reinspection evidence
matches across 17 fictional forms (67 fields and nine walls).
The Linux workspace suite passed all 1,641 tests (334 ignored), strict
Rustdoc passed with broken intra-doc links denied, and Clippy passed
with existing app platform-dependent warnings. All 427 JavaScript and
358 compiled layout/zoom checks passed. No native model, external
employer page, provider connection or Windows installation was tested.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite | `747df2177bf75fb2db385123632d59855782a17edf80aa683ec6eaaa4b585206` |
| Strict new owner and app Rustdoc | `0c500be3da1d7dd7db12c2fbcc5005997ac8d09198285b3fd0f66f73ad12ed9d` |
| Browser and app Clippy | `7a0d9aa566113eadc8c7535162bc8d3dcb7cee001325fd097ebbdcc1d7a72e09` |
| Adjusted label/section source and exact remaining mapping/documentation comparison | `799e9fb0b4577320dd75648181af9c281cd7a4e50ef8e3f59d7e72b90c1dbc98` |
| Prior native read-only cases | `07398b984e01b0cd16141fb89079ccb1b78b153a761d9ca224878b66aff9436e` |
| Candidate native read-only cases | `0ca8a2687417d27124fe65f30f01d1ac2b91cdc0d1b7cda235453ff59cc835af` |
| Prior exact ordered native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Candidate exact ordered native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Matched workspace feature artifacts | `5f3be2d45109ae811fdcdaece51dcc1c1b228e364d48262966b97b7e5f28cbd9` |
| Exact oracle fixture list | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Exact native fixture list | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| JavaScript suite | `932161b3bc932d21a12ec177e04eab3518b81038b8353273feb07b435b72f151` |
| Retained Rust overflow reference | `48fc59eeee2cf2c6f1e155848b8aa5bc7357ee1a36ad05e6b4a3b42900c83f78` |
| Compiled layout/zoom | `dc2c06da0569780a4f0e55a4a38833c4f16eb78fd5463bf5f2c909ce2808a952` |
| Optimized candidate | `ec5870e9c858186d616633735748f87efe9c99c5f9808806fa4b882877d67e1a` |
| Visible function inventory | `96eee1c99cd42872ef36a155d82170939cbb10b6574bec3c0014b0bd8d7584e1` |

The preceding native field reference and selector context checkpoint `256a4247`
passed hosted Windows coverage (1,763 tests, 470 ignored, 28 result rows)
and all five CI jobs. The separate CI build job passed 1,766 tests,
470 ignored across 45 result rows, with zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47566924377) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47566924392).
This records that earlier exact source, not the subsequent native owners.

## Visible function contracts, validation and worker launch

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/e2d9e988f3292cf7d921f3d61ed8021c81e67d3b) · [Contract-only source](https://github.com/strmt7/smart-job-seeker/commit/3f0a43c0b76d0fa4d6d6940f670629d08be120af)

This pass completes the remaining 105 visible app function contracts
and corrects two earlier descriptions (same-origin destination
selection and returned password-connection admission errors). All
55 contract-only files have identical exact non-comment lines. The
structural inventory now documents all 1,943 visible non-test
Rust function items under its definition, including all
1,384 Result-returning items; 965
have explicit Errors headings. This is documentation presence, not
a claim every private helper, trait method, existing description
or semantic path is complete.

The field validation-context owner preserves the separate native
error-message cache and required-marker observation budget. The
original 75-line phase matches after the recorded callback and context
substitutions; the remaining field mapping is byte-identical. Two pure
regressions check cached error text after the native-read deadline,
missing error details, required attribute and group precedence, the
24-marker budget and review walls. The native inspection method now
spans 503 lines and 45 branches (before:
561 and 58).

A shared fallible detached-task launch owner replaces infallible
thread creation in six admission paths: contact advice, CV check,
answer drafting, PDF preview, extraction and conversion. These
callers hold their existing slot locks while admitting the new
reservation. An OS thread launch error restores the preceding slot
entry, including a retained result where replacement was permitted.
Worker bodies match except formatting; normal admission, collection
and model/evidence guards remain unchanged. Three isolated regressions
cover empty and retained rollback, successful replacement, and
admission visibility before worker publication. The failure path uses
a deterministic injected launcher error rather than exhausting the
host. The retained [Rust thread Builder documentation](https://doc.rust-lang.org/std/thread/struct.Builder.html)
establishes its fallible creation contract; no native model or
provider operation was needed.

The prior label/section candidate supplies the exact baseline for
18 local read-only native checks and 17 complete schema oracle cases.
All candidate cases passed (67 fields, nine walls); ordered fields,
walls, entry barriers and reinspection evidence match. All 1,646
CPU workspace tests (334 ignored), 427 JavaScript tests and 358
compiled layout/zoom checks passed. Strict Rustdoc and Clippy passed,
with existing platform-dependent app warnings. No live employer,
native model, external provider or installed final bundle was tested.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite | `1c5057de23ae164da4e3d002dce2ad1d2e74208bb2f95b9179238a9ed864becd` |
| Strict browser and app Rustdoc | `20abeba6428218ef2d077c489125d236cf98960ebb105bfa9cbfc6b6647c87bc` |
| Browser and app Clippy | `558758bd87112e2752c82690188cccffaa331c7e00fa51d7c5566eaf28058c41` |
| Adjusted validation and detached worker body comparison | `712a184374f322af63cfaed9cc4f3b4cc6461e74c08f13fb1d5f989eb992c54d` |
| Exact comment-only source files | `5091a858b014b3c0842381257e970c0a528fc7977eb55838a4a4c03761d4fa10` |
| Prior native read-only cases | `0ca8a2687417d27124fe65f30f01d1ac2b91cdc0d1b7cda235453ff59cc835af` |
| Candidate native read-only cases | `1bdb7a40d82c347569cf090f6d48dbec071e697ec9e70d423e969340ae018a09` |
| Prior exact native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Candidate exact native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Matched feature artifact link | `5f3be2d45109ae811fdcdaece51dcc1c1b228e364d48262966b97b7e5f28cbd9` |
| Exact oracle fixture list | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Exact native fixture list | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| JavaScript suite | `d78304d837d198bee21d5d0740ff0c6d451572ad049ca7e0e54b43b9af05a47e` |
| Retained Rust thread builder reference | `472ba33b976a19df2be1862747d811a1e03254f18c116dd6a619dddb948f464e` |
| Compiled layout and zoom | `6cd871ed813c3cde95ef47334c3a10b8616a7dab0f005cddd7cddf31d419e53d` |
| Optimized candidate | `218f781359ab0dcf9296141167a385e75cc21773bfc7c5c0f1a8ea30d7329a66` |
| Visible function inventory | `eaffc02bc8cab7cc8af16eee5dc67646da565e0613584a867393a90902facad6` |

The preceding native label/section and archive-sequence checkpoint `252abffc`
passed hosted Windows coverage (1,766 tests, 470 ignored, 28 result
rows) and all five CI jobs. The separate CI build job passed 1,769
tests, 470 ignored across 45 result rows, with zero-warning Clippy.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47569000486) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47569000435).
This records the earlier exact source, not subsequent worker changes.

## Native radio projection, recoverable workers and web contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/822c33b665bbd00ecc36117b6b0b4ad840162cda)

Radio-group aggregation now owns the 160-line original projection
phase. It borrows the same captured native owner, container and
reference maps, receives the existing field identity by move and
returns it for ungrouped controls. The shared native question budget,
first selector, option order, required and sensitive states, section
identity conflicts and multi-container review walls are retained.
Adjusted source and final projection compare exactly under the
recorded substitutions. Three pure regressions check contained,
uncontained and cross-container native groups. The original
inspection method now has 372 lines and 30
branches (before: 503 and 45).

Thirteen more admissions share fallible task-slot reservation:
choice/control/link advice and visual review, duplicate search and
comparison, template plan/suggestion/edit, PDF transcription, search
planning, document review and drafting. Prior completed results remain
recoverable if launch fails; publication and completion remain with
the original owners. Application check uses fallible creation before
recording its slot, and the background duplicate index falls back to
existing idle indexing if its worker cannot start. Navigation and
reviewed choice share recoverable owned-input launch, returning the
same session if no thread started. This does not restore a consumed
review grant or authorize an automatic retry; normal caller cleanup
and explicit new review remain required.
All 17 normal worker bodies match except formatting and the original
owned-input transfer. Four new regressions cover preserved PDF preview
and extraction receipts on injected launch refusal and exact owned-input
recovery/transfer; the injection is test-only and thread-local.
The retained [Rust thread Builder documentation](https://doc.rust-lang.org/std/thread/struct.Builder.html)
supports this fallible boundary.

The seven small web modules have 44 new JSDoc contracts with identical
non-comment parsed tokens. The named-function presence inventory
counts 309 of 581 top-level declarations
and 75 of 181 nested declarations
documented. This excludes arrow-function callbacks and is not proof
of semantic completeness. All 1,945 visible Rust items remain
documented under their separate inventory.

All 18 local read-only native cases passed before and after; all 17
full native oracle cases match (67 fields and nine walls).
The same five actual fictional choice/navigation fixture tests passed
before and after, including reviewed one-use opening and recovery,
multiple ARIA references, changed attachment refusal and an unsent
local wizard transition. All 1,653 workspace tests (334 ignored),
427 JavaScript tests and 358 compiled layout/zoom checks passed.
Strict Rustdoc and Clippy passed; the initial unused Rust import was
removed and its diagnostic retained. App warnings remain the existing
platform-dependent Linux ones. No native model or live external
employer/provider operation occurred.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite | `662fc0b28e0111e5c92a2b02789bcfc25fad6c02781a4bcc1c1b0c6559cf3828` |
| Strict browser and app Rustdoc | `c9c4bda4bff6c9b4e23eecfd13b95e4f23bf3c2bd62ea6f1950f3ab570578152` |
| Browser and app Clippy | `047a6e9d0aa3781ee2ac4e0b88900ffdb3b54f3d9f54666b4b80bbe5f150fc9c` |
| Initial unused import warning retained | `eca6852a19d51a1bd663ac7b8b1cfd4a2736b6063a5efa1da55af9f30c15a85c` |
| Radio/17 worker bodies and seven JS exact token inventories | `7dffe5d4ecc2c21580beecf89cd7715ae88788282df7160bfd2780afa7048465` |
| Prior native read-only cases | `1bdb7a40d82c347569cf090f6d48dbec071e697ec9e70d423e969340ae018a09` |
| Candidate native read-only cases | `c551a066cb6a39aded28d2e2b1d441340ee139d3cd6e8776eef7aaf4a5a32199` |
| Prior exact native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Candidate exact native schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Matched workspace feature artifacts | `5f3be2d45109ae811fdcdaece51dcc1c1b228e364d48262966b97b7e5f28cbd9` |
| Exact oracle fixture list | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Exact native fixture list | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| Prior actual fictional choice/navigation tests | `fce154ff63ef04e31177a506ed1bc53712c52ebb3a7b24ed5703f0ffba1278ee` |
| Candidate actual fictional choice/navigation tests | `dea23c691fdbe2cfdc73ba41553176b7266914f7fc45240f8ed5ca45234efa48` |
| JavaScript suite | `7880dc1529ed965875988cf821650a7446ba15a9b35390f19f3ad2996df5d8d1` |
| Retained Rust thread builder reference | `472ba33b976a19df2be1862747d811a1e03254f18c116dd6a619dddb948f464e` |
| Prior named JS contract inventory | `f18da67cfd0bdbcbf81cdca8d157fb017c096b7a17b3e81777e7309ea27063f3` |
| Current named JS contract inventory | `e6840767927d41ea6b50a57076d96b814e3522e4532c4ad34888c1b2b80d8377` |
| Explicit fictional worker fixture list | `d544b168acbc1c423e08155f9682947c0619aa7b5d72426209a29643ef3c94fe` |
| Compiled layout and zoom | `3dae7ecf82085061e05e5e3e36814a161c03ba112f5a05f7c9e5a13210a642bb` |
| Optimized candidate | `f8c90afb20dad890ee151b18677cc34fbbcc8af38732ce8ef6738c16e8e24b6a` |
| Visible Rust function inventory | `ecce6f26c1852b56f06b5888db184d2fa40ee55b4f0a63106ff0958189750674` |

The preceding complete visible Rust contract, form validation and
worker admission checkpoint `fba93c42` passed hosted Windows
coverage (1,771 tests, 470 ignored, 28 result rows) and all five CI
jobs. The separate CI build passed 1,774 tests (470 ignored,
45 result rows) with zero warning lines.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47570876770) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47570876763).
This applies to that exact earlier source, not the later radio or worker changes.

## Remaining app worker launch and web contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/23a41c241b4696690fb166e1de988c2721071f9f)

Four Gmail task admissions now report failed thread creation without
leaving a running reservation or replacing a retained inbox result.
Neither the tests nor the development environment used real credentials
or performed a provider operation. The two letter export workers use
the same fallible task owner. Recapture returns the original browser
review session if no worker starts; the existing route clears the
matching pending capture and restores its session. Visual document
review preserves the archive and records a failed review if launch is
refused; this is manual-review evidence, not a completed visual report.
No consumed authorization is restored or retried.

The Linux local PDF input writer now uses a fallible named launch,
kills and drains the child on admission refusal or missing input,
and distinguishes a successful child exit with incomplete input from
a successful complete transfer. The Windows PDF process boundary is
unchanged. Normal bodies of eight task workers compare exactly apart
from formatter-only closure braces and commas. Three new deterministic
CPU regressions check retained inbox count, archived failed visual
review and local PDF input transfer/refusal.

Ten actual local fictional tests passed before and after: session
recapture with stable/changing forms, PDF extraction, page and region
rendering, inline and mixed image coverage, nonselectable pages,
the PDF capability probe, text geometry and two-page visual traversal.
The initial one-page sample for the last test was the wrong fixture;
its failure is retained and the corrected two-page fixture passed
against both exact binaries. All 1,656 workspace tests (334 ignored),
427 JavaScript tests and 358 compiled layout/zoom cases passed. Strict
Rustdoc and Clippy passed with the existing Linux platform warnings.

Read [JSDoc parameter contracts](https://jsdoc.app/tags-param) and
[return contracts](https://jsdoc.app/tags-returns) using the repository
Crawl4AI interpreter; the first wrong-interpreter diagnostics are
retained. The saved-page copy module now documents every named
declaration; app.js gained 129 named top-level contracts. The full
production JS inventory counts 438/581 top-level and 107/181 nested
declarations documented, excluding arrows. All 1,946 visible Rust
functions remain documented. The 161 new comments preserve identical
parsed non-comment tokens; this is a presence measure, not proof of
semantic completeness. The Windows coverage/build job on the earlier
source `46f52052` exposed 13 missing type references in three
Windows-only test modules after the root import removal; the modules
now import the type directly at `23a41c24`. The Linux suite and optimized
assets qualified unchanged production code from `8aa52133`; the
additional import correction is confined to Windows test modules.
[Failed Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47572378589) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47572378521).
Do not mark the corrected Windows source qualified until a new run
passes. No native model, live mail or employer activity,
installation publication or release occurred.

| Evidence | SHA-256 |
| --- | --- |
| Workspace suite | `a752e0b75842797b11040a316854842330101f0d7fd56f9154cf5ce23d312018` |
| Strict Rustdoc | `e8b78ca449a87aa62ca02a050d5a0b2361c1487a95327e8a79716e9c60284210` |
| App Clippy | `c3bef37792b93cb79bc15bdfd8367b70a9be45a5d5c7a75f07cd451c136f7b72` |
| Eight normal worker bodies and two JS token inventories | `dba6b3826443517944250bbfecdaaaf7cbdd157b0b00afeccf38566a1824ac6a` |
| Prior local recapture and PDF fixtures | `52cd398850567d61c5e8d543ddeb75013155be769e6cd07557c5d91b23c5ca2f` |
| Candidate local recapture and PDF fixtures | `0d6dd9527fc0c15e336fe76f96ca4bdb5d7d940cfa413a071a5d43383d94b3ba` |
| Initial one-page fixture mismatch retained | `1e279a0307a19503fc1300ba83326ca330623f7e5fcaa4dc77e6c39ba4613f1f` |
| JavaScript suite | `1f0c09c49c6e9d7f9b5482585a8f237baf2b0900d89eaf4c8edd4b35371b3f1f` |
| Rust Builder retained reference | `472ba33b976a19df2be1862747d811a1e03254f18c116dd6a619dddb948f464e` |
| JSDoc parameter reference | `927e020921031a68da1e1ad13d617f22e53ab4bf6290d29023b11b903323d928` |
| JSDoc return reference | `1fb65b7f121bc6c6036ba7905515bb61db0407e8dfd2220251409ec2b4aa1a80` |
| Initial interpreter failure retained (parameter) | `649631e4982c8758be77cbffa804da80f056ea6d90a0a1f91a8f32ff8a7daf0a` |
| Initial interpreter failure retained (returns) | `4cd194090b030db9ae65bfd60ed370aca62cdfeb1e41870818d275822b94115e` |
| Current named JS declarations | `4a69bb5141bfc1e4c61ed25983a3049f0f14fa5f71c2188d3f49705317bcbf54` |
| Current visible Rust declarations | `0d89c2f8393a2f5d990d241ecc44d04effd0bade167333f095a1cb4df1ff1c8a` |
| Prior Windows coverage compile failure | `0ebd0ebfdf36fc5023510fd88eee3c06c5474ee9152626e7a7434fafb3775dfc` |
| Exact ten local fixtures | `32a5b25ca58037ed016e99e855bb8035bb9781d9d09fc12862a687fc72c4cda9` |
| Compiled layout and zoom | `1aae130b8f71c9a415c281ab552d5e6cbeff6bbe30a7bcf3915c6eb5ad217359` |
| Optimized candidate | `41c9a7a2d67208f13bb88719e03c52fa6bd05c8c0ee25e190aca83a434928eac` |

## Windows registry reader and workspace contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/5fb21890dc1c9f0992b6a625855feaf287c055cc)

The Windows-only fixed browser App Paths query now creates its bounded
reader fallibly; on refusal it attempts to stop the child and skips
that entry. Normal discovery parsing, 800 ms query deadline, 100 ms
receipt wait and candidate policy are unchanged. Its Windows
qualification is pending; Linux does not execute that branch.

The app gains 53 named function contracts for saved archive/draft
disclosures, evidence, document library, workspace/scoped reads,
reviewed profile updates and assessment batch state. Noncomment parse
tokens are identical. The current presence inventory is 491/581
top-level and 107/181 nested documented; all 1,946 visible Rust
functions remain documented.

The earlier Windows build log confirms all 13 missing-type errors
in the three qualification modules. The correction run on
`50173f18` reached its format check and rejected two import ordering
differences; its coverage run is separate. The local whole-workspace
format check reproduced the exact import order differences; fixed
at `0adfb6dd`, with the corrected local format check passing.
[Prior CI format run](https://github.com/strmt7/smart-job-seeker/actions/runs/47573284036).
Do not claim a hosted pass for the correction until CI and coverage
have actually completed. The additional import ordering change is
Windows-test-only; the Linux qualification below used unchanged
production source.

All 1,656 Linux workspace tests (334 ignored), 427 JavaScript tests
and 358 compiled UI layout/zoom cases passed. Strict Rustdoc and
Clippy passed with existing platform warnings. No native model,
real provider or employer operation, or release occurred.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite | `6f993ac91b383049b4ff76ea748876a73ec48bc1ea7c07ef0c0b730ca29f2bf5` |
| Browser and app Clippy | `19af548f81c568b9087dc1b2a0f2fae4313bff65212660c5f2746ce4c0c7e8c3` |
| Strict Rustdoc | `46ab85fc7a7e873943e155c751b536c536a36732728f87b694be4f8d7241c249` |
| Exact JavaScript noncomment tokens and registry source | `b17f8851115a1860ab72db25037e562ee8cc16c50f1443b5c90a7ca788061271` |
| JavaScript suite | `39086765400934fb6c56ff965a7f7ed54cec8fd11c2bb019aec53e8da8c883db` |
| Visible Rust declarations | `e1ccd51b81b123d893191b48faded2151e1dc3e50bf4df7b00219eb9a2be11e5` |
| Named JS declarations | `d2fc74774c1ada22a8611bb8f7bbbe4387d15b661e647a99bd4ddbccb9831bd4` |
| Earlier Windows missing-import CI log | `efd3a5fc86a2364bbb79db2b3aea5e2fcb76f43972152883a6d6eacbc429eb69` |
| Retained local import-order diagnostic | `b6b016a592ffbb664c67eb2c620d73ffbd438c06674a722fea6efe2c25fd9357` |
| Local full-workspace format check after correction | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| Compiled layout and zoom | `957578853a1ba3d437168be5c803b34716789909ae083bd2bda670426c7e8de2` |
| Optimized candidate | `b66e6f843cd7acfb1d18db84c248c493243f8be38518e95fbc070e1ebaa5a1a5` |

## Static group scan and complete named web contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/2cd791a0acd963e7b23ff97e5df66174b28c885d)

The static group scanner owns the 183-line original section and radio
group observation phase, retains the same shared 50,000-node budget,
outer-before-inner traversal, nearest native radio requirement,
nine-context bound, ambiguous headings and missing backend identity.
It receives the supplied DOM node, normalized tag and original
attributes; no native calls, visibility decisions or admission
authority move into this owner. Its exact normalized body matches
after state ownership substitution and formatter closure braces;
the remaining original scan matches after the narrow boundary
and output substitutions. The static scan now has 457 lines
and 59 branches (previously 644 and 74). Two pure
regressions check nearest-group precedence and budget/identity evidence.
The retained [fieldset](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/fieldset)
and [native radio semantics](https://html.spec.whatwg.org/multipage/input.html#radio-button-state-(type=radio))
references remain advisory context for native qualification.

All 18 actual fictional read-only native cases passed on both
checkpoints; the 17 full native oracle cases match exactly (67 fields,
nine walls). The unchanged Rust source at
`cdc969ad` passed all 1,658 Linux workspace tests (334 ignored).
The initial multi-line comments split three compact source lines
used by four line-extraction JS fixture harnesses; the failure is
retained. The final comment placement preserves those line boundaries
without changing the parse tree or the tests. At the corrected source
`2cd791a0`, all 427 JavaScript tests and 358 compiled layout/zoom
cases passed. The
whole-workspace format check, strict Rustdoc and Clippy passed;
existing Linux platform warnings remain. The earlier Windows format
diagnostic is retained separately. No native model, external
employer/provider action, or release occurred.

The final 164 JSDoc comments document 90 top-level and 74 nested
declarations. The complete non-comment parsed tree, including node
structure and leaves, is identical. The tracked production web
inventory now has 581/581 top-level and 181/181 nested named
declarations documented across all modules. All 1,948 visible Rust
functions also have documentation. This is declaration-level presence,
not proof every private helper, arrow callback, argument meaning,
implementation behavior or platform path is fully documented. Continue
semantic reviews of private and externally significant callbacks instead
of duplicating accurate prose merely to increase the count.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite | `57316a1cbf7bd2c7bc289402640ddd14bb9ebd3eb35f5a8b521e2e0fed93dbb3` |
| Browser and app Clippy | `fad204d8102baad316a7ad32acd99e729e68fa1ba2a0e5e3505adacb381a4a57` |
| Strict Rustdoc | `dd02af7bb6a1548d1d051da316c6f9c470baf023d4ccb545cb1d9ffa6b33bcf7` |
| Whole-workspace format check | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| Exact static group owner and remaining scan comparison | `a61e54c22ded40790ee5e857e1d14b36bdda6c60fc44be40f9d1b47ddc1cba33` |
| Complete JavaScript noncomment parse tree comparison | `8da004032547ad61ce533052314c472d20ffbb52e256f34d48ebb4e9765df55f` |
| JavaScript suite | `90521fbf0331e6214d8281a2b83d99e87716e092491468ed6cbe570de3dc40ca` |
| Initial source-line fixture extraction failures | `f5872539091b9956978eda9b157e0e5f9d9dc80fcfb979c4d6db00a06add0e51` |
| Initial identical parsed tree | `12ab4e5a3f444ffaa19896b5aa99161d5e8ddb967152b9c328786874e7949997` |
| Prior actual read-only native fixture results | `c551a066cb6a39aded28d2e2b1d441340ee139d3cd6e8776eef7aaf4a5a32199` |
| Current actual read-only native fixture results | `29297a045138564a8ce69af9cac75943362342cc00d1c2c4a7e7786cf22c92e0` |
| Prior full schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Current full schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| Matched native workspace feature artifacts | `5f3be2d45109ae811fdcdaece51dcc1c1b228e364d48262966b97b7e5f28cbd9` |
| Explicit read-only native fixtures | `63494ad9b4ae8288038cae4e31b8fec24810ea8935cd0b42b0dc4bfb2f5df33c` |
| Explicit schema oracle fixtures | `4ce6dddbfb7cca8516ee3260e40746f5ee1bf9c158947cd35f804ca79387ca3c` |
| Current visible Rust declarations | `ac008de325608304695afd5abf49915729a01fd38f37895e6c9732d110e3f123` |
| Current named JS declarations | `daeaf30a3cfe9d637cd13fcd0001d212e2829e9aaec1d43f57a8014a53d956fc` |
| Retained JSDoc parameter reference | `927e020921031a68da1e1ad13d617f22e53ab4bf6290d29023b11b903323d928` |
| Retained JSDoc return reference | `1fb65b7f121bc6c6036ba7905515bb61db0407e8dfd2220251409ec2b4aa1a80` |
| Retained MDN fieldset semantics | `e025bc9770766092cd205fb1e2443853c4e0e91619d921cb00c42c2bb9ba2445` |
| Retained WHATWG native radio semantics | `d59b64fd2fdd134924baf6d59141c0ba8db6802dd693910eeb63fb7ca8a30f03` |
| Retained Windows format-only failure log | `7481e3259c76f3e3adb85925dcb25a756201835cb130960b4a6369549f121fdc` |
| Compiled layout and zoom | `2058636b002a8e182a20850ddd99a03520fcd614728d71c030a14bbf7fef22a4` |
| Optimized candidate | `abbc18313192e9f7a94d3fe5b94745d04e9fdd0157f2610eafcdca4da2a6c3f4` |

The earlier source `50173f18` passed hosted Windows coverage:
1,780 tests (470 ignored, 28 result rows), including archived visual
review and retained inbox receipt startup-refusal tests.
Its separate CI run had four successful jobs and one build failure at
the two Windows-only import ordering format differences; that run
did not reach CI Clippy or workspace tests.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47573284023) ·
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47573284036).
The local formatting correction `0adfb6dd` passes full workspace
formatting; a subsequent hosted run is required for its exact source.

## Complete measured named function contracts

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/3f7240933076af3744f85f9d24dbc71200158ebc)

Four focused Python checkpoints add 368 function/method docstrings:
93 runtime and packaging/replay contracts; 55 frozen-form and
independent fit evaluator contracts; 73 class method contracts; and
147 remaining public developer-tool function contracts (51
distinct Python files). The exact parsed AST in every affected
file matches after removing only the newly added docstring nodes.
The user-visible docstrings deliberately change; executable code,
assertions, model prompt text, policy, release criteria and frozen
truth remain unchanged. The retained
[PEP 257](https://peps.python.org/pep-0257/) and
[Python Args/Returns convention](https://google.github.io/styleguide/pyguide.html#38-comments-and-docstrings)
support the parameter, output and error descriptions.

Twenty-six Windows script functions gain comment-based help in four
files. Removing the added help blocks reproduces the original bytes
exactly. The measured production PowerShell function inventory is
28/28 documented (two were already documented); PowerShell execution
was not available locally and must be qualified on Windows.
[PowerShell comment-based help](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_comment_based_help?view=powershell-7.6)

The measured source-bound inventories now contain:

- Rust: 1,948/1,948 visible public/restricted function declarations.
- JavaScript: 581/581 top-level and 181/181 nested named production
  function declarations.
- Python: 443/443 public top-level function declarations and 99/99
  selected direct class methods, including constructors and context
  methods, in 61 first-party non-test files.
- PowerShell: 28/28 named production functions with comment-based help.

These are **presence measures**, not a claim that every private
helper, arrow callback, trait implementation, type, argument meaning,
or conditional platform behavior is semantically complete. The
structural source map spans all 321,396 first-party
physical lines in 992 files; it maps
15,188 function and callback ranges, not a
claim of individually read or independently verified behavior.

Twelve matched local Python runtime checks passed before and after
(131 unittest passes, two platform skips, plus five assertion-script
checks), including fictional PDF extraction/edit/geometry, model
file identity, recorded replay and package/repair fixtures.
The initial package fixture failed the actual overlay disk check;
the unmodified test was rerun in a private shared-memory mirror.
The Office repair fixture needed 4 GiB free while only 2.6 GiB
remained; the separate existing fictional sink test was rerun with
only its capacity observation substituted. Real component provisioning
and model execution were already mocked by that test. The original
low-capacity refusal test remained unmodified and passed.
Both original capacity diagnostics are retained. This is not an
installed Windows or real capacity qualification.

All 84 frozen-form and independent fit evaluator tests passed before
and after. The full offline agent-tool suite passed 200 tests
(20 platform-specific skips) before, after and after final help
comments; the handoff validator passed all 17 checks using an
existing interpreter with its dependency. Its initial wrong-
interpreter diagnostic is retained. The full Linux workspace suite
at `1713aabb` passed 1,658 tests (334 ignored), plus ten actual local
fictional recapture/PDF tests. Later Python changes are
document-only and independently AST-compared and tested; the
optimized Linux asset qualification passed all 358 layout/zoom
cases and 427 JavaScript tests. Full Rust format, strict Rustdoc
and Clippy checks passed; only existing Linux platform warnings
remain. No actual native model, live qualification provider,
employer action, release or external package publication occurred.

| Evidence | SHA-256 |
| --- | --- |
| Linux workspace suite at embedded runtime checkpoint | `a2876b999d8bcecefd32ef8325ae804e23d899d6c91424b54f91cd1815798914` |
| Browser/app Clippy | `96d65cd7bc8dd14264352b12f40bc7a8b6d65cac2c0cfc761472291348fbaadf` |
| Strict Rustdoc | `edfd562ba5d51a8f042c7ca080ca6aac6dfa6ddbef49fa1b51e72ba1100bd5a1` |
| Whole-workspace Rust format check | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| Runtime Python exact AST comparison | `e0859733f69d98ffe46e2ae5963b81c85842f98a827f8a102eeae636565a8588` |
| Independent evaluator exact AST comparison | `95cb38f246f3c7192236a4a91362d33561aecc8ec5c53afb23b76aaf294fb9ca` |
| Python class method exact AST comparison | `da9cf525c5996bcff243b5967e4b16520e31efbe05893f47f2bde81ed46291e7` |
| Remaining Python tool exact AST comparison | `ec9fb92bbd21097fa0f6f31f421c65a0355f10b3dcb94bd0882e0e9c857f2269` |
| PowerShell original source bytes after help removal | `a2277a98990be93e6d44041103eee87a297e399a2ab85b60e5b53e7e9b4f59e8` |
| Matched selected runtime Python fixtures before | `88ddc46541662b714d7a16b51cf84becbb8d926d4cd88aee067369a92da73e42` |
| Matched selected runtime Python fixtures after | `a9a9047e0eed6abf2f54b24e37e54c25dd6f9c3626f4a2a249c25de7a901c711` |
| Initial package fixture overlay capacity failure | `bf71677c8da786e0ca332ae1918012795e6b8498778035391937176ed821f60e` |
| Initial Office fixture capacity failure | `978dff2f370c27d2f907771d25b89e69f7efcb19e931377b361f066669437294` |
| Evaluator suite before | `68194fe9befbf616ae1bb034d9f8f2d9e3a5b3fc68b52b31bc989b762a3e578a` |
| Evaluator suite after | `780af026be06197d61da4093f8839613caf8c14e25e444ad6a67cff444df181f` |
| Tool method fixtures before | `4af15a187b8ab98226313dd38af2bb3513cd80f50c90cdd73e80f883c226ee34` |
| Tool method and replay fixtures after | `ccd7c96253cb0076b0306f590a072663f4fef7ab9940480ce0ed03fa0131d24b` |
| Full offline tool suite before final top-level docs | `869f92b784029225e4fc12465461067dcb25ad22d05f583671bd437fd08fbddf` |
| Full offline tool suite after final top-level docs | `2acf25d5c6ef3667720f8348a34f7489ba32f705230f67bc08d1d56710e7c58c` |
| Full offline tool suite after PowerShell help | `12a940664382d510de82a7effd56e834ed5a160f69a7b353320180d87aa844cc` |
| Handoff validator before | `cbb6752c3d0b604b9921c9c80df98e6f78feb2e7560b85fcdac496f47f9e8094` |
| Handoff validator after | `cbb6752c3d0b604b9921c9c80df98e6f78feb2e7560b85fcdac496f47f9e8094` |
| Handoff validator at final source | `cbb6752c3d0b604b9921c9c80df98e6f78feb2e7560b85fcdac496f47f9e8094` |
| Initial wrong-interpreter diagnostic | `4373450defb48a36386ac5037e3066adb8ab1e09814769181f85a171b23a51a4` |
| JavaScript suite | `9ee67517404b8abe3df10d4cac9fc5479365e5c52035ea75ae4ad3102dbd73a9` |
| Ten actual fictional recapture/PDF runtime fixtures | `920c158284c7052c5edc91a116c87a009e16e96b63a2dcada3aee630ab83bd08` |
| Retained Python PEP 257 reference | `36e4338957d5c46628c44a777cb60fd6ea2ce79c91c87c85195a557cd1ad6787` |
| Retained Python Args/Returns convention reference | `cc23ce84845bf5fa6e7090cf4c739b8f64589b1204b120d0cadb046cd18af693` |
| Retained PowerShell comment-based help reference | `6915cae5ab1c0a32cc6e099aa82ca29dd355cec81308bb6f62be63d444b4091b` |
| Prior Python public declarations inventory | `80ef98def27b448bf34de92ebafac05b4d559c3fd5ca31f83a46657fb9ec4887` |
| Current Python public declarations inventory | `a6b48e20bbc61755f0726faa43ad55742d91a7fe9ec0ebcc1e0041fa632c2de2` |
| Current production PowerShell function help inventory | `bca576164c47fba4f9ba5a8278204b711e14f3df6c3b26b5f8d12fdbd528dea3` |
| Current visible Rust declarations | `6cd5a7cbca26c01155431a59b5b914cfbfd3873a08f72ff292b13ac95c15fcbc` |
| Current named JS declarations | `19e8ab11d43c50b59b328667e6f9a9df237936a13ba51a274713711485056760` |
| Ten actual local fixture names | `32a5b25ca58037ed016e99e855bb8035bb9781d9d09fc12862a687fc72c4cda9` |
| Private mocked Office sink-fixure capacity wrapper | `ee6795b415a996993f8893e3c9429436757107c5bb2bfa29a7e2e9241ffe614a` |
| Compiled layout and zoom | `9e0305939d17b0ad75d40d8c51984b3d720a6a68748bc899f42a0ccbb6a7bde9` |
| Optimized candidate | `194dd3e105f172e32996f075f533ecc6968f8743412e5af497a58dfa0de6e551` |

## Named JavaScript parameter and return completeness

6 December 2026 · Prior production `8569c450` · R13

The preceding documentation inventory measured JSDoc presence rather
than its individual parameter and output tags. A separate tree-sitter
pass inspected all 776 named production web functions. It detected
five missing simple parameter tags and 34 missing return tags across
36 distinct functions. The initial line-based parser had counted
second inline tags as missing; the corrected audit distinguishes those
113 multi-tag comment blocks from the actual omissions. All 20
destructured option signatures were reviewed for their named object
parameter; this is not a proof of every property's semantics.

The reviewed comments now state the missing inputs and outputs,
including conditional receipt retirement, selection/pagination side
effects, explicit recovery affordances, the bounded async generator
and the template-plan evidence boolean. All 113 multiple-tag blocks
use one JSDoc block tag per line. The exact post-audit finds no missing
simple parameter or return tags, duplicate/extra literal tag names or
malformed tags across the same 776 declarations. The
[parameter guidance](https://jsdoc.app/tags-param) and
[return guidance](https://jsdoc.app/tags-returns) were both captured
successfully from their primary sources. The
[documentation convention](../agent-tools.md#function-contracts-and-documentation-ownership)
now makes the explicit return format and single-tag line rule clear.

Only the comments changed in the two production JavaScript files.
The entire non-comment parse trees and leaf token spellings matched
exactly: 273,260 nodes in the main workspace script and 7,504 in the
history-mapping script. No endpoint, prompt, storage operation,
selection rule or runtime executable expression changed. A prior
full JavaScript run exposed a test's brittle one-line comment
sentinel: it accidentally evaluated unrelated startup code after the
comment was reformatted. The corrected test bounds the same source
section by the following function declaration, asserts both
boundaries exist, and retains every original behavior assertion.
The original failure is retained.

The full JavaScript suite passed 438 tests and Linux Rust passed
1,660 with 334 ignored. The two exact compiled CPU binaries produced
identical observations in twelve Chromium views: record groups and
independent summary reads, nested page focus/failure/retry and malformed
page recovery, each at 1,280 and 412 CSS pixels. All thirteen owned
listeners (including the fixture seeder) closed normally, with no page
errors or external requests. The checked-in 15-case archive qualifier
and compiled layout matrix of 358 cases, ten semantic samples and
438 named controls also passed. The revised executable differs because
the source comments are embedded assets; its exact hosted and installed
receipts must remain source-bound. No native model started.

| Exact private evidence | SHA-256 |
| --- | --- |
| Corrected before-tag audit | `c0747bb251f19a50fe8cd8640626314b1f7faa7989122da9483e34fdeed827fd` |
| Complete post-tag audit | `7f800009e33f679118d805f76511520ca93c69ad335422f0096d8b238ae3357a` |
| Main workspace non-comment tree | `c8dedbf2fcdc0fcd8d119fde55aa72499f65e750ab746d2caf2840b99a0debd6` |
| History mapping non-comment tree | `d82892bbf2e1783b0e0326fc19ba7d0a9bebda3fbafeca8e3e3096e43fc3f7ea` |
| Revised executable | `e015a779b1ecb6132bf39f2c232db9c14a5b1aec4c0aa1b15251097a75121e22` |
| Matched compiled browser observations | `e2ffc88379d62b092337347d1a973161ccaeac05093f17a3eddd44ea73cf365f` |
| Compiled archive qualifier | `abb40a95f118ed58c52dc70d4f8ef7823699ce185ba7cb2609a8453213735ddd` |
| Compiled layout result | `44f87307220f862901038f81d7d894f45110f062d0d0aa8ee5363fee5acf3d91` |

These checks measure documentation tag coverage, exact syntax preservation
and the exercised workflows. They do not prove every callback, destructured
property, private helper, error condition or real assistive-technology
announcement.

## Bounded native radio requirement scan

5 December 2026 · R06, R09, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/57deaad33b91365935887a94854b6f5fb3cd8bf8)

The independent radio requirement budget limits cumulative traversal
to 50,000 nodes across all groups in one inspection. The existing
50,000-node section context budget is not consumed by this pass.
The new visitor preserves the original depth-first order (including
nested nearest-group precedence); its callback does not need the
old in-control state. The separate incompleteness flag is sticky,
and the rendered inventory returns an explicit manual-review error
before interpreting or publishing a partial required-choice map.
The three focused pure tests cover nearest-group precedence,
section exhaustion, and sticky radio exhaustion with independent
section capacity.

At this source, Linux workspace: 1,659 passed / 334 ignored in
43 result rows, strict format and Rustdoc passed, Clippy succeeded
with unchanged existing Linux platform warnings. All 18 selected
actual fictional native browser fixtures passed. The 17 full native
schema oracle rows (67 fields, 9 walls, repeated inspection identical)
match the preceding revision byte for byte. The optimized Linux
executable passed 358 local compiled layout/zoom cases and all
427 JavaScript scripts. Exact selected inventories remain Rust
1,948/1,948, JavaScript 762/762 and Python 542/542; PowerShell has
28/28 at the preceding documentation-only checkpoint.

The earlier Windows source `b2734933` completed all five jobs in
[CI 47576276469](https://github.com/strmt7/smart-job-seeker/actions/runs/47576276469),
including formatting and zero-warning Clippy. The build job contains
1,785 passes / 470 ignored in 45 result rows. [Coverage
47576276405](https://github.com/strmt7/smart-job-seeker/actions/runs/47576276405)
has 1,782 passed / 470 ignored in 28 rows and artifact 15957315781
(999,868 bytes); [CodeQL](https://github.com/strmt7/smart-job-seeker/actions/runs/47576275454)
also completed successfully. This validates the earlier correction
without erasing the original failed CI record.

No native model, live employer/provider interaction, installation
or release occurred in the local candidate checks. The new source
still requires hosted Windows and final native-model gates.

| Evidence | SHA-256 |
| --- | --- |
| fmt | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| focused | `9fd24f51cfa83e2b3515b22ca68ae70cc676f889bf384e0afbd73d84efd81b49` |
| workspace | `40bb1ac1ca33e6a37b44028c524d66bd1d359cc1dc20991ce06ae3882ffd8e33` |
| clippy | `99b8d9a500515abeee651e89f40d5aca11f92abe25927814c9e1f0d67c0ac5fd` |
| rustdoc | `c6850fec5aa7365702d79aa9f905430e8134783fe3ffeeb41f4c2c664717d3ba` |
| production | `f2946597ae1f118a6982531d9786a1ab9acd5a64b0ab338e3923bb572425b14b` |
| layout | `eccb04268ab94edcd61f929f6632e9e8c52d3f4733509cea6c52743aba571ce9` |
| js | `4a68267d63d3dbd1a23d539e7be30dedab179cbbf8e8f5039c35f22496a0ad19` |
| native fixtures | `27f5d281af4cede4ae5231f7adda9e21362905cdd10748b7ef4456b997cfe2af` |
| schema oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| optimized binary | `4a9a90add8adfcc7d1a348a54b1d76c7fe7efed21c443f5683a1bd411caee0af` |
| inventory sha256 | `5429521a82727179fcc61b06bb9564176b5276341dcdc7d2d35e0f0fbe377190` |
| http methods sha256 | `ae5631db455f8ba45ce607b1805e4f08e205ecd96b983f0abdbf3e7d8d835cd1` |
| indirect review sha256 | `f4193eb0f052af260e89579e2d54416e7f479b31c19ff3de2f335f08cec067b9` |
| Earlier Windows CI log | `76fa371c1a851b4d72e7d759d1ee98482badc57cc4d05c03ff7a2f92bb3a83eb` |
| Earlier Windows coverage log | `2e9fb09b6471d0ab26a75f32e736cf42368e00772e198669c6f20311c602ad56` |

### Hosted qualification of the documentation and bounded radio checkpoints

The documentation-only source `ae545eb7` passed all five jobs
([CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47578262423):
1,785 passes / 470 ignored across 45 result rows), [coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47578262409)
(1,782 passes / 470 ignored, 28 rows, artifact 15957911325,
999,952 bytes) and [CodeQL](https://github.com/strmt7/smart-job-seeker/actions/runs/47578261815).

The next complete candidate `458164f3` with production source
`57deaad3` passed all five [CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884082)
(including zero-warning Clippy, format and 1,786 passed / 470 ignored
in 45 result rows), [coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884065)
(1,783 passed / 470 ignored in 28 rows; artifact 15958717967,
999,732 bytes), and [CodeQL](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884659).
[Dedicated installed qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884226)
began on the exact same candidate at 22:58 UTC with installed
workspace, standard-user install, reviewed form, previous workspace
and previous installation upgrade enabled. Both live-provider
options were false. At 23:43 UTC, five ordinary CI checks had passed;
the extended installation job was still in the previous-schema
upgrade step after the reviewed-form and encrypted restore steps.

| Hosted job log | SHA-256 |
| --- | --- |
| Documentation CI | `8e8b3436259fc7ee1717c7ad1149a88f14a52f8add0e3ba11aa647d03e0bae0d` |
| Documentation coverage | `caeaa83665037ff58217c511145b364656b64b85ae5b2b28517627c1d6b0432c` |
| Final source CI | `adad4d470adb867ede8e751c26dec151bbe78aeb53d0bc376768d227278c1ed3` |
| Final source coverage | `d3c67599cb0b9c7ff057cc04fe1504065535c9d681109651fa9cee4426711d79` |

### Final CPU installation checkpoint

[Run 47579884226](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884226)
completed successfully at 23:52 UTC on 5 December 2026, 53 minutes
after dispatch on `458164f3` (production source `57deaad3`).
All five jobs passed; the main Windows job has 1,787 passes /
470 ignored in 46 result rows, including the selected reviewed-form
journey. Formatting, zero-warning Clippy, build, encrypted restore and
standard-user package qualification passed.

The prior-schema executable was built from `42302dc`. Both the upgraded
and fresh CPU installations reopened 14 files, five PDFs and nine
verified packet files per qualification; their reviewed DOCX and PDF
originals remained unchanged and terminal results replayed. The
verified Chromium and Office tools ran under non-administrator accounts.
Each installed executable passed 90 viewport cases, for 180 total.
Fresh repair and interrupted repair preserved the staged replacement and
default shortcut. Uninstall and disposable profile/account cleanup passed.
This run did not enable either live provider, separate offline PDF setup,
or a standalone reviewed-export qualification; it did not use a native
model or publish a release. The earlier offline PDF setup evidence
remains separate. The final native bundle, held-out scoring, and target
workstation resource checks remain open.

| Evidence | Value |
| --- | --- |
| executable sha256 | `8dd2ff556272d3d39ff4a7ce01712a20fbb693ca74085c47d66f3c9a360fa267` |
| previous executable sha256 | `23647f60c3b9fd3a68e0fd41896551ea6ec6622c9066c4abcc8dc3850075e508` |
| previous bundle sha256 | `be9df09057d58671f381fb67113d9e2e299a20a90256bf38fd571dab62df1d40` |
| upgrade bundle sha256 | `92012aa2e1ce6c3f3814550c1c9430f845c92d59f2e7f0500b6b62d4da0587ad` |
| fresh bundle sha256 | `2c9f4059ac812d7afebf7517b043054fc69d2471d8525e43e2f6f3caba232e9e` |
| upgrade viewport sha256 | `a46961d53625fc1d7aa6f2c7cfa54309ff45ee4b71aee434863482a10d542b94` |
| fresh viewport sha256 | `7cd18eb3323e38b2aefcf76375ef3dcf3dd2fe6ecfd8c84d32de9754033b72fc` |
| log sha256 | `e9cfd6c86a38e8c0221b2d1a6735696cb2a6c9bb57e8771de2dc8817e2b9e1b2` |
| layout artifact id | `15959114740` |
| browser artifact id | `15957588954` |

## Form editor ownership and accessible selection status

6 December 2026 · R06, R12, R13 · [Refactor source](https://github.com/strmt7/smart-job-seeker/commit/0954758acd208fff61c2c84a95d74d32a9f311fc) · [Status source](https://github.com/strmt7/smart-job-seeker/commit/01be8a4c2faa833849f7e71490ee73cebaed2180)

The large review renderer previously used one compact 9,800-byte
statement for every suggested and manual answer editor. Six smaller
documented owners now handle typed text controls, multi-selection,
suggested and manual fields, draft controls and the editor projection.
The review session retains the original fill, attachment, replacement
and navigation ownership. On 200 fields with reversed suggestions,
the former per-field lookup reads 20,100 selectors and the new index
reads 200; the fixture preserves field order and the first matched
suggestion. This is a measured operation count, not a runtime or model
speed claim. The cap of 100 selections per field and 40 choices per
displayed page, original payload order and the sorted replacement
comparison remain intact. The [Map reference](https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/Map),
[HTML select reference](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/select)
and [WAI grouping guidance](https://www.w3.org/WAI/tutorials/forms/grouping/)
were captured from their public primary reference pages (HTTP 200).

The first matched compiled Linux browser fixture uses nine fictional
captured fields, four suggestions including a duplicate selector and
85 multi-select choices at 1280 and 412 pixels. The before/after values,
repeated-field selection, typed date and number, filtered selection,
saved-letter control and all action counts matched. A new isolated UI
test checks 105 options, the rejection of the 101st selection, filter
and page changes including no matches, payloads and the indexed case.
The initial full JS run found three formatting-sensitive source checks;
the assertions now tolerate whitespace while retaining their behavioral
checks. The initial browser fixture omitted the now-required inspection
task binding; the corrected identical input ran before and after.

The next checkpoint gives the changing range/count message the
status role, preserving the static selected-value summary.
[WCAG 2.2 status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)
supports communicating updates without moving focus. A paired real
browser test verified keyboard toggling, filter focus, the same
count text and the addition of status to the browser accessibility
tree at both widths. This is not a Windows screen-reader test.
Both optimized builds passed 358 compiled layout/zoom checks each
and the final full JS suite passed 428 scripts. No form fill,
attachment, draft, external request or model start occurred.

The measured first-party inventory is 993 files, 321,830 physical
lines and 15,226 function/callback spans. All 587 top-level and
181 nested named JS functions have contracts; Rust, Python and
PowerShell are unchanged. The HTTP inventory remains 245 server
addresses, 204 explicit method/path pairs and 252 explicit calls.

| Evidence | SHA-256 |
| --- | --- |
| before | `9a27e9682ccc1ec652037d6cf1a47d717eff65ce41d31000a4b0d278b3c7411f` |
| after | `1d0d25a42104c87a7a0222b879880331fd0572dc0d2f69242d4fc166d0bbb3a6` |
| a11y-before | `993a47732e91973b745988c0f1887d80cccc6f72074fb0327fdfa49c15cc464d` |
| a11y-after | `464e64efcea94e033b1ea2e630cec39307e4ac4c03bdbb0f530afae8fe99b495` |
| js-initial | `606b2305d592ae4ad1e3f18ad6ed54293305db74f63f112b483814ede6380b9d` |
| js | `0a071eea7309f810df5b6b4bb3541cf748e91bca972ab4203528cfbc71646928` |
| a11y-js | `d936011e0fe1f61e08a6e9b0f99e2d4ea9da530fe9156802adf5a9018fda62d2` |
| layout | `98dab978b582bf02ac0c0443033a53a8272f11426dc83d8873521cc77613c73e` |
| a11y-layout | `f9285cc8c978daf4f28a7e5582680e0b621c1cfa11af4cc34499189864730a52` |
| before-initial-context-failure | `3e65550ff0bd8108c26ab38ce18a7a931153b55918844bf58c85298b84184317` |
| build | `21502acee2c15a1ec7468128f68b8462026c54d490574a60c6e35401b1715268` |
| a11y-build | `a93323d0a748668366f7dd0434adf166ab0e041e1e3aa5b89e79fad4e236618f` |
| research map | `08a3ae3de4eb6ae43479340f9645417421e70c740c63bfe231c752ed593aecba` |
| research select | `27950085a5bc1cc2e733168d0168be58d8fd5249f25a08611cdfdc8e7df309bb` |
| research grouping | `5bff8a644f5b8774e19ec52b3eaebece8a896a20157bdf50698e47a176379398` |
| research status | `bc29e98c180b4009f344e4b612d41ff97b5a4aa5bde9e6ca966d0a0044d32e67` |
| compiled refactor | `61baf72907bd817f675685ba72df807c7622c52c816d71cc115e0c7e97aafd4a` |
| compiled accessibility | `391855d5e87b05242202be966db9804c732f59723a5df0b6be617fa2fc1622f5` |
| inventory sha256 | `55f4ac261723d7e90f4e549e9d50b75afa9fabc28ba3979f519451221b95e1ad` |
| http methods sha256 | `030dc7f5ccfc43f13a214ff19acd0dd609bfa2f6ded03a645b955b6e830b3dcf` |
| indirect review sha256 | `d7bf90023638b1205a0fcde4a41d6bf149d2417f4842059176440c8a2f2d129b` |

## Saved preview owners and compiled interface qualification

6 December 2026 · R06, R12, R13 · [Readiness correction](https://github.com/strmt7/smart-job-seeker/commit/8c206cf7af0fc8961a812997569bbf0381cd315b) · [Preview source](https://github.com/strmt7/smart-job-seeker/commit/ca6c6a4a76c1f21a822b9754143f9a700044d1c8)

The original interface pass runs the unmodified checked-in history,
saved attempt review, image viewer and visual follow-up scripts
against the optimized compiled Linux app at `01be8a4c`, in a disposable
mirror with exact script bytes and read-only linked source paths.
It passes 53, 10, 21 and 70 cases respectively without model or
employer actions. The separate saved-question-only script initially
tried to read its job while the app still reported “The workspace
is opening.” Its startup reader now matches the complete workspace-ready
announcement, rather than the opening listener; the new focused check
covers a partial line, unrelated log line and full LF and CRLF.
The corrected script passes 11 fictional saved-question cases on the
same optimized executable. The Linux direct script check does not
claim the Windows wrapper's runtime provisioning or containment.

The new static saved-preview header, technical research and document
inventory owners preserve the original 7,588 bytes of header code
when inlined in their original order. The remaining `previewView`
declared body falls from 501 lines/36,511 bytes to 408/29,075 with
direct branches 67 to 18. The final optimized app passes the same
70 visual follow-up and 11 saved-question cases; their case arrays
match exactly and the saved-question report bytes match. The
429-script suite and 358-case compiled layout/zoom suite pass.
The original failure receipt remains retained. The five interface
suites are CPU checks; no independent native model quality,
actual screen reader, employer or release action was tested.

The read-only artifact audit used six explicitly retained run
receipts with separate ordinary copies. Five verified and the
failed saved-source receipt was protected. Every original and
retained digest matched the inventory after the dry run. Nothing
was deleted. Current structural inventory: 994 first-party files,
321,893 physical lines, 15,230 function/callback spans, 587
top-level and 184 nested documented production JS declarations.
The Rust/Python/PowerShell declaration inventories are unchanged.

| Evidence | SHA-256 |
| --- | --- |
| candidate history | `435ff5fb61563eb1542073a5c25ee5417a0e0309501b1f0407d06e0c4ee8d8a8` |
| saved review | `cf3edeeb25c02431bc432fccf8297efc100babba0071747fc4b7167d11352ecf` |
| image viewer | `657d4ad22600d557cdbe50ebc9f6c991aa0909c0525acc9590f1cd7d26fb38ff` |
| visual before | `1969f7dbc31d1542e5b78115581a2ace77716aa69cd74239037ff7489bf10d44` |
| visual after | `86a55d17f9b8e50a874a99c6c3807663eaf8351e5c512717a171b07b65d0acab` |
| question initial failure | `b0eac94dce399df58fd9cc9cc9e131d11a5d98e0c9dce5554bae9476bf517c1e` |
| question before | `2f892777685af0d956948bd107aaa318098054ad000cda8cc88e03a4aee1e9ad` |
| question after | `2f892777685af0d956948bd107aaa318098054ad000cda8cc88e03a4aee1e9ad` |
| retention audit | `4e1a183ed1527c4c56029c010b7de076899ee71f2470f523431fb5768b5318e4` |
| retention inventory | `ece403d2417fe002decfa8631b8837aecf1421cae4d4556ff8de7ada683f70e1` |
| js | `9b38bcbb3f46c1c95f96c7961d3de1835a80cd2e2c1f8e55d70df2ea372bfcea` |
| build | `a8620a684352e7b21084a6b9f308da4cab9fd5f1a1f74aae640950c6fed2295f` |
| layout | `36a248b9e3e51f2755dd9afb97685265b8bfa76b97abb6ca8cd570a09ba4511a` |
| original header | `d28755a1eaf56c11fbb94e508ea9c30c70945a053dd9a929357202aba188cf48` |
| optimized candidate | `566076c1b0a84d6d82f030645f8852cda4828354ba0277bdaf6c1f6903129ec6` |
| inventory sha256 | `8cb7bceed238642d13a9cc29aab3ec9e5765e929abf8feafd6b38bf2835c78b5` |
| http methods sha256 | `74f14c2bafe07e128f1d6c95fd2998f48f3437b75cf7a78185a72949096cbd84` |
| indirect review sha256 | `72175b6ecb311cdab6624ab74fa028f080a659b13a1a756c35d27f7ba628ed89` |

## Rendered accessible-name qualification

6 December 2026 · R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/f02485cbba5eb85e834113e2c2b3dec900835df6)

The independent accessibility-tree check on the optimized
`ca6c6a4a` Linux app samples five workspace views and the opened
job-search tools at widths 1,280 and 412. It reports 322 enabled,
exposed focusable-control observations in 12 basic cases and 1,110
in 12 expanded-panel cases, none unnamed. Observations may repeat
the same control across views; they are not unique control counts.
The initial fixture incorrectly expected a dialog rather than the
existing focused search tools; its corrected input is retained.

The tracked layout qualifier adds ten representative native
tree observations (five primary views at 320×568 and 1,280×960,
100% browser zoom). It includes enabled exposed focusable controls
with the tested native interactive roles, including disclosure
triangles, and rejects an empty or unnamed set. The full and
viewport-only runs each observe 438 controls, no unnamed controls,
and pass the 358 and 90 geometry cases respectively. The 18-case
quick viewport run intentionally has zero semantic samples.

The Python receipt validator now requires the exact ten labels,
positive integer counts and no unnamed roles, or the explicit
empty quick matrix. Focused tests cover missing, duplicate, wrong
label, zero-control, unnamed and malformed records; the actual
three compiled receipts were accepted. The full JS suite passes
430 scripts. The full Python 3.13.18 suite runs 221 tests, 201
pass and 20 platform cases skip. An initial invocation under the
system Python lacked the required standard-library API and failed
five unrelated backup tests; the supported interpreter passed
without source or assertion changes.

The previous field-editor hosted coverage at `0aa05cd8` passed
1,783 tests / 470 ignored across 28 rows
([run 47586329994](https://github.com/strmt7/smart-job-seeker/actions/runs/47586329994),
artifact 15961068385, 999,752 bytes). Its ordinary CI was still
running when this record was written. The new qualifier is
development-only; the compiled production source remains
`ca6c6a4a`. No actual assistive-technology, model or live employer
qualification was performed.

| Evidence | SHA-256 |
| --- | --- |
| basic browser tree | `a1c1d934cc2ae8ec03e6be161611e698dde6895e392141ba7251352f5df87119` |
| expanded browser tree | `fe4bf33195f981e48f242b6136d7b9832bd244144ad5bc044b8bc3ae0413fed3` |
| initial fixture mistaken dialog | `7526e0f66bc1158262c8c60244cde5f0e8ce3cd39572bde77dd779de7dd66dc1` |
| compiled matrix | `1413008b536c21206812815f016f0b59812d033013ca7676fe8fab4bdc4f8831` |
| viewport only | `2b0f5ba6b960ed989e17b0e12b4b443ab10ce7e2ff0a7a523e6ae5b226f53cde` |
| quick viewport | `a27c813782692579a7b19f5912d04c9d6bfb16c7de8460065edbd565478eaf83` |
| js | `2229ea15154c62838fdd30314177579dffc67ae5d0dd45bd0c2f7e1a5985489f` |
| focused python | `853e6e1bd26ce317f072e23bbb00ac1e0bea8796362f0beb4cac23a1a2eaa720` |
| python full | `055292279182f5eb7b64232758da2a86035b4b84bf8ad1420169d537a6a00725` |
| python wrong interpreter | `4fce383982a219f9b7ad6dd291958e92a04d6aae5e9b8879ad117e63ffabfece` |
| inventory sha256 | `8dda9e7d88e30071e53b8e26c9ba3900521063f3d946c316bcb28102979b1637` |
| http methods sha256 | `ac5dc7b0411d18902f25ed9fc45604628313b6de850a5a07ed08389abf698ab9` |
| indirect review sha256 | `0178f19788fa7341c098f4e7888f5d3471a105d825f90ee8bad58afcb6a39f8d` |
| Earlier form-editor hosted coverage | `11c808f4d1aa9822ff6fde2c6e9fafe766befd662635deefa1e4bf6f51e06ebb` |

## Hosted large histories, ranked workspace and reviewed export

6 December 2026 · R06, R10, R11, R13

[Run 47584948432](https://github.com/strmt7/smart-job-seeker/actions/runs/47584948432)
passed all five jobs on `4cf0563b` (production source `57deaad3`).
The optional inputs requested large histories, durable ranked pages and
the installed CPU bundle's separate reviewed-export check, without live
provider checks, previous upgrade or standard-user mode. Its main
Windows job contains 1,787 passes / 470 ignored in 46 result rows.

- The 4,051-record saved history checked 82 pages at a 213.76 ms
  median, preserved insertion/restart order and reopened the older
  exact PDF review. The cold copied workspace retained 16,504 files,
  16,502 directories and 3,745,574 bytes. The 16,501-attempt role
  resumed at entry 1,024 after interruption, checked 331 pages,
  rebuilt changed membership and reopened the exact saved attempt.
- The encrypted ranked workspace held 120,000 fictional jobs,
  48,000 automatic fit candidates and 183,296,000 database bytes.
  The cold page was 1,992.43 ms; reopened published order was
  214.5 ms, and the independent control progressed during the cold read.
- The installed administrator CPU bundle verified the standalone
  reviewed export (one test using bundled Office and PDF Python),
  90 packaged viewport cases, repair and uninstall, and restored
  14 files, five PDFs and nine verified packet files.
  This is separate from the prior standard-user upgrade and
  interrupted repair receipts.

The exact binary digest is `df69409a8020179530980265c02617652edb48d34ae4f7f1ead531858ada73d7`.
Package digest `0997d296d69786f0c4ad6939470d1205392883cd5c6d29c1ebd8f2c9d6033a6a`.
The layout artifact is 15960939087 and the browser observation
artifact is 15960206320. The decoded hosted log was retrieved
through the GitHub connector and its retained UTF-8 SHA-256 is
`35b2af97b5898e7f4fcd6f48714c0b2ed23241e3d63a9b9cce564f522142cc25`.
The installed offline PDF setup, native-model and target
assistive-technology/resource gates are not claimed by this run.

### Hosted field-editor CI follow-up

[Run 47586329638](https://github.com/strmt7/smart-job-seeker/actions/runs/47586329638)
completed all five jobs successfully at `0aa05cd8`: 1,786 passes /
470 ignored across 45 result rows, format, zero-warning Clippy and
release build. The retained connector-decoded job log SHA-256 is
`296e1769af94a61687abaad4625a442177c62d8da4df77096fc50b0794766a88`.
The current saved-preview and qualification-tool source remains a separate
candidate for hosted validation.

## Exact-source Linux CPU requalification and target interaction plan

6 December 2026 · R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/6281b1da0bdd33a776c35f17a0c5e340ee29df64)

The full Linux workspace at the latest pushed candidate completed
1,659 passes / 334 ignored in 43 result rows and formatting passed.
All 18 selected native Chromium form fixtures passed. The 17-case
schema oracle (67 fields, nine walls, identical repeat inspections)
matched the prior bounded-radio source byte for byte. The native
model was never started. The new target Windows non-GPU interaction
runbook specifies physical display scaling, keyboard, screen reader,
installed document/settings and tray acceptance without model tasks.
It is planned, not executed: the real target desktop and actual
assistive-technology states are not qualified by headless Linux.
Four official source pages were captured successfully, including
the redirected Microsoft Narrator document.

| Evidence | SHA-256 |
| --- | --- |
| linux workspace | `e9774b02ae7321a6d1045e53eb8e2aa9ba788bbc6eb2d3568db5e0fe7e95e1fb` |
| native fixtures | `129d769809daf521aae41c82ed1ae43107e8c09f4888f550664106391d6021d1` |
| native oracle | `9a2b68e8570b223e9cd37bce7018496ca15ead28183a58f6830143354338ad4b` |
| [focus](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html) | `0471fd2ca8fe8f6f6e1fecbcb5b1efcc0d41b9151d6bf5751433e232e962538d` |
| [reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html) | `7c74da2ef6ac9dd6089e950d12483053608a41fe9fb7e859cee468f3a04e0761` |
| [narrator-scan](https://support.microsoft.com/en-us/accessibility/windows/narrator/chapter-3-using-scan-mode) | `6c9a6f8014c1f43a1bbd8a213e815a2a26418a68877a835715190e00b5e47fb5` |
| [edge-test](https://learn.microsoft.com/en-us/microsoft-edge/accessibility/test) | `deff105153887114663279324c1e23506f612a1145205cfc35e9052ebecf7bcd` |

## Exact-source Windows CPU and offline PDF qualification

6 December 2026 · R11, R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/6281b1da0bdd33a776c35f17a0c5e340ee29df64)

The ordinary [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47588524555)
passed all five jobs (1,786 passed / 470 ignored in 45 result rows),
including formatting, zero-warning Clippy and the full build. The
new compiled layout verifier reports 358 geometry/zoom cases and ten
accessible-name observations with 438 enabled focusable controls.
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47588524591)
has 1,783 passed / 470 ignored in 28 rows; artifact 15962625394
(999,727 bytes).

The dedicated [offline PDF setup workflow](https://github.com/strmt7/smart-job-seeker/actions/runs/47588584673)
also passed all five jobs (1,786 / 470 in 45 rows) from the exact same
source and separate build. A fresh non-administrator account used
the minimal package, verified a retryable blocked download with no
failed staged setup, restarted, reused verified packaged Python,
and closed both fictional workspace listeners. The controlled
offline condition was removed by teardown. Default shortcut,
repair, uninstall and disposable profile/account cleanup passed.
The workspace restored 14 files, five PDFs and nine verified packet
files; no separate installed viewport or standalone reviewed-export
check was part of this minimal bundle run. The regular layout step
again passed 358 cases and 10/438 semantic observations. No live
provider, real employer, model or release action occurred.

| Evidence | Value |
| --- | --- |
| ordinary CI log | `76c1f23f07fbf6f094a2375825a8f15d913679e43a4cc41f417f5ac958ed5455` |
| coverage log | `55e30448047ee27c00b7b40ea6aa1151087a83800881b4e263b4d838cc940472` |
| ordinary executable | `9cc3e186df0f6f7a9153303bdd4476b07021fb64fdae9fcc8f4b33790fb0b26e` |
| ordinary layout | `7d6332bf4886bc5ebf105dc69b8d878d2d86151ce57e4308d2ca912bb8cb82c1` |
| offline job log | `5159df3661b00041ba827ee9e6b9c5f898877b7d2c96b53ee07b4ee40773bfdd` |
| offline minimal bundle | `1fb9c1904a615f532b4232d4780818623ee97423e0431fcef4c361432714ba0a` |
| offline executable | `8715e072f95b60d4ec76f93c782e5db354374ca3c46498b7a9aa449553480c14` |
| packaged Python | `d4e19e9a33268fb0ce575a24ab2d4b85972524f1933df008a6befc14dce19fbd` |
| offline layout artifact | `15962169125` |
| offline browser artifact | `15961982118` |

The actual target Windows assistive-technology, DPI and tray
interaction sequence remains open. GPU and cybersecurity work
are outside the current scope; no release readiness is implied.

## Notification-area startup error retention

6 December 2026 · R11, R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/41fbaf31d34bd7c4b12ff0ab689c8e9c2dd3547e)

The tray owner previously converted both native construction errors
to an empty option, requested shared shutdown and could return a
successful event-loop result. The candidate retains the actual
icon initialization error and reports it after the loop exits;
if loop execution also fails, both error details remain. The
existing main owner requests stop and joins the workspace server
before reporting the startup failure. The original pixel-building
code matches after formatting normalization. Icon lifetime, menu
and double-click actions and the shared worker shutdown remain
unchanged.

The pinned [tray-icon builder](https://docs.rs/tray-icon/0.26.1/tray_icon/struct.TrayIconBuilder.html)
and [winit event loop](https://docs.rs/winit/0.30.13/winit/event_loop/struct.EventLoop.html)
references were captured successfully from the versioned upstream
documentation. The local Rust test compiled the exact extracted
pure result-combination function and its four assertions, covering
normal loop exit, initialization failure, loop failure and both.
Whole-workspace formatting passed. This is not actual Windows
compilation or notification-area interaction. The hosted Windows
module and regression must still be qualified; prior exact CPU
qualification remains bound to `6281b1da`.

| Evidence | SHA-256 |
| --- | --- |
| local exact helper test | `79e73dac0c98fc4d9a5aa7e5b1ab2f03030334a4291bac3898f5185abb5c22cb` |
| tray icon reference | `05ab4c7c469b0650fa5dba8061bdf1d17c337120194dacc3662077dbc2c30107` |
| winit reference | `4d0a9e80621d5576dc17cc1b00bdb821e2d1d058842480b29b1c339559db462c` |
| inventory sha256 | `e4576baa69f26619e8cf65c9ce28fb4d46a66cdd1f9b0afa9a464c8d5687b720` |
| http methods sha256 | `1752476ccd6140974dfc59ed5218d799b24c369e69a5c8a4d37f3d988131f93d` |
| indirect review sha256 | `076a2db8ff8c7a7f05461a92680318c5883d0b9eacc20c05f0c0bfc56c8aa222` |

### Hosted notification-area qualification follow-up

The exact candidate `434b9ff9` (production source `41fbaf31`)
passed all five [Windows CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/47591500765)
with 1,787 passes / 470 ignored in 45 result rows, formatting,
zero-warning Clippy and release build. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47591500767)
has 1,784 passes / 470 ignored in 28 rows (artifact 15963630981,
999,874 bytes). The actual Windows tray module's new regression
passed in both logs; the compiled layout matrix passed 358 cases
and ten accessible-name observations containing 438 controls.
Neither run creates a target desktop notification-area icon.

The preceding documentation-only `3baabd53` push had a successful
ordinary CI; its duplicate coverage run 47591083154 was superseded
by the new production push under the existing concurrency policy.
The complete prior production coverage and installed CPU evidence
at `6281b1da` remain retained; no cancelled result is counted as a pass.

| Evidence | SHA-256 |
| --- | --- |
| Windows CI job log | `415b6c4139ee1c3ded917ff6b82e391d50396cc3152e87546fe01db883b238ae` |
| Windows coverage job log | `a7b18484aa4d9c1c7b7be30ebb35a876b4417ca227355e6e17e18f5c6cd4f168` |
| Optimized Windows executable | `b0f9e415dcd1a05a3282529c53061df8235dfe113349c81eaa3ebab4feb6f7b8` |
| Compiled layout report | `404cfb1df0e90172e3523419c0f3b41e746038784378570989085afab9ee6a11` |

Actual target Windows notification-area, assistive-technology and
display-scaling acceptance remain unverified. The user decides
whether to release; GPU and cybersecurity work remain excluded.

## Default browser handoff and tray retry feedback

6 December 2026 · R11, R12, R13 · [Source](https://github.com/strmt7/smart-job-seeker/commit/0db8e62c8af42c070090fdca4ad1a5cdedb10a39)

The initial browser launcher and both tray open paths previously
ignored the launcher result. The named handoff owner now reports
a fixed actionable failure without echoing the local address. On
Windows an active tray keeps the same workspace and displays a
retry label and tooltip until a successful handoff is admitted.
An intentionally disabled tray plus a failed browser handoff requests
the same shared stop and returns a reported failure after worker
join. No browser is launched by the headless path. A successful
handoff only returns the normal Open action; it is not a claim
that the browser loaded or displayed the page.

The pinned [webbrowser open reference](https://docs.rs/webbrowser/1.2.6/webbrowser/fn.open.html)
and [Microsoft default apps guidance](https://support.microsoft.com/en-us/windows/apps/change-default-apps-in-windows)
were captured successfully from their primary reference pages.
The README and target interaction runbook describe the retry.

The full Linux workspace passed 1,660 tests / 334 ignored in
43 result rows, including the new injected-launcher regression.
Two local tests compile the exact extracted tray feedback and
result-combination helpers without opening a native browser.
Strict Rustdoc, formatting and Clippy passed with the same existing
Linux platform warnings. The optimized compiled app passed all
358 layout/zoom cases and ten semantic samples containing 438
controls; no model or live employer action occurred. Actual
Windows compilation, browser association and tray interaction
remain separate. The prior Windows qualification remains bound
to the preceding tray initialization checkpoint.

| Evidence | SHA-256 |
| --- | --- |
| linux | `7cd7ffd9ca9658769da88467d946ac24c0607a0a9290cc7c5d6ac23fc216e316` |
| clippy | `5ed6ba805cb65661c9bd8c61191b3e1f8bdbfe77f84bd640209de28a3889d617` |
| rustdoc | `8a340de362e34c6944ed694458087ea2aaf764bfe39ebf9ba78cc4dc758f973e` |
| build | `d818549c7fc01e4af632b4b7d197f0725f3e54fcffb27c5681ea2da7e43a19db` |
| layout | `b784d5000565b88e878240565f48fa3b7415b543b69c074a5465000a3804e413` |
| exact extracted tray tests | `8560da3d14f5b8d1f1953e87128887d9fcad4af3e64d55c1fa45d8eff8a66483` |
| compiled executable | `b810518fb515a5580ed40e456232f41abe40127098885550299144b3cda6cd59` |
| research webbrowser | `249bca96ff43f2b261810ecfe4cc0ff0ac5e457268cc717bdfad94c524e59066` |
| research default-apps | `c86db5bf4bd1d5cc643c67f1df6ce4b460ff990dea40571c78177fb463a580f6` |
| inventory sha256 | `793ee74bf01fed1969d237654576422f2b63095cecc1702eb12a8b0954d0fa0f` |
| http methods sha256 | `97950b90322a217d035fa8dad5f126baf0fd7a077d31eab8a10e9da0bac96dfb` |
| indirect review sha256 | `4cdf2a007f6165db9542312a2a4c1988067e48ca6590dce8dd83922b37817ffe` |

### Hosted default-browser handoff qualification follow-up

The exact candidate `ccf78ce7` (production source `0db8e62c`)
passed all five [Windows CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/47594924000)
with 1,789 passes / 470 ignored in 45 result rows, formatting,
zero-warning Clippy and release build. [Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47594923948)
has 1,786 passes / 470 ignored in 28 rows (artifact 15965370431,
1,000,084 bytes). Both new browser-handoff regressions passed
in the actual Windows module and in both hosted logs. The compiled
Windows layout matrix passed 358 cases and ten semantic samples
containing 438 controls. Neither run qualifies actual Windows
desktop browser-association or notification-area interaction.

| Evidence | SHA-256 |
| --- | --- |
| Windows CI job log | `a1ddb147939a0276ac98090dece825950db3e66a5fc908d6a9b98294c3045908` |
| Windows coverage job log | `f0d88eb6aa32385de7854e9add3175190e24c4877571f4d5a7e0cc9a12fd8575` |
| Optimized Windows executable | `dcd8877fc9b3501fb49fb47e7599ede1683ea61f3e168fb29de13ea1fa2b6334` |
| Compiled layout report | `ed2fb30b3ced002e6e5f872dfce9dafe9855763b641566e2551cfce924c2f2ef` |

The actual target Windows interaction gate remains open; the
preceding packaged CPU qualification, native-model exclusions and
user-only release decision remain unchanged.
## Longitudinal public board membership without implied closure

6 December 2026 · Production workspace library from `307da780`.

The 1 December frozen public board responses for Vercel and Indeed Flex
were compared with one fresh read of each of the same documented public
board endpoints. The API host's robots response allowed the board paths;
both new native JSON requests returned HTTP 200. The old and new responses
contain posting metadata rather than complete descriptions. The independent
comparison was made on the publisher's posting IDs, exact listing URLs,
employer requisition strings and internal-job identifiers, before replay.
[Greenhouse Job Board API](https://developers.greenhouse.io/job-board.html)

| Board | 1 Dec rows | 6 Dec rows | Same posting ID and URL | Earlier ID absent | New ID |
| --- | ---: | ---: | ---: | ---: | ---: |
| Vercel | 86 | 81 | 80 | 6 | 1 |
| Indeed Flex | 15 | 16 | 13 | 2 | 3 |

The 93 shared posting IDs retained their exact URLs and requisition values.
Fourteen shared rows had a different publisher `updated_at` value. No shared
requisition changed its set of reported internal-job IDs between these two
observations. Consequently this sample contains **zero verified recycled
requisitions**, not proof that reuse never occurs. The eight missing rows
were absent from the later feed, not independently verified closed vacancies.

A separate native harness linked the exact existing workspace, connector
and domain release-profile libraries and replayed the four captured responses
through the ordinary workspace discovery path with `StaticFetcher`. It did
not issue a network request. The old responses inserted 101 saved jobs;
the later responses inserted four and retained 93 existing identities.
All eight absent records kept their original observation timestamps. Repeating
the later responses inserted zero and reported all 97 rows unchanged. The
disposable test workspace shortlisted four records and archived two of the
absent records before the second intake; all four stages and both archive
revisions survived the cold reopen. All 105 saved identities and observation
timestamps matched. This is offline native-library replay, not a fresh
installed-app or employer-application qualification. The earlier private
harness crate-name and ordering-trait compile failures and the first shell
receipt status discrepancy remain retained; the final fresh harness exited
zero and checked every reopened timestamp and both archive revisions.

| Exact private evidence | SHA-256 |
| --- | --- |
| Vercel, 1 December | `4ace2f174c8f74bdb2bc6e0d372272c34900375daefd5234e9b13e8c98604840` |
| Vercel, 6 December | `3cde3d41c007d6c9e768a93f401c002d9fd04533f9c97ebe7087e60640d51eed` |
| Indeed Flex, 1 December | `1a4467d7b54eee5a9ab66dae4386428c0a3e454b7dc420e57d9dca6d09f8fa43` |
| Indeed Flex, 6 December | `a4493d45c47825dcfe9b8577d0e103dfd271ff0e1f85f7bd6b9761af29a06468` |
| Complete replay, independent labels and library/binary identities | `99602628201f2af070f7951c70b5cae16f29326d92171e4c2a6024751876593e` |

Keep these two temporal observations separate from the same-time shared
requisition and observed-destination studies. The next sample needs a
longer observation interval and independently adjudicated recycled opening
identifiers. Reapply the same overlap, observation-time and reopen checks;
do not turn disappearance from a feed into automatic closure or merge.
[Public destination evidence](../g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#observed-posting-destinations-and-shared-requisitions)

### Four additional public boards, 2–6 December

6 December 2026 · Exact workspace libraries unchanged at `34c7a880`.

The earlier 2 December board responses for Figma, Discord, HR Wallingford
and Third Bridge were retained from the public connector studies. One
bounded read of each of the same documented Greenhouse API queries on
6 December returned HTTP 200, and all reported totals matched parsed
posting counts. The host's robots response permitted each query. Third
Bridge used the same content-enabled query as its prior capture; the other
three used the metadata-only form. The independent comparison precedes
the offline replay. The prior replay times below are the retained
response-file write times, not publisher creation times; current times
are request-start times.

| Board | 2 Dec rows | 6 Dec rows | Same posting ID and URL | Earlier ID absent | New ID |
| --- | ---: | ---: | ---: | ---: | ---: |
| Figma | 136 | 132 | 129 | 7 | 3 |
| Discord | 30 | 32 | 29 | 1 | 3 |
| HR Wallingford | 6 | 7 | 6 | 0 | 1 |
| Third Bridge | 156 | 153 | 145 | 11 | 8 |
| **Total** | **328** | **324** | **309** | **19** | **15** |

All 309 shared postings retained the exact URLs, internal-job IDs and
requisition values. Twenty-four had a changed `updated_at`; zero shared
requisition strings changed their internal-job ID sets. The library replay
linked the same four exact release-profile libraries as the first two-board
study. Ordinary discovery inserted all 328 prior rows and 15 later rows;
the second read retained 309 identities, updated 14 records and left 295
unchanged. The third read inserted none and reported all 324 rows unchanged.
All 19 feed-absent records retained their original observation times, and
the 343 saved identities and observation times, eight shortlisted stages
and four archive revisions survived the cold reopen. There were no
external requests during this `StaticFetcher` replay. Neither replay
visited an application page, inferred closure or made a merge decision.

The two studies together cover six boards, 448 distinct saved identities,
402 overlapping posting IDs and URLs, 27 feed absences and 19 additions.
They contain **zero confirmed recycled openings**. Continue with a longer
interval and independently adjudicated changed requisition/internal-job
sets; do not mislabel repeat observations as recycled-opening evidence.
These are ordinary compiled-library tests, not installed-package or
held-out native-model accuracy measurements.

| Exact private evidence | SHA-256 |
| --- | --- |
| Extended comparison and library replay record | `f5bc46957b33f459fabad67f3b6353a9ef12d05452767236d521b205a1db3a24` |
| Retained comparison, current native responses and replay archive | `be88a335b667024dc5d9a92807da69021c4f604a8f9e0f4694b8f7911a4423d5` |

## Archived board membership and same-posting reappearance

6 December 2026 · Independent public archival extension · Unchanged
production workspace, connector and domain libraries since `34c7a880`

The [Internet Archive Availability API](https://archive.org/help/wayback_api.php)
returns a closest capture, not necessarily the requested date. A bounded
query of the six previously studied exact board API URLs returned four
older captures; HR Wallingford and Third Bridge had no matching capture.
A second date lookup found a November 2025 Figma capture; Vercel returned
the already retained November 2026 capture, not another observation.
Two additional, larger public Greenhouse boards (Databricks and Cloudflare)
had earlier archive captures. One current public metadata GET each compared
those exact queries. No current board from the first six was polled again.
The same-day Greenhouse robots response and the archive.org Availability
API robots response permitted their respective queries; web.archive.org's
robots.txt returned 404. All seven unique archive responses and both
current responses returned HTTP 200.
The archived responses were gzip-encoded; retain their original bytes and
headers, then decode with a bounded length and validate the reported total.
Actual archived capture timestamps, not requested lookup dates or retrieval
times, are used below.

| Board | Earliest archived capture | Observed rows in chronological order | Distinct posting IDs | Absent from 6 Dec feed |
| --- | --- | --- | ---: | ---: |
| Figma | 6 Nov 2025 | 123 → 139 (17 Oct 2026) → 136 (2 Dec) → 132 | 308 | 176 |
| Vercel | 11 Nov 2026 | 87 → 86 (1 Dec) → 81 | 97 | 16 |
| Indeed Flex | 20 Nov 2026 | 16 → 15 (1 Dec) → 16 | 20 | 4 |
| Discord | 20 Nov 2026 | 29 → 30 (2 Dec) → 32 | 37 | 5 |
| Databricks | 22 Sep 2026 | 883 → 846 | 1,277 | 431 |
| Cloudflare | 15 Aug 2026 | 305 → 539 | 750 | 211 |
| **Total** | | **3,495 observations across 17 snapshots** | **2,489** | **843** |

All snapshots were complete against their reported posting totals. Of the
3,495 row observations, 2,990 contained both a nonblank requisition and
an integer internal-job ID. Across 17 pairwise snapshot comparisons,
1,045 shared nonblank requisition comparisons retained the same sets
of internal-job IDs. No disjoint or changed internal-ID set for a shared
requisition was observed. Two Figma posting IDs present in November 2025
were absent in October 2026 and returned in the December feeds with their
exact URL, internal-job ID, requisition and first-published value unchanged.
This establishes **same-posting reappearance**, not hiring closure,
reopening or a genuinely recycled requisition.

Five shared Cloudflare posting IDs changed their requisition metadata
without changing URL, internal-job ID or first-published value: one
previously reported value was omitted, one missing value was filled and
three nonblank values were replaced. The omission retained the same
listing context. These are separate metadata observations, not independent
confirmation of different vacancies using a recycled requisition. The
existing workspace refresh contract retains a saved value for an omitted
requisition in unchanged context and accepts a new explicit value.

The native replay used the same exact four release-profile libraries as
the earlier longitudinal studies, and `StaticFetcher` for all 17 frozen
responses. It issued no external request. Ordinary discovery preserved
all 2,489 saved identities and the last observed timestamp for each,
including the two reappearing postings. Nineteen shortlisted stages and
eight archive revisions survived a cold reopen, including one reappearing
posting deliberately archived before the intervening absence. All five
Cloudflare requisition refresh expectations matched, with the original
saved identity and shortlisted stage retained. Repeating the six latest
responses inserted or updated zero jobs and reported all 1,646 rows
unchanged. The earlier four-board replay produced identical receipts on
a fresh second run; its first compile error and shell-status discrepancy
remain retained. The final six-board harness exited zero. A checked-in
fictional Greenhouse regression now covers a complete intervening feed
omission, a cold reopen before same-posting reappearance, retained first
and last observation times, stage, archive revision and identity. The
focused test and full Linux Rust workspace passed (1,661 passes, 334 ignored);
its initial exact-name filter selected zero tests and was corrected. No
production runtime code changed. No public body, private archive or
workspace is packaged or committed.

The earlier two additional boards (HR Wallingford and Third Bridge)
remain in their separate December replay. Across all eight board cohorts,
2,660 distinct saved posting identities were observed. The longer interval
and actual reappearance/metadata corrections materially extend the evidence,
but still contain **zero confirmed recycled openings**. Keep genuinely
recycled employer requisition evidence independently adjudicated; a missing
feed record does not establish closure and a metadata correction does not
prove a new vacancy. This is compiled-library evidence, not real employer
application behavior or installed-desktop acceptance.

| Exact private evidence | SHA-256 |
| --- | --- |
| Complete comparison | `13552b37fe8af65ea22109c22ecd83a712f636f0111b3c6c9a4176b3f75b16e0` |
| Frozen replay input | `cf4377abe2e28a307b767f9478cd4fe2f858ffdf81c2540b41025ebeb77d1571` |
| Native replay harness source | `a99afc38f83e54f80ca5cbe9cc6a5f319877def644dbce2af8917cc8645be0d5` |
| Native replay executable | `6ac4d17f33fd58c9235223dd77f51883d6a4aaa7108f08c88f91aa95f347853f` |
| Six-board replay receipt | `782d2ace9dd71455efec4d42a8ef75a8f9c078bd172e8c9d4ae0c75c4a128159` |
| Primary archive API guidance capture | `984e5256905b6e307f44a7e6fd577de152364ca8ad8c5d780afe2308c73ae4a0` |

## Fresh standard-user CPU qualification after the publisher review changes

6 December 2026 · Exact hosted source `a3339672` · Production code `307da780`

The ordinary push CI and coverage passed on this source. A separate workflow
then enabled only the installed CPU bundle, fresh standard-user install and
reviewed fictional form journey. All five jobs passed. This qualifies the
new startup and publisher-review code in a fresh hosted standard-account
package; it does not exercise an actual target desktop or perform a real
application. Native-model/GPU work and live provider checks remained disabled.
[Installed CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47604011603) ·
[Ordinary CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47602048391) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47602048389)

| Observed scope | Result |
| --- | --- |
| Workspace tests and reviewed form | 1,790 passed, 470 ignored in 46 result rows, including the separate one-test fictional reviewed prefill fixture. |
| Default installation | Fresh non-administrator account, default program path and shortcut verified. |
| CPU tools | Bundled Chromium, LibreOffice and PDF tools verified; source-bound conversion, extraction modes, rendering and preview replay passed. |
| Closed restore | 14 files (36,151,944 bytes), five PDFs and nine verified packet files; profile and manual-review attempt reopened. The 10,482,875-byte PDF packet and 14,346,385-byte unsent draft remained bound to the restored record. Two tracker rows, including one archived record, exported identically. |
| Reviewed template changes | DOCX plus PDF outputs and PDF-only output replayed; original templates remained unchanged. |
| Repair and removal | Repair and interrupted repair preserved the default shortcut and staged replacement; restored CPU tool and executable identities matched. Uninstall and disposable account/profile removal passed. |
| Installed interface | 90 viewport cases, 10 semantic accessibility samples, 438 named controls. The separate compiled browser zoom matrix passed 358 cases and the same counts. |

The ordinary workflow ran 1,789/470 tests; exact coverage ran 1,786/470.
The separate installed run's additional reviewed-form test accounts for the
one-test increase. The installed run is not the earlier schema upgrade,
offline PDF setup or standalone reviewed-export run; those receipts remain
separately bound. Actual Windows DPI/scaling, assistive-technology speech,
notification-area and default-browser association recovery on the target
desktop remain open. No release package was published.

| Exact evidence | SHA-256 |
| --- | --- |
| Fresh CPU bundle | `9a01e71cda19a13010cf24cd242d745b4731df3d763239294eb2664d3601d0b2` |
| Installed and release-profile executable | `2d494514ce3e98de25cf7daaee31d30d5f39a1248e806b909572d6148041fe0e` |
| Installed viewport receipt | `73cd29954e30e50dd706f90daf5bf54ec268cab69dd12645650f69f2b68ecbc3` |
| Compiled layout receipt | `24b06599b09b2572a630b6f89b6ba7490d5c441072402c790382deaf0e82e20a` |
| Parsed standard-user receipt | `21fd52bebe462990113b137b9816e38fdcbd12052b4b28f60af685121e8c9af6` |
| Hosted build job log | `536f287290d7f2db7eba9b43a9b5317b75ef862e4e46073902ed8772c920ce9a` |

The observed run began at 03:35:11 UTC and completed at 04:08:51 UTC.
No real candidate data, application or email was used.

## Final exact-source standard-user CPU qualification

6 December 2026 · Exact hosted source `8f7f8071` · Comment/contract
checkpoint `bad81171` · Unchanged behavioral code since `8569c450`

The ordinary push CI and coverage passed on this exact source. A
separate workflow dispatch used the same commit with only the fresh
standard-user installation, CPU bundle and fictional reviewed-form
journey enabled. The other seven optional inputs (live Jobicy, live
board compensation, large archived history, large ranked workspace,
previous workspace, previous installation upgrade and offline PDF setup)
were false. No model was started, no real employer application or email
was delivered, and no release was created.

[Ordinary CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47615873214) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47615873189) ·
[Fresh standard-user CPU CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47617494796)

| Observed scope | Result |
| --- | --- |
| Exact ordinary hosted CI | All five jobs; 1,789 Rust passes / 470 ignored in 45 result rows; zero-warning Windows Clippy |
| Exact coverage | 1,786 / 470 ignored in 28 result rows |
| Same-source installed workflow | All five jobs; 1,790 / 470 ignored in 46 result rows; reviewed fictional form fixture passed |
| Standard account | Non-administrator; default install and shortcut, repair, interrupted replacement recovery, uninstall and profile/account removal passed |
| Closed-workspace restore | 14 files / 36,151,944 bytes, 5 PDFs, 9 verified packet files; exact 14,346,385-byte unsent draft; profile and tracker export reopened |
| CPU tools | Installed browser path, bundled PDF setup, one-page fictional DOCX conversion, exact source-bound extraction in normal/layout modes and reopened preview passed |
| Reviewed edits | Original DOCX and PDF remained unchanged; saved edited outputs and terminal receipts replayed |
| Missing-key recovery | Missing key reported, read/write blocked without changing the database, draft reopened after retry; owned listeners exited normally |
| Installed viewport evidence | 90 cases, 10 semantic samples, 438 named controls |
| Separate compiled layout | 358 cases, 10 semantic samples, 438 named controls |

The installed executable matches the same run's restored-workspace,
interrupted-repair and compiled/installed layout receipts. The ordinary
hosted build has its separately recorded executable identity. The
bundle and logs remain private qualification artifacts. The installed
run does not repeat the earlier upgrade, offline PDF setup or separate
reviewed export; those exact earlier receipts remain separate.

| Exact private evidence | SHA-256 |
| --- | --- |
| Fresh CPU bundle | `3cc649a3dda6e681fb12b73663e77b2d04eb0266ca4ea95c60cdb686bffae273` |
| Exact installed executable | `0c8e166de4fcce099ade1eb9ba45d487cae644b57fa7bd09e5af68fac7abdcfb` |
| Installed viewport result | `abd8669fd4539fbadf66aa3339a7d03e215721b82d34ebe5d30bafe527cc5804` |
| Same-run compiled layout result | `a84b1d154b46f21dd8c8e9cbdec3321eb1225aa02372c3f2fc6ff0a8009fce19` |
| Full standard-user receipt | `dafa96e832ba7f03eeab250d8b7ffc98d5a28fc50eefa26903ee7b2268d314b6` |
| Full installed build-job log | `7b1a77644737e6c9724dc6b44a606497cc9a8e757e0f223d831701d277a6efa6` |
| Retained installed evidence archive | `306e585471052df97720ca22a9304071bf63242de563745eae0ec2380c126721` |

The qualifying automation observes the installed package under a
disposable hosted Windows account, not real target display scaling,
actual Narrator speech, tray/default-browser interaction, held-out
native model accuracy or a positive longitudinal recycled opening.
The [target Windows interaction runbook](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md#target-windows-non-gpu-interaction-acceptance)
and independent temporal study remain open acceptance work. The
maintainer alone decides release after those and the excluded
native-model/GPU and cybersecurity gates. Do not treat these automated
CPU receipts as permission to publish.

## Current-source native public provider qualification

6 December 2026 · Exact hosted source `21ed8311` · Build job
`146008115811` · [Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47626206809)

The separate workflow dispatch enabled only `jobicy_live` and
`board_pay_live`; the other eight optional inputs were false. The
checkout log identifies the exact source. All five jobs completed
successfully (1,790 Rust passes, 470 ignored in 45 result rows,
zero-warning Windows Clippy). Both public checks used the same optimized
Windows executable as the compiled layout check (358 cases, 10 semantic
samples, 438 named controls). These are read-only public metadata
observations in disposable workspaces, separate from the retained
[installed CPU package](#final-exact-source-standard-user-cpu-qualification).
No native model was started, no application or email was delivered,
and no release was created.

| Source | Feed results | Observed and reopened evidence |
| --- | ---: | --- |
| Jobicy | 50 | One status batch completed: 50 listings, 50 updated, 50 publisher-reported open after saved-workspace reopen. |
| Ashby | 72 | 72 with published pay, 60 with multiple tiers, 218 tiers, 471 components, no partial records. |
| Linear (Ashby) | 30 | 10 with published pay, 10 tiers, 20 components, no partial records. |
| PostHog (Ashby) | 10 | No published-pay or partial records observed. |
| Figma (Greenhouse) | 132 | Three selected details: two with published pay, one empty, none partial. |
| Discord (Greenhouse) | 32 | Three selected details: all three with published pay, none empty or partial. |
| HR Wallingford (Greenhouse) | 7 | Three selected details: all three empty, none with published pay or partial. |

All 112 Ashby records and nine separately sampled Greenhouse details
reopened. Jobicy's search/reopen and compensation's discovery/reopen and
Greenhouse check/reopen each exited with code zero and a closed
workspace listener (six teardowns). The public observations are a
point-in-time sample, not independent confirmation of active vacancies,
a complete pay census, the final application route or a recycled
opening. In particular, an empty pay result is not evidence of zero
compensation. Earlier
[Jobicy](../g1/JOBICY_AVAILABILITY_2026-12-02.md#native-windows-qualification)
and [board pay](../g1/BOARD_SALARY_2026-12-02.md) receipts retain their
own sources and observed populations. The latest temporal cohort
continues to have zero independently confirmed recycled openings.

| Exact evidence | SHA-256 |
| --- | --- |
| Shared Windows executable | `480bd8cd0cb8df3849889e8bd8aaec40b0a1fe23eef4dc1f06ae8aa22f2764b2` |
| Compiled layout result | `26a9d7f64c13cf9ef581b145050d5f314e1c154f1254eb73d4181c0675d85d6a` |
| Two parsed provider receipts (private JSON) | `7b0a4303dd811cd2d9195b2ed7ed443c8a0e8234d5671d7c29d19c5660af794c` |
| Decoded hosted build-job log (private) | `c01a2e74385746fb31e6b715ec926f183393f93ed0dc56447dafea4078bb556a` |

The provider steps emitted their final receipts at 08:32:20 and
08:32:44 UTC. Actual target desktop display scaling, assistive
technology and notification-area/default-browser behavior still need
their separate acceptance runbook; this run makes no change to those
criteria.
