# Independent receivers for saved browser contexts

The Windows test opens a saved cross-site frame, an `about:blank` popup and a
dedicated worker. Each context attempts a fictional POST to its own route on
the same local receiver. The test verifies the native target inventory against
the admitted browser context, archived document or script URL, and popup
opener. The browser contexts send separate attempt and result observations.

The native test controller sends a real POST to each receiver route before
triggering the browser and again after the browser shuts down. All six control
requests received HTTP 204. The receiver counted zero additional requests
while the browser acted and through shutdown. All three browser contexts
reported a rejected fetch. The AppContainer profile was removed after close.

## Interception evidence

The baseline replay grouped three refused requests into a single sample. The
updated replay records digests of the interceptor target and native request
frame separately and counts acknowledgments from the corresponding protocol
session. Missing frame identity stays unknown. Neither the receiver routes nor
request payloads appear in the replay samples. The driver retains the archive
and current Windows policy binding in the same saved report.
[DevTools Fetch interception](https://chromedevtools.github.io/devtools-protocol/tot/Fetch/#event-requestPaused)

The cross-site frame had its own intercepted request and acknowledgment. The
other two refusals used the main page's session and frame identity. Chrome's
native census independently found the popup without its own attachment and
the worker attached without its own Fetch interceptor. Those two refusals
remain grouped because the observations do not distinguish their initiating
contexts.

The local receiver proves the HTTP outcome on these routes. Chromium can also
enforce local network permissions before the Windows boundary, so this test
does not isolate the contribution of each layer. The test uses the normal
headless and AppContainer settings. No employer site, candidate data or remote
receiver is involved. [Chrome Local Network Access](https://developer.chrome.com/docs/modern-web-guidance/guides/security/local-network-access)

## Reproduce

```powershell
py -3.13 -B tools/qualify_replay_receivers.py --engine <absolute-headless-shell-directory>
```

The runner retains the archive and source digests, native target and replay
report, receiver counts and resource measurements under
`target/replay-receivers-*`. The pre-change baseline is
`target/replay-receivers-3qxcyt3a/`. The final source-bound run on
HeadlessChrome 157.0.8103.38 is `target/replay-receivers-z8ez5og_/`. It
verified all three acknowledgments and matched the frame's interception and
request frame to its native target. Minimum sampled available RAM was
35,001,032,704 bytes. Windows logged zero new browser firewall events across
the checkpoint and the host audit found no owned processes remaining.

The 76 replay tests, existing native replay and alias lifecycle cases, and
1,492 Windows workspace tests passed. The workspace command left 627 opt-in
tests outside its count. Warnings-denied Clippy and the Windows build passed.
Transient related targets, service and shared workers, and already-established
connections still need independent qualification.
