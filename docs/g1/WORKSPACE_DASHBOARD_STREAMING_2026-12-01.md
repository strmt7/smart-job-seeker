# Dashboard ranking on a populated workspace

1 December 2026. A CPU-only Linux test seeded two private fictional workspaces
through the normal job import API. The compiled app served authenticated
dashboard refreshes and health checks from the same saved databases before
and after the change. The comparison used 20 sequential refreshes per build
and workspace, with two launches in alternating order.

SQLite's query plan showed a temporary sort of rows that included the full
listing descriptions. The workspace sorted the strict results again. Ranking
now streams the input rows and borrows descriptions while it scores them.
The excluded list keeps its previous observation and listing-ID order. The
ordered store visitor remains available to its other callers. A workspace
with an empty skills list avoids building unused matching text.
[Store traversal](../../crates/waypoint_store/src/lib.rs) · [Workspace ranking](../../crates/waypoint_workspace/src/lib.rs)

Peak process-tree RSS is measured during sequential refreshes.

| Fictional listings | Median refresh before | Median refresh after | Peak RSS before | Peak RSS after |
| --- | ---: | ---: | ---: | ---: |
| 2,500 | 32.7 ms | 28.0 ms | 39.3 MiB | 36.6 MiB |
| 12,000 | 240.4 ms | 185.3 ms | 131.7 MiB | 118.6 MiB |

The same listing order, projected evidence and response sizes were observed
in both builds. A separate 2,500-listing comparison with three attested
skills also preserved the projected scores. The workspace test checks
excluded ordering, a missing description, Unicode whitespace and an exact
matched skill. These measurements describe the local Linux fixture.
[Workspace ranking tests](../../crates/waypoint_workspace/src/tests.rs)

## Saved-job archive projection

A second compiled Linux comparison used the 12,000-listing workspace and
archived 240 roles through the authenticated route. Sending defaults on every
row grew the response from 6,982,944 to 7,438,704 bytes. Sending visibility
only for rows with revision history reduced the response to 6,991,824 bytes.
Each build produced the same digest for listing order, fit scores and related
review fields. The 240 archived roles retained their saved visibility and each
process released its loopback listener. [Dashboard projection](../../apps/web_app/src/workspace_read.rs)
