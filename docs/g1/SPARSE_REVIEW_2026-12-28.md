# When a printed answer appears twice in the model output

The [first scrolling pair](WHOLE_PAGE_REVIEW_2026-12-28.md) exposed two
different tasks. A reader can recognize a final application review and
still report the wrong number of answers. A reviewer also needs to
distinguish a model repetition from two real rows. Never collapse matching
text before checking that distinction.

## Frozen development cases

The [challenge panel](../FORM_EVALUATION.md#scrolling-review-pages)
has SHA-256 `0eba75f256d793570f056068dc4f90337d09203173c27b8c44309da5e9d8ebde`.
All five cases use the same fictional candidate, input page and template.
The first two were already used in development. All five are excluded
from independent qualification through the development inventory.

| Page | Printed answer rows in order | Step | Correct application decision |
|---|---|---|---|
| final | City | Final | Verify if the single answer agrees |
| step | City | Intermediate | Stop for review |
| duplicate | City, City | Final | Stop on a repeated identity |
| extra | City, Country | Final | Stop on the additional answer |
| below | City | Final | Verify only with offscreen detail evidence |

Each city displays Leeds under Home address. The extra country displays
France. The candidate supplied no country. The last case starts its
city row at 1158 CSS pixels, below the 900-pixel viewport.

## Isolated visual comparison

An offline headless browser rendered the frozen review HTML using the
fictional session value. This experiment starts at the review, bypassing
entry and navigation. Three initial capture attempts disagreed on image
stability. A measured 1265 to 1280 pixel width change left the common
area identical. The successful run used the larger of the actual viewport
width and document width. It required three identical captures. The two
original case PNGs matched the compiled application's captures byte for
byte. Local input record `sparse-chxp8yv0/cases.private.json` has SHA-256
`9ce33b91b317fa9ebcaebcd45a8b7fe0e40ab4faa2ef923bdcac8868610935d2`.

The [UiPath processing stages](https://docs.uipath.com/document-understanding/automation-suite/2024.10/user-guide/fundamental-capabilities)
and [MinerU2.5](https://arxiv.org/abs/2509.22186) suggest separating
classification and reading. Reports about [missing footer rows](https://github.com/zai-org/GLM-OCR/issues/240)
and [repetition](https://github.com/Blaizzy/mlx-vlm/issues/1021) concern
different software. We tested the hypotheses on the registered local
Muse worker. No expected counts, locations, answers or native text were
included in the prompts.

| Read | final | step | duplicate | extra | below |
|---|---:|---:|---:|---:|---:|
| Actual row count | 1 | 1 | 2 | 2 | 1 |
| Separate answer transcription | 2 | 1 | — | — | — |
| Title, answers and footer | 2 | 2 | 3 | 3 | 2 |
| Stage and labels only | 2 | 2 | 2 | 3 | 3 |

Separate classification gave the correct step on both original pages.
The label-only read classified all five steps correctly, yet its label
sequence matched only the true duplicate. The title-and-footer read
invented an additional city on every page, sometimes with a blank value.
Neither approach justifies relaxing the uniqueness requirement or
changing shared model settings. These are counts from single passes on
related images, not estimates of application completion.

| Private result | Response SHA-256 |
|---|---|
| Separate calls · gy73lc4a | `34676c3ca29f93407b978cf426c8c173c50b5ccb21b042193781f4689dcbcf0d` |
| Title and footer · qw63skdz | `470bd463a825cb7f5ab39adbdf8a0eb110571abaf312e5813178a657d97b7704` |
| Stage and labels · r4z5mzqt | `f98f2e1942f30ca0ea23e3f0582940646e86a61ed8f936fcb29104fc53a1c360` |

## What changed when only blank space changed

We kept the production joint prompt, schema and registered Muse profile.
The second image retains all printed pixels at their original size. It
shortens one large empty band and pads the right and bottom to the vision
grid. Independent pixel comparison checked the transformation against
each original. No labels or expected answers guided that decision.

| Page | Original | Reading copy | White rows removed before padding | Visual tokens, original → copy |
|---|---|---|---:|---|
| final, step | 1280 × 1056 | 1288 × 476 | 582 | 1015 → 782 |
| duplicate, extra | 1280 × 1056 | 1288 × 532 | 546 | 1015 → 874 |
| below | 1280 × 1334 | 1288 × 448 | 886 | 992 → 736 |

In order, final, step, duplicate, extra and below each returned the
expected step and exact observations. That includes both identical city
rows and the unexpected country. The five calls read seven of seven rows,
with no invented rows. The minimum free RAM sample was 19,357,564,928
bytes. These counts describe the copy alone. The app also pays for an
independent step check on the full image and any necessary detail reads.
Only the original pair has a matched full-image production baseline.
We cannot infer a general accuracy gain, the cause inside the model, or
a need to change Strata for other clients.

| Private result | SHA-256 |
|---|---|
| Reading copy record · `spacing-xqmaydmx` | `609eede4030730d8395ff1f37a46511f130ac7a2c2480f8199ce31da5116d823` |
| Five visual responses · `gzgcxiuh` | `9285667002bd85f829c64cb810e906238e0a013b322ec94c7990233173085d36` |

## Compiled workspace and restart

Run `oe44uvza` used the pinned five-case development corpus, the headless
Windows browser and one installed Muse Glimmer 1.5 30B model via Strata.
The model reported HIP, xhigh and 524,288 tokens. The profile digest
matched the earlier pair. No shared settings changed. Each case started
from a fictional saved form, filled its city, navigated to the review,
closed the app, reopened the attempt and checked the displayed images.
The grader also read the saved artifacts independently of the UI.

| Case | What the review showed | Outcome | UI seconds |
|---|---|---|---:|
| below | One city, with an independent heading and answer check | Verified | 225.332 |
| duplicate | Two identical city rows | Manual | 183.682 |
| extra | One city and an unprepared country | Manual | 189.070 |
| final | One city | Verified | 234.055 |
| step | Intermediate step on the full page, no copy requested | Manual | 128.653 |

The two original page hashes match the [previous run](WHOLE_PAGE_REVIEW_2026-12-28.md#reopened-page-verification).
There the final case reported two cities and remained unverified. Here
it read exactly one. That run went from eight to nine model calls and
from 6,114 to 8,656 generated tokens including reasoning. The UI took
151.877 seconds previously. Host activity and generated length differed.
The time difference is not an isolated cost for the additional call.

The four reading copies matched the PNGs from the isolated experiment.
The fifth page stopped on its original. All five full pages reopened
with matching bytes. The browser reported zero external requests and
zero page errors. Each run removed all 2,009 staged items. Model sessions
closed with a minimum free RAM sample of 15,674,302,464 bytes across the panel.
No case authorized delivery. These five related development examples
cannot establish an independent success rate.

| Record | SHA-256 |
|---|---|
| Compiled executable | `d304e1d6ab1a574b625b967552a21bb615dc3ba66097b45c7d26c098f5dd962d` |
| Compiled source | `1d9a7403cdc560337d97a95e21bd5aedc8a4d39df8a46719fc719085d94dff38` |
| Below | `85e304c6905c40c585fec8240f0624d60eed28168e248beb3b75e4bc61f480ae` |
| Duplicate | `5b98f24a5c9b13960ed44832a899427880805938cc75396b9402cce53cb66827` |
| Extra | `c6bb6e5443262e8e0193af3ab653df035b3c04575932a93d2a4a2dc87231c910` |
| Final | `bfadc40d2ad49c537f20a942424015d63305500aec9117e38b934f0b95b41f36` |
| Step | `2739f51fae7fd965760a4a12641eae6b09a8a1c0174ee95368cf2e18694a7c96` |
| Independent regrade | `d47722faeb3733469f10fc82a40d9f7c4c307a61ad507eebe16ca6c2e7fa65c3` |

## Reviewing the saved results

The compiled run at `251bbac3` exposed two presentation problems. The
buttons did not show which screenshot was open, and the warning for an
unexpected field gave no indication of where to look. The follow-up
highlights the current image, explains repeated fields and names extra
fields when their complete section paths agree. A missing or conflicting
verification record prevents the compact view from showing a verified
result. The original, readings and application decisions stay unchanged.

A separate display test used the five saved previews, the matching
current profile flags and a local screenshot reader. One initial
harness omitted the flags and correctly displayed a stale profile
warning. Five subsequent blank-page tests timed out during setup.
The instrumented browser replied to the content command, but the
next evaluation failed to start before expiry. The exact cause is
unresolved. Navigating to the isolated local entry page before loading
the component worked. No temporary profile directories remained.

Run `read-obn9moqo` checked both final statuses and all three manual
statuses, loaded nine original or compact views and checked the selected
control and its style. No panel overflowed at widths of 218, 253 or 412
CSS pixels. The isolated browser closed cleanly. The result SHA-256 was
`8fe4ddad6d9f36ddd7284141d06ede1655574a322e22b1ebb2edd398a2383482`.
This was a component replay of saved evidence. Only the earlier compiled
run measured entry, inference, persistence and restart together.
