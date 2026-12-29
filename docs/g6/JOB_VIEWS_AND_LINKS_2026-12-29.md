# Job views and application links · 29 December 2026

## What belongs next to the job list

The list answers three questions. What have I saved? Which jobs am I
working on? What details do I want to see? Search and Filters narrow the
list, Selection acts on checked jobs, and View changes the details on
each card. Opening a menu never starts an application.

I reviewed the HTML labels of the 22 retained examples again. I looked at
headings, links, options, buttons and disclosure labels in each entry page.
The [tracker study](WORKSPACE_LANGUAGE_2026-12-28.md) and
[editor study](WORKSPACE_PREFERENCES_2026-12-28.md) record the local
versions and limitations. Some pages have little static text or require
sign-in. Commercial comparisons below cover published product flows.

| Evidence | Decision |
| --- | --- |
| [Huntr](https://help.huntr.co/en/articles/13413245-the-job-board), [Teal](https://help.tealhq.com/en/articles/9530119-job-tracker-guidance), [Simplify](https://help.simplify.jobs/articles/2140179-use-the-job-tracker) | Save, shortlist, check a match and prepare a draft are different actions. Name each action and keep stage changes out of View. |
| [Careerflow](https://help.careerflow.ai/en/articles/11188383-adding-a-custom-column-on-the-job-tracker), [Jobright](https://jobright.ai/tools/job-tracker), [Jobscan](https://www.jobscan.co/job-tracker) | Group actions around saved jobs. Make it easy to compare roles or revisit dates without losing a selection. |
| [Linear display options](https://linear.app/docs/display-options) and [Reactive Resume](https://docs.rxresu.me/getting-started) | Put common choices near the work. Show changes immediately and keep the full editor reachable. |
| [Fluent motion](https://fluent2.microsoft.design/motion), [reduced motion](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/At-rules/%40media/prefers-reduced-motion), [focus reports](https://github.com/radix-ui/primitives/discussions/3105) and [menu behavior](https://github.com/radix-ui/primitives/issues/2414) | Keep motion brief. Close after a single view choice. Return focus to View on Escape and let an outside click keep its destination. |

## Design passes

1. A generated concept explored white job cards, a light tab strip and a
   small list menu. The product keeps the existing icon set and conditional
   status text. Each view changes the same eight visibility preferences as
   Settings. Undo restores those preferences alone. Standard restores the
   original mix of fields. Manual combinations may have no selected preset.
2. In the first render the raised tabs overlapped the search box. Increasing
   the minimum height of the strip alone left the heading obscured. At 1,376
   pixels the grid reserved 42 pixels while the strip ran from y=78 to 126
   and the heading began at 106. Sizing the first [grid track](https://developer.mozilla.org/en-US/docs/Web/CSS/Reference/Properties/grid-template-rows)
   to its content keeps the next section below every row of tabs.
3. At 320 pixels the toolbar wrapped one item onto a second row. Short
   widths now keep text and drop toolbar icons first. Appearance has
   shortcuts to Style, Navigation and Motion. Tab style, sidebar shading,
   fade-only transitions, cards, toolbar icons and the List settings
   shortcut use the existing tab store, search, reset and undo. Turning
   off panel animations or reducing motion takes precedence over fade.

## Which opening owns Apply?

A repeated label can only be interpreted in context. The W3C examples for
[enclosing list items](https://www.w3.org/TR/WCAG20-TECHS/H77) and
[preceding headings](https://www.w3.org/WAI/WCAG21/Techniques/html/H80)
describe that context. [Playwright's ambiguous matches](https://github.com/microsoft/playwright/issues/21043)
illustrate why selecting the first result is unreliable.

The read-only link check now keeps all anchor occurrences until attribution.
It uses one browser document to associate each action with its nearest
semantic entry. For competing openings it looks for the saved title and
a matching first detail after the heading, before an application action.
If the same normalized destination occurs outside that entry, the check
stops for review. All labels still participate in the final-action check.
Only the existing public read policy can allow a destination. After name
resolution, the app reads the URL and owner evidence again before opening.

Structural evidence alone cannot establish employer or visual identity.
Arbitrary layouts, different place names, repeated cities, CSS visibility,
company identity and changes after the last read require separate evaluation.
The [earlier visual comparison](REGIONAL_PAGE_EVIDENCE_2026-12-29.md)
tested two pages with Muse. The structural test uses no model and loads no
external destination.


## Verification and limits

- A private Windows AppContainer loaded the source assets on a local
  server with fictional jobs and blocked external traffic. The quick menu
  check covered 246, 320, 390, 520, 768, 920, 1,080, 1,260 and 1,440 CSS
  pixels. Checking a job, searching for it, changing view and using Undo
  kept the checkbox and search text intact. Pinning List settings, resetting
  a section, changing tabs, opening the motion shortcut, switching to
  fade and honoring reduced motion passed.
- A separate pass measured all five main tabs at 246, 320, 390, 768,
  851, 1,080 and 1,440 pixels. The first probe measured the hidden heading
  instead of the selected section. We corrected the probe. Visual inspection
  at 246 then exposed broken words despite good outer bounds. After wrapping
  whole tabs, all 35 measurements passed, with word checks at 246 and 320.
  The private runs were `viewmenu-0chm_olb` and `viewmenu-4j6sx2vp`.
  Compiled browser zoom and the complete hosted layout run are separate.
- Run `python -B tools/qualify_review_ui.py --native-link-owners --browser-bundle <engine>`
  with the verified Windows browser bundle. The final run on one offline
  page selected four expected destinations (above, below, adjacent and
  Greek) and withheld four (absent city, shared URL, conflicting label
  and duplicate city). All eight repeated reads matched and all reported
  zero non-read requests. No link was followed. This tests destination
  selection, not the subsequent navigation or application completion.
- All 206 UI scripts passed after restoring the explicit batch limit.
  Seven launcher tests, 49 focused web tests and Clippy on both affected
  packages passed. The browser library run passed 187 tests before the
  last multi-entry location restriction. The native run included that
  restriction. The desktop runs skipped 102 browser and 32 web tests
  requiring separate selection or infrastructure.
