# Checking the selected job on a long page · 29 December 2026

**Decision.** Give Muse the whole scrollable document when a single
native-scale image fits. Check which job a notice describes before
suggesting that an application form is present or a vacancy has closed.
Neither result can change a job's status or authorize an action.

[Google's expired posting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
covers several different ways that an opening can disappear.
[Greenhouse](https://support.greenhouse.io/hc/en-us/articles/16183212618139-Change-a-job-post-s-status)
distinguishes a job from its public post. A date or an inaccessible
page alone cannot settle which opening a notice concerns.

## Evidence path

1. Read the selected title and employer with the existing listing binding.
   Treat both the saved data and the destination as untrusted.
2. Get the [root layout bounds](https://chromedevtools.github.io/devtools-protocol/tot/Page/#method-getLayoutMetrics).
   Capture a single PNG without moving the viewport. Check the returned
   size. The application allows at most 16,777,216 pixels, 16,384 on
   either axis and 4 MiB of base64. These are capture budgets. Browser
   and codec behavior can vary, as reported for [long pages](https://github.com/puppeteer/puppeteer/issues/359)
   and [shifted captures](https://github.com/microsoft/playwright/issues/20859).
   Embedded, zoomed, offset and oversized layouts use a viewport instead.
   A failed or unstable capture can leave no visual advice.
   [Nested scroll areas](https://github.com/microsoft/playwright/issues/12962),
   lazy content and unopened sections remain limitations.
3. Ask for image evidence first. For a form or closure, ask the same
   model again using block-separated text up to 32,000 bytes. Both
   responses must identify the selected role and quote a title found in
   the text. Recheck URL, text, coverage and pixels after inference.
   The title check alone cannot distinguish same-named roles or prove
   that a phrase belongs to the quoted title. Two passes may agree in error.

## Windows checks

Use the verified offline browser directory inside the checkout's target
tree as the argument to `--browser-bundle` in both commands.

- `python -B tools/qualify_review_ui.py --native-link-checks --browser-bundle <engine>`
  passed seven fictional cases with zero non-read requests. These include
  the [four owner cases](LINK_FORM_OWNERS_2026-12-29.md) and three pages
  with a Greek opening followed by another job's closure after byte 6,000.
  At 1,280 pixels wide, PNGs for heights 2,800 and 5,000 included both
  colored ends. At 14,000 the viewport image was 1,280 × 900. All three
  kept the late text and rejected a modified observation. The first design
  fell back at 5,000 despite sufficient pixel area. The second uses the
  area budget and a separate axis bound.
- `python -B tools/qualify_review_ui.py --native-page-advice --browser-bundle <engine>`
  uses the registered Strata installation and the three frozen fictional
  pages in `apps/web_app/tests/page-advice`. The outer Job allows 23 GiB
  for the browser, wrapper and 22 GiB vision worker. The worker checks
  live physical and commit capacity again before loading each time.
  The first run verified the application form with Muse Glimmer 1.5 30B,
  xhigh, 988 image tokens, two completions, matching image digest and
  owned listener shutdown. The second load lacked the required free RAM
  above the 10% reserve. We retained the failed run and repeated the
  full set once host capacity recovered. No reserve or model change
  was needed.

## Complete model run

On the second run all three pages passed. The isolated test took
170.78 seconds. Build and execution together took 298.66 seconds.
Each page used a fresh owned worker with a verified image, 988 image
tokens, xhigh reasoning, two valid responses, zero invalid completions,
no non-read requests and a closed listener.

| Fictional page | Image judgment | Follow-up |
|---|---|---|
| Application form | Form for the selected technician role | Text agreed on the form heading |
| Listing | Open optical lab vacancy | Ranked the candidate link ahead of staff and press links. Opened none. |
| Closure | Selected engineering vacancy may have closed | Text agreed on the closure notice |

This run predates wording changes to the displayed result. In particular
the original message printed two prefixes before a link label, described
internal limits even on a three-link page and added a second period
after quoted sentences. The revised wording reports candidate coverage,
partial checks, failed ranking and omitted details where applicable.
The count concerns the eligible shortlist. The page scan rejects reaching
the inventory limit, retains up to 30 additional choices, ranks at most
ten after removing already recognized links and shows up to three.
The prompt, grading of the selected job and model settings are unchanged.

The final repeat on the new wording took 170.92 seconds in the test
and 172.19 seconds including launch. All three PNG digests matched
the previous run. All three judgments and six response checks passed
again, with no clicks, field edits or non-read requests. Six distinct
worker sessions over two runs represent three examples, not six
independent test cases.

## Regression checks

- The focused Windows route and binding suite passed 30 tests, with 24
  separately opted-in tests skipped. Five Python launcher tests passed.
  Clippy passed for both affected packages with warnings denied.

The next independent set needs misleading closures, repeated titles in
different locations, unrelated forms and tall multilingual pages. Compare
viewport and document judgments on the same fixtures, including omissions
from image downsampling. These browser observations establish capture
coverage only. They do not measure autonomous application completion.
