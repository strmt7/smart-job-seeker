# Transient pages during a saved application rehearsal

The replay broker enables browser target discovery and checks the root page's
native browser context before releasing the first attachment. It records new
pages in that context from creation through destruction. Where Chrome supplies
a known opener, the report keeps its digest along with the new page's digest.
Pages with only context evidence retain that narrower association. The saved
report keeps bounded identity records and timestamps. Raw target URLs and
window titles stay in the broker. [DevTools target discovery](https://chromedevtools.github.io/devtools-protocol/tot/Target/#method-setDiscoverTargets)

Each replay report waits for a fresh native page list. The broker uses the
response to process preceding target events and compare the current pages
with the lifecycle record. A mismatch or omitted page leaves the observation
incomplete. The driver stops automatic section navigation when an additional
page remains open or one opens during the current action. The saved view
shows a review message even if that page has already closed.
[DevTools target list](https://chromedevtools.github.io/devtools-protocol/tot/Target/#method-getTargets)

## Native verification

The fictional Continue control opened and closed a popup while replacing the
current input with the next section's input. Chrome's snapshots on either
side contained no popup. The broker recorded the creation, destruction and
opener identity. Its section outcome required review despite the underlying
form having changed.

The first run recorded the review outcome and both lifecycle events. Its
fixture also required every request counter to remain unchanged. The measured
follow-up showed one extra archived read while the safety counters stayed
unchanged. The qualification keeps both observations and evaluates the same
request counters used during navigation. The initial result remains under
`target/replay-receivers-rg4rtg1z/`.

The separate receiver case retains the open popup identity and its native
target match. The measured frame, popup and dedicated worker each attempt a
fictional POST. The independent local receiver counts the control requests
and zero browser requests through shutdown. Service and shared workers,
already-established connections and cross-host qualification remain open.

The final runs retained the transient popup result under
`target/replay-receivers-6_h91eox/` and the receiver results under
`target/replay-receivers-61bckikd/`. Both browsers exited and their profiles
were removed. The baseline replay and alias lifecycle each passed one native
case. Two planned-navigation cases also passed with the current census guard.

The focused Python replay suite passed 79 tests and the source-copy JavaScript
test passed. The first Windows workspace run failed an inspection-attempt
status assertion, followed by three tests that shared its poisoned test lock.
The isolated status test and the subsequent workspace run passed. The first
failure's cause remains open. The assertion now includes the inspection
response for diagnosis. The rerun passed 1,492 tests with 628 ignored, and
warnings-denied Clippy and the canonical Windows debug build passed.

The closing host audit observed no owned process, loaded model, service,
scheduled task or startup entry. It measured 35,761,909,760 bytes of available
RAM. Firewall records 52749–52815 contained zero entries matching the
browser, application or model-runtime processes used in qualification.

```powershell
py -3.13 -B tools/qualify_replay_receivers.py --engine <absolute-headless-shell-directory> --transient-popup
```
