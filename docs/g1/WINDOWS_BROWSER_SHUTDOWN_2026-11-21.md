# Verified Windows browser shutdown

21 November 2026. The standard browser owner previously acknowledged Stop
even when termination, root exit or private-profile removal failed. An
unclaimed startup could also race cleanup from two threads.

The Windows owner now terminates its job, waits for the root and verifies
that the job has no remaining members. It releases the kill-on-close handle
before removing the profile. The profile is allocated exclusively, bound to
its canonical directory and removed by the owner after the verified stop.
Repeated shutdown calls return the same result. Profile cleanup failures
reach the inspection caller. Startup retries another browser only after
cleanup has succeeded.

## Native process evidence

The standard ownership path ran against local, windowless subprocesses.
One case left a live descendant in the job after the root exited. Shutdown
drained the job and removed the profile. A second case kept a profile file
open during startup failure. The caller received both the startup and
profile errors, while the exact root and descendant exited. A repeat
shutdown preserved the error. The delayed startup test also waited for the
unclaimed owner to finish cleanup before returning.

The first attempts used process identity lookup as a liveness check. On
Windows that lookup can still open an exited process with a retained handle.
The passing test verified job membership and matched the recorded process
creation tokens against the process table. The focused Cargo test passed.
Its first summary command rejected the extra zero-test lines from filtered
workspace binaries. The unchanged log records the single passing native
test. SHA-256
`9bdc232edce0b025cd6f13d083ce070422af15e66eba49ec5c37f4f496f59b79`.

Ordinary Chrome and Edge communication still needs dedicated-runner
qualification. The local native proof used no Chromium network listeners.

The source passed 1,512 workspace tests with 653 ignored. Clippy with
warnings denied and the Windows web build passed. The host check found
31.6 GiB available RAM, no surviving fixture workers and no new matching
firewall event 2099 records. Windows boot time stayed unchanged. The busy
GPU had 13.6 GiB of dedicated memory allocated at the final measurement.
The queued local-model runs remain pending.
