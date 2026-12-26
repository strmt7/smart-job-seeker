# Browser validation and visual decisions, 26 December 2026

These are R02 development observations from the Windows workspace.
Every employer, answer and application was fictional. Delivery was disabled.
The [first four cases](COMPILED_ENTRY_ORDER_2026-12-26.md) and cases
five through eight used the same revision 7 corpus and original build.

## What failed

* **Delayed validation.** The field retained the right email. The browser
  checked validity while a site-defined error was still active and stopped
  before visual readback.
* **Formatted telephone.** The overview transcribed the label correctly.
  The independent detail lost two letters. The app refused to enter a value.
* **Embedded contact.** The German email field passed visual and native
  checks. The planner interpreted an overview action as a return to a
  previous page. Its prompt only supplied fields, steps and controls.
* **Inactive contact.** The app left inactive controls alone and reached
  the declared final review.

Across these eight cases the original build verified three of six
attempted final reviews and two of two expected manual stops. It
verified eight of ten supported fields. Two unknown fields remained
empty. One entry was unverified. No case claimed a false final review.
Twelve cases lacked receipts.

## Design and verification

The browser can only observe whether a [custom validity
error](https://github.com/mdn/content/blob/main/files/en-us/web/api/validitystate/customerror/index.md)
exists. It cannot infer whether it will clear. [React Hook Form](https://github.com/react-hook-form/react-hook-form/issues/40)
describes debounced validation. [Playwright's assertion guide](https://github.com/microsoft/playwright/blob/main/docs/src/test-assertions-js.md)
distinguishes repeatable observations from actions that can change the
page. A [text entry report](https://github.com/microsoft/playwright/issues/28920)
illustrates why repeating a fill can produce different effects.

After the final input event, only a custom error on the exact retained
value permits additional observation. The browser services events for
up to two seconds, checking the same focused object with increasing
intervals from 32 to 128 ms. It never sets validity or retypes.
Built-in errors still stop immediately. A subsequent check of an older
answer must pass immediately. The isolated browser regression
`recorded_text_waits_for_the_same_unchanged_control_to_become_valid`
accepted the delayed Greek text once. It rejected a persistent error,
a value rewrite, lost focus, an ARIA error and a replacement control.
The page counted exactly six completed entries across the six scenarios.

[BrowserGym](https://github.com/ServiceNow/BrowserGym/blob/main/browsergym/core/src/browsergym/core/observation.py)
exposes screenshot and DOM observations. [Browser Use issue 4518](https://github.com/browser-use/browser-use/issues/4518)
describes a stale control after an input enabled a button. [Issue 5964](https://github.com/browser-use/browser-use/issues/5964)
describes an apparent success on a disabled button. [Stagehand issue 943](https://github.com/browserbase/stagehand/issues/943)
describes misidentified control scope. These reports motivate separate
checks for a current page, specific target and observed transition.
The Strata planner now sees a fresh viewport when the browser requests a
section decision. A separate target read and native checks still follow.
Unclear destinations stay in review.

The [earlier scale trial](FORM_REHEARSAL_2026-12-26.md) used the
existing image path in a test build. The compiled runner now offers
the same experimental second scale. It duplicates pixels exactly when
the entire view fits the vision budget. It never supplies the expected
spelling to correct a model response.

## Measuring model work

The original eight UI stages took 2,418.134 seconds. Seven model sessions
reported 59 completed generations, 24,686 output tokens and 430.506
seconds of decode time, or 57.34 tokens per second. Prompt processing
took 148.736 seconds. The embedded case discarded an additional 8,192
tokens in a repetition recovery. That attempt took 137.395 seconds of
decoding and 1.800 seconds of prefill. The remaining UI time includes
startup, browser work and teardown. No per-phase timing attributes it
to a particular component.

The [vLLM metrics documentation](https://github.com/vllm-project/vllm/blob/main/docs/features/per_request_metrics.md)
distinguishes end-to-end speed from decode speed. [A parallel benchmark
report](https://github.com/ggml-org/llama.cpp/issues/17148) illustrates
the risk of summing rates with different denominators. Here each
session is serial and the summary divides timed output tokens by total
native decode seconds. [Windows Job memory](https://github.com/MicrosoftDocs/sdk-api/blob/docs/sdk-api-src/content/winnt/ns-winnt-jobobject_extended_limit_information.md)
is reported separately from sampled host and GPU use.

## What changed in the paired runs

Each comparison used the same saved candidates and revision 7 inputs,
64K context, maximum advertised reasoning and model ordering enabled.
The single-answer pages gave the model no ordering decision. All runs
used the compiled workspace. The switches were `--strata` and
`--model-entry-order`, plus `--strata-detail-zoom` after the original
run. Keep each application and source digest separate when resuming.

1. Replaying cases 5–8 with validation observation, larger pre-entry
   detail and current-page navigation verified one final review again.
   The delayed email and telephone passed native checks, then stopped at
   filled-field transcription. The embedded case retained the right
   field but the model was unsure of the destination. The inactive
   control case still passed. No improvement in completed cases was
   measured on this comparison.
2. Replaying cases 5–6 with enlarged filled-field detail verified both
   fields and one final review. The first six archived PNGs for each case
   matched the previous run byte for byte by SHA-256. A separate seventh
   image let the model read each full caption, label and value. The
   email case reached final review. The phone case stopped at a disabled
   control. The model never received a navigation choice on that page.
   The two UI stages took 616.717 seconds. Thirteen completed generations
   produced 5,829 tokens in 99.307 decode seconds (58.70 tokens/s).
   Minimum sampled free RAM was 24.29 GiB. Both runs removed all 2,009
   tracked staging files per case.

### Ending an edit

The phone form formats its value and enables the next action on focus
loss. [HTML change events](https://github.com/mdn/content/blob/main/files/en-us/web/api/htmlelement/change_event/index.md)
can occur then. [Native blur](https://github.com/mdn/content/blob/main/files/en-us/web/api/htmlelement/blur/index.md)
removes focus. The [Cypress command documentation](https://github.com/cypress-io/cypress-documentation/blob/main/docs/api/commands/blur.mdx)
also calls out focus as a prerequisite. [Playwright discussion 10724](https://github.com/microsoft/playwright/issues/10724)
raises explicit focus release. [Cypress issue 2650](https://github.com/cypress-io/cypress/issues/2650)
illustrates why a successful input action still needs readback.

The progressive replay path now releases focus on the same inspected
native control before checking the final display. It checks document,
transport, node identity and the resulting answer. Live pages receive
no new action. In an isolated Greek telephone regression the expected
formatting passed. A changed digit, a custom error, focus redirection
and node replacement each stopped. The page observed one change and
one blur per entry and zero button clicks. The replay reported no blocked
requests, cached non-read responses or external delivery.

### Final review of a formatted value

The next compiled telephone replay verified the formatted field, selected
review and reached the saved summary. The workspace correctly withheld
completion. Two different checks failed. The summary compared the displayed
number to its unformatted input. The model read the value accurately but
misspelled the label on a mostly white 1280 × 900 viewport. Eight responses
took 45.633 seconds of decode time and the UI stage took 320.886 seconds.

The final comparer now accepts the prepared string or the exact presentation
already verified on the native telephone input. The latter requires a
verified international telephone comparison and a fresh check of the
international number. No country code is inferred. The final visual value
must still exactly match the displayed native value. [Google's phone number
FAQ](https://github.com/google/libphonenumber/blob/master/FAQ.md) discusses
the distinction between validity and formatting. Neither infers ownership.

The [Tesseract guidance](https://github.com/tesseract-ocr/tessdoc/blob/main/ImproveQuality.md)
describes difficulties with large blank margins. [Qwen's earlier vision
utilities](https://github.com/QwenLM/Qwen3-VL/blob/main/qwen-vl-utils/src/qwen_vl_utils/vision_process.py)
illustrate alignment to a patch grid. These are hypotheses for this model.
With the optional scale experiment the summary reader keeps every pixel
that differs from opaque white, retains all intervening pixels, adds a
white gutter, aligns to the grid and doubles each sample. A large or
empty region keeps the original view. The archive retains the full
viewport and any derived image. The scorer charges the generation to
the image actually read. No spelling correction or fuzzy label comparison
is used.

On the next replay the first eleven archived PNGs matched the preceding
telephone run exactly by SHA-256. The twelfth was the 640 × 448 enlarged
summary. The model read the correct section, label and formatted number.
The native summary recheck and independent scorer verified the declared
final review, including the exact expected telephone display. The app
reopened and removed 2,009 of 2,009 tracked staging files. The UI stage
took 320.340 seconds. Eight generations produced 2,738 tokens, including
2,460 reasoning tokens, in 47.216 decode seconds. Minimum observed free
RAM was 24.47 GiB. This is one successful development pair with two
changes. It cannot establish the independent contribution of either
change or the full-panel success rate.

## Next comparison

1. The final telephone run used commit `cd6a46a0`. After a source
   change, including the test directory lifecycle update, start a new
   segment with `--after-case confirmed-email --max-cases 4` and the
   switches above. Cover delayed validation, the formatted telephone,
   the embedded contact and the inactive controls. Record whether a failed
   decision came before or after a verified change in available actions.
   Never authorize navigation from an enabled state alone.
2. Compare the experimental and default scales on unchanged inputs.
   Include long summaries, dark themes, duplicate labels, remote edge
   pixels and script-driven redraws. Keep every changed digit, changed
   owner and contradictory image as a failure. Verify release of focus
   against dependent fields and repeated history groups.
3. Before any promotion, collect a coherent twenty-case panel per arm
   with all missing and interrupted attempts visible. Reserve the held-out
   inputs for a separate, independently reviewed qualification.

## Evidence identity

The corpus SHA-256 is `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399`.
The original binary and input digests are recorded in the first four
case report. Each row below identifies a separate private result.

| Comparison | SHA-256 of regraded report | SHA-256 of application |
| --- | --- | --- |
| Original 1–8 | `2497ac168a85b5653510430173ac4060de2ab4630255d586e3429bf156791911` | `d3c09a7c0c84ab6865b4a7e222b4d2d4763dbb6bd4ba9a5a8b54647fb6a29e34` |
| Pre-entry 5–8 | `4df83627ae7609a0c69afac7715e5501fde9124c3e9fc39e76c3726a601dee3e` | `6dca5d5675657d06f17546c1cccdc35086006a4f361d755547001eb7a6c94b06` |
| Readback 5–6 | `25aa33b6a9681c4ceb0d49642c552856dbb7390c40e8b3dd1a678763c5523d57` | `fae74b4875e45f845bd9fac2843dc2492247349d42a59cc5879a7ab2672da638` |
| End editing 6 | `7ec670b959fd8a49172967bd748fb6169d1c6b0648c7aff26f92191d8e82b877` | `c9c119c63f769897ae9f477a8079a9076f1a1c856411645aaa546b6caaa156c3` |
| Summary 6 | `e45859768aaed3b5c01996ea1bfa89ca1b2ee12dc33d46d05182b045ce20cb1b` | `86729c53ebbba97ea1b37081a381351fe5a540496af6dbd30b85c0c5548c09fc` |
