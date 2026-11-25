# Recorded section navigation and visual verification

25 November 2026 · Windows x64 · Development baseline `385e0a92`

The [frozen employment holdout](EMPLOYMENT_TABS_NATIVE_HOLDOUT_2026-11-25.md)
reached the second tab, then ran out of time. Navigation used 7,980 completion
tokens. Visual verification of the tab took 454.721 seconds. The new component
probe restores the two independently verified fictional field values and
exercises the actual navigation planner, visual gate and browser transition.
It keeps the archive and verifies the four labels present after the remount.

## Implementation

- The browser resolves a selected tab only when its single-selection list,
  unique tab identity, reciprocal panel association and visible state agree.
  An already displayed tab cannot be proposed or clicked as a progression
  control. Incomplete relations retain the existing control inspection. The
  same tab lookup serves inactive-panel inspection.
  [WAI-ARIA tab pattern](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/)
- The planner asks for one structured decision with an eligible control ID, an
  exact label and a concise reason. The adapter constrains the final response
  with the current schema and the app checks the intent, ID and label again.
  The runtime retains its selected 65,536-token context, maximum advertised
  effort and existing total completion allowance.
  [Pinned llama.cpp grammar documentation](https://github.com/ggml-org/llama.cpp/blob/e300919cc704ddde3a8a8346a8714f57eeeee71b/grammars/README.md)
- The browser retains both context and a crop of the selected native control
  and revalidates the document, control identity, verified values and transport
  before clicking. Visual review asks for one caption and type from the
  focused pixels. An empty valid read permits a wider inspection. A conflicting
  caption, wrong type or malformed read requires review.

The upstream documentation was captured on 25 November with the isolated
research provider `0.9.5+flitzzip.portable2`. Both requests returned HTTP 200.
Private capture digests are recorded below.

| Capture | SHA-256 |
| --- | --- |
| Tab pattern | `207a30eef8ecae5b7740c94e0aeed9326c914b8311a8738858cbedeb2cd6e6d8` |
| Pinned grammar documentation | `03a5058c95a551cf0f410b89165bc76b3f24f22b2caaec938208cd9c707d5544` |

## Isolated native transition

The browser excluded the visible current-employment tab after binding its
active panel. The model selected the other tab and read its printed caption
from the focused crop. The browser then observed the four expected controls
in the remounted former-employment panel. Both model calls reached a natural
stop and showed observable reasoning at `xhigh` with 65,536 context tokens.
The inspection retained the context, control crop and post-transition page.
The model and browser closed, and the replay reported no delivery.

| Observation | Result |
| --- | --- |
| Component outcome | 1 of 1 transitions |
| Runtime | llama.cpp `b12631`, Vulkan |
| Structured navigation | 176.883 seconds, 1,350 completion tokens |
| Focused visual verification | 11.302 seconds, 78 completion tokens |
| Controller including setup and teardown | 261.472 seconds |
| Minimum sampled free physical RAM | 6.59 GiB with a 6 GiB reserve |
| Peak controller Job commit | 17,914,134,528 bytes |

The historical visual check on this tab took 454.721 seconds. The component
probe restored a prior verified state directly and changed the available
action evidence and capture scope. Its timing covers that transition.
The full-workflow rerun measures the combined effect on completion.

| Private result | SHA-256 |
| --- | --- |
| Controller receipt | `fc244756492d5a23386b37debb9b5bfeb71eccb3f922103af237ee98780f2c44` |
| Native transition | `21fe481a3b7f0da016a72fe6cfad4d19a1a43f4ab74eebb3ad6f5748ef46d231` |
| Model process receipt | `740c45512082e57f0daf3eccd7b0367cdc2785ff121be3d024ab2fa41a3e2e73` |

## Full archived holdout

The rerun used the same archive, corrected candidate snapshot, independent
truth and 3,600-second workflow deadline as the earlier attempt. It completed
one of one journeys. Five of five expected answers passed independent
verification, the optional reference telephone stayed blank and all five
final review rows matched in their proper sections. The month control showed
November and its recorded native option value was `11-final`. The evaluator
reported zero incorrect, unexpected or unverified entries and no journey
issues. The replay recorded no delivery or cached non-read replies.

| Observation | Result |
| --- | --- |
| Current to former employment | 257.083 seconds to plan, 13.788 seconds to verify the button visually |
| Former-employment plan | 256.642 seconds for two calls |
| Former employment to review | 227.043 seconds to plan, 21.227 seconds to verify the button visually |
| Independent result | `verified_declared_final_review`, five matching rows, 31 verified model completions |
| Runtime | llama.cpp `b12631`, Vulkan0, 65,536 context tokens, `xhigh` |
| Full controller duration | 2,949.923 seconds including setup and teardown |
| Minimum sampled free physical RAM | 8.84 GiB against a 6 GiB reserve |
| Peak controller Job commit | 18,504,982,528 bytes |

History prompts were unchanged. Their timing varied between runs. The two
employer targets still took 526.571 and 352.301 seconds to verify before
entry. The retained focused image appeared 498 and 322 seconds after each
initial capture. These intervals identify which input scopes to compare in
the next independent visual check.

The native receipt recorded `runtime_closed`, and the exact model process
identity had exited. The closing host audit showed zero matching processes,
services, tasks and startup entries and 27.71 GiB of free physical RAM. No
new Windows firewall permission requests appeared since the initial
checkpoint. These observations cover the owned rehearsal and its teardown.

| Private result | SHA-256 |
| --- | --- |
| Independent grade and controller receipt | `50fb2dcfd3e69777cd38e698899e7d261e1802cbaabb71ef07fc8b1252338b32` |
| Complete app replay | `262165e658774c0ce63229125d7d990b0d4a3a16ce1f723793881c139dfe26c5` |
| Native process receipt | `8ba4563eb2f0ea2073b346751c494267e803b9198f4a3b62a6541d91dce38297` |

## Native control regressions

The distinct-panel rehearsal verified that the visible selected tab stays
ineligible while the next eligible tab remains available. The ten-case
ownership matrix exercised an ordinary hidden panel, unrelated ownership,
nonreciprocal labels and controls, duplicate IDs, multiple selected tabs,
multiselect lists, hidden tabs, transparent active panels and hidden active
fields. It kept the expected requirements or review stops for each case.
The visual parser accepted the exact printed caption and type and refused
wrong types, different captions and duplicate observations.

The Windows workspace suite passed 1,582 tests with 678 opt-in tests ignored.
Warnings-denied workspace Clippy, Rust formatting and both changed
JavaScript syntax checks passed.

The isolated component check is
`recorded_preview::section_qualification::native_archived_section_transition`.
It consumes a private, digest-bound fixture inside `target/`, an inventoried
fictional archive and independently verified setup and expected state. Run it
through the owned Windows qualification controller with the production native
profile and isolated browser. Grade a complete journey separately with
`tools/qualify_private_rehearsal.py` and the frozen case, candidate snapshot
and independent truth bundle.

## Entry binding in the app

Source capture now records the entry body filename in its digest-bound
inventory. The app passes that declared name to the existing replay worker,
which requires the matching retained initial HTML response. Older captures
can supply their original entry through the caller. A declared filename
missing from the inventory is rejected.

The next source checkpoint exercised the unchanged held-out manifest with
`career.html` declared in the inventory while the caller still requested
`index.html`. The app retained the expected two-control first view in the
isolated browser. The screenshot matched the current-employment panel, no
candidate values were entered and the replay recorded no delivery. The
Windows app suite passed 1,010 tests with 440 opt-in tests ignored, and
warnings-denied app Clippy passed. The closing audit showed no matching
processes, services, scheduled tasks or startup entries, with 28.82 GiB free.
No new firewall permission requests appeared. The combined source, archive
and test receipt is `6fb265378cf2dae849d3af62d208c46299632028ed612236f844e602cca740ca`.

## Follow-through

1. Qualify focused pre-entry review on the two employer controls. The existing
   browser capture binds the field, label and enclosing captions to the same
   frame. Use that complete proof to select the scoped observation and compare
   its literal caption, label and control type to independent native evidence.
   Exercise an adjacent duplicate, a wrong group, a hidden caption and a frame
   change. Incomplete geometry or a genuinely absent observation can request
   a wider read. Conflicts require review. Retain the separate post-entry
   readback and the verified-action and final-summary checks. Compare the same
   controls and reasoning profile using the existing path and focused path.
2. Bind the selected-job UI check to the frozen archive through its original
   URL and manifest, and the inventory with its verified entry. Stage the
   unchanged fictional history in a separate encrypted workspace, select it
   in the app, and bind the resulting candidate snapshot before model
   execution. Use the independent case grade and verify the same archived
   record after reopening the workspace.
3. Extend the held-out panel to independent form families. Use the existing
   dialog and career-date cases to cover different transitions and control
   representations. Report complete journeys, wrong and unknown entries,
   review stops, and teardown separately for each case. The broader release
   criteria remain in the [stable release execution plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md).
