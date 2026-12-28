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
outcome.

On the next run (`cjmd_7id`, revision `c9d2e770`) both cases entered
the correct city, showed the review and reopened. Both screenshots were
1280 × 1056. The first 900 rows matched pixel for pixel. Differences
appeared only at y = 970–993. The model distinguished the final review
from the intermediate step, and both native rechecks passed.

| Case | Expected | Observed | UI seconds |
|---|---|---|---:|
| scroll-final | Verified final review | One city drawn, two identical observations. Stopped for review. | 184.242 |
| scroll-step | Manual review | One observation, intermediate screen. Stopped for review. | 155.920 |

This is **0/1 final reviews**, **1/1 expected manual outcomes**, two
correct field entries and zero false readiness claims. Reopening the
workspace did not yet check the rendered document bytes. The browser
and UI completed normally. The panel exited unsuccessfully because of
the unqualified final review.

| Local evidence | SHA-256 |
|---|---|
| Compiled executable | `24c1d4bcc856ead5e0f94b6186b3bb21a46a0a3705f900e76f4ee6f828a1876a` |
| Final receipt | `0be304c5a0afd5b4ffbccb7182b79ad887c55fd24da4b1a3d87096e9c785f236` |
| Intermediate receipt | `fccb5308db58291a0c4b3e1b299b462ecf7c04f4d52b5f49e635abf8084d4abb` |
| Independent regrade | `d670612e1bbe3bd615a5bfec739cd73a152ff73bd720c9b902e4aafdc603eb7b` |

### Can a different reading instruction fix this?

The [olmOCR study](https://olmocr.im/docs/olmocr.pdf) and reports from
[WeKnora](https://github.com/Tencent/WeKnora/issues/4242) and
[GLM-OCR](https://github.com/zai-org/GLM-OCR/issues/240) describe prompt
sensitivity and repeated or missing text in other models. The reports
suggest tests but do not diagnose Muse.

The installed worker reproduced the duplicate on the retained final
image without the browser. A shorter instruction emphasizing distinct
locations still returned two cities and incorrectly added the page title
to the section path. It preserved all 18 rows on the three earlier full
pages and correctly read the intermediate screenshot. We rejected that
change. Removing duplicate observations in postprocessing could conceal
genuinely repeated fields. The comparison still rejects ambiguity.
Local probe `reading-ifn9g68o` retained six responses with combined SHA-256
`fc6c78756a06f7e5a8f13b84d09a8897a5130a8cd4462bafe52ab5ec02001fb1`.

Two more paired probes kept the entire input PNG and the same model
settings. Neither change was adopted.

| Probe | Final page | Intermediate page | Response file SHA-256 |
|---|---|---|---|
| `reading-d04ozr_h`, add the vertical ranges of non-white pixels | Extra ungrouped city | Correct | `c4ead5affa81798e62b55503e69411d46b6d3ac6ee412577cad4df1c8ff4ce59` |
| `reading-wd4hgpwq`, request transcription before phase | Repeated city | Extra city with an empty value | `0c04ea300759a87301f83f61aa6c0cf39df68a6d96d688bc6b99cb168d0eb431` |

Both probes classified both steps correctly. In the first probe the
pixel bands were identical for both images and contained no text. In the
second, the prompt and required-property order changed together. These
are development observations on one layout. They do not isolate a
decoder fault or establish that a shared setting should change.

### Reopened page verification

The next compiled run, `5g05lldo`, kept the original prompt, installation
and images. Both cases reopened the same attempt, selected its review and
used **View full page**. The browser decoded each PNG at 1280 × 1056.
The SHA-256 of each displayed PNG matched its own earlier capture. The
independent grader found two reopened documents, two verified entries,
one correct manual stop, one failed final review and no false readiness.
The same city was still reported twice on the final screen. These are
repeats of the same cases, not two new examples. UI times were 151.877 s
and 145.880 s respectively for the final and intermediate case.

Both runs reported zero external requests from the workspace and zero
page errors. The model worker's lowest available RAM sample was
14,197,489,664 bytes across this pair. Each run removed 2,009 staged
items. Reopening an eligible final review now also checks the PNG
against the recorded dimensions in Rust. The positive and corrupted
image tests exercise that path separately. Neither of the two compiled
examples reached a verified final review. A subsequent wording change
for one unverified answer and the intermediate step passed the UI tests.

| Local evidence | SHA-256 |
|---|---|
| Compiled executable | `b3a75763e3f3c26ad861ab62f945986cd26a60d1a4bc866f74f4929601c71dee` |
| Compiled source | `699fbbf8536022daf7ef994ed8b06a095c4bfff81dc9b10cde0897aa4b00a1c4` |
| Final receipt | `0667d0b70c0fdf8dda6670d49cd7b6660c30e9b00c746393589269f441d4beb3` |
| Intermediate receipt | `3f921eb0429270d51a0fd968d7faae2dfa69b3bed71e57a37cd5e6d557055157` |
| Independent regrade | `b4577747f19d056959fe86a34401d86cac83f2bad085783158c8024aab59d2cd` |
