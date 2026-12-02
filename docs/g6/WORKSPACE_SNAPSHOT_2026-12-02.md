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

The baseline source is `6ac4d368`. Baseline and candidate Linux executable
SHA-256 digests are
`ac4fa1905cf3290c3718fd99c23d95d5c503fab114c93dfeb61f5474968cf38b` and
`f1f6b8551d1db1d70ec81dd03765c863a3715440c51b0014bbd850f9b3673407`.

## Next steps for large workspaces

1. Trace refreshes after a profile edit, an archive decision and a fit result.
   Measure server work, JSON parsing, DOM work and requests separately. Include
   500, 5,000 and 20,000 saved roles and a long multibyte description.
2. Keep the saved job ID as the selection and application-history key. Design
   an indexed page cursor only after defining which workspace and ranking
   revision makes its score and tie-breakers valid. Store or compute the
   stable sort key consistently before evaluating keyset pagination.
   [SQLite scrolling queries](https://www.sqlite.org/rowvalue.html#scrolling_window_queries)
3. Keep the current role selected across a profile change, archive update and
   a page transition. Exercise bulk selection within the visible results and
   manual assessment of a role outside the search criteria. Verify that
   revised counts and recovery messages are announced without moving focus.
   [WCAG status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)
4. Compare the same workspace and interaction trace before and after each
   change. Check exact rows, unknown criteria, out-of-order reads, restart and
   reopen of an archived job's saved files before changing the default path.
