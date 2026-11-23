# Deferred Settings checks

23 November 2026 · R01 · Windows x64

Model inventory, comparison status and GPU status each use one cancellable
worker. Up to four callers share a pending check. Further callers to the same
check receive HTTP 503. Later callers get a fresh observation. Only the
workspace owner publishes replies, and it prunes expired connections before
publication.

The comparison worker shares three seconds across residence, inventory binding
and advertised vision checks. Inventory still has its own three-second metadata
deadline. Its RAM and GPU annotation now runs in the inventory worker. Windows
GPU status uses a hidden child with a three-second guard and a 256 MiB Job
commit limit. Cancellation terminates the process tree and checks exit. The
app reports unavailable observations explicitly. GPU counters are sampled
observations. [Windows performance counters](https://learn.microsoft.com/en-us/windows/win32/perfctrs/collecting-performance-data)
· [Windows Job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)

## Verification

| Case | Observed result |
| --- | --- |
| Windows app suite | 998 passed and 439 ignored in the default run. The deadline test exercised a slow residence read followed by a slow binding read. Windows Clippy and the canonical debug build passed. |
| Explicit owner-loop checks | Both passed. The inventory fixture verified four coalesced responses, one HTTP 503 and an independent control response within 500 ms. While the comparison response was held, inventory, native status and rejection of an unknown Stop task each responded within 500 ms. |
| Compiled headless app | A fresh profile reported the native default of 65,536 requested tokens. The GPU child sampled one Radeon adapter in 328 ms. The idle comparison runtime reported 30 installed models and zero resident models. Inventory, including its hardware annotation, returned in 987 ms. |
| Ownership and headroom | The isolated app exited gracefully, released its listener and drained its Job. Peak app Job commit was 18.5 MiB and sampled free host RAM was at least 26.40 GiB. The closing snapshot found zero matching processes, tasks or startup entries and 26.47 GiB of free RAM. CIM service inventory was unavailable. The readable service registry and monitored firewall events had zero matches. |

The initial compiler run reached its 4 GiB Job limit and exited. The
successful validation used a 6 GiB build Job and kept the 6 GiB host reserve.
The compiled Settings check exercised metadata only. Full scorer replay,
paired held-out application and document workflows, and a clean Windows upgrade
remain open before Ollama retirement. See the
[retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate).

| Private receipt | SHA-256 |
| --- | --- |
| Source-bound Windows checks | `a22a9631f78a1092353ecbfc025a2563ca81e397ca234aef47ae611b28e8e721` |
| Build limit failure | `a6f2d59c829de3de61aab53420eeece1dd82b39533878be528e24c74d18360e0` |
| Headless app observations and teardown | `d08667459a39f2ebdb29b20fd40b08f9e3e226d37ad2b34159861531d61c6017` |
| Closing host snapshot and registry/firewall observations | `af3c97b5c336adf57d87a8ed158f76e73024d349982af60d7e29d053ea8c8846` · `20bd3fd60cdea7b8921e8ca96e3a5ab218e25b403973b6b312dc9305a6ab69bf` |
