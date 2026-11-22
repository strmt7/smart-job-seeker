# Saved-form Stop during SQLite contention

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

Live status and Stop use the active capture task. The Stop acknowledgement confirms that the task accepted the signal. The capture worker verifies teardown and writes the terminal result on its own workspace connection. A busy or locked SQLite response keeps the report waiting on that worker. The workspace control loop collects completed work after the write. [Run control and publication](../../apps/web_app/src/job_capture.rs)

## Compiled Windows comparison

A separate bounded process opened the encrypted fixture database through SQLCipher 4.20.0. It acquired a write transaction after the saved-page worker's launch identity was committed and held the lock for about 3.3 seconds. The test used the same fictional archive and operation across both executables. It sampled the normal HTTP status route while the lock was held. SQLite documents that an immediate transaction obtains a write reservation and that an exclusive transaction in rollback-journal mode also prevents other connections from reading. The fixture reported `delete` journal mode. [SQLite transaction semantics](https://www.sqlite.org/lang_transaction.html)

| Observation | Baseline `6df1c4e2` | Worker-owned publication |
| --- | ---: | ---: |
| Writer held | 3.303 s | 3.303 s |
| Stop response | HTTP 400 after 118.0 ms | Requested after 26.21 ms |
| Status samples | 84 | 103 |
| Samples missing the stopping state | 67 | 0 |
| Status p95 / maximum | 26.39 / 105.26 ms | 23.39 / 25.34 ms |
| Lock release to observed durable cancellation | 612.81 ms | 261.87 ms |

The original reproducer also saw a Stop error at 102.11 ms and ended when status lost the stopping flag. In the sampled run the baseline stopped the native worker and eventually saved the report. Its HTTP error and later progress misrepresented separate stages of the same operation. An earlier candidate build acknowledged the same Stop in 1.4 ms and retained the stopping flag in all 96 replies. The table records the final, formatted build.

With the new executable an independent exclusive transaction lasted 3.301 seconds. Stop was acknowledged in 1.26 ms and all 98 live status replies retained the stopping flag. Status p95 was 24.78 ms and the maximum was 26.07 ms. The exclusive path also checked the pending route and a repeated Stop. The terminal cancelled status was readable after release and reopening in both lock cases.

A separate check terminated the app after it staged the stopped report and while the writer still held its transaction. Reopening returned `interrupted`, retained the exact staged bytes and returned the original run for the same operation key. Ordinary preview completion and Stop without a tab, publication failure, tampered-report refusal and encrypted legacy migration passed on the same executable. Zero applications were submitted.

The Windows build, warnings-denied Clippy and 1,527 workspace tests passed. The suite ignored 656 tests. The candidate executable SHA-256 is `111b96ba97a8387a7137ac0ff21519184133d6406e08946749517d0d202d9db8`. All test-owned app trees and lock holders drained. The final host snapshot showed 33.20 GiB available RAM and zero resident models. There were no scoped browser receipts or new matching firewall events. Service enumeration timed out. A read-only registry check found no matching entries among 889 service image paths and the readable service DLL entries. Four parameter keys were inaccessible.

These measurements cover live capture status and Stop with a competing SQLite writer. Historical report reads, file operations that stall inside the native supervisor and sustained whole-workspace load still need qualification.

| Private receipt | SHA-256 |
| --- | --- |
| Initial baseline failure | `0c49b7b75fbcc9d1ed0a7df23ee7df9c279730664d6aa36b214e37a8e91dcaf9` |
| Sampled baseline | `4c937d536ac31205657fcddad0d50687fc25576f342739942aa907db8fb44366` |
| Earlier candidate writer contention | `298850bef1ba37cd0cd6afed169e8b244fddfbaddab01ff065ebf7ec1d50709b` |
| Final candidate writer contention | `816e5cb5f2831cd71ad352ba4bfa7fc6bb46d0c0d47a58c4e284ce8adad86847` |
| Final candidate exclusive lock | `b07fdec23f6d1b47f24c60595af63f563149bbe3f181d63800f437d7703561b5` |
| Final candidate interrupted publication | `03be8dcbd7399bfe216f088b132e7e0db0bc5755c3239f4aac52fb07d245bf64` |
| Compiled preview regression | `ca0ed2b9abdfd704dcc4db98b31575a9ee6ab7bc319c8020aeb46d61659d1f70` |
| Source-bound Windows checks | `8bda16d0fe82270237f197881b0a2aa6f019020364047034adfef1b530193a06` |
| SQLite transaction documentation | `a5f7c81cccaa9200de1a39a166611704660605101c43ac8e1d5b9fc9840fc30d` |
