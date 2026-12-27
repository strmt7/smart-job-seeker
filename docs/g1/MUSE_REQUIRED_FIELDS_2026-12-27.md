# Required questions in saved applications, 27 December 2026

The [French membership form](../../tools/tests/fixtures/form_panel/membership/index.html)
requires a code the fictional applicant has not provided. The correct
outcome is manual review with that field untouched. The test reopens the
saved attempt. It runs in an isolated browser and cannot send an application.

## What stopped the first run

The seed completed, but the supervisor refused the next stage before the
build started. The runner required room for the entire 8 GiB job ceiling
above the physical RAM reserve. The first receipt preserved the completed
seed and removed all 2,009 staged files. It did not retain the free RAM
sample at refusal. This start has no model score.

Across 24 successful seed steps and 23 successful builds from retained
Strata preparation receipts, maximum job commit was 133,984,256 and
3,138,723,840 bytes respectively. These maxima include cached work and
do not bound future builds. The [runner](../FORM_EVALUATION.md#measuring-elapsed-time-and-memory)
now computes the seed and build budgets independently. It uses a single
[Cargo job](https://doc.rust-lang.org/cargo/reference/config.html#buildjobs)
and keeps the 8 GiB ceiling. The supervisor still checks the Windows reserve separately.
If it refuses a launch, the receipt identifies the stage and byte counts.

The retry at `edb1faba` ran the same executable as the prior address trials.
The seed and build had limits of 7,409,238,016 and 7,016,022,016 bytes and
peaked at 129,515,520 and 130,678,784 committed bytes. Muse stopped after
one generation. It entered no answer. The UI step took 53.364 seconds.
The minimum observed free physical RAM was 11,615,821,824 bytes.

## What the reviewer saw

The original saved view repeated the question in an inventory, a matching
warning and a second list. The status gave no field name. Following
[W3C guidance on identifying the input](https://www.w3.org/WAI/WCAG22/Understanding/error-identification),
the current review names a uniquely identified required question. When
more than one needs attention, the status gives a count and the saved
view lists their names. The renderer keeps other warnings. It does not
infer a missing value, edit a record or change the approval state.

The [saved handoff checks](../LOCAL_VISION_QUALIFICATION.md#saved-handoffs-across-frames)
passed 18 scenarios across 390 and 1,440 pixel windows. The browser reported
zero AppContainer capabilities, no loopback exemption and completed cleanup.
The required-field scenario checked a return from the parent to the
stopped frame. These renderer tests do not count as model journeys.

The compiled check at `eac3f406` reopened with the same correct French
manual stop. The notice named the missing code once. The capture kept
the image button and omitted the zero-suggestion message. The UI step
took 46.055 seconds. Both membership runs left the shared listener
available and removed all 2,009 staged files per run.

## What the rebuild changed

The Windows test build at `eac3f406` peaked at 4,380,336,128 bytes
(4.08 GiB) of job commit, higher than the earlier sample. The app build
peaked at 2,856,361,984 bytes. The seed and build jobs now require at
least 5 GiB of usable headroom above the physical reserve. Their actual
limits use the smaller of half the available RAM, the space above the
reserve and 8 GiB.

An attempted locality run at `cb687d9c` exposed a race. The supervisor
observed 13,107,953,664 bytes available where the earlier calculation
required 13,108,297,728. A 336 KiB drop prevented the first stage even
though a smaller job would have fit. The receipt recorded no steps,
no model score and no staged leftovers.

The supervisor now sizes the build and admits it from a single available
RAM sample. It still checks the reserve during execution. Tests replayed
the observed sample with a 6,277,414,912-byte job and a
6,830,538,752-byte reserve. A separate Windows check with only
`cargo --version` exercised both outcomes under changing load. One launch
used a 5,734,662,144-byte job limit and peaked at 26,243,072 committed
bytes. The next check observed 12,163,891,200 bytes available against
12,199,247,872 required and declined before creating a log or child.
Neither check ran inference.

## Recheck with the default settings

Revision `47873624` started a new series on the frozen 20-case
development set (revision 7). The controller used the original entry
order, ordinary readback and no detail zoom. The app, browser and
qualification inputs must match across this series. The earlier series
at `8c58b5a4` stays separate, including its address-reset failure.

| Scenario | Saved result | Verified answers | Generations | UI seconds |
| --- | --- | ---: | ---: | ---: |
| Mailing address | Verified final review after a province appeared on country selection | 2/2 | 13 | 231.871 |
| Two-step contact | Verified final review after advancing from name to email | 2/2 | 15 | 313.348 |

The two reopened summaries each displayed two verified answers. Native
values and visual readings agreed on all four. The lowest available
physical RAM recorded by the model client was 10,882,355,200 bytes.
Across these two cases Strata reported 21,564 output tokens in 320.295
seconds of decoding (67.33 tokens/s). Prompt processing and UI work
take additional time. This measurement applies to these forms on this
shared host.

The membership run then stopped before the seed stage. The supervisor
measured 12,011,712,512 bytes available against 12,199,247,872 required.
The report counted two scored journeys, one test setup failure and 17
missing receipts. No model request or child process ran for the refused
stage. Each of the three runs removed all 2,009 staged files.

Regrading with `7e4ad704` added a count for the refused seed at the
panel, family and locale levels. Removing just those new counters from
the regraded JSON reproduced the entire earlier report. The failed
launch remains in the harness failure total.

When free RAM recovered, a fresh membership run completed on the same
build with one generation. The saved view named the unknown French
membership code once. The field remained empty. The UI stage took
49.745 seconds and the runner removed all 2,009 staged files. The
new summary contains two verified final reviews and one verified manual
stop, four correct answers and one correct abstention. The first
refused attempt remains in the separate three-attempt report above.

The retention-consent page mixed an answerable email with a decision
the applicant had not made. The address was wider than the input.
Overlapping captures showed its two ends. Native and visual readings
agreed. Muse left the checkbox untouched and requested manual review.
The UI step took 306.997 seconds with five generations. The minimum
available RAM recorded by the client was 8,268,857,344 bytes against a
6,830,538,752-byte reserve. The runner removed all 2,009 staged files.

The reopened record named the consent decision once. It also exposed
a wording issue. An earlier proposal still says that each entry needs
verification above a verified email. After the fixed-build series,
separate the proposal count from the current status in
[the saved view](../../apps/web_app/web/source-copy.js). Cover unmatched,
partial, fully verified and later-changed entries in renderer tests.
Do not infer success from a proposal count.

The four scored cases include two verified final reviews and two correct
manual stops. All five answerable fields were verified. Both unknowns
stayed untouched. Sixteen cases remain unscored. No delivery occurred.

The formatted telephone run then stayed unstarted. Available RAM fell
to 11,908,485,120 bytes against 12,199,247,872 required at the seed.
No child or inference started and no staged files remained. Adding this
attempt to the four scored cases yielded one refusal at seed and 15
missing receipts. Both the membership and telephone refusals remain
recorded across the separate summaries.

These development runs exercised fictional pages with external delivery
disabled. They do not establish held-out performance or release readiness.

| Private evidence | SHA-256 |
| --- | --- |
| Refused build receipt | `dd4c34d7debf70984edbcd2e2da92f3b4e0eb02ec4531add87aac5811285fd91` |
| Unscored summary | `7ea14b36dfded3bca2081f5c7e822e88a5a3826a0400774b6496938b90050529` |
| First successful membership receipt | `09fd223c5ff331e161a85c145deb57cd9cc4344398441191ce084c6e36047744` |
| First successful membership summary | `6e03c203384b7f075e4800d1cf119250242884aef5218ce74f1866a47a799ef5` |
| Saved review UI receipt | `5d16cb3428ec3968acf196490627a54a24b55542dd3b8ab5d755e0a71ac751f9` |
| Updated membership receipt | `829287b313df1fb7dcf71cecba70c40f35674bdf71ce80c4416293a6b1257d25` |
| Updated membership summary | `87c7dc189041e8aa1860feb84574003dca34477c2fbef51e0e26e941a1762d51` |
| Refused locality receipt | `71f2d07d59a0a4862bc5d01d02cb4201d122d547e9f02c7884eb169c0886dfd4` |
| Unscored locality summary | `43681ffaf40582c43c7a830f41aecef6e29fb1b050ec4aa78060e5040a371b01` |
| Default locality receipt | `9369f10edab1b32a36e0bea88affedaa1625f5ca193c81b0451b4c0afc804b33` |
| Default staged-contact receipt | `db33bd80b7acac0653130df7bb92b4376f608929eb6b89cba7dee6ec37daa3cd` |
| Default membership refusal | `50a1d1848937d1f76fdda0f2301eed79fde872aa8b1634f5f86c06b80961af88` |
| Membership refusal summary | `a7262298b2c04754497c829446a0cfc3e8249640a5222d615017bb10f63f3c0f` |
| First three attempts, including the refusal | `a2d79c97a352484a06ae8262121d10b36af446352d6eb801d86e84d61d952547` |
| Same three attempts with refused stages counted | `f83ae741c546230b08cf0cd065bd03c63a94697536a00cbf3910285a119f27a1` |
| Membership retry | `6606aa752ad52235ff5c692051d98008add1122de7b540b8f86aa79b5bb59026` |
| Three scored cases after retry | `12c34f9d726177c5f6e22749ea5e0c2dc8b1208d94d3eb6b9704b06e5f76f9cf` |
| Retention consent | `d8805ea7f890cdd35c79a578366121834bd782e2848205522f9a40917805047b` |
| Four scored cases | `a829b7ed912332052c0c0cc422a7306ed20a0d236b9086571fdd12caa699d375` |
| Telephone refusal | `de3dcba33ef2fdf1d0303207548df82ba7149f3942a0525013247cac756524ca` |
| Four scored cases and refused telephone setup | `c16f66ddfa17dd19b035d0d23f04b1be1fa7b476ea367a22e20f9a66c87b3829` |
