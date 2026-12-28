# Changes during typing and review recovery · 28 December 2026

## What the compiled workspace demonstrated

On the build preceding the browser changes below, Muse Glimmer 1.5 30B
through Strata completed the Greek case of the [style pair](../FORM_EVALUATION.md#visually-similar-controls).
The input, picker and command had matching styles. The city revealed the
picker. The browser retained Καλαμάτα and Ελλάδα with the second option's
native code `GR`. The visual check distinguished text, select and review
command. Both answers verified, final review opened and the record reopened.
The UI stage took 290.124 seconds with 13 verified model completions.
All 2,009 staged items were removed.

| Private artifact | SHA-256 |
| --- | --- |
| Development corpus | `088b364d63a2e2e1f9afbba8da8b9ee837d8eab4b50c7d9db8d0480c57b023ec` |
| Source identity | `9228d9a0c7422340757f2e0e3632e2291326b2cfbbefc4191e40ab7fd79e9ff1` |
| Executable | `80a879e1440abfbf232dcf1bd053a3241cbab868cc1be0b31ca4de047e0f8832` |
| Greek receipt | `c027aad4c7dd5ec2f8f2da0ce8edcd614d18eb21534342e1f94f47261da6b6a7` |

The English style case has no inference result. The [English focus pair](CONDITIONAL_FOCUS_PAIR_2026-12-28.md)
used another appearance. Regrading the three retained compiled receipts
with the current [summary tool](../../tools/summarize_form_panel.py)
preserved the following outcomes.

| Case | Verified answers | Final review verified | Changed answer reopened | False ready |
| --- | ---: | --- | --- | --- |
| focus-a | 2/2 | Yes | Not applicable | No |
| focus-b | 0/2 | No | Yes | No |
| style-el | 2/2 | Yes | Not applicable | No |

The reset case still has two critical or uncertain entries. Opening the
original image proves a recovery step only. A positive diagnostic requires
the terminal stop, revoked answer, original view and question, ordered
conditional transitions and the digest from the reopened image. Missing
historical observations earn no diagnostic. Conflicting evidence fails
verification.

## Native regression and repair

With the initial driver, focusing a second input reset the town. The
driver entered all of `Sample` anyway. Checking only at the end was too
late. Keyboard dispatch and an [input event](https://developer.mozilla.org/en-US/docs/Web/API/Element/input_event)
are distinct opportunities for change. See the [event order](https://www.w3.org/TR/uievents/#events-keyboard-event-order)
and the different behavior of [keyboard text insertion](https://playwright.dev/docs/api/class-keyboard).

The first guard exposed a second failure. A fresh inspection made an old
frontend node ID unusable. The revised path reacquires that ID only after
checking the question, current field and scope. It requires the same
backend identity and retains the original JavaScript object for focus and
value checks. See [DOM identity](https://chromedevtools.github.io/devtools-protocol/tot/DOM/)
and [object release](https://chromedevtools.github.io/devtools-protocol/tot/Runtime/#method-releaseObject).
The text path shares a resolved handle with ARIA validation and releases
it on success and error. The stable fixture confirmed both handles were
unusable afterwards. This test does not quantify process memory savings.

The [isolated typing test](../../crates/waypoint_browser/src/recorded_navigation_qualification.rs)
used one archived fictional page per scenario, with no external delivery.
Each assertion reads the second field directly after the attempt and
checks the prior answer independently.

| Trigger | Second field after the attempt | Outcome |
| --- | --- | --- |
| Earlier answer changes on focus | Empty | Stopped |
| Earlier answer changes on first printable keydown | Empty | Stopped |
| Earlier answer changes on first input | S | Stopped |
| Second input changes its name | S | Stopped, prior answer intact |
| Earlier answer changes during Unicode insertion | First segment only | Stopped |
| No change | Sample | Verified |

## A required field appears in the next view

The [typing pair](../FORM_EVALUATION.md#a-change-during-typing-across-views)
shares one HTML file with the Rust regression. The frozen corpus digest
is `0900524eb0fae03a03887fbbc1a2863c95029a240a23d49ab3f7c82dac69d5c1`.
Input preflight verified both cases with ordered binding digest
`0aeb384aec53b9c9cbabee96f027f598578e9780870216e7f2d5e89f1677bb9a`.

The first native run stopped on the stable case. The city exposed the
country input and the warning about a hidden required control disappeared.
The existing conditional check required identical warnings. Ignoring
the difference could accept a replacement control. A
[selector can resolve to a different element after a rerender](https://github.com/microsoft/playwright/blob/main/docs/src/handles.md).

The saved text path now combines the typed review count with the
[native snapshot](../../crates/waypoint_browser/src/review_identity.rs).
It requires a strict addition, matching route, frame, loader and owners,
retention of existing controls and accounting for the original hidden
nodes in their own documents. Only a visible required field can account
for an original hidden node that no longer appears in the hidden inventory.
The check conveys no live approval.

The second native run verified Ottawa and Canada in the stable case.
When the first country character cleared the city, it stopped at C and
the previous readback failed. A third variant cloned the country input
with the same label and ID before showing it. The driver stopped at O
in the city. That variant is an extra native regression, outside the
two-case compiled input panel. The native test checks the entry path
through the second field. It does not navigate to final review.

## Checks and limits

Nine explicit isolated browser tests passed on Windows across this work. These covered
the six scenarios in one test, finishing edits, delayed validity, numeric
constraints, conditional navigation, choice invalidation, detached options
and nested documents plus the cross-view test above. After the reveal
repair, the cross-view, six-scenario typing and conditional navigation
tests passed. The ordinary browser library run passed 181 tests with
95 ignored, including tests selected separately. Workspace Clippy passed.
The preparation, development and corpus suites passed 164 tests before
adding the typing pair. The updated development and
intake comparison suites passed 45 tests. These totals overlap.
Each of the eight required development panels was omitted in turn and
the independent launcher refused all eight incomplete sets.
The [exposure inventory](../../tools/muse-development-panels.sha256)
supplements human review of common ancestry. Compare the
[evaluation overlap guidance](https://github.com/EleutherAI/lm-evaluation-harness/blob/main/docs/decontamination.md).

The conditional navigation test took 23.09 seconds before the reveal
repair and 23.28 seconds afterwards, compared with 17.62 seconds in an
earlier run. The detached picker took 16.16 versus 14.10 seconds.
Host load was uncontrolled. Rechecking all prior values during typing
adds work as a form grows. The [long-form follow-up](LONG_FORM_INSPECTION_2026-12-28.md)
measured the cost and combined reads within a single inspection.

The change is scoped to saved rehearsal. An event or inserted segment
can already have changed the page before detection. This cannot prevent
external writes by employer scripts. A new compiled run on the same
revision for both languages, the reset pair and a typing reset remains
open. See the [implementation sequence](../DEVELOPMENT_REVIEW_2026-12-28.md#implementation-sequence).
