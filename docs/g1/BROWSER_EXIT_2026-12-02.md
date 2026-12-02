# Browser exit after the Windows job empties

2 December 2026 · R01

The hosted Windows browser suite at `6ac4d368` passed 139 checks and failed
one during shutdown. The shared-radio fixture had already checked its five
control groups and repeated inspection. The close returned an error because
the borrowed process wait timed out and the first root observation remained
inconclusive. The Windows job was already empty. The later suite at
`71d5c3f0` passed all 140 checks before this change. The failure was
intermittent in those two runs.
[Failed browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/46855657398/job/143371415284) · [Later CI result](https://github.com/strmt7/smart-job-seeker/actions/runs/46857190750)

Shutdown keeps the existing two-second borrowed process wait and one-second
job drain window. When the wait times out and the job is empty, the owner
uses the rest of that window to recheck the original root. A reused PID is
compared with the original creation time. A process lookup that reports no
such PID can establish absence even when the creation time was unavailable.
The profile is removed only after the root and job drain are both verified.
[Windows job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) · [Pinned process wait API](https://docs.rs/processkit/3.3.4/processkit/fn.wait_any.html)

Two CPU tests cover a later root observation within the drain window and
both incomplete outcomes at the deadline. The Windows-target library check
passed in the cloud. The cross-target test build requires the Windows
`lib.exe` tool for the SQLite development dependency. The existing radio
fixture now uses the repository's fictional loopback server because this
cloud Chromium blocks `file:` navigation. That fixture passed three
repetitions with native headless Linux Chromium. Windows ownership and
profile cleanup still need the exact revision's hosted browser run.
[Ownership source](../../crates/waypoint_browser/src/cdp.rs) · [Fictional radio fixture](../../crates/waypoint_browser/tests/cdp_live.rs)

## Separate hosted fixture failures

At `f353a5ef`, the hosted browser suite reported that the second fictional
page stayed in `loading`. The workspace suite also recorded a `WouldBlock`
error while its fake readiness server was reading an accepted connection.
Windows accepted sockets inherit settings from their listener. The
readiness fixture explicitly selects blocking reads with its existing
timeout. The browser test uses the shared loopback server, which separates
idle preconnections from HTTP requests and processes concurrent connections.
Its checks still bind the requested frame and loader before advancing.
[Hosted run](https://github.com/strmt7/smart-job-seeker/actions/runs/46861807788) · [Winsock accept](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-accept)

The socket fixture passed on Linux. The fictional browser fixture passed
three native headless Chromium runs. The exact-revision Windows suite can
confirm both transport changes under its own scheduling.
[Shared loopback fixture](../../crates/waypoint_browser/tests/support/loopback.rs)
