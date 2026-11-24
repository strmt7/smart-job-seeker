# Selected-job source status recovery

24 November 2026 · Windows x64 · Change based on `e9d67843`

Opening a job reads its latest finished source run by job identity. The
workspace still has one active source run and one Stop control for that run.
The selected job's saved evidence remains visible while another job is
running. Opening a job starts its saved report read. Closed rows skip
verification, and the view discards late results after it closes. The v57
index supports the lookup by job and run sequence.

| Check | Observed result |
| --- | --- |
| Windows application tests | 25 passed, 1 ignored. A verified source report stayed with its job while another owned the slot and after reopening the workspace. Editing its saved archive resulted in an evidence-unavailable status. |
| Store tests | 2 passed. The durable admission, ownership and contention checks ran against the updated schema. |
| Browser-script tests | 172 passed. The selected-job test covered opening and closing, another job's active run and Stop, a busy report worker and a delayed response after closing. |
| Headless Windows application | Two launches against a private copy of the preceding encrypted workspace passed. The authenticated job-status and pending routes returned the expected results for two synthetic jobs without source runs. A request with both identities returned HTTP 400. The served JavaScript matched the working files. Both Windows Jobs drained and both listeners were released. |

The Windows application smoke check exercised the idle API and workspace
reopen. The current-run and archive cases used application fixtures and
browser-script tests. The Rust test receipt precedes the frontend adjustment
that clears a stale Stop error. The compiled app receipt includes the
adjustment and precedes the argument borrow correction in the non-Windows
dispatch arm.

| Private result | SHA-256 |
| --- | --- |
| Application and store tests | `1671aef2ea46493cc298c65c92fec16dfb5060f2372f019763730433416aea69` |
| Browser-script suite | `b09303287e8f3998b1f6648ca28465ab87c69a22c8aec92cd17e48f1dd033dc1` |
| Compiled application launch and API checks | `54cc526840159ebf64f9895373da6fc7575b20dcedea17aba905ad8a6c1704de` |
