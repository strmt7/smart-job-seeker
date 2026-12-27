# Which question received the answer? | 27 December 2026

## Failures reproduced

On `5c8e709c` with the first regression test added, an input retained its
label, selector, browser node and typed value after a script reassigned it
to another form. Checking the earlier answer still succeeded. The first
revision caught that change on readback. A second test reassigned a
scripted dropdown on option hover. The first revision returned an error
but the event counter already showed **one option press**.

The tests used fictional, locally archived pages inside isolated Windows
Chromium. Neither test needed a model decision. An unrelated first rerun
stopped before launch because two tests requested the same output directory.
Each now uses its own destination. The failed run supplies no coverage.

## How the check works

1. [Native inspection](../../crates/waypoint_browser/src/review_identity.rs)
   uses the browser's form association, including external `form=` controls
   and button triggers. For each projected question it binds the document
   or shadow root, element, associated form if present and a digest of the
   control name. Form positions are temporary. Inserting a preceding form
   leaves these identities intact.
2. [LiveForm](../../crates/waypoint_applications/src/driver.rs) carries that
   evidence in memory. An incomplete, duplicated or misordered projection
   cannot supply a reusable question. The portable form schema, model input
   and persistence format stay unchanged. Group and frame identity still
   come from the inspected section and document paths.
3. [Recorded entry and review](../../crates/waypoint_browser/src/captured_frame.rs)
   compare a fresh inspection with the planned view and check each answer
   against its own native question. Retained review decisions keep their
   original evidence. An unrelated surviving question can be reused after
   reinspection. The full view must still agree before accepting saved
   pixels. Ordinary single-field rehearsals now retain the same binding.
4. [Scripted dropdowns](../../crates/waypoint_browser/src/recorded_combobox.rs)
   keep the original trigger when a popup renders elsewhere. The
   [click check](../../crates/waypoint_browser/src/lib.rs) uses a stable
   browser node through the inspection after pointer movement. The previous
   [catalog checks](SCRIPTED_CHOICE_IDENTITY_2026-12-27.md) still verify
   the actual option and its code.

The [HTML form association rules](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#association-of-controls-and-forms)
and [MDN form attribute examples](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Attributes/form)
explain why the nearest ancestor form alone cannot identify the recipient.
[Playwright locators](https://playwright.dev/docs/locators) describe fresh
element resolution. The [HTML implementation discussion](https://github.com/whatwg/html/issues/11136)
and [repeated-field remount report](https://github.com/orgs/react-hook-form/discussions/11770)
helped select changing-page cases. Only the local tests establish behavior
in this application.

## Verification

The [archived navigation tests](../../crates/waypoint_browser/src/recorded_navigation_qualification.rs)
ran headlessly with fictional data, local responses and zero browser
network capabilities. Fourteen separate opt-in tests passed.

* In a top-level page and an inline frame, the same control moved between
  equally titled fieldsets, switched form, changed name, lost its owner,
  or kept its form ID while the form node was replaced. All ten changes
  invalidated the answer. Unrelated decisions survived. Inserting a form
  and a decorative sibling, or restoring the original association, passed.
* The eleven-variant scripted dropdown refusal test observed the changed
  owner and **zero option presses** in the hover case. Other scenarios
  reached review with a button, a non-button or a late list. Missing
  replies and mismatched or ambiguous hidden values remained unverified.
* Separate checks exercised review reuse, an empty remounted dependent
  list, a conditional follow-up, a replaced frame, stable and changing
  parent answers and a fictional PDF detached from the parent form
  during child review.

The ordinary browser library run passed 181 tests and skipped 92 opt-in
tests. The 14 above came from those 92. The applications library passed
43 tests. Workspace Clippy passed with warnings denied. The Windows job
peak across the successful runs was 2,407,915,520 bytes of committed memory.
All 18 stages removed their scratch directories. The local receipts bind
the commands, inputs, logs and process results. The first run preceded
an expansion of the separate repeated-group test. Its production sources
match the later runs.

| Run | SHA-256 of private receipt |
| --- | --- |
| Dropdowns and lint | `d3508228575c8772dba64453a82b84697572d3d033e1e72a41b08611cf638ab7` |
| Ownership, frames and conditional entry | `6dd5b637b3057531b0f5790aee8ff0d4bfc26bbc5846be0117985a748ef05fa6` |
| PDF, ordinary libraries and lint | `80627f13915dc19132a437a1aaaf502a34c256e2adc1caffe0b92bf313dde1b4` |

## Remaining limits

These are browser checks. They do not measure Muse recognition, blind
completion or external delivery. A browser inspection and a later input
event are separate operations. Timing changes during focus, keystrokes or
other event handlers need separate tests. A script can also change the
meaning of a repeated record while preserving every observable identity.
The next check should measure whether an earlier answer can change during
the next field's review or activation and whether the workspace returns
to the affected question with current evidence. Keep real sites read-only.
