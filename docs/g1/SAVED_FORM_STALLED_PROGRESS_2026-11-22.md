# Saved-form Stop while a progress file is blocked

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

The contained capture process now sends task-bound progress over its existing diagnostic pipe before writing the phase evidence. The supervisor bounds each notice, accepts only the capture's run ID and known phases, and leaves terminal publication under the owner's control. The final stdout receipt and the report digest retain their existing checks. Saved phase files remain available with the attempt. [Capture supervisor](../../apps/web_app/src/job_capture.rs)

## Compiled Windows comparison

Both executables opened the same fictional saved-page archive. The harness acquired a Windows level-one opportunistic lock on the fixture's `phase-saved.json` and observed the native break notification. It held the handle open past Stop. Windows documents that an incompatible operation waits for its oplock break acknowledgment and that closing the handle acknowledges the break. [Level-one oplock](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_request_oplock_level_1) · [Acknowledging oplock breaks](https://learn.microsoft.com/en-us/windows-hardware/drivers/ifs/acknowledging-oplock-breaks)

| Observation | Baseline `5e8b1430` | Pipe-based progress |
| --- | ---: | ---: |
| Stop acknowledged | 0.84 ms | 1.65 ms |
| Native process during the held break | Still alive after 1,103.08 ms | Exited before the handle was released |
| Verified cancellation and saved report | 125.15 ms after releasing the handle | 930.85 ms after Stop, while held |
| Cancelled outcome persisted after reopen | Yes | Yes |

The baseline supervisor reached its phase-file read and stopped making progress until the handle closed. In the rebuilt app the worker reached the held write after rendering. The UI received the finishing phase while the write was still blocked. The exact worker creation identity had exited and its scratch folder had cleared when the saved cancellation was observed. The same operation key returned the original task.

The earlier candidate probe allowed 12 seconds to reach the held write and expired during rendering. The reopened fixture reported interruption and removed its scoped browser profile and scratch directory. The final run reached the held write after 15.83 seconds. The retained early result and cleanup receipt document the test timeout.

The same executable passed ordinary preview, Stop without a tab, failed publication, tampered-report refusal and encrypted legacy migration on the normal API. The Windows build, warnings-denied Clippy and 1,527 workspace tests passed, with 656 ignored. The executable SHA-256 is `cc4081719ef2d8a87d6ba161c86af49f1b3e1b56064acc544ab429068ab56bc1`.

All test-owned app trees drained. The final host check found zero matching processes, browser receipts, resident models or new matching firewall events. Available RAM was 32.18 GiB. Windows service enumeration timed out. A read-only registry check found no matching service entries among 889 image paths and the readable service DLL entries. Four parameter keys were inaccessible. Zero applications were submitted.

The measurement covers the phase-file stall and the saved-form Stop path. Native startup, report publication, and recovery can still encounter other filesystem stalls. Interruption before Windows Job assignment and cleanup that has already been partially deleted remain open.

| Private receipt | SHA-256 |
| --- | --- |
| Baseline held-file qualification | `29a687d20b2cd34b4cfbb6dda3031936cf3c2ab05f31bdb19626fba92917c388` |
| Initial candidate observation timeout | `1af68a1522294998c22b5e6097d40424373d8ba7376524c1e350f032a7cc442e` |
| Recovery after the timeout | `f3d4dac7e654193bb2f568106435fdc6f77d3f7ee120b8633080dacd529a569e` |
| Candidate held-file qualification | `53e58a3317e958b3ddfbde12871ab367da4eb9dd26eec6cbdd29b2ce15f81632` |
| Compiled preview regression | `1d9ee53a543feacf69c91dfbce7fd5b1adc55db00585368dfd6fcc5a5e5cc51e` |
| Source-bound Windows checks | `8b954a2af9cdbea1be6e96646beb4f7225bf843901e73b5d797b6dbc09aeb1d5` |
| Native level-one oplock documentation | `603dbbe936e3f71be19c1f0e3c111f36156f788d837c06ac419303d3090a734a` |
| Native break-acknowledgment documentation | `edf6a2bb3c8904491b7a1b7343b074a39a358a5814b3f7d0dc22c7e5271c45f9` |
