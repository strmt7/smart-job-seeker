# When a choice changes the form

## What failed

The prefill loop used to compare the live form with the reviewed layout
after the whole batch. A scripted driver revealed a new question after
the first edit. The original loop returned a review error but recorded
**two** actions. The second field had already been touched. Checking the
error alone would have missed the failure.

The first repair stopped after one edit. A second regression changed
the first field's label while the app was checking the last proposed
answer. The first repair still wrote the value before noticing the change.

The loop now checks origin, schema, review barriers and available native
scope before each field and after final readback. It compares observed
network activity with the original count before and after each action and
at the end. The scripted regression also introduces a delayed request
during the inspection between fields. The expected last write is the
first field. A changed label during preflight must leave all fields blank.

## Isolated dropdown

The initial version of the [conditional entry case](../LOCAL_VISION_QUALIFICATION.md#a-field-appears-during-entry)
used a private file page. The current runner also exercises the workspace routes.
The Windows test uses the compiled planner, reviewed batch operation,
in-memory workspace and a headless browser with a private fictional page.
The test supplies two separate one-use prefill grants after checking each
proposal against independent expectations. It cannot grant approval in
the shipped application.

| Stage | Observed on the first run |
|---|---|
| Initial plan | Qwen4 proposed country and email |
| Country selection | The city appeared. Exactly one action was verified and the grant was consumed |
| Independent inspection | Both city and email were empty |
| New plan | The planner mapped all three controls. The app retained the already selected country and entered city and email |
| Visual review | Three of three transcriptions agreed with the live controls without a focused retry |
| Negative control | The same transcription disagreed with a different expected email |

This run used the first repair and the shared Strata HIP profile on
an RX 9070 XT. The Rust test took 143.65 seconds. Whole-host available
RAM had a sampled minimum of 23.00 GiB across 358 observations. The
browser closed with zero observed non-read requests. Native report SHA-256
`5ae2cf67734a65ddebcfbafa6fd2c0054bd22c4f2b90f6e38047831eda51d5a9`.

## Final timing checks

The final Windows build passed lint and all 1,132 active application
tests. The 225 opt-in tests were excluded from that count. The separate
conditional run passed in 147.74 seconds with the preflight and delayed
event checks. The initial, expanded and final images were byte-identical
to the corresponding images above. The two plans, two consumed grants,
one initial action, two untouched inputs and three final comparisons
all met the same criteria. The negative control also passed. No focused
retry was needed. Both runs recorded zero non-read requests, verified
browser closure and no related events in the observed Windows firewall log.

Strata 0.1.79 HIP used Qwen4-35B-A3B-Unbound-Compact with a 32,768-token
context and xhigh reasoning. The two planning requests took 25.97 and
26.96 seconds. The final run sampled 24.62 GiB minimum available physical
RAM across 294 observations. Peak Windows Job commit was 4.88 GiB.
These are different measurements and neither measures dedicated VRAM.
Native report SHA-256
`93f26a22c456c8e7e5ad56d286175172e72bc77d47153cdd7478389331999c53`.

## Workspace routes

The next version replaced the direct second planning call with application
recapture and rescan requests. The same fictional markup was served by
offline HTTPS replay. A disk workspace retained the original posting,
answer records and captures. The handlers received in-process requests.

The first launch did not meet the host RAM requirement. After memory
recovered, the first route run stopped at the duplicate-index gate before
entering any fields. The fixture now indexes the single saved role through
the application and checks readiness before starting inference.

The next run took 148.16 seconds. Recapture verified the selected country,
recorded the changed layout and kept the review open. The old reviewed
request failed both before and after rescan. The new session also refused
a request without a review gesture. A new reviewed request retained the
country and filled city and email. Both tasks recorded and cleared their
pending reasons. The attempt retained five answer files and seven
screenshots. The three comparison PNGs were byte-identical to the earlier
file-based run. The browser reported zero non-read requests.
Native report SHA-256
`e89d9a9c8715f455be9f9f964f390122bcb84e5bed3e20306f2dde396dd15781`.

The workspace now distinguishes a changed form from an uncertain network
event with the HTTP 409 codes `form_changed` and `fill_network_uncertain`.
The former offers inspection and optional lesson review. The latter takes
precedence even if the form changed too. Both stop automatic visual review
against the old plan. A successful rescan still requires fresh approval.

## Reopening the disk workspace

The first run with the restart check passed in 148.50 seconds. The first request returned
`form_changed` after exactly one verified action. The app retained the
original description and URL. The two archived answer sets matched the
independently graded proposals. The final three values matched both
visually and natively with no focused retry. The alternate email failed
comparison as expected. The browser recorded zero non-read requests and
closed successfully.

After that process tree exited, the launcher started a fresh test process
without the model configuration. It verified the report digest and loaded
the disk workspace through the application. The same role remained
shortlisted with the inspection and manual review reasons intact. The
application readers returned five ordered answer records and seven readable
screenshots. The original posting and both outcomes were still accessible.
The attempt status was `manual_review` and submission was `not_assessed`.
The second launch including the build helper took 1.70 seconds.

The two processes ran serially. The launcher sampled a minimum of 29.47 GiB
available physical RAM across 363 observations. The first Windows Job peaked
at 4.91 GiB commit. No retained firewall events matched the project,
headless browser or Strata identifiers during this run. Native report SHA-256
`8e965fa6ab2f94462b8043de24412615652647ab6630ae69d6f07ec9cfb36677`.

The final revision also returns the changed-form code if the layout is
already stale when prefill starts. The scripted test changed the first
label before admission and verified no write and no grant consumption.
The isolated route repeat took 155.18 seconds. All three visual and native
comparisons passed on the first reading, and the negative control passed.
The fresh process recovered all five answer files and seven screenshots.
The sampled minimum available RAM was 29.69 GiB across 311 observations.
The browser closed with zero non-read requests. Native report SHA-256
`4e5d474b80e6bc010d546812e9197a2cd0596926971dbf87d4732fb32f1e178f`.

## Stop a review during generation

The [interruption test](../LOCAL_VISION_QUALIFICATION.md#stop-a-rescan-during-generation)
follows the same route through selection and recapture. A test worker
creates an empty marker when it reads the first valid generated token
for the new plan. The test refuses a different task ID, requests stop
twice and waits for the recorded outcome. It checks that the original
review can no longer be used. The second process reads the saved job,
attempt, manual review reasons, answer files and screenshots. Cancellation
does not earn a completed workflow or a visual grading result.

The first attempt found a real teardown failure. After 581 ms the
browser had closed and the worker reported a scratch cleanup error.
The directory still existed when the application returned. Cleanup
by the outer test launcher would have hidden this error. The trial
did not establish which handle was responsible.

The worker now waits for its process group to drain, releases the
runtime handles and retries cleanup for up to three seconds within
its own namespace. A Windows test holds a file open, verifies removal
fails, then releases the handle. The same test checks that a mismatched
owner leaves the data in place. If cleanup fails, the user sees the
original failure as well as the cleanup error.

The first repeat settled in 1,102 ms. The workspace recovered two
answer files and three screenshots. Available physical RAM reached a
sampled minimum of 31.13 GiB over 149 samples. Native report SHA-256
`ca313c88a47a9c318308a79dd0da3e96649ccf9fab8907eadcb0f2567c22654f`.

The final repeat settled in 922 ms. The timer starts at the stop
request and ends after reading the recorded event. Both successful
stops closed the browser with zero observed non-read requests, removed
the scratch directory before returning and retained the same partial
archive counts. The second repeat sampled at least 31.33 GiB available
over 147 observations. Native report SHA-256
`afa328a5e0c0bd24cf8e5a090ca0cf6f148802f4feb2052113452bfcdc742381`.

The uninterrupted control on the same revision took 153.12 seconds
in the native test. The first visual reading passed, the altered
answer was rejected and the frame stayed unchanged. Strata used HIP
for generation and the CPU for the vision projector. A new process
recovered five answer files and seven screenshots. The sampled minimum
available RAM was 29.52 GiB over 308 observations. The first Windows
Job peaked at 4.89 GiB commit. Native report SHA-256
`b674c81df9015cb0b669aad53e09cbcce0af465cd5cd956dbdd214e68ac8d475`.

The final Windows build passed formatting, lint and 1,135 active app
tests with 226 opt-in tests excluded. All 199 UI test scripts passed.
Python ran 247 tests including two skips. The stop control was tested
with a simulated UI. The native tests used real application handlers
and an isolated headless form, with no external employer connection.

## Reload during cancellation

The [compiled workspace test](../LOCAL_VISION_QUALIFICATION.md#replay-a-stopped-review-in-the-compiled-workspace)
found three interface problems. Reloading while the worker was stopping
re-enabled the stop button. The recovery panel offered a second way to
resume an active poll. At 390 × 844, the fixed navigation bar covered the
button even though its rectangle was within the viewport.

Session recovery now reports the stop flag with the registered job and
task. A status poll can confirm a stop whose acknowledgement went missing.
An older running response cannot reverse that confirmation. The workspace
reveals the progress panel once and hides the redundant resume control
while polling. The test checks the exposed button with hit testing before
clicking, including near its upper and lower edges.

The first controller attempted to forward an incompatible CDP envelope.
The adapter now sends just the fields the pipe accepts. Early tests also
blocked legitimate startup reads, then overloaded the loopback server
by forwarding intercepted requests concurrently. The final controller
lists the required read routes and allows six concurrent forwards.

The native Qwen4 run stopped in 829 ms with zero observed non-read
requests. A new process recovered two answer files and three screenshots.
Available physical RAM stayed at or above 30.59 GiB to two decimal places
across 139 samples. Native report SHA-256
`fc9a79c4ded95040cb3b6d05b79b5561c7773cf31eac3d359d3d1aff53b79c6c`.

The controller then replayed those responses against the compiled app
at 1440 × 900 and 390 × 844. Both runs recovered after an incomplete
acknowledgement, a delayed status reply and reload. The same task
received two stop requests. After settlement another reload showed no
pending review. All 12 served assets matched the checkout. The browser
reported no page errors, console warnings or errors. The isolated engine
reported complete cleanup and both children exited successfully.
Workspace result SHA-256
`64f092195db8a2cd5ebeca184a1ff90ba7bc2b9ceac1adc3a6a34d3fca2d6132`.

The recorded responses test the interface after the native run.
This does not measure a simultaneous click and live model shutdown.

## Limits

This is one development fixture. CSS revealed the additional field.
The test explicitly performs the second inspection and approval. It
does not measure autonomous recovery, navigation or delivery. Reopening
verified saved evidence after a completed batch. Recovery during an
in-flight write and browser session restoration remain untested here.
Inspection and browser actions are separate operations. A script can
still mutate a page between them.
Network observation can report an event after it occurred. Keep real
employer pages read-only during qualification.

The earlier [progressive saved-form workflow](CONDITIONAL_FORM_CONTINUATION_2026-11-14.md)
has separate native identity checks for additive transitions. Compare the
two paths on the same inputs before reusing its automatic planning step
in the workspace. Each new batch still needs its own reviewed approval.
