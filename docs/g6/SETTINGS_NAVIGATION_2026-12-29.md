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
