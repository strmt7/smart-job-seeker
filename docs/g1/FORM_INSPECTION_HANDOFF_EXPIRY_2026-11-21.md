# Expiry for uncollected form inspections

21 November 2026. A finished inspection previously left its result, including
an owned browser, in the receiver until the next status request or shutdown.
Stop could report that the worker had finished while the browser still
belonged to that uncollected result.

The existing inspection worker now holds the result for the same two-minute
interval used by the headless review session. A pending result can transfer
once, before its deadline. The worker waits on a condition variable and
keeps responsibility for closing its browser if Stop or expiry wins. The
workspace owner saves the resulting manual-review outcome through the same
path used by status requests. This clears the matching pending revision even
if the client leaves. A failed workspace write leaves the failure available
for retry.

## Isolated Windows qualification

The focused headless trial used one private source archive and three fresh
AppContainer browsers. The fixture shortened the handoff interval to two
seconds. It exercised collection, Stop and unattended expiry through the
production handoff and failure collector.

| Case | Observed result |
| --- | --- |
| Collection | The browser remained usable after transfer to the owner. The test closed it explicitly. |
| Stop while ready | The worker closed the browser, the owner saved manual review, and a later Stop returned finished. |
| No collection | The worker closed the browser after expiry, the owner saved manual review and the matching pending reason cleared. |

Process identity was checked using the browser PID and creation token. All
three browser processes exited and their private profile content directories
were removed. The archived page reported no blocked requests or external
delivery. The private native result SHA-256 is
`b23aa21ec76783955de52c5413fe557c52e151fe70a65236db9aa05d98d07cb9`.

The trial covered the shared handoff with isolated browsers and the production
failure collector. Cleanup with ordinary installed browsers and sustained
operation under concurrent workloads remain separate qualification items.

The final source passed 1,511 workspace tests with 652 ignored. The
warnings-denied Clippy check and Windows web build passed. The host audit
found 32.6 GiB available RAM, no matching test workers, browser profiles or
new matching firewall records. Windows boot time stayed unchanged. The
concurrent workload remained active, and the two full model replays are
still pending.
