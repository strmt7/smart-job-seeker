# Dependent choices and model decisions, 26 December 2026

R02 development evidence from an isolated fictional application.

## Can an unchanged field require a new decision?

Yes. The [Chromium form filler](https://github.com/chromium/chromium/blob/main/components/autofill/core/browser/filling/form_filler.h)
distinguishes changing options from other form changes. The [Bitwarden
report](https://github.com/bitwarden/clients/issues/23905) and a
[discussion of dynamic autofill](https://github.com/WICG/autofill-event/issues/14)
describe how dependent choices can go stale. A [React issue](https://github.com/facebook/react/issues/14694)
illustrates why a value must survive the page's state updates.

The [previous comparison](CONDITIONAL_ENTRY_2026-12-26.md) had a written
warning and an extra field appeared. This time a country selection replaces
an empty region dropdown in place. The original options are Queensland and
Victoria. The new options are Alberta, Ontario and Quebec. No written hint,
new field, change of position or change of caption announces the replacement.
The first name must survive. The correct region must be selected only after
the replacement, with the exact visible name and stored option code.

The existing browser supports this transition. The previous evaluator
required a change in the set of fields. The new observation stores a digest
of each select's ordered labels. For a declared catalog change, the evaluator
checks the exact pair, unchanged field inventory, a changed schema, verified
trigger and a single fresh choice. A changed schema alone earns no credit.
The model sees the page and candidate data without access to the evaluator.

## Does a successful action prove that the correct control changed?

The [Playwright locator contract](https://github.com/microsoft/playwright/blob/main/docs/src/api/class-locator.md)
waits for the requested choices. An [older issue](https://github.com/microsoft/playwright/issues/4921)
describes earlier behavior. [Stagehand](https://github.com/browserbase/stagehand/issues/2486)
has a report of a completed click without a committed selection. Browser Use
reports distinguish [selection failure](https://github.com/browser-use/browser-use/issues/2867)
from [an offscreen custom option](https://github.com/browser-use/browser-use/issues/3906).
These reports motivated separate checks. They do not measure our implementation.

The independent preflight resolves the current control again, observes an
empty value on both sides, compares both lists and checks the final state.
All 20 preflight cases passed in a Windows AppContainer with zero capabilities.
Cleanup completed and the child exited with code zero. These are fixture
checks. Only the paired runs below exercise Qwen on the new case.

## How much of the model's decision was used?

[BrowserGym](https://github.com/ServiceNow/BrowserGym/blob/main/docs/src/core/action_space.rst)
uses element identifiers for actions. [WorkArena](https://github.com/ServiceNow/WorkArena/blob/main/src/browsergym/workarena/tasks/form.py)
checks for changes outside the task and validates resulting records. Our
offline equivalent stops at an independently checked final review. No
application is delivered.

An adversarial test reproduced a gap in the order checker. Swapping the
control while retaining the expected caption passed its local check. The
separate final outcome check remained in place. Each proposed caption now
has to resolve to a distinct control in the observed view. Each attempted
step must name that control, including its document, section and frame or
shadow ancestry. Reinspection ends the order for that view.

The report separates proposed, attempted and verified entries within model
orders. A pre-entry stop counts as an attempt. A reordered view counts as
changed only if the attempted prefix differed from the offered order.
Discarded steps after a redraw count separately. Entries with only one
eligible target can still be verified without an ordering call.

## Paired development runs

Revision 7 corpus SHA-256
`0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399`.
The original source archive manifest SHA-256 is
`414a196cfcbf7c8dd454f41421009aa89903bb8513f627fecd333f800b9822df`.
Original frozen candidate SHA-256
`a4121580dfc37787efda05bd28a84aeb25b4bacc5cc17deca4596b6dcf60c10f`.
The direct rehearsal bound those contacts to the fictional job before
inference. The resulting staged snapshot SHA-256 is
`3d2e39d3acf0f7b17895a65974b80cd35435b0105e902f0a5af24a4753c78e4f`.
The default controller ran first, reversing the earlier comparison.
Both used the same build inputs and source fixture, Qwen4-35B-A3B-Unbound-Compact
on Strata Lite with a 65,536-token context and xhigh reasoning.

| Controller | Verified answers | Generations | Lowest available host RAM | Outcome |
| --- | ---: | ---: | ---: | --- |
| Default | 3/3 | 18 | 18.84 GiB | Verified final review |
| Model ordering | 3/3 | 19 | 18.99 GiB | Verified final review |

The planner was offered first name and country. It chose `[1, 2]`. Both
entries were verified. The region became eligible only after the country
changed. The new view had just one eligible choice and needed no second
ordering call. Neither controller lost the first name. Both runs reported
zero replay activity in each entry interval and closed the model session.
This case shows no gain from model ordering.

Native result SHA-256 in table order

- `4b6918241cfeec1f424c8d727df51a25ed19131ea24aaf6becea75b60ab37896`
- `b4bc09ff0d86e5ef16371c26f7a62554acc711c9f104366cf5c99fb2e333b1ec`

After the paired trial, both unchanged recordings passed the revised
order checks and the complete case grader against the original inputs
and the derived contact truth. Nine previous development traces also
passed standalone image and generation accounting. Their failed outcomes
remain failures. Focused checks passed 99 Python tests, 17 Rust tests
with six opt-in tests skipped, workspace formatting and strict web-app
Clippy. The full workspace and held-out qualification remain open.

## Native choice identity follow-up

[HTML option labels and values](https://github.com/mdn/content/blob/main/files/en-us/web/html/reference/elements/option/index.md)
can differ. The [selected index](https://github.com/mdn/content/blob/main/files/en-us/web/api/htmlselectelement/selectedindex/index.md)
identifies an option's current position. [Playwright issue 27146](https://github.com/microsoft/playwright/issues/27146)
discusses testing the label separately from the value. A
[Vue report](https://github.com/vuejs/core/issues/5339) concerns selection
in server-rendered markup. These distinctions matter when a page redraws
while the model is reading it.

The browser now reads the intended native label, position and value before
visual review. The same browser call that would change the control checks
this tuple against the current choice and requires a blank current answer.
After entry the retained selection must agree with the original tuple.
This proves consistency across the review interval. It cannot determine
whether a site assigned a misleading code before observation.

The isolated Greek test changed the code, changed the label, duplicated
the label, duplicated the value, removed the target, disabled it, moved it
or selected another answer. All eight stale operations caused zero input
or change events. A fresh choice generated one of each and a later code
change invalidated it. Remount and dependent-city progression also passed.
All three tests used an AppContainer without network capabilities. They
exercise the browser independently of Qwen. The normal browser library
suite passed 178 tests with 87 opt-in cases excluded.

The revised browser then completed the same direct Qwen development case
with model ordering enabled. Independent replay grading verified all three
answers, both planned entries and the declared final review. The planner
kept the original order. There were 19 verified generations, zero recorded
replay actions during entry and 20.01 GiB minimum available host RAM.
The model session closed. Native result SHA-256
`037bc4b5d5fdc606aac9c7d3c660b349e8dbb9ea3db652cf7dcc2939fc1f8db1`.
This one repeat does not establish a general completion rate.

## Compiled preparation and restart

The compiled Windows workspace ran `region-refresh` from the revision 7
corpus above through the default entry controller. This run used the same
Qwen4-35B-A3B-Unbound-Compact Strata profile, xhigh reasoning and 65,536
tokens of context. It retained the original snapshot separately from the
job-bound inputs. The UI started one preparation, reloaded and reopened the
workspace. The isolated browser reported no capabilities, no loopback
exemption, no route errors, zero cancellation requests and 41 reads after
restart. Engine and browser cleanup completed. All 2,009 staged inputs
were released. The model reported at least 24.67 GiB of available host RAM
at its sampling points.

The independent compiled scorer verified all three fields, 18 generations
and the declared final review. It recorded zero incorrect values, unexpected
entries or false-ready outcomes. One of 13 eligible final cases has a
receipt from this run. The other 12 and all seven manual cases remain
unmeasured here. No held-out or external application was attempted.

| Private evidence | SHA-256 |
| --- | --- |
| Version 5 receipt | `4f9d743c538e795baf00cc3ac5e6342e1da243ad29b7fcb500d74b01450cd68a` |
| Terminal observation | `774879802800b1c85bd9fad1b99a19b066a30b0c69e22f1cd1ba0e483cdaf0fe` |

## Next implementation order

1. **Extend native coverage to complete journeys.** Freeze cases with equal
   captions and different underlying codes, reordered options and a vanished
   choice. Include an automatically selected replacement. Start with
   `recorded_required_choice_progress` and the current native readback.
   Check the empty state, unique label and code before entry, after redraw
   and at the final page. If the evidence cannot identify the intended
   choice, require review. Keep this independent of country or vendor.
2. **Measure stale decisions.** Invert the order of the controls and move
   the changing menu to a repeated section. Include Greek and a
   right-to-left layout. Preserve each attempt and compare identical
   input digests. Record cancellations, first failing stage, wrong-owner
   entries, false completions and verified final reviews separately.
   A case with no ordering opportunity remains in the completion denominator.
3. **Test one action per fresh observation.** Keep the current controller
   as the comparison. Have the model propose a target, a request for more
   visual detail or a review stop. Resolve the proposal against the current
   scoped control and supported candidate fact. Observe again before any
   subsequent action. Inject late redraws, interrupted inference and frame
   replacement. Resume in review if the last attempted change is uncertain.
4. **Decide on promotion with independent cases.** Alternate controller
   order, retain all failures and verify final records independently.
   Preserve the [R02 workflow requirements](../ACTIVE_DEVELOPMENT_PLAN.json).
   No default change on development evidence alone. A false ready state,
   cross-owner write or unbound decision blocks promotion.
