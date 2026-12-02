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
