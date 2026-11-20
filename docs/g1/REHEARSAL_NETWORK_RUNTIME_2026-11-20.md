# Network checks during saved application rehearsal

The Windows worker re-reads the loopback exemption table for its exact
AppContainer SID before browser commands, during idle resource checks and at
shutdown. It checks the policy again after staging the saved copy and before
reporting readiness. The worker retains the Windows function binding and reads
the actual table on each check. A failed read or observed exemption ends the
session and invokes the existing owned-job cleanup.
[Windows loopback configuration](https://learn.microsoft.com/en-us/windows/win32/api/netfw/nf-netfw-networkisolationgetappcontainerconfig)

A replay report requires a fresh child-token audit, a successful policy read and
a live browser process handle. Rust checks the report's browser, AppContainer
profile, archive digest and startup observation against the admitted session.
It rejects a repeated or older sample. The attempt archive retains the two
observations separately under `network_isolation` and `isolation_recheck`.
The latter records when policy was checked in the session sequence. It carries
no network payload and represents a policy observation rather than a trace of
all connections. [AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation)

## Verification on Windows

The unchanged fictional saved form recorded eight replayed responses, one
blocked request and one saved non-read response both before and after the
policy checks were added. The earlier report carried only startup evidence.
The later report bound samples 12 and 943 to the same native browser, profile
and archive. The separate alias lifecycle case passed and both profiles were
removed. The replay still records one dedicated worker for which broker
interception is unavailable. See `target/replay-qualification-p8fswpsu/` and
`target/replay-qualification-f5emlbu4/`.

A native worker test simulated a changed policy immediately after receiving a
command, then verified that the command never entered the debugging pipe.
The original browser process exited and the worker removed its profile. The
test used the normal isolated worker and left the actual Windows policy alone.
The same run passed the existing local receiver admission and recovery cases.
See `target/rehearsal-qualification-4k4_hihm/`.

The final Windows workspace passed 1,492 tests, with 626 opt-in tests outside
that count. Warnings-denied Clippy and the Windows development build passed.
The compiled read-only saved-report case stored sample 263, bound to the
selected archive, with one view and four recorded responses.

Qwen 3.8 27B advanced to the second document in the frozen three-page
application. Both entered values matched native readback. The model left the
second value blank in its visual transcription, so only one of two entries
passed visual review and the attempt stopped before final review. Both runs
used the same filled image for that value. The recorded result carried current
policy sample 1058, zero blocked requests and zero saved non-read responses.
The owned model exited and the private endpoint had no remaining listener.
The original failed journey remains under
`target/private-rehearsal-qualification-fmqdwywp/`.

Windows recorded zero new browser-related firewall events across the research
and checks in this checkpoint. The final host audit found no surviving owned
processes or loaded models and measured 32.89 GiB of available physical RAM.

Independent receivers for saved frames, popups, worker channels and ongoing
transports remain on the qualification queue. In particular, recursive browser
attachment and request interception are separate from OS network isolation.
Live employer interaction stays read-only. [DevTools Target auto-attachment](https://chromedevtools.github.io/devtools-protocol/tot/Target/#method-setAutoAttach)
