# Saved forms that validate or save during entry

## What happened

An application can request a lookup as soon as the first letter appears.
Choosing a file can also trigger a request. Previously, a blocked office
lookup left the entire answer in the field before the driver stopped.
A blocked check on a selected PDF still produced a verified field. Neither
request reached the independent receiver.

The archive worker now signals each refusal to the driver as soon as it
decides to refuse. The signal contains only its event name. It travels on
the existing private pipe. The driver counts these events independently
of its bounded event history and checks the count at the existing typing
checkpoints. This adds no protocol round trip per character. The full
replay report still checks browser acknowledgments, connection activity
and isolation at field boundaries, including after file readback.

The saved preview records an unverified entry and halts on a driver error.
Selecting a file can leave it in the local control. Stopping does not undo
an edit. An earlier acknowledged refusal can precede a new field. A new
refusal during entry is enough to require review even when the visible
value is correct.

The [input event](https://developer.mozilla.org/en-US/docs/Web/API/Element/input_event)
and [change event](https://developer.mozilla.org/en-US/docs/Web/API/HTMLElement/change_event)
occur at different points. The fixture uses both. It checks the browser's
[interception acknowledgment](https://chromedevtools.github.io/devtools-protocol/tot/Fetch/#method-failRequest)
and a separate local receiver. Reports of [interception event ordering](https://github.com/puppeteer/puppeteer/issues/14515)
and [repeated file selection](https://github.com/microsoft/playwright/issues/38755)
motivated separate measurements and fresh sessions for each control.

## Windows observations

HeadlessChrome 157.0.8103.38 ran five fresh, isolated sessions against
fictional records. Each field received one target review callback. The
test supplied that callback directly. No model or employer was involved.

| Trigger | Initial behavior | Final observed result |
|---|---|---|
| Office lookup on input, GET | Stopped after Oslo | Stopped at O |
| City autosave on input, POST | Stopped at L | Stopped at L |
| PDF check on change, GET | Accepted the file | Required review |
| PDF upload on change, POST | Required review | Required review |
| Region lookup with saved response | Accepted Kent | Accepted Kent after an earlier missing resource |

Each blocked case produced one observed refusal, one browser acknowledgment
and one rejected page request. Four native HTTP controls succeeded before
entry and four after browser shutdown. The local receiver saw zero additional
requests through shutdown. All five browser profiles were removed. The final
run sampled at least 23,480,057,856 bytes of available host RAM.

The initial test incorrectly expected an HTTPS URL digest for loopback
HTTP. A repeat showed Chromium classified the intercepted requests as XHR
even though the fixture used fetch. The test now checks the missing digest,
unsupported URL reason, page context, method, request count, XHR or Fetch
type and acknowledgment. The positive case separately verifies the exact
digest of a missing HTTPS resource before the successful saved lookup.

The companion receiver runs covered a frame, popup, dedicated and shared
workers, a transient popup and a WebSocket observation gap. Service worker
registration failed. That case checked the manual stop only.

Seven separate browser checks passed for typing, unavailable and saved
choices, conditional steps, a nested PDF and a changed answer. The saved
origin and script integration check passed. The browser library passed
182 tests with 100 opt-in tests skipped in the default run. The replay
and qualification Python suites passed 89 and 19 tests respectively.
Workspace Clippy and formatting passed.

## Reproduce

Run on Windows with the selected headless engine and existing development
Python. The controller uses the private SDK through the Windows build helper,
one Cargo worker and a private scratch directory.

```powershell
python -B tools/qualify_replay_receivers.py --engine <absolute-headless-shell-directory> --form-activity
```

Local receipts stay under `target/replay-receivers-*`. The original,
diagnostic and final runs have suffixes `ozxuncur`, `7ty6ors3` and
`bp1xur4n`. The final archive SHA-256 is
`c7b7efc97a8f972f74060fab88e279c099ede624c36345790cf698a71ba4574f`.
The final native receipt SHA-256 is
`e1a3a7c73ee595b68f899e1900b2362514e58f1dd1edf8adaeea9ad89107f871`.

These are saved-form driver checks. They do not prove behavior after
the last observation, interrupted transfers, real server validation,
all background workers, a complete rendered application or safe delivery.
Real employer pages remain read-only during qualification.
