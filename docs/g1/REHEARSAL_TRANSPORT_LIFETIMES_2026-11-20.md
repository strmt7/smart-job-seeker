# Connection continuity in saved-form rehearsals

The replay broker starts native network observation before releasing a managed
page or frame. It records WebSocket and WebTransport lifetimes by browser
session and request identity. Reports keep digests, timing and event types.
An outgoing WebSocket event still increments the driver's non-read counter
after the broker removes its payload. [DevTools Network domain](https://chromedevtools.github.io/devtools-protocol/tot/Network/)

The driver checks for unresolved connections before field entry and section
navigation. It checks again after visual review and after the action. A
connection can prevent progression even when its creation count predates the
action. Losing the observer, seeing a late unmatched event or exceeding
the evidence budget leaves the observation incomplete. A native close resolves
the corresponding recorded lifetime.

## Measured scope

In the headless fictional fixture, a WebSocket reported an attempt, an
error and a close. Its recorded lifecycle matched the native page identity.
The independent receiver counted its positive controls before the test and
after browser shutdown. It received zero browser HTTP requests.

The same rehearsal completed a native field entry after the connection closed.
Interrupting network observation then left a second field blank and stopped
the section action before Continue, even though the creation count stayed
unchanged. The browser closed and removed its profile. The private source-bound
report is under `target/replay-receivers-vh8ok1d_/`.

The receiver, worker and transient-popup fixtures passed on the same source.
Both native planned-navigation cases passed. The Windows workspace passed
1,493 tests with 629 ignored. The Python rehearsal suites passed 103 with
eight skipped. The source-copy UI check, warnings-denied Clippy and the
Windows debug build passed.

The full Qwen 3.8 27B rehearsal on the same fictional three-page archive
verified both entries visually and natively. At final review, both expected
answers matched, with no extra answers and fresh native revalidation. The
owned model session closed after the 192.18-second run, which sampled at least
18,185,519,104 bytes of available RAM. The run's native evidence is under
`target/private-rehearsal-qualification-cma2olph/`. The earlier run took
136.545 seconds. This timing comparison was uncontrolled and leaves the
guard's performance impact open.

The final host audit observed 36,327,141,376 bytes of available RAM and zero
owned processes, loaded models or rehearsal profile folders. Firewall records
52872–52915 contained zero entries matching the qualified runtime.

Protocol-event tests exercise a connection already active at the time of
review, terminal closure, observer detachment, missing creation evidence and
the retention budget. The native test exercises a blocked WebSocket attempt
and an observation gap. Successfully established native WebSocket and
WebTransport connections and traffic in unmanaged contexts still require
qualification.
