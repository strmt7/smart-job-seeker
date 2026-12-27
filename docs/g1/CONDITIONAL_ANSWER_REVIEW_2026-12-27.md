# Earlier answers during dropdown selection | 27 December 2026

[Question ownership](QUESTION_OWNERSHIP_2026-12-27.md) checks who will
receive an answer. The same form can also change the **value** of an
earlier answer when a later menu opens. Equal form schemas do not establish
equal values.

## Reproduction and correction

On `80a86c76` with the new test alone, the fictional dropdown's focus
handler changed an earlier text answer. The app eventually noticed, but
one mouse press reached the option. After the change, the focus and option
hover cases both observed the changed text, the original schema, a failed
prior readback, **zero option presses** and no selected option.

* [Browser](../../crates/waypoint_browser/src/captured_frame.rs) —
  Before pressing a scripted trigger or option, reread the active answers.
  Share one closing inspection of the trigger and the earlier questions.
  Retain the native value, selection, file and document checks and the
  existing verification after the action.
* [Application record](../../apps/web_app/src/recorded_preview.rs) —
  Recheck the retained captures after failed entry or dropdown inspection.
  Revoke verification for each failed answer. Keep its saved image and
  remove any current attachment claim. The terminal `field_changed` stop
  carries the first affected entry's one-based `changed_entry` position
  within `rehearsal.fields`. Original progress checkpoints stay historical.
* [Saved review](../../apps/web_app/web/source-copy.js) —
  Select the original entry only with a continuous series of conditional
  inspections in the same section and page or frame. Keep the two views
  linked in both directions. Open the original image only on request,
  checking its reference and digest. A missing or inconsistent pointer
  leaves the user at the ordinary stop.

The [DOM input event reference](https://developer.mozilla.org/en-US/docs/Web/API/Element/input_event)
describes the distinction between scripted and user edits. The
[UI Events specification](https://www.w3.org/TR/uievents/),
[Downshift blur discussion](https://github.com/downshift-js/downshift/issues/1011)
and [Playwright focus report](https://github.com/microsoft/playwright/issues/14254)
informed the event timing cases. The tests read the actual earlier value
and count presses, independently of event notifications.

## Verification

The [archived browser cases](../../crates/waypoint_browser/src/recorded_navigation_qualification.rs)
used the zero-capability headless engine with fictional pages. Eight opt-in
tests covered the two new timing cases, invalid and valid scripted choices,
a non-button trigger, delayed and missing options, hidden backing values
and a conditional follow-up. The ordinary browser library suite passed 181
and skipped 93, including those eight. The Windows application filter
`recorded_preview::` passed 18 tests and skipped six. Workspace Clippy passed.

The [saved review tests](../../apps/web_app/tests/source-copy-ui.test.js)
first opened the third view instead of the affected first view. After
the fix they selected the affected view, returned to the later stop and
rejected nine inconsistent or incomplete histories. The
[rendered replay](../../apps/web_app/scripts/qualify-saved-handoff.cjs)
passed 13 scenarios at each of 390 and 1440 pixels. Reopening the conditional
case twice selected the earlier question, kept the warning visible and
loaded the original image exactly once after a click. Both screenshots
were inspected. Three review runner tests also passed.

To repeat the rendered checks, use the [isolated browser setup](../LOCAL_VISION_QUALIFICATION.md#replay-a-stopped-review-in-the-compiled-workspace)
with `tools/qualify_review_ui.py --saved-handoff --browser-bundle <verified-directory>`.
This specific mode uses the repository's web assets and synthetic saved
responses. It does not launch a live model or send an application.

| Private run | Receipt SHA-256 |
| --- | --- |
| Focus, hover, positive reviews and browser library | `a3cef3a3c628f3dfecd0b9019acfe1fc843ab77f6b4d229eb1e98d0c12311b16` |
| Windows application and lint | `f3623fb8cb9e3f35f3702329feb746a8829d308d44886f9e077b23bd0f64c251` |
| Final rendered replay | `992608584be4b6754871ac4194e94f693dc61d8906f02a76540a779974e4b8df` |
| Additional dropdown regressions | `d309e90813f64b2c71cb9618f5b5e688f857e481cb9f729dacc40171fd2fe717` |

The browser, record and interface results are separate. A single compiled
Muse journey through this failure and reopening its saved record still
needs qualification. These checks do not establish atomicity across
JavaScript events, behavior during arbitrary typing, or a new autonomous
completion rate.
