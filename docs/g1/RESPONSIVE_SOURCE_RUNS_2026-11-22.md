# Responsive saved-form preparation and reporting

22 November 2026 · [Saved-form cutover](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

The workspace owner reserves a run and returns its ID before staging documents. The worker attaches to the existing encrypted workspace under a copy of the owner's lock handle. It prepares the selected inputs, runs the contained browser and publishes the verified report. The owner commits the small terminal receipt. Stop can interrupt preparation between documents. If the store is busy, the worker receives the stop signal immediately and the app retries recording the outcome. [Capture lifecycle](../../apps/web_app/src/job_capture.rs) · [Worker workspace attachment](../../crates/waypoint_workspace/src/source_runs.rs)

## Matched Windows measurements

One baseline run at `2f3945d5` and one revised run used the same compiled local API, encrypted SQLite storage and seven synthetic inputs totaling 56 MiB. Six files passed the staging checks. The seventh contained a deliberately invalid PDF header, so the job stopped before native browser or model launch. The pending request was issued after the first staged file appeared. These are elapsed times for this matched pair.

| Observation | Baseline | Revised build |
| --- | ---: | ---: |
| Start response | 3,596.9 ms | 37.4 ms |
| Pending response during staging | 2,992.6 ms | 16.6 ms |
| Pending still showed an active run while the staging request was outstanding | No | Yes |
| Files staged before the format error | 6 | 6 |
| Owned process-tree peak commit | 42,889,216 bytes | 42,995,712 bytes |

A second revised run accepted Stop in 5.4 ms during preparation. It recorded `cancelled` with no staged PDFs and no native launch. A focused regression also verified cancellation after one staged file, preserving that file with no usable candidate snapshot. Another held a SQLite writer reservation, checked that the separate control write yielded, released the reservation and verified the terminal update. The encrypted attachment test verified the same candidate protection and workspace lock on both connections.

The compiled headless preview also verified Stop after the native child started, completion without status polling, idempotent start, recovery after owner loss, tampered-report refusal and migration of an older encrypted workspace. A deliberately obstructed summary path produced `failed` and retained the underlying worker result. These cases used a fictional saved page. Zero applications were submitted.

## Verification scope

The Windows workspace passed 1,525 tests, with 656 ignored. Warnings-denied Clippy, formatting, the canonical Windows build and nine relevant interface scripts passed. The build SHA-256 is `f37b0782a4538425c42dcafc768868666d1fe50d37e65b68de2a6ecc33329c61`.

All five owned app trees drained. The native preview group peaked at 175,132,672 bytes of commit. The host boot time stayed unchanged. The audit found 31.50 GiB available RAM, zero matching processes, zero resident models, zero retained rehearsal receipts and zero matching new firewall events. Windows service enumeration timed out. A read-only registry check found no matches in 970 service image entries and the readable DLL entries. Four parameter keys were inaccessible.

The speed comparison covers preparation of one 56 MiB synthetic selection. The native publication fault was a local path conflict. Sustained disk pressure, shutdown during a blocked filesystem call and a compiled lifecycle run with Qwen loaded remain open. [Existing Qwen context evidence](QWEN_64K_CONTEXT_2026-11-21.md)

| Private receipt | SHA-256 |
| --- | --- |
| Large-input baseline | `78c6d5f9b561d4f1e1b17b5c8e4468f90c370634085172aee0c49b1af0ef2357` |
| Large-input revised build | `26f484104fe53e7b716230fe998dc77cf46f4d644c7f6f21d58c0718ef805c83` |
| Compiled lifecycle comparison | `c9581a769b0807e66f49dc684fb99a357c1fa4679b2d783a69a74268a3e72311` |
| Source-bound Windows checks | `69f70786136486fe559c7128de511400fb890c16036d850d6aa7ded67ff3e099` |
