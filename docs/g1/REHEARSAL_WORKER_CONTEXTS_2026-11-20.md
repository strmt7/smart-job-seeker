# Background workers in saved application rehearsals

The replay broker records worker creation and destruction in the replay
browser context. Each report reconciles the recorded workers with a fresh
native census. It keeps bounded digests and timestamps, including workers
that appear without an interception session. A census discrepancy or an
unidentified context leaves the observation incomplete. [DevTools Target domain](https://chromedevtools.github.io/devtools-protocol/tot/Target/)

If startup of a worker is interrupted, the broker checks for the exact
target through the browser connection. It can keep the saved page available
after the target disappears or the session detaches. It records that
interruption and pauses automatic section navigation for review. An unresolved
live session still stops the broker. The saved report distinguishes worker
visibility from interception evidence.

## Native observations

The extended fixture uses a saved fictional form and an independent local
receiver. Native positive controls reach every route before the browser
actions and after shutdown. The popup, frame, dedicated worker and shared
worker each attempt their scoped request. Chromium exposes a shared-worker
target without attaching an interceptor. The receiver sees zero browser
requests in those four measured contexts.

The service worker fails registration with a `TypeError`. Its resume
command returns protocol code `-32000`. The recorded creation and destruction
and the follow-up census identify the same worker. Service-worker request
coverage remains open because its script never reached the request.

The first three extended attempts ended at the broker error. The next run
kept the page available, verified the four attempted contexts and captured the
service startup interruption. The original results remain under
`target/replay-receivers-0e613_4o/`, `target/replay-receivers-_zsh9fzd/`,
`target/replay-receivers-69icaqi3/` and `target/replay-receivers-rz88yd7r/`.
The initial section-review test reached the existing embedded-frame review
condition first. The repeat isolated the worker decision after removing that
fixture frame and closing its popup. The driver returned `worker_needs_review`
with one editable field and left Continue untouched.

The final extended report is under `target/replay-receivers-ki0twcwy/`.
It binds five planned contexts, four observed request attempts and one
unavailable startup. The receiver counted only the five positive controls
through browser shutdown. The final positive controls reached all five routes
again. The original three-context lane and transient-popup lane passed under
`target/replay-receivers-o1uh65vj/` and `target/replay-receivers-ghfysxtr/`.
All three browsers closed and removed their profiles.

The Windows workspace passed 1,492 tests with 628 ignored. The two native
planned-navigation cases passed. The focused Python suites passed 99 tests
with eight skipped. The source-copy UI check, warnings-denied Clippy and the
canonical Windows debug build also passed.

The extended run sampled at least 33,602,510,848 bytes of available RAM.
The closing audit observed 34,209,734,656 available bytes and zero owned
processes, loaded models or rehearsal profile folders. Windows firewall
records 52816–52871 contained zero entries matching the qualified runtime.

Already-established connections, other transports and cross-host coverage
remain open.
