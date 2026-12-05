# Reopening a saved-form rehearsal after owner loss

22 November 2026 · [Saved-form architecture](../architecture/SAVED_REHEARSAL_CUTOVER_2026-11-21.md)

Schema 53 keeps the cleanup reservation for a bound request across app exit. The contained worker receives its request after the workspace records its process creation identity. Reopening records an unfinished attempt as interrupted and checks its capture and model identities and scoped browser profile on a worker. Cleanup releases the reservation only for the matching request digest. Earlier schema versions retain their outcome and report read path. [Migration](https://github.com/strmt7/smart-job-seeker/blob/6df1c4e24746ae28e3a1fdf1f5ed41f78223db1d/crates/waypoint_store/src/lib.rs#L466) · [Windows recovery](../../apps/web_app/src/capture_recovery.rs)

## Compiled headless qualification

The test used a fictional archived form and the pinned Qwen 3.8 27B default. It verified the capture, private Ollama, browser worker and browser creation identities inside the test's Windows Job. It checked that only the owned Ollama process served the private loopback port and that the native runtime reported the expected model digest and 65,536-token context.

| Measurement | Observed result |
| --- | ---: |
| Start to observed loaded model and live browser | 37.78 s |
| App root termination to zero active processes in the test Job | 155 ms |
| Reopen to verified cleanup, including startup and status polling | 648 ms |
| Native reported VRAM use | 15,133,468,261 bytes |
| Peak committed memory in the app Job | 13,384,421,376 bytes |
| Minimum sampled available physical RAM | 14.07 GiB across 118 samples |

After terminating only the app, the test observed an empty Job before invoking harness cleanup. The private listener was gone. The scoped AppContainer profile and both runtime folders were still present. With a mismatched request hash, reopening retained those folders, reported the interrupted attempt, allowed workspace status reads and refused a new preview with the ownership error. Restoring the recorded bytes and reopening removed the profile and runtime folders. The interrupted attempt and its evidence hashes remained intact. The original operation key returned the same run and a new key produced a completed recorded preview. A final reopen retained both outcomes.

The earlier runs exposed a Windows process-inventory timeout, an overly broad test RAM requirement for reopening, and an unrelated form-review message masking an ownership refusal. The final check used direct Job membership queries, separate model and reopen memory budgets, and the corrected start route. Their partial receipts are retained. The verified run required no separate profile recovery.

The same executable passed ordinary preview completion, Stop with no tab, interrupted-run recovery, failed report publication, changed-report refusal, and encrypted legacy workspace migration. The Windows build and warnings-denied Clippy passed. The workspace passed 1,526 tests, with 656 ignored. The executable SHA-256 is `b82d21e0757018e8a81ac3f0d98a4b280ca97b5df1abf2142b0cf79a97d1413e`.

All seven app trees in the final two comparisons drained. The host check found no surviving owned process, no scoped browser receipts and no new matching firewall events. The shared model service had zero resident models before and after the loaded comparison. The host had 30.95 GiB of available RAM at the final audit. Windows service enumeration timed out. A read-only registry check found zero matching service entries among 889 image paths and the readable service DLL entries. Four parameter keys were inaccessible.

The loaded run was interrupted before the model's completed form performance could be scored. The test submitted zero applications. It covers interruption after process admission and leaves the native spawn-to-assignment window and storage stalls open. Microsoft's documented Job cleanup behavior supports the containment design. Its engineering note describes the suspended launch window and assignment at process creation. [Windows Job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) · [Atomic Job assignment](https://devblogs.microsoft.com/oldnewthing/20230209-00/?p=107812/)

| Private receipt | SHA-256 |
| --- | --- |
| Loaded owner loss and reopen | `79024daf1d7eee00fb6830cd43451443bff6d0564e5fc30278eb8eebbf0b29e8` |
| Compiled ordinary preview | `4307f4e4a92f70b2c5e5c37c29b543aabb54c01f54948bba3c9085fa90afefb6` |
| Source-bound Windows checks | `2c1408771446a17fe26f5354de2f91400431d1ef69bb4d74a3b79a160d088066` |
| Process-inventory timeout | `4cbb31bfe72a806d21dcc2891cec3690c9fa545f9e8874893d0b5ef7b8d79bce` |
| Reopen RAM admission refusal | `f3276418e049a5488f09d00951b407c2a2641cbe590d72301ca6e8103f661402` |
| Misdirected start-route refusal | `eb341ee127f9a1e8bdefcaa6d4bceed8b136ad7a767bdb4d0d560b6e848be719` |
| Windows Job documentation native capture | `addc234434c6609a94bab0101a82e3213d708e2b7d46b839d49c75a7dd85b852` |
| Atomic assignment article native capture | `967649b16dee8257f0856757938dc6d9535d21de4aefa27b1a3fefcdbdab6df4` |

The initial dated article URL returned a listing. That receipt is retained separately from the verified article permalink.
