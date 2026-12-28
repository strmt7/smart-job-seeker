# Does the rest of the page change the answer?

On three fictional review pages the local model transcribed all 18
heading, label and answer combinations from full-page screenshots. The
first screen alone showed 12. The most useful difference was a warning in
the footer of a page titled “Application review”. It said the applicant
was on step 2 of 4. Muse called the first screen a final review. Given
the complete page it recognized an intermediate step.

## What this measures

This was a paired screenshot test, independent of the application's
acceptance logic. Each page had three sections and two rows per section,
with repeated field labels. We froze the screenshots and reference rows
before inference. The prompt received no expected text, counts or field
locations. A row had to have the exact section, label, value and position
in reading order. An intermediate page still had six displayed answers.

| Page and image, in run order | Exact rows / page | Phase reported | Image tokens | Decode ms |
|---|---:|---|---:|---:|
| Work history, first screen | 4/6 | Final review | 1008 | 7198 |
| Work history, entire page | 6/6 | Final review | 1023 | 7341 |
| Addresses in Greek, entire page | 6/6 | Final review | 1023 | 10976 |
| Addresses in Greek, first screen | 4/6 | Final review | 1008 | 8952 |
| Intermediate step, first screen | 4/6 | **Final review, incorrect** | 1008 | 6130 |
| Intermediate step, entire page | 6/6 | Intermediate | 1020 | 7647 |

Both views transcribed every answer they could see. The gain was
additional context. No visible row became more accurate. The existing
workflow can request detail images and checks native evidence separately.
This experiment does not show that the old product accepted the
intermediate page, or that individual field checks can be removed.

The browser ran headlessly in a Windows AppContainer without network
capabilities. We served fictional markup from memory and refused other
requests. Two earlier attempts to inject markup into a blank page hit the
session deadline. Their temporary profiles were gone after exit. A third
run found a 15 px scrollbar difference. The paired run used the same
scrollbar styling throughout and compared the first screen byte for byte
before and after each full-page capture. The viewport was 1024 × 790.
Full page heights were 1107, 1107 and 1172 CSS pixels. Every screenshot
was a single PNG. No stitching, OCR service or remote model was involved.

All six reads used the registered Muse Glimmer 1.5 30B model, Strata
HIP 0.1.94, CPU vision, xhigh reasoning and 524288 text context on one
shared worker. The existing summary prompt and schema from the grouped
readback study were held constant. The client verified six completions,
no invalid answers and at least 15,105,208,320 bytes of available RAM
at its samples. Wall time including admission and verification was
170.573 seconds. Decode time excludes image processing, queue time and
other work. One pass on three related layouts gives no general speed
or accuracy estimate.

Local run `whole-99i1l1mq` under the private interface study retained the
fixture generator, screenshots, expected rows and responses. SHA-256
identifies each input group.

| Item | SHA-256 |
|---|---|
| Cases and image hashes | `05592bb7c8be816e0bd798d2f8ade2475977ae977b631383489ba88614081402` |
| Prompt | `c561e73ea5076feb871b7993fb28859723bfd96493d99ce126dddacc28446115` |
| Worker responses | `f94d3a62533b6c8b4291f43c7c2525a51c0d9a56508324fe3334233a8185cb8f` |

## Design and limits

[Microsoft Power Automate](https://learn.microsoft.com/en-us/power-automate/desktop-flows/ui-elements-fallback-mechanism)
documents image fallback for locating elements.
[UiPath](https://docs.uipath.com/activities/other/latest/ui-automation/cv-scope)
organizes visual actions within a screen scope.
[ScreenSpot-Pro](https://arxiv.org/abs/2504.07981) and the
[zooming study](https://arxiv.org/abs/2512.05941) evaluate grounding
in other tasks and models. None establishes a success rate here.
We use the page to interpret the step and retain local independent
checks for the individual answers. No vendor integration is required.

The [model card](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B)
lists a reference maximum of 4096 visual tokens per image. The
[Strata maintainer's description of the shipped grid](https://github.com/Niko1221/Strata/issues/11109#issuecomment-8007142569)
distinguishes 4096 patches from 1024 merged tokens. The local adapter's
expected counts agreed with the engine's prompt accounting. Increasing
the text context or changing an accounting constant cannot increase the
image detail. [CPU encoding reports](https://github.com/Niko1221/Strata/issues/10949)
also concern different versions and workloads. We left the shared
installation, profile and quantization unchanged.

The recorded browser now takes a single root-document screenshot for
scrolling summaries at the origin and device scale 1, within the existing
2048 × 2000 tile and 4 MiB encoded input limits. It uses
[Chromium page geometry and capture](https://chromedevtools.github.io/devtools-protocol/tot/Page/)
without scrolling or changing the window. It retains this image as the
review and sends it untrimmed. A second capture after inference must match
both its size and its digest. Native row visibility continues to require
the original viewport checks. An offscreen answer still requires separate
verification. A fresh label, changed heading, extra row or changed answer
cannot be accepted just because the page looks complete.

Short pages retain the existing overview. Oversized pages, embedded
views, independent scrolling regions and virtual lists do not gain full
coverage. See the [Playwright scroll container report](https://github.com/microsoft/playwright/issues/12962)
and [Puppeteer capture discussion](https://github.com/puppeteer/puppeteer/issues/5080).
Measure those separately, including sticky elements, overlays and late
changes. Test held-out layouts and compiled journeys before making any
claim about autonomous completion.

Run `tools/qualify_rehearsal.py --engine <isolated-engine> --recorded-case scrolling-review`
on Windows using the existing isolated Python environment. The native
regression passed. It reaches a read-only review, checks the exact
document image, changes just the offscreen step number and verifies
that unchanged viewport bytes and an unchanged answer cannot conceal
the change. No model is needed for this regression.

## Compiled follow-up

The [scrolling pair](../FORM_EVALUATION.md#scrolling-review-pages)
has input SHA-256 `3ece53c748b8ba999df6ee8f91e2443346f01be17305fc19498c651304e0b363`.
The first attempt was refused before the seed stage. Windows reported
11,925,602,304 available bytes against 12,199,247,872 required including
the system reserve. No child started for that stage, all 2,009 staged
items were removed, and the private receipt was retained under
`preparation-panel-6epsh6iz`. This is a host interruption, with no case
outcome. Use the same frozen pair when there is headroom.
