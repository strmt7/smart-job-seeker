# Responsive encrypted workspace startup

Smart Jobseeker starts its loopback server while the workspace opener loads
the selected folder, opens the encrypted database and restores saved-run
state. The opening page can report progress or a startup error under the
existing session token. Workspace calls receive a temporary unavailable
response until the database and its owners are ready. The same server and
token then serve the full workspace. Try again starts one new opener after a
failure. A retry during an active open keeps the existing opener.
The existing readiness line on stdout is emitted only after the workspace
is ready. An earlier, separately labeled line identifies the opening page.

## Controlled Windows comparison

The test used two copies of the same encrypted fictional workspace. A native
file hold delayed opening its database. The baseline at `73d783ba` exposed
no local URL during a one-second observation after the file break. The updated
app served the opening page in 51.5 ms and answered the authenticated startup
status in 30.9 ms while the file was still held. It refused an unauthenticated
status request and a job mutation during opening. Both builds exposed the
same verified workspace after the hold was released. The updated app emitted
the original readiness line at that point, using the same URL as the opening
page. The response times measure individual requests during the file hold.

A missing-key copy remained unchanged at the first failure. After the key was
restored, Try again reopened the same database in the same process. The startup
and failure pages rendered at 360 and 1,280 pixels in headless Chromium and
both transitioned to the full interface. The final layouts fit the viewports.

## Saved record controls

Under a 48-request concurrent burst, 44 requests completed and four received
the existing report-reader busy response. The affected routes completed on
the post-burst checks. The baseline burst retained seven busy responses and
stopped on the first harness's all-success assertion. The recorded native
startup observations preceded that assertion. While a preview waited on a
held saved file, Stop responded in 89.9 ms alongside 15 successful evidence and
control reads.
The preview reached its cancelled state after release of the file hold.

A separate held legacy history read still delayed an unrelated storage-status
request past its one-second observation deadline. The history response and
storage status recovered after the hold was released. The legacy history path
reads its saved summary on the workspace thread. This case remains open for
the archive reader changes. Sustained mixed-load qualification also remains
open. [Legacy history reader](../../apps/web_app/src/attempt_record.rs)

The Windows build, Clippy and 1,544 workspace tests passed, with 666 ignored.
The web UI checks passed 180 tests. Four owned application and rendering Jobs
drained in the final native run. The host audit observed 32.51 GiB available
RAM and no matching processes, scheduled tasks or startup entries. The
registry fallback found no matches in readable service entries and could not
inspect four entries. None of the four new firewall records matched the test
executables.

Source-bound builds, request timings and headless screenshots are retained
under `target/startup-control-73d783ba/`. The test used the application's local
workspace and saved fictional application records.
