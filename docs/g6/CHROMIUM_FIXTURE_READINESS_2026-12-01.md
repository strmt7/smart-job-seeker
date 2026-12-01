# Chromium fixture readiness

1 December 2026. A hosted Windows first attempt missed a worker attachment
and timed out during a separate fictional navigation. Both checks passed
when retried at the same revision. The worker tests formerly accepted any
page load event and ignored the result of the worker creation expression.
One test's fixture server could expire while Chromium was still launching.
[First hosted attempt](https://github.com/strmt7/smart-job-seeker/actions/runs/46621329579/attempts/1)

Use the shared loopback server and start it after the CDP connection. Wait
for the exact fixture URL and completed document. Verify the return from the
worker creation expression and the attachment event's `waitingForDebugger`
field. Keep the existing observation windows and assertions. The exact
protocol schema was retained from the pinned upstream revision after the
rendered reference capture omitted the domain details.
[Target protocol](https://github.com/ChromeDevTools/devtools-protocol/blob/3df8ed24be935a2edd041acbf521cc51e0e0465e/pdl/domains/Target.pdl) · [Page protocol](https://github.com/ChromeDevTools/devtools-protocol/blob/3df8ed24be935a2edd041acbf521cc51e0e0465e/pdl/domains/Page.pdl)

Three local repetitions each passed for worker-domain attachment, parent
interception and paused-request disconnect. The selected Linux Chromium
suite passed 137 tests. Four cases with separate public, private-capture or
scripted-action requirements were outside that run. Hosted Windows remains
a separate validation lane.
