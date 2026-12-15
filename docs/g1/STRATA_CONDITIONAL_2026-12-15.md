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

Run the [conditional entry case](../LOCAL_VISION_QUALIFICATION.md#a-field-appears-during-entry).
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

## Limits

This is one development fixture. CSS revealed the additional field.
The test explicitly performs the second inspection and approval. It
does not measure autonomous recovery, navigation, persistence of a
partially completed session or delivery. Inspection and browser actions
are separate operations. A script can still mutate a page between them.
Network observation can report an event after it occurred. Keep real
employer pages read-only during qualification.
