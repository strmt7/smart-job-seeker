# Visual verification and inference settings, 18 December 2026

The selected Qwen4-35B-A3B-Unbound-Compact pack is a third-party derivative.
Its [published checks](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata)
do not establish accuracy on application forms. Use the same frozen inputs,
driver and answer keys when comparing changes. The [runtime audit](QWEN_RUNTIME_2026-12-18.md)
records prior failures, context usage, prompt comparisons and capture digests.

## What to keep and what to test

1. Keep the highest advertised [reasoning effort](https://huggingface.co/Qwen/Qwen4-35B-A3B)
   and 65,536 context for these single-turn checks. Evaluate longer budgets where
   the runtime reports truncation, exhaustion or loss of necessary history.
   The overview spelling error occurred well inside the available context.
   Record prompt, image, reasoning and final token counts separately.
2. Compare the deterministic decoder with the official thinking sampler on
   matched inputs. Use temperature 1, top-p 0.95, top-k 20, min-p 0, repetition
   penalty 1 and presence penalty 0. Preserve the seed and keep the planner
   fixed. [Community reports of loops](https://www.reddit.com/r/LocalLLM/comments/1yke8n7/qwen4_stuck_in_reasoning_and_iteration_loops/)
   motivate tracking stuck generations, invalid JSON and missing stop tokens.
   They do not establish which sampler wins on this pack.
3. Keep the full overview and selectively request additional native-resolution
   regions for unresolved fields. [UI-Zoomer](https://arxiv.org/abs/2604.14113)
   and [GroundCascade](https://arxiv.org/abs/2611.13177) study selective zoom
   and the risk of losing surrounding context. Their target is GUI localization.
   Evaluate text accuracy, section ownership and native values independently here.
   The [official multimodal tools](https://github.com/QwenLM/Qwen-MM-Plugins/blob/main/src/capabilities/api/skill/SKILL.md)
   use normalized boxes on orientation-corrected pixels. Compare against
   browser geometry in the same frame and scale before using a region.
   Keep applicant images local. A [community report](https://github.com/Niko1221/Strata/issues/9537)
   describes repeated prefill on image turns with a different Lite build.
   Measure cache reuse before retaining long visual histories. This report
   does not explain the single-turn French transcription errors.
4. Compare the newer AMD runtime on a separate derived pack. [Strata 0.2.34](https://github.com/Niko1221/Strata/releases/tag/v0.2.34)
   retires Lite on AMD and performs a migration. Check conversion footprint,
   profile binding, image reader, context, private transport, memory and stop
   behavior before loading any candidate against the application. Preserve
   the original shared pack and keep installation changes isolated.
5. Test dense screenshots with measured picture budgets. A [Strata issue](https://github.com/Niko1221/Strata/issues/9359)
   reports 2/5 correct document numbers at 300 and 5/5 at 2,048 image tokens.
   That experiment used the GGUF reader on NVIDIA. The [pinned Lite reader](https://github.com/Niko1221/Strata/blob/v0.2.33/engine/src/q4lite/q4_vision.hpp)
   has a different ceiling of 1,024. Altering the app's accounting alone
   cannot raise it. Compare 1,024 and 2,048 only on a reader verified to
   support both, using the same inputs and actual expanded token counts.

## Matched sampling comparison

The contact-similar separate-frame run used the same browser, fixture,
model weights, projector, runtime, xhigh effort and 65,536 context as the
latest deterministic run. The PNG and rendered prompt digests matched
for all three inputs. The overview used 532 image tokens and the two
independent heading checks used 84 and 72. Only visual sampling changed.

| Visual decoding | Overview criteria | Isolated headings | Generated tokens across all three calls |
| --- | ---: | ---: | ---: |
| Greedy | 2/2 | 2/2 | 1,532 |
| Official thinking sampler, seed 137 | 2/2 | 2/2 | 2,015 |

Both verified two child entries, left the parent blank and rejected the
incorrect email. The sampled browser closed with zero non-read requests.
Minimum sampled available host RAM was 20,416,471,040 bytes. Together with
the earlier failure on contact-regions this supports keeping the current
default pending wider matched tests. Neither setting is proven optimal.

Native result SHA-256 digests, greedy then sampled

- `89545646792f9bf7dbb5a6ef56f396c0828ab44630138c3346b3fec79733983a`
- `f22f82f3080cb9d64c156ebac1577c8772bdf6bdccd0de6e263f5d3b4f9c3954`

## Local visual tools

[Qwen MM Core](https://qwenlm.github.io/qwen-mm-plugins-hub/plugins/core/cookbook/)
offers local image crops, box annotation and document rendering. Its coordinates
are normalized to 0–1000 on the displayed image. The [OCR and grounding plugin](https://qwenlm.github.io/qwen-mm-plugins-hub/plugins/api/)
requires a compatible model endpoint. Keep candidate images local. The current
worker uses private pipes. A second call to the same reader can repeat the
same error. An independent local recognizer can offer another observation.

On this host the [Windows OCR engine](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr.ocrengine)
recognized both headings and both populated values as unique, case-sensitive
lines in each of three English screens. This included the Candidate heading
previously misread by the model. The probe refused a substituted screenshot.
It checks **line presence only**. All three screens share the same two values.
No field association, visual approval or general recognition rate follows.

To repeat with the retained fictional PNGs, point each variable at the
corresponding full screenshot in its native run's vision-fixtures directory.

```powershell
powershell.exe -NoProfile -NonInteractive -File tools/compare_heading_ocr.ps1 -Regions $regions -Sections $sections -Similar $similar
```

### French paired comparison

The [French cross-frame case](QWEN_RUNTIME_2026-12-18.md#french-contact-ownership-in-a-child-frame)
used identical source captures, overview and rendered prompt hashes with
and without `--double-headings`. An independent bitmap comparison verified
every output pixel against the original sample at half the coordinates.

| Heading | Original tokens | Doubled tokens | Qwen at both sizes | Windows OCR on overview |
|---|---:|---:|---|---|
| Contact d’urgence | 80 | 312 | Contact d'urgence | Contact d'urgence |
| Vos coordonnées | 76 | 296 | Vos coorddonnées | Vos coordonnées |

Both Qwen runs failed strict heading verification despite correct field
values. Keep enlargement experimental. The doubled run closed the browser,
stopped the worker and recorded zero non-read requests. Native receipt
SHA-256 `a1d3983d247a9a54101a5e45761f51c4440f8ec568d94e07840cd4dddf1f4048`.

Append `-French $french` to the OCR command for the frozen French overview.
The en-US reader matched one heading and both values using ordinal comparison.
Both readers missed the same punctuation. Agreement between them cannot
replace independent verification. The English controls retained six of six
headings and six of six values.

Next, evaluate box overlap with native section and field bounds, translated
labels, identical headings, reordered sections, clipped text, low contrast,
blank fields and deliberately incorrect answers. Require the current image,
frame, selector and live readback to agree. Preserve the original disagreement.
Missing language support or conflicting evidence must leave the field pending.
Keep [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR/releases) as an
independent comparison candidate if Windows language coverage is insufficient.
