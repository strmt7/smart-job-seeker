# Recorded application research and implementation, 26 December 2026

R02 remains open. The observations below concern saved fictional pages in an
isolated Windows replay. A successful replay ends at review. It grants no
permission to submit, contact employers or change an account.

## Round 1. Identify the first failing model decision

Use the shared Qwen4-35B-A3B-Unbound-Compact weights and Strata Lite 0.1.83
Windows RX 9070 build. Keep 65,536 tokens, vision and xhigh. The publisher's
[generation configuration](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/generation_config.json)
and [chat template](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/tokenizer-compat/chat_template.jinja)
give a sampling comparison and the xhigh instruction for the base model.
They do not establish accuracy on these derived weights. Test temperature 1,
top-p 0.95 and top-k 20 at seed 137 against greedy decoding. Keep effective
sampling, profile hashes and failed generations with each result.

The earlier greedy replay on the Greek PDF journey retained two positive
field checks but stopped on generation 14. It consumed 8,192 output tokens
with 795 prompt tokens, including 320 image tokens. No closing reasoning
boundary or periodic suffix was observed on that turn. No complete receipt
establishes recovery of the earlier repeated turn. Increasing the context
alone would leave this output stop unchanged. Keep early stops and loops
separate, as illustrated by [Qwen issue 26](https://github.com/QwenLM/Qwen4/issues/26)
and [Strata issue 10001](https://github.com/Niko1221/Strata/issues/10001).
Neither report diagnoses this run.

The seed 137 repeat reached nine generations. The PDF passed. At the second
control the model read the Greek name label correctly but mixed Latin and
Greek characters in its heading. This stopped entry with one of two fields
verified. Keep the two previous RAM stops separate. The frozen mixed corpus
SHA-256 was `f2a87adee0540ff92eebe905e3f3aef64fc81e7a96f82c4e47a3e4ab256cab60`.

## Round 2. Give the model a real ordering decision

[Stagehand](https://github.com/browserbase/stagehand) separates observation
from native execution. [Job Application Copilot](https://github.com/NgoBenny/job-application-copilot-public)
describes revalidation and verification. [JobApplyAutofill](https://github.com/aaa-wxl/JobApplyAutofill/blob/main/README.en.md)
marks unresolved fields for review. These are design comparisons. None
provides a measured baseline for this corpus. [Playwright locators](https://github.com/microsoft/playwright/blob/main/docs/src/locators.md)
re-resolve controls and its [actionability checks](https://github.com/microsoft/playwright/blob/main/docs/src/actionability.md)
differ by action. [Ambiguous locator reports](https://github.com/microsoft/playwright/issues/30191)
and [repeated checkbox actions](https://github.com/browser-use/browser-use/issues/2452)
motivate explicit checks for target identity and progress.

The first implementation delegates ordering on a saved view with at least
two eligible answers. The planner sees the view image and numbered questions.
The text request excludes answer values and selectors. The model may order
the entire eligible set or stop for review. The browser rechecks document
and form before execution. An open dropdown keeps priority. A new form
requires fresh observation. The evaluator binds the executed prefix to the
view, schema, screenshot generation and scoped field keys. The switch is
opt-in. Ordering alone cannot defer a single question or resolve a missing
candidate fact.

The contact panel now stages private fixtures for 14 contact cases using
one existing isolated browser bundle. The frozen contact corpus SHA-256 was
`f0a0b9513eb2b2a38fcfec10c6213387866fc3412d4c1911137d986ee116d3bf`.
On the first confirmation trial, whole-host available RAM fell by more than
the forced 10 GiB allowance while over 24 GiB remained available. The outer
Job peak was about 4.16 GiB. Global changes cannot identify a process.
[Windows memory samples](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex)
and [nested Job limits](https://learn.microsoft.com/en-us/windows/win32/procthread/nested-jobs)
answer different questions. The launcher now passes its actual outer limit,
reserves 1 GiB for its other processes and retains the 8 GiB host reserve.
The worker selects an existing tier at launch. Production limits are unchanged.

## Round 3. Resolve repeated labels without guessing ownership

With an automatically selected 16 GiB worker the planner returned the
original order. Both native email values matched. Only one visual check
passed. The overview contained one unscoped label and one fully scoped label
with identical values. The saved detail had the complete second heading.
The controller declined to read it because each singleton could match.

Permit one blind read of a separate native-bound text detail only for this
exact pair, in either order. Require all caption regions, one exact scoped
literal observation and identical nonempty native and visible values. Keep
the original ambiguous observation. A missing heading, different value,
duplicate scoped row or conflicting label cannot receive credit by this path.
The independent grader reconstructs both observations from the native key.

| Confirmation development replay | Native values | Visually verified | Final review | Generations |
| --- | ---: | ---: | --- | ---: |
| Model ordering, prior readback | 2/2 | 1/2 | Stopped | 9 |
| Model ordering, revised readback | 2/2 | 2/2 | Verified | 13 |
| Default ordering, revised readback | 2/2 | 2/2 | Verified | 12 |

Both successful runs used the independent neighbor read and reported zero
replay activity in both entry intervals. Both reached the same original
order. Keep ordering experimental. The comparison measures one development
case. It demonstrates neither a planner advantage nor a population rate.

The first default-order attempt was refused before launch. The launcher
had requested all 18.73 GiB above the reserve and the second sample was
slightly lower. Automatic outer limits now request 11, 13 or 17 GiB to
match usable Strata tiers. Explicit limits and the supervisor's second
check still apply. The model-ordered and default runs had different outer
limits (22 and 17 GiB) and identical 16 GiB workers. Minimum sampled free
RAM was 18.74 and 17.07 GiB respectively. Do not compare timing across
these two runs.

Native result SHA-256 for the revised runs, in table order

- `51a08ff142de24a3e6979c8349c239f53c220fd94ac6312acc32ed1f9f143c5d`
- `11796556919b0c3a2c89b3a8bb7f41836736b5caad7a02b847c5d3b49a08d859`

## Round 4. Check what the model saw before entry

[WebArena-Verified](https://github.com/ServiceNow/webarena-verified) describes
offline scoring from captured traces and typed comparisons. A separate
[agent trace judge](https://github.com/browser-use/benchmark/blob/main/judge.py)
uses screenshot samples. For release evidence, preserve every scored entry
and reconstruct its observations independently. A later correct answer must
not compensate for a missing pre-entry image. The original grader consumed
post-entry and final image reads but left pre-entry evidence unchecked.
Require a unique matched pre-entry target per credited view and label, the
expected widget class, a separate generation for its overview and any
recheck, and the original source for derived images. Bind the section button
read to its native detail when that view was used. Reject a receipt if two
reads spend one generation. A screenshot digest establishes input identity.
It cannot establish that the model reasoned correctly.

The [Qwen4 processor configuration](https://huggingface.co/Qwen/Qwen4-35B-A3B/blob/c93e56b88723044caa5fb44d752795e41f7a0cc8/preprocessor_config.json)
specifies 16-pixel patches and a merge factor of two. [Qwen-Agent zoom](https://github.com/QwenLM/Qwen-Agent/blob/main/qwen_agent/tools/image_zoom_in_qwen3vl.py)
is precedent for inspecting details on a different model. [Qwen-VL localization reports](https://github.com/QwenLM/Qwen3-VL/issues/691)
and [processor drift reports](https://github.com/huggingface/transformers/issues/46688)
suggest controlling resize and input identity. These reports do not establish
a Qwen4 or Strata defect. Keep the existing overview and test exact 2× sample
replication for the complete aligned text-control detail, including every
heading, label and widget. The 864 × 288 Greek detail occupies 243 merged
patches. At double scale it occupies 972, within the current 1,024 limit.
Do not enlarge an image that would then need downsampling. Do not repair
text by accepting lookalike characters. Keep the experiment off by default.

### Greek PDF and name replay

| Seed 137 | Heading | Verified fields | Final review | Generations |
| --- | --- | ---: | --- | ---: |
| Original detail, 243 tokens, 10 GiB worker | Mixed alphabets | 1/2 | Stopped | 9 |
| Enlarged detail, 972 tokens, 16 GiB worker | Exact Greek | 2/2 | Verified, PDF retained | 14 |
| Original detail, 243 tokens, 16 GiB worker | Same mixed alphabets | 1/2 | Stopped | 9 |

The first ten screenshot files matched byte for byte. The model profile
digest and all six rendered image prompt digests through request nine
matched. Independent comparison of the two eleventh PNGs confirmed that
all 995,328 output pixels matched the corresponding source sample.
The enlarged run transcribed “Προσωπικά στοιχεία” and “Ονοματεπώνυμο”
exactly, matched both native and visible rows at review and verified
one retained attachment. Both entry intervals recorded zero replay
activity. The final control run used the same 17 GiB outer limit and 16 GiB
worker as the enlarged run. It reproduced the original eleven PNG files
and the same transcription error. Minimum sampled available RAM was
19.75 GiB with enlargement and 19.23 GiB in the matched control. This is
one development case at one seed. Repeat on unfamiliar layouts and scripts
before changing the default.

Native result SHA-256 in table order

- `1825f60bb3af9dfe265c2e851d0a5220e605c9135023ce31c8dfa869a8d62606`
- `d4504149935bc9d7bd494dff9462e6ed815887a72346cbc442517ee53b7521fd`
- `dfb64415442cd3b79bb79ee7ec9d72474a5dd60acfc5395bc238f727b54c9324`

### Local verification

The four focused Rust filters passed 91 tests with 17 opt-in tests skipped.
The Python corpus, launcher and panel suites passed 94 tests. Workspace
formatting and strict web-app Clippy passed. The native trials used the
private rehearsal test separately. The complete workspace, installer and
held-out qualification suites were outside this checkpoint.

## Prioritized implementation plan

1. **Verify the trace before expanding model authority.** Regrade saved
   cases with the independent evaluator. For each admitted generation retain
   image and prompt digests, replay state, target and actual native readback.
   Test missing, swapped and duplicated evidence, frame replacement and
   changed documents. Reject an unbound transition. A failed trial stays in
   the denominator with its first failing stage.
2. **Isolate recognition from planning.** Pair original and enlarged reads
   on the same captured bytes with the same worker, seed and prompt. Include
   Greek file and name controls, French punctuation, repeated English
   headings and a different writing direction. Measure exact heading,
   question and value agreement separately. Count character errors for
   diagnostics only. A case must still reach its declared state. Revert any
   proposal that creates an incorrect acceptance.
3. **Test a real ordering advantage.** Freeze cases with a prerequisite
   selector listed last, a dependent field that disappears, repeated groups
   and an already-open choice list. Alternate controller-first and
   planner-first runs. Require at least one valid nonidentity order,
   reinspection after structural changes, no repeated writes to verified
   controls and no loss of existing completions. Compare cost per completed
   journey, wrong entries, false-ready outcomes, appropriate deferrals and
   unresolved stops across all 44 staged cases before promotion.
4. **Move from a permutation to a single next decision.** Expose scoped
   actions for one field, more visual detail, deferral, review or a proposed
   section change. Each action needs an observed document, scoped control,
   candidate fact references and an expected state change. Reinspect after
   the action. Record failures and invalidate stale plans. Test changed
   choices, iframe replacement and interruptions. Preserve the existing
   controller for paired regression tests.
5. **Qualify runtime changes separately.** The inspected
   [Strata v0.2.44 release](https://github.com/Niko1221/Strata/releases/tag/v0.2.44)
   differs from the private Lite build. Verify the actual Windows GPU
   component against the [packaging report](https://github.com/Niko1221/Strata/issues/10161).
   Compare cold load, prefill, decode, image agreement, completion,
   peak commit and minimum available RAM on identical inputs. Preserve
   shared weights. No runtime replacement on version alone.
6. **Require new evidence for release.** After a development improvement,
   run frozen unseen employers and platform families once. Keep application
   delivery disabled. Verify review handoff, restart recovery, attachment
   retention, resource cleanup and the remaining R01–R14 gates in the
   [active plan](../ACTIVE_DEVELOPMENT_PLAN.json). Report sample sizes,
   abstentions and uncertainty. This development set cannot establish a
   worldwide completion rate.
