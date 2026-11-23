# Closing during local tool and model setup

23 November 2026 · Windows x64

The app retains the PDF setup, package repair, model installation and runtime
startup workers until result collection or shutdown. Closing the app first
signals all four workers, then gives them a shared 20-second window to finish
and confirm their exit. Package setup closes its private Windows Job and
checks that its descendants have exited. The portable PDF bootstrap downloads
the four pinned artifacts through contained workers so closing can interrupt
DNS or TLS waits. The parent still verifies sizes and digests before activation.

Native Qwen setup preserves its resumable files and removes its installer
scratch after exit. The legacy pull path preserves streamed progress and
closes its own connection when the app exits. The regression fixture observed
the connection close while the fixture server remained available.

## Compiled Windows qualification

The supervisor started the built app with `--headless` in a Windows Job and
opened a fresh encrypted workspace in a private profile. It closed the
app's lifetime pipe while the package and model stalls stayed in effect.
The app returned exit code zero in all five sessions. The supervisor confirmed
empty Jobs and released workspace listeners before closing its Job handles.

| Case | Observed result |
| --- | --- |
| Portable PDF bootstrap | Installed and verified its private interpreter from a clean profile in 6.058 s. A repeated status request returned the same receipt. |
| Stalled llama.cpp package repair | A loopback proxy held the CONNECT to the pinned archive host. Storage status responded in 21.423 ms. Exit took 0.146 s and released the Python worker and connection. The PDF pointer was unchanged, the failed setup stage was retained and the llama.cpp pointer was absent. |
| Package repair after reopening | A fresh repair downloaded and activated the pinned runtime in 4.992 s. Independent readback matched all 50 inventory digests. |
| Stalled native Qwen import | A held NTFS file lock blocked the owned installer on the fixture projector source. Storage status responded in 34.357 ms. Exit took 0.237 s and reaped the Python worker. The retained 64 MiB partial file matched its prior digest, the pair was unpublished and installer scratch was removed. |
| Native Qwen import after reopening | Reused an already staged complete weight file and copied the remaining 864,037,568 projector bytes. The restarted installer verified both pinned artifacts and published the 14,077,539,936-byte pair in 29.948 s. The original fixture files were preserved. |

The first pass verified portable PDF setup and stopped at a fixture assertion
that expected HTTP/1.0 on CONNECT. The repeated pass accepted either HTTP/1.0
or HTTP/1.1 for the exact pinned host and completed the full sequence.

## Build and host observations

The Windows build, warnings-denied Clippy and workspace tests passed with
1,551 passed and 666 ignored. Minimum sampled physical RAM available was
30.78 GiB. The largest app Job peaked at 181.50 MiB committed memory. The
closing audit measured 31.57 GiB available RAM and found zero matching
processes, startup entries, scheduled tasks or resident Ollama models.
The service query was unavailable. The read-only registry fallback found
no matches across 889 readable image paths and 241 service DLL paths, with
four inaccessible keys. Both newly observed firewall records were CrowdSec
rule updates with no application target.

The bootstrap success covers the normal PDF download path. Deliberately
stalled PDF downloads and LibreOffice's separate MSI service lifecycle still
need their own evidence. Mixed live controls under database write contention
and sustained lifecycle checks remain in R01. Paired application-workflow
qualification still governs retirement of the legacy runtime.
[Active plan](../ACTIVE_DEVELOPMENT_PLAN.json)
· [Retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Windows build and checks | `e447d5aa3077ce4ed9b9d92a667c1186eff08b9d6080d152479de628c414f844` |
| Initial fixture protocol assertion | `b43f4aa02249d6d35207ded7b161759991f6d129c698f14c4aca133dff0118ed` |
| Complete shutdown and recovery observations | `98c9c60ebad7da22de94084042211f7e64ebf066ff9d0cdfe9537d34392d1acc` |
| Test containment | `7ae50c60e3d05502765ae6c614afad78a6d73c69677616942f57a3bfb3256cb8` |
| Closing host snapshot | `17157d4232bc86a23d2511e86e4548ae280a1a6c24e87e6c3d9ad213a7192a5e` |
| Firewall and registry observations | `959d8c9b4288b042852448022031c795affa3b9f7eda9f004a43706fa27ed5ef` |
| Firewall record attribution | `b360b8479a1f4381e0d04f7e3f2162229ca6cf90bd22892d005591bc13b7c2cc` |
