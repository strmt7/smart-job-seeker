# Native dropdown availability | 27 December 2026

## What failed

Two new tests failed against the implementation at `6aa0cc6a`.
The static form scan offered North, East and West in addition to South
when the first three choices were hidden, inert or inside an inaccessible
group. In a separate headless Chromium test the preview still returned a
reviewable Greek region after the document hid the option. The test stopped
at preview. It did not establish that an external form received a value.

The [HTML option contract](https://html.spec.whatwg.org/multipage/form-elements.html#the-option-element)
and [inert semantics](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Global_attributes/inert)
inform the checks. The [Selenium discussion of disabled options](https://github.com/SeleniumHQ/selenium/issues/10812)
and [Playwright discussion of invisible options](https://github.com/microsoft/playwright/issues/14172)
illustrate the difference between selecting a native option and clicking
a standalone visible element. We check the rendered menu and suppression
of individual choices. We do not require a separate visible rectangle for
each item in a collapsed menu.

## Changed behavior

The [static inventory](../../crates/waypoint_browser/src/lib.rs) excludes
options and groups marked hidden, inert or hidden from accessibility.
It preserves the leading empty prompt separately. The [browser operation](../../crates/waypoint_browser/src/single_choice.js)
now checks one or more requested captions and the [dependent catalog](../../crates/waypoint_browser/src/conditional_field.rs)
with the same availability rules. Live checks include computed styles.
The inventory alone cannot attest to CSS visibility.

Before dispatch, resolve all requested choices and reject ambiguity,
including an unavailable option sharing the same submitted code.
After the events, verify the identities, labels, codes, selected set and
availability again. A mismatch after dispatch requires fresh inspection.
Never infer that the first event had no effect.

## Windows checks

The final browser library run passed 181 tests and skipped 91 opt-in
tests. Five of those 91 were run separately in isolated Chromium against
fictional saved pages. All five passed. The other 86 were outside this
focused run.

* Hidden or changed options failed before dispatch with no input or change
  events. The test covered Greek single and multiple choices, CSS, inert
  and hidden groups, inaccessible options, duplicate codes and repeated
  captions in the request. Both valid controls passed after restoration.
  An option retired during a change handler failed readback.
* The dependent catalog stayed pending while a changed group was hidden
  by CSS and became ready when the group appeared. The check caused no
  input events.
* Existing controls covered stale codes, an empty remounted required
  dropdown, lingering old options and replanning after a city list changed.

The test stages ran one at a time, with peak Windows job commit of
1,352,560,640 bytes. All six stages removed their private scratch.
The private run receipt has SHA-256
`d775cc535ef833c9a2fd9d29fac79ceb1586aa2ebbc5efca23825d98dc61632b`.
The digest of its sorted compact source map is
`3a8eab817c97b641eaf6345b89e2d9c0a1fa85eb0d0e5bd037b8ecf22a30ad00`.

Workspace Clippy passed with warnings treated as errors. These checks cover
native dropdowns. Scripted listboxes and arbitrary employer pages remain separate.

## Rebuilt application

The [matched Muse panels](MUSE_COMBINED_PANEL_2026-12-27.md#matched-default-comparison)
preceded this change. A separate compiled check used the same revision 7
development corpus, the shared Strata Muse profile, model ordering and
grouped readback. Detail zoom stayed off. Both cases reached final review
and verified the original candidate after reopening. The other 18 cases
were outside this check. No employer contact or submission took place.

| Case | Verified fields | Reordered views | Matched grouped reads |
| --- | ---: | ---: | ---: |
| Address reset | 3/3 | 1 | 1 |
| Region refresh | 3/3 | 0 | 0 |

Across 38 generations the minimum sampled available physical memory was
13,268,762,624 bytes. No unverified entry or false-ready outcome was
reported. Each case removed all 2,009 tracked staging entries.

| Identity | SHA-256 |
| --- | --- |
| Compiled sources | `4bf65206096758a6c274402b95ca8de6a3a98e9fd8af397d07980fc4a70ad470` |
| Windows executable | `897c5caaf229e0c436bec394ec0fbc858f14a1be3c309dae7d833a61b7e06dc9` |
| Independent regrade | `c5b64e50a44b62d2a8cc3612db6c72f7f71c58181cc5ef87262b9ee1896222ea` |
