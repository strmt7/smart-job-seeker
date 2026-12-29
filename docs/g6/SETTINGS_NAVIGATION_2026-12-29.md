# Settings in a narrow workspace · 29 December 2026

## What we compared

We revisited the private [tracker](WORKSPACE_LANGUAGE_2026-12-28.md)
and [editor](WORKSPACE_PREFERENCES_2026-12-28.md) studies, including
the saved screenshots, controls and interaction logs. We also checked
the HTML of all 22 retained examples. Nineteen had a short heading,
option, link, summary or button. Eighteen had button text with at least
one ASCII letter. Among those 161 button labels, the median length was
two whitespace-separated tokens. The words Export, Add and Save occurred
in ten, eight and seven projects respectively.

This is a vocabulary check. We counted source text nodes inside
those elements with Python HTMLParser, trimmed whitespace and excluded
strings over 64 characters. This can include hidden controls and miss
script-created ones. It undercounts non-Latin labels. We did not log into
commercial accounts, treat all demos as working applications or copy
their code. The following comparisons use published workflows.

| Reference | What we took from it |
|---|---|
| [Huntr board](https://help.huntr.co/en/articles/13413245-the-job-board) and [Teal dashboard](https://help.tealhq.com/en/articles/9524944-exploring-the-dashboard) | Distinguish adding a job, changing its stage and changing the view. |
| [Simplify settings](https://help.simplify.jobs/en/articles/8686025-manage-copilot-autofill-settings) | Keep actions that can affect an application separate from display preferences. No display control grants permission. |
| [Jobright tracker](https://jobright.ai/tools/job-tracker) and [Careerflow columns](https://help.careerflow.ai/en/articles/11188383-adding-a-custom-column-on-the-job-tracker) | Keep workflow words specific. A comparison can change layout without moving a job. |
| [Reactive Resume](https://docs.rxresu.me/getting-started) and the local editors | Separate the reading preview from file editing. Use a short label and show the result. |

[Mobile design discussions](https://www.reddit.com/r/UXDesign/comments/1qwmayz),
[compact navigation feedback](https://github.com/microsoft/fluentui/issues/35613)
and [focus reports](https://github.com/radix-ui/primitives/discussions/3105)
suggested testing discoverability, resizing and focus after closing.
We used [Fluent navigation](https://fluent2.microsoft.design/components/web/react/core/nav/usage)
and [disclosure navigation guidance](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/examples/disclosure-navigation/)
to keep real links inside a collapsible navigation region.

## Three passes

1. The previous narrow layout showed ten destinations above the content.
   The first pass folded them into a single picker and left search visible.
   At 320 pixels the selected label appeared twice.
2. **All settings** now shares the heading area with search. Opening the
   picker reveals the existing links. Selecting a result goes to the
   current value without changing it. Escape returns focus to the picker.
   Closing Licenses returns to its trigger. Wide panels have a grouped
   sidebar. The breakpoint follows the available workspace width.
3. **Comparisons** offers automatic or stacked descriptions, panel height
   and three ways to mark changed sentences. The example uses fictional
   text. Table highlights remain a separate switch. **Reading** adds
   text size, weight and word spacing. Each section restores only its own
   defaults. Existing per-tab settings remain valid. Search includes
   static option names and excludes form values. The shared motion timings
   apply to opening the menu and changing choices. Both system and app
   reduced motion take precedence.

## Checks and boundaries

The Windows development build served the checked HTML, CSS and scripts
in an isolated headless browser. We compared the served bytes with the
working files. An English and Greek pair from a fictional encrypted
workspace retained both descriptions and the current difference after
changing display settings. Stacking, height, size, spacing, weight and
underlining were verified on those descriptions. There was one pair read.
A temporary read-only text area separately exercised the reader style check.

The reading page and its control groups fit at widths 246, 320, 390, 620,
850, 851, 920, 1120, 1376 and 1600 CSS pixels with enlarged text. At 390
we visited eight sections, opened and closed Licenses, checked focus and
verified both reduced motion paths. We reviewed desktop and narrow
screenshots. The three browser runs reported cleanup and all six temporary
firewall rules had matching removals. All 205 UI test files passed locally.

These checks cover viewport changes. Actual browser zoom and the complete
hosted matrix require a separate check on the new revision. Measure
whether people can find the compact menu and make correct decisions on
unfamiliar job pairs before claiming a usability gain.

## Seeing and undoing changes

A second review covered static headings, summaries and button text in
the 22 retained examples. Thirteen had local HTML digests that matched
their manifests. Nine had revision labels without an equivalent digest
in those manifests. We checked the retained [ATS CV Builder](https://github.com/mdistiakislam/ATS-CV-Builder-Pro/tree/ce2a91139f0f68bf6ccc0145f6c3827b63a6990a)
screen again. Its reset sits beside theme and preview. In the
[application tracker](https://github.com/ixdon/job_application_tracker/tree/bae47479be9baf5028ee6dae4f66b8ef06274c75),
the action names the filters it resets. Neither example by itself tells
us whether people understand which changes a reset will discard.

The [Huntr activity menu](https://help.huntr.co/en/articles/10042702-activities)
separates filters, counts and actions. [Teal's guidance](https://help.tealhq.com/en/articles/9530119-job-tracker-guidance)
and [Simplify's tracker](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker)
place job actions in the context of a particular role. Keep preferences
separate from posting, profile and application state. For distinguishing
user choices from defaults, see [Firefox preferences](https://support.mozilla.org/en-US/kb/about-config-editor-firefox)
and the [editor discussion](https://github.com/microsoft/vscode/issues/219676).
[Fluent motion](https://fluent2.microsoft.design/motion) and the
[reduced motion issue](https://github.com/microsoft/fluentui/issues/23193)
informed the interaction checks.

**Restore defaults** affects the section in view. **Undo reset** restores
that section even after visiting or editing a different one. A new edit
in the reset section retires its snapshot. Reloading drops undo history.
Only validated display preferences use session storage. The length check
now derives from the longest supported serialized choices, including
all switches off. Panel sizes have their own reset.

The first pass put markers before labels. They shifted the labels on
selection. The second keeps labels aligned, shows a count by the heading
and places controls for panel animations and press effects together.
Setting descriptions can be hidden separately. Device and workspace
reduced motion settings still take precedence.

Both Windows source-asset passes used an isolated headless browser,
a temporary workspace and fictional records. With larger text, the
document, workspace pane, Appearance section and individual rows fit at
320, 390, 768, 1,080 and 1,440 CSS pixels. We reviewed desktop and narrow
screenshots. We exercised all four reset and undo pairs and checked that
changing another section preserves undo. The second pass checked pressed
movement with the switch both off and on and checked the changed count.
Both browser and server trees exited cleanly.
All 206 UI test files passed on the revised source. Actual zoom and the
compiled workspace remain separate checks.
