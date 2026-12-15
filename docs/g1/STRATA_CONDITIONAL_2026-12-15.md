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
