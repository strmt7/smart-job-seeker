# Windows status during saved-form file stalls

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

Windows can delay an open operation until an opportunistic lock holder acknowledges a break. The workspace owner previously waited on committed report verification itself. On Windows, pending and status requests now hand committed report reads to one owned process. The reader checks the attempt identity, report bytes and digest, request binding and archive inventory through the existing verification path. The owner rechecks source and candidate revisions when it replies. [Windows oplock behavior](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/breaking-oplocks) · [Status projection](../../apps/web_app/src/job_capture.rs) · [Report reader](../../apps/web_app/src/source_report_read.rs)

The worker receives its request after Job admission, verifies at most one report at a time, and shares the read among up to three callers for the same run and receipt. A five-second verification deadline leaves time for native teardown and an explicit response within the transport deadline. Exit must be confirmed before another reader is admitted. Deferred responses recheck the shared transport buffer limit when they are ready to send. [Native launch and teardown](../../apps/web_app/src/capture_child.rs) · [Transport budget](../../apps/web_app/src/http_server.rs)

## Compiled comparison

The baseline at `1c915a91` and the final candidate used the normal authenticated API, the same fictional archive and isolated headless Chromium. The harness observed each native lock break and held its acknowledgment while exercising the controls.

| Held operation | Baseline | Final candidate |
| --- | --- | --- |
| Read the committed summary and ask for storage status on another connection | Storage status timed out in 1,315.87 ms | Storage status returned in 2.19 ms while the read was still held |
| Append the publication event | Pending, storage status and Stop response in 62.24 ms total | Same three responses in 49.59 ms |
| Read capture ownership during startup reconciliation | Pending, storage status and new-run refusal in 7.14 ms total | Same three responses in 4.48 ms |

The final three waiting status callers received unavailable evidence after the read deadline. The retained native reader handle signaled exit with the file lock still held, and Job membership returned to its original set. Releasing the lock restored the verified report. Altering its bytes still made evidence unavailable. Three further reads after restoration added no resident Job members. The initial observer assumed a single extra process and stopped on its count assertion. The corrected observer matched the reader's image and creation identity and also observed console hosts in the fixture Job.

Pending continued to show publication in progress while the event write waited. Stop reported that the run was saving. The same run completed after release. While startup reconciliation waited, pending showed the interrupted run and new work was refused. Reopening after release verified cleanup and preserved the interrupted run, its original ownership record and its operation key.

The Windows build, warnings-denied Clippy and 1,530 workspace tests passed, with 657 ignored. Two focused deferred transport tests passed. The final compiled executable SHA-256 was `01a0656260f1b89d7eb0d957d459f71361e28d9726684bd0ff0211085915aa82`.

All three final fixture Jobs drained. Minimum sampled available RAM was 31.98 GiB across 140 samples. The host snapshot found 32.60 GiB available, zero matching processes or startup and scheduled-task entries, zero browser recovery receipts and zero resident models. Two new firewall events were logged and neither matched the tested runtime. Service enumeration was unavailable. The registry fallback found zero matches in 889 readable image paths and 241 service DLL values, with four keys inaccessible. Zero applications were submitted.

This comparison covers the saved-form status endpoints and the two held write and recovery paths. Initial database opening, selected attempt details, saved question inputs, whole-workspace saturation and other native launchers remain open.

| Private receipt | SHA-256 |
| --- | --- |
| Compiled held-file baseline | `5e88edd96106ff18ba64480ddca354e72eb254edb4af7d09b1c9ed61bf97c47d` |
| Initial process-observer failure | `c0e45780b1dacfe2e12209f160aefe4bf9586117e45871b77de2df3e792ecf78` |
| Final compiled qualification | `5ad5e7cb90affc2e3f95db59e5e0d9c135e16264eef3491f2b74e573059003d4` |
| Source-bound Windows checks | `ddcc7e92ec8343f1f504d19fbf04c11f08555e9c43d0a9ff19808a331785211d` |
| Microsoft documentation capture | `66b1bcd6fa3b5e6c78635f9a36261ae991bb2d6f8de583b49acd1f897e587137` |
| Earlier documentation URL returning 404 | `04b22f856c409a1a195a71c1f3fa2378da5e208de371aa457d66d0bdc88e4e5a` |
