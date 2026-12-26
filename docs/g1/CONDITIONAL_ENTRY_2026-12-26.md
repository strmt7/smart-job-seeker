# Conditional entry and visual ownership, 26 December 2026

R02 development evidence. No external application or live website was used.

## Research question

Can the local model use the rendered warning to avoid resetting a verified
input, then recognize a newly revealed field without repeating a previous
entry? The prior confirmation case produced the same order with both
controllers. It could not answer this question.

[React state reset behavior](https://github.com/reactjs/react.dev/blob/main/src/content/learn/preserving-and-resetting-state.md)
and [address autocomplete semantics](https://github.com/mdn/content/blob/main/files/en-us/web/html/reference/attributes/autocomplete/index.md)
describe why address controls can be replaced and why administrative
levels vary between countries. [WooCommerce's country transition report](https://github.com/woocommerce/woocommerce/issues/46270)
describes the old region being checked against the new country. A
[second report](https://github.com/woocommerce/woocommerce/issues/63423)
describes a different interaction between autocomplete and a changing
form. [Expensify's address report](https://github.com/Expensify/App/issues/102630)
raises the opposite failure mode of retaining a previous state. These
are hypotheses about dynamic forms. They are not measurements on job sites.

## Frozen development case

Revision 6 appends one case to the existing 18. The case starts with city
above country and warns that changing country clears the city. Selecting
the candidate's country also adds a province. The terminal review uses
values retained by the page. A disabled button is the only delivery control.
Neither the applicant values nor the dependency order is coded into the
planner. The controls and candidate are fictional.

The [independent preflight](../FORM_EVALUATION.md#fictional-development-panel)
knows the authored dependency and enters the trigger first. It verifies
that the case is solvable. It does not measure model performance. On
Windows it now shares the existing private-pipe browser launcher. Chromium
157.0.8103.38 ran in an AppContainer with zero capabilities and no loopback
exemption. All 19 cases passed, including 12 final reviews and seven manual
stops. The receipt bound the terminal images, the worker exited successfully
and cleanup was confirmed. Previous revisions reproduced their digests.

- Corpus SHA-256 `a0220512ff64ef393ec3e92b38e713b1f0474da4bcdcbc4120dc475ef20b39c6`
- Preflight SHA-256 `de606d47cb5598916e68c39499e2f8b31024e41e9274fe3ca2e2c74bb4bf6851`

## Model comparison

Run the [private rehearsal](../LOCAL_VISION_QUALIFICATION.md#model-selected-order-in-a-saved-form)
with `address-reset`. Use the shared Qwen4-35B-A3B-Unbound-Compact model,
Strata Lite 0.1.83, xhigh, greedy sampling, 65,536 tokens, a 17 GiB outer
Job, a 16 GiB worker and an 8 GiB host reserve. Keep the detail zoom
experiment off. The first two runs used identical app source.

| Controller and readback | Verified fields | Generations | Outcome |
| --- | ---: | ---: | --- |
| Model, original detail | 2/3 | 16 | Province heading unresolved |
| Default, original detail | 0/3 | 7 | City cleared by country change |
| Model, isolated detail | 3/3 | 19 | Verified declared final review |

In the first run the model returned `[2, 1]`. It selected country first,
discarded the rest of that plan when the form changed and chose `[1, 2]`
for city and province in the new view. All three native values were correct.
In the default run the browser invalidated the city entry and stopped on
the change. Neither run incorrectly reached a ready state.

## Isolating a label from surrounding fields

The first overview showed the correct province value under a bare label.
The required second read repeated the question as its own section caption.
The source contained several controls and the actual heading was far above
the input. [OmniParser](https://github.com/microsoft/OmniParser) separates
interface elements. [Qwen-VL issue 1001](https://github.com/QwenLM/Qwen3-VL/issues/1001)
and [SGLang issue 11896](https://github.com/sgl-project/sglang/issues/11896)
describe localization difficulties on different models and workloads.
No code or model was imported.

Use the existing region renderer on the second read when a crowded
overview contains one bare target with the exact native value, lacks a
scoped match and has no competing owner for that leaf. Retain the overview
and original detail. Require the complete caption chain, printed label and
control regions from one capture. Never combine overlapping regions.
The reader receives separate pixel strips without the expected answer.
Only one exact section, label and value reading can pass. The independent
grader checks both observations and consumes a distinct generation for the
derived image. The previous repeated-value path remains separate.

### Repeat and limits

The revised run repeated both orders. Its first 18 screenshot files matched
the initial planner run byte for byte. The nineteenth was a bound image
with the correct heading, question and value. The final review matched
three native and three visual values with no extra rows. The three entry
intervals recorded zero replay activity. Minimum available physical RAM
was 19.72 GiB during this repeat. This shows one development completion
where a nonidentity order mattered. The default had already stopped before
the affected readback. It was not rerun with the revised reader. The raw
generation totals cover different stages and cannot establish throughput.

Native result SHA-256 in table order

- `9e6e3812f084b1c2fc30c3960544f0268b8e68886264152102698a97362d00cd`
- `c956e6f16b6e2a7e8997274bee8163b506a094457523067855a76e4c2fb5742e`
- `1ce365c88c22d2c688c4f9b1305b2f80ac4dde5d22b6b6fa6902ae01df39c7de`

Focused verification passed 61 visual review tests with nine opt-in tests
skipped, 97 Python tests, workspace formatting and strict web-app Clippy.
Nine private model traces passed the image and generation accounting checks.
These include failed journeys. Accounting does not change their outcome.

### Next comparisons

1. Reverse the run order on another family. Include a dependency without a
   written warning and a form with a valid value that must survive a redraw.
   Measure decisions before any state change and preserve the first failing
   target. Count correct manual stops separately.
2. Pair repeated groups and competing owners, including non-Latin text.
   Reject cross-owner answers, stale captions and overwritten evidence.
   Test stable and disappearing choices before expanding allowed transitions.
3. Keep model ordering opt-in. Expand the [paired plan](FORM_REHEARSAL_2026-12-26.md#prioritized-implementation-plan)
   to include the new development case. Compare proposed orders with actual
   entered prefixes and complete journeys on unfamiliar platforms. Keep
   delivery disabled and retain the independent release gates.
