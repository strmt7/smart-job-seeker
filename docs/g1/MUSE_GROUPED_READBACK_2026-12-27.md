# Grouped field verification on Windows, 27 December 2026

## Question

Can Muse verify an entered value and its owner when several related
fields appear together? The [earlier Greek rehearsal](ADDRESS_RESET_PAIRS_2026-12-27.md)
retained the correct region but introduced an extra letter when rereading
the label. That journey remains a failure. The [English entry order
trial](MUSE_ENTRY_ORDER_2026-12-27.md) addresses a different problem.

The compiled comparison uses the [same Greek form](../CLOUD_DEVELOPMENT.md#compare-grouped-text-on-the-greek-address-form),
a fictional applicant, model-selected entry order and no detail zoom.
Both runs use source `fd4bad9c`, shared Muse Glimmer 1.5 through Strata,
xhigh reasoning and a 524,288-token maximum. The browser has zero
AppContainer capabilities, no loopback exemption and no delivery path.
The app closes and reopens the saved attempt in each run.

## What changes in the trial

1. Keep the original post-entry screenshot. For a text field in a group,
   the first pass must report multiple rows with exactly one matching
   full path and value. Reject a competing leaf label even when its
   capitalization or spacing differs. Reject a repeated value.
2. Use the same mandatory second generation. For an eligible match, present
   the section captions, label and control as separate strips from one
   screenshot. Do not send the expected text in that read. Require exact
   agreement on all three parts and independent browser confirmation.
3. Recheck the retained screenshot identities on reopen. The offline
   grader separately reconstructs each strip from the native boxes. It
   checks every sample, including the gutters. A repeated capture number
   fails even if the two files would have identical bytes. Separate
   captures of the same view can legitimately have identical pixels.
4. Keep both receipts, including incomplete journeys. The
   [comparison command](../CLOUD_DEVELOPMENT.md#compare-grouped-text-on-the-greek-address-form)
   checks the effective and requested settings separately and requires
   actual use of the layout. A run that falls back everywhere cannot
   establish an effect.

Native scale refers to the extracted pixels, before the
[Strata vision encoder](https://github.com/Niko1221/Strata/blob/v0.2.44/engine/src/glimmer/glimmer_vision.cpp#L1479-L1612)
forms its grid. The [image sizing discussion](https://github.com/Niko1221/Strata/issues/11109)
describes different behaviors across revisions. The final image can still
be resampled. [Pillow verification](https://pillow.readthedocs.io/en/stable/reference/Image.html#PIL.Image.Image.verify)
alone does not decode pixels. The grader reopens and decodes each PNG.

## Matched Greek result

| Address form | Native values | Visually verified | Grouped reads | Generations | UI seconds | Result on reopen |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Original image | 3/3 | 2/3 | 0 | 16 | 348.701 | Review required at region |
| Separated strips | 3/3 | 3/3 | 2 | 19 | 448.406 | Verified final review |

Both runs selected the country first, refreshed the form and entered the
city and region. The grader found no entry for the unsupported previous
city, no unexpected or incorrect values and no false ready state in
either run. The saved view opened on the affected field after a
stop. The successful attempt reopened on its three verified review rows.

The six original entry and detail image hashes, the three field keys
and their native values matched across runs. Only
`runtime.grouped_readback_enabled` and
`compiled_identity.grouped_readback_requested` differed in the
comparison identity. All identity fields were available.
The original blind read reported `Περιοφέρεια` instead of `Περιφέρεια`.
The trial used strips for both city and region and transcribed
`Περιφέρεια` and `Πελοπόννησος` exactly. The reviewer did not
accept approximate spelling. Both clients closed, with all 2,009 staged
files removed from each run. The shared listener stayed available.

The baseline produced 16,212 tokens in 189.027 seconds of native decode.
The trial produced 22,634 tokens in 300.386 seconds of native decode.
The trial reached the later review steps. These durations include
different amounts of work on a shared host. One matched development
pair cannot establish a speed change or justify a new default.

| Evidence | SHA-256 |
| --- | --- |
| Compiled sources | `6e832a86fda68d45517b1ffddc902980b64c3807ffbe6e029c20fbdca6c1bb5c` |
| Windows app | `f8cc5e98a1b6c2a5f5409bd42b140cdc355e91081aa7bfcbc069f06e1167fcba` |
| Baseline receipt | `b981979b7e805c001bef07f79c66b637bc2ce4f92db9807cff878b00a005609f` |
| Trial receipt | `a028f70530db690095b4c0ad723d1bd7de96d3ea65cc1d77b456880b9211350c` |
| Matched regrade | `bc783e371b307ede0ac6a37ae8de3de0ea5d587e22160166d3824e379c5deb9b` |

## Interrupted Arabic comparison

The `address-ar-b` baseline on the same build stopped when Windows
reported 6,432,444,416 bytes free, below the calculated reserve of
6,830,538,752 bytes. The browser stage had run for 420.475 seconds.
The qualification job recorded 526,479,360 peak committed bytes.
That job excludes the existing shared server and other projects.

The whole owned process tree drained. All 2,009 staged files were
removed. The grader recorded one interrupted start and zero scored
journeys. Keep it separate from the earlier successful Arabic run.
Do not start a competing model. Repeat the ordered baseline with a
fresh directory when capacity permits, then run the trial independently.

| Evidence | SHA-256 |
| --- | --- |
| Interrupted receipt | `403239b69e2648b0618af248422805be232cd7d09e8f32c08778f75d0fec06d6` |
| Interruption summary | `fc7030dd811d17ae390d8543d20c68e066b23629c4e8467734e432a8cab78b46` |

## Scope of the other checks

- The Windows Rust workspace run at `67adbbc6` passed 1,866 tests with
  499 ignored. Later changes passed workspace Clippy, seven grouped
  tests and 31 capture tests with three opt-in tests ignored. A separate
  run of the earlier capture code ended before reporting its duration.
  There is no measured speedup.
- The Python suite ran 429 tests. Of these, 420 passed and nine skipped.
  Seven skipped image checks passed with the existing Pillow 13 interpreter.
  The two remaining cases concern replacing a path under an open file and
  creating a symlink on Windows. The [shared-client checks](MUSE_SHARED_MEMORY_2026-12-27.md)
  cover memory pressure and private startup.
- All 18 saved review checks passed across 390 and 1,440 pixel viewports.
  A user can revisit the last verified checks from a sign-in stop and return
  without re-entering an answer. The saved viewer can open the rechecked
  field image, original overview and bound enlargement. Inspecting an image
  never clears a stop.
- The nested mailing address preflight verified distinct outer legends
  around identical inner headings and city captions. The previous city
  was empty initially, after the current city edit and after the province
  edit. These samples do not establish continuous absence of a write.
  This was a browser fixture check, separate from model performance.

| Evidence | SHA-256 |
| --- | --- |
| Saved review UI receipt | `b582e66a9c1ecc78ec33df2b05339888950720132a4869bed7e6d21d43c72a40` |
| Nested form corpus | `93b6bca365a141991b1a9c289233fc1880794d643de124301314b34cb78c36c3` |
| Nested form preflight receipt | `7b2e37fe9014e4aaba31d59aced86eab74b13d8d2cdf157b4dd4df4369186d31` |
