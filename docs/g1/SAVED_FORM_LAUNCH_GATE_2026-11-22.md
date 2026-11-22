# Saved-form worker exit before Job admission

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

The capture worker starts with an empty private request pipe. The launcher assigns the worker's native handle to the existing memory-limited Windows Job, checks membership and commits the creation identity before sending input. If the launcher exits during those steps, the pipe closes. The worker exits on empty input before setup, filesystem writes or browser work. The supervisor verifies direct process exit and Job drainage before releasing the capture reservation. [Capture child and pipe limits](../../apps/web_app/src/capture_child.rs) · [Admission and teardown](../../apps/web_app/src/job_capture.rs)

Windows documents that an anonymous pipe reaches EOF when every write handle closes. Its engineering guidance describes the orphaning interval when a controller exits after suspended creation and before Job assignment. The capture gate keeps setup behind the request handoff throughout that interval. Admitted model and browser processes remain under the capture Job's existing limits. [Pipe handle inheritance](https://learn.microsoft.com/en-us/windows/win32/ipc/pipe-handle-inheritance) · [Windows Job creation guidance](https://devblogs.microsoft.com/oldnewthing/20230209-00/?p=107812/)

## Native qualification

The Windows regression uses the production worker entry point and launch settings in the test executable. It terminates the fixture launcher before adoption and leaves the outer test Job in place to observe the worker. The first run found a short interval when Job membership was empty while the creation-identity query still returned a record. The final regression checks both observations under a single deadline.

A separate fault probe launched the compiled app's actual worker entry point under each creation mode and waited on the exact native process handle. Both workers were initially active inside the outer harness Job. The controller terminated only the fixture launcher. The suspended worker remained active for 258.86 ms and the harness then terminated it. The gated worker exited on EOF in 9.38 ms with code 1 and no workspace open. Both fixture Jobs drained.

The compiled app passed the held progress-file test again. Stop acknowledged in 1.23 ms, the worker exited and the saved cancellation appeared after 1,110.15 ms with the file still held. Reopening retained cancellation. Ordinary preview, Stop without a tab, failed publication, changed-report refusal, interrupted preview recovery and encrypted legacy migration also passed through the normal API.

A rehearsal loaded the pinned Qwen 3.8 27B model with a native 65,536-token context alongside the isolated browser. Terminating the app emptied the owned Job in 156 ms. Reopening verified cleanup in 590 ms and admitted a fresh preview while preserving the interrupted attempt. A mismatched receipt retained the old files and held admission until its original bytes were restored. Minimum sampled available RAM was 14.89 GiB across 111 samples. The loaded check covered admission and teardown.

The Windows build, warnings-denied Clippy and 1,528 workspace tests passed. The suite ignored 657 tests, including the contained launch subprocess entry used by the native regression. The verified executable SHA-256 is `86c80674bd8f3abd000067b13eb5d37e4a65e714f2647d59452274183b212078`.

All test-owned trees drained. The final host check found no surviving owned process, browser receipt, resident model or new matching firewall event. Available RAM was 32.09 GiB. Windows service enumeration timed out. A read-only registry check found no matches among 889 image paths and the readable service DLL entries. Four parameter keys were inaccessible.

The gate applies to the saved-form capture launcher. Windows still assigns the Job after process creation. The pre-admission worker has no capture request or setup authority during that interval. Other launchers, filesystem stalls at startup or report publication, and restart recovery after partial deletion remain in the release queue. Zero applications were submitted.

| Private receipt | SHA-256 |
| --- | --- |
| Initial native observer failure | `5822823eb3565539678280cb13fd91926ebcc414f289f59d6a0c19cbba2011a4` |
| Compiled launch probe and exact process exit | `23840082ca929be4f485cb6931fed6eff253d73ca65e60221a98b08d51eb16ed` |
| Compiled held-file regression | `76ca218b57d346e55961ca0579aaa4305e0b88a3e61cfe024750b9a15504e7ca` |
| Compiled ordinary preview regression | `564fceec83c83884601c8b125b456f24ad12ed3e8b7550993961df8c2361ef66` |
| Compiled Qwen and browser owner-loss regression | `1d5b882c6dcd242623435e623e8a627cd5633de0b93e9202a11b6d8859adaf73` |
| Source-bound Windows checks | `9cd631d117d4127cdbfed52291e8c50f2e53994ce6472b48eab2bf3246c2df4f` |
| Native pipe handle documentation | `859c5cf326a411821fd3a87d0fe23080d1f9ebc514f184f40703658399a47cb3` |
