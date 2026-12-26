# Navigation after verified entry, 26 December 2026

The [previous comparison](FORM_VALIDATION_2026-12-26.md) left an embedded
contact form in manual review. Its fields belonged to a frame. The parent
contained an action naming a destination. Qwen could see the page but had
no evidence of how that action related to the answers.

## What the planner can observe

During an isolated Strata rehearsal the browser records visible disabled
native buttons before entering the current view. An embedded form can use
its container only when its own complete control inventory is empty.
The inventory must remain stable during observation. Composite views,
independently attached child editors, incomplete inventories and ambiguous
controls receive no new signal.

An eligible option can carry `disabled_before_entry` only after these checks.

1. The workspace has at least one new answer in this view. The browser
   and visual reviewer verified every new answer.
2. The browser rechecks the answers and binds the same document, inline
   scope, action owner, field schema, selector, native node and label.
3. The current action independently qualifies under the existing checks.
   The earlier observation cannot add an action to the eligible set.

The current screenshot and control inventory go to the local model.
The earlier disabled state can support an interpretation of a destination.
It cannot establish causation, authorize an action or declare a final
review. An uncertain destination still requires manual review. The browser
revalidates the target again after inference. The final review has its own
native and visual checks. No external delivery is enabled.

## Why retain native identity

[Playwright locators](https://github.com/microsoft/playwright/blob/main/docs/src/locators.md)
can resolve a new element after a render. That is useful for finding the
current control, but it does not establish that the earlier control was
the same object. The browser compares the [Chromium backend node
identity](https://github.com/ChromeDevTools/devtools-protocol/blob/master/json/browser_protocol.json)
within the inspected document. [Actionability checks](https://github.com/microsoft/playwright/blob/main/docs/src/actionability.md)
separate availability from other conditions. A [Playwright report](https://github.com/microsoft/playwright/issues/38625)
illustrates why dispatch alone is insufficient. A [Browser Use proposal](https://github.com/browser-use/browser-use/issues/5137)
discusses reporting observed changes to the agent. Neither report supplies
qualification evidence for this application.

## Checks

The isolated attachment test replaced a disabled button with a clone.
The clone preserved the ID, label and selector. The earlier observation
gave it no history. With a fresh observation the same button changed
state and the browser verified the attachment through a saved document
transition. The ineligible submit control received no history. The
independent grader rejected a fabricated change on an ineligible or
ambiguous option and on an unverified answer.

## Compiled results

The Windows app used the frozen revision 7 fictional development panel,
Qwen4-35B-A3B-Unbound-Compact, Strata Lite 0.1.83, 65,536 tokens and
`xhigh`. The first segment used `--after-case confirmed-email --max-cases 4`
with `--strata --model-entry-order --strata-detail-zoom`. Each saved
application was prepared once with delivery disabled and reopened.

| Case | Earlier pre-entry scale comparison | Current result |
| --- | --- | --- |
| Delayed validity | Filled-field review failed | Verified final review |
| Formatted telephone | Filled-field label unobserved | Verified final review |
| Embedded contact | Destination uncertain | Verified final review after one image retry |
| Inactive contact | Verified final review | Verified final review |

All four cases observed a change in button availability and verified
one answer each. The embedded form used a German destination label.
Qwen identified it as the next review step. It independently read the
section, label and value on the summary. No label translation list or
fixture-specific selector was supplied. The independent regrade found
no false readiness, changed values, unexpected entries or missing field
verification. Three pairs improved and one stayed verified. The
[intervening changes](FORM_VALIDATION_2026-12-26.md) include ending edits,
enlarging detail images and verifying formatted display values. This
comparison cannot attribute the gains to a single change.

The four UI stages took 1,501.270 seconds. The 32 completed generations
used 17,161 output tokens, including 16,178 reasoning tokens, and 291.469
seconds of native decode time (58.88 tokens/s). Prompt processing took
103.687 seconds. A separate repetitive image read discarded 8,192
tokens in 143.862 seconds of decoding and 1.834 seconds of prefill.
This was the embedded filled-field overview, before the navigation
decision. The browser never repeated the entry. Minimum sampled host
RAM available was 22.99 GiB. Each run removed 2,009 of 2,009 staged
files. The segment retained 242 files with 4,160,736 allocated bytes
including the regrade and no DLL or GGUF files.

| Private input or result | SHA-256 |
| --- | --- |
| Corpus | `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399` |
| Build inputs | `0121e3f5e5667b946976181d177b0a6b6531021b5c70766aa841066927f5dc94` |
| Application | `54446ae407f8d4d273a0ca683677764a10f2f6344fb1437ee5d3f301d8592e3c` |
| Four-case comparison | `9fea75d08bd81b04a545783e80c440759f1a24a2ca220608650761f51258cea5` |

## Continuation and resource stop

The next four starts continued from the inactive-contact receipt with
the same build and options. The conditional locality case reached verified
final review. Missing membership and missing license correctly stopped
for review. Ordered employment failed during startup with 501 MiB of
dedicated memory available against a 1 GiB reserve. A later host sample
showed another model server. The sample cannot establish causation.
The failed run retained its stopped manifest. All four runs removed
2,009 of 2,009 staged files each.

The independent compiled regrade of cases 5–12 received eight receipts
out of 20 planned. Five of six attempted final reviews passed, both
expected manual reviews passed and one start failed before scoring.
Among seven scored cases the grader verified seven answerable fields,
observed two unknown fields left untouched and counted zero false-ready
outcomes. Twelve cases lack receipts on this build. No held-out cases
contributed to these numbers.

Across seven completed runs the model produced 29,142 tokens in 52
generations, including 27,552 reasoning tokens. Native decode took
491.666 seconds (59.27 tokens/s). The discarded read reported above
is separate. The eight UI stages together took 2,670.474 seconds.
The combined private regrade SHA-256 is
`c6655a1e213cb78d2606e3bf35250f858c6bc87f2d40e40f438019be46a2f2a8`.
