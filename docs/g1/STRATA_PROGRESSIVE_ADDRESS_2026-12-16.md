# Successive required questions on an isolated form

On 16 December 2026 the [three-review exercise](../LOCAL_VISION_QUALIFICATION.md#consecutive-required-questions)
passed twice on Windows x64. Commit `46b68128` froze the HTML and answer
key before the change. The planner received the observed form and three
fictional profile facts. The grader used the key separately. The route
handlers ran in process with an isolated Chromium browser, a local HTTPS
replay and a private SQLCipher workspace. No employer received a request.

## What changed

Previously all hidden required controls had to become visible together.
With each new question the browser now checks the same document, control
order, fields and native identities. If required controls were hidden,
their count must decline. Each original hidden node must either remain
hidden in order or appear as a required field. The next inspection must
account for every remaining node and warning. Additional barriers, lost
nodes and replacement controls prevent continuation. The application
then requests a fresh review before further entry.

| Review | Hidden required before entry | Selected | Verified result |
| --- | ---: | --- | --- |
| 1 | 2 | Country | Entered Finland. Stopped when City appeared. |
| 2 | 1 | City only | Retained Finland. Entered Helsinki. Stopped when Postal code appeared. |
| 3 | 0 | All three | Two unchanged values and one new entry, `00100`. |

Each transition refused the old selection and an unapproved new request.
The two previous-residence fields remained blank. Both transitions returned
`questions_added`. All three proposals matched the independent key.
Separate identity tests covered dropped, replaced, reordered, duplicated
and misclassified nodes. Those mutations used snapshots, not the live page.

## Evidence

- Qwen4-35B-A3B-Unbound-Compact ran through Strata on HIP with xhigh
  reasoning and a 32,768-token context. Three mapping calls and one
  988-image-token viewport reading completed. Each reported zero invalid
  completions and a stopped worker.
- The final image transcription and native comparisons agreed with all
  three values. Comparing the same observations with `100` instead of
  `00100` produced a mismatch.
- One attempt retained three requests, two incomplete outcomes, two
  inspections and one verified outcome. A separate process without the
  model reopened all eight answer records, eleven screenshots, the
  original posting and the manual review state. Submission remained
  unassessed. The browser reported zero non-read requests.
- First native report SHA-256
  `0a290f7a799962a4317dfc7791ffb8fa5a0e8ee0bb2f20e2985c712bea405350`.
  The main run took 255.409 seconds including compilation. Recovery took
  1.536 seconds. Peak Windows Job commit was 4.79 GiB. Minimum available
  physical RAM across 505 host samples was 25.09 GiB. Both scratch
  directories were removed. The host audit found no project survivors
  or registrations.

## Second run with browser mutations

Before loading the model, two independent replays entered a synthetic
country and verified that the stable reveal could be reviewed. One
replaced the still-hidden postal code input with a clone. The other
removed it. Each invalidated the earlier observation and prevented a
new extension. City remained empty. The clone even preserved the hidden
count and the observed form schema. All four 1280 × 900 screenshots
had identical bytes, SHA-256
`b7c75c834db456938a6336affe110fb7c300db036f0576c5dbab03095e40ce4a`.

The browser reloaded a blank copy before the three reviews. All three
transcriptions matched again, the negative comparison failed as intended
and the archive reopened with the same counts. The browser reported zero
non-read requests. The main run took 262.445 seconds with 4.79 GiB peak
Job commit and 24.09 GiB minimum sampled available host RAM. Both scratch
directories were removed. Native report SHA-256
`1ada3a8c74c7ab7ce99940022c9ee737c720e8b65b05b11b793f49e84e32b8a6`.

This measures one fictional layout with three simulated approvals per run.
It does not establish a general completion rate. The rendered workspace,
live node replacement during inference and narrow-screen recovery still
need separate coverage for this sequence. The workflow never submitted
an application.
