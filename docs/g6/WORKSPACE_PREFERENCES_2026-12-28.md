# Appearance and job list review · 28 December 2026

## What we tried

We opened 15 locally retained snapshots in isolated headless Chromium at
1250 × 840. Only the local demo origin could return files. Thirteen displayed
at least some controls and two displayed no usable controls. Sign-in and
file prompts limited two reviews. One demo reported a script error.
These are observations of the retained versions with no external
assets or accounts. They say little about the services behind them.

| Local version | Interaction | Decision for this workspace |
|---|---|---|
| [Remote Job Tracker](https://github.com/ceciliaidangwork-oss/remote-job-tracker/tree/301a5e0d6f555c10b5b9e867a72347134c1c9665) | Started the example and filtered four roles down to one due. | Give the list a count and two equally reachable actions. Keep the primary action distinct. |
| [PlainResume](https://github.com/Jc-965/PlainResume/tree/e0b53d311315c48ad9d6b36adbb4cfd4367e12a5) | Used zoom and Fit beside the editor. | Show the result of a change immediately. Keep panel sizing and appearance resets separate. |
| [Resume Builder](https://github.com/migcarva/resume-builder/tree/e9395080a28445ca67f2b0464c8008e3937adb51) | Added a role in the work section. | Name the object being changed. Use Add job for a saved listing and Find jobs to search. |
| [Atoresume](https://github.com/miladbasery/Atoresume/tree/f8b03b28a39920066602bbb0fc7572c71d2e54fa) | Changed the interface from Persian to English. | Allow room for label growth. A translated external demo establishes no language coverage here. |

We also compared the published flows for [Simplify](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications),
[Huntr](https://help.huntr.co/en/articles/9859408-the-huntr-chrome-extension)
and [Teal](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications).
They give filling, tracking and changing a job's stage distinct actions.
The published guides describe the products. We didn't exercise their signed-in
features. No code, images or customer records were imported.

## Design passes

1. The first rendered comparison put each mutually exclusive choice in a
   radio group and used switches for immediate changes. The device's reduced
   motion preference wins over every selection. The same timing variables
   drive switches and panel transitions. See [Fluent switch guidance](https://fluent2.microsoft.design/components/web/react/core/switch/usage)
   and [W3C reflow guidance](https://www.w3.org/WAI/WCAG22/Understanding/reflow).
2. At 320 and 920 CSS pixels the largest text made the hidden words beside
   selection boxes cover job titles. The page width still passed. We excluded
   those labels from text scaling and checked their actual rectangles. Search
   and manual entry now have a separate row. At intermediate widths the icons
   move above the section names so Settings can stay on the same row.
3. Only saved and shortlisted indicators can be hidden with Show job stage.
   Archive, manual review, later stages and stale listing warnings remain.
   The display settings stay in this browser tab across reloads. Reading the
   old preference format preserves existing density and motion choices.
   Private review folders include `peertest-bvliicq3`, `design-b_1lkg27` and
   `design-hy02j8j5` under `target/interface-review-fq1pl_uo`.

## Rebuilt Windows workspace

The dev build in `page-check-g9v97qz9` supplied the interface in
`design-2u8qk_qg`. The headless check compared embedded assets to source
and supplied fictional records. It checked the five main views at 320,
390, 568, 768, 850, 851, 920, 1024, 1120, 1280 and 1440 CSS pixels and
six settings destinations at 320, 851 and 1120. The enlarged display
combination passed seven widths, including the checkbox overlap test.
Restoring appearance, reloading the tab, device and app motion preferences,
list selection, unsaved edits, history and license sections passed.
All 204 UI test files and the accessible-name inventory passed separately.

We retained 51 screenshots (3,841,373 bytes) in the final private run and
reviewed selected comparisons visually. The main review folder contains
synthetic records and stays out of Git. The script reported closed and
its temporary scratch was removed. Windows DPI, real browser zoom, spoken
output, translated workspace text and installed builds still need testing.

## Compact spacing after restoring panel sizes

The [Windows layout run](https://github.com/strmt7/smart-job-seeker/actions/runs/52332755980)
at `38a82cfa` completed 360 cases with browser zoom enabled. One failed.
At 1440 × 900 and 100% zoom, `appearance-motion-preferences` reported a
clipped heading. The report recorded no script errors and verified cleanup.

Replaying the motion and reset sequence with the source assets in the
headless workspace (`design-pw9sauli`) revealed a 77 px scroll offset.
The heading began at 111 px while the sticky navigation ended at 118 px.
The spacing preference left the appearance rows at 15 px vertical padding
on each side. Those rows now use 9, 12 and 15 px for compact, standard and
relaxed spacing, preserving control sizes. In the same local sequence
(`design-fql4wj7_`) the offset stayed at zero and the heading began at
188 px. The original hosted layout assertion remains in place.

## Separate job list settings

[Teal’s dashboard](https://help.tealhq.com/en/articles/9524944-exploring-the-dashboard)
distinguishes saving a job from applying to it. [Huntr’s job card](https://help.huntr.co/en/articles/12640406-understanding-the-job-card)
puts the company and title first. In Smart Jobseeker those stay visible,
while Settings → Job list now controls scores, availability, job stage,
source, posting date and first seen. The last three start off. The source
can report a creation date, and first seen records local discovery. Neither
date proves availability. See the [date check](SEARCH_TO_COMPARISON_2026-12-28.md).

Job list and Appearance have independent resets and share the existing
per-tab display record. A failed save updates both pages. Panel sizes
remain separate. Expanding comparison details uses the same timing and
reduced-motion preference as the other settings pages.

The first pass showed six repetitive labels and numeric dates. The next
grouped source and dates together and used short month names in the list.
A check first read the hidden Profile heading. We scoped it to Settings
and verified the heading cleared the sticky navigation at 920 pixels.
The isolated Windows source review used fictional listings with a zoned
date, milliseconds, an invalid date and missing values. We checked reload,
both resets, reduced motion, rendered dates and enlarged text at 1280,
920, 851, 768, 600, 390 and 320 CSS pixels. The initial desktop view used
1376 pixels. Private captures are under `target/interface-review-fq1pl_uo`
in `design-j0o0yam4` and `design-moef80ri`. The 204 UI test files passed.
The separate packaged layout check now exercises the new menu, exact dates
and reset isolation.

## Follow-up · finding controls and reading long listings

We compared the [Teal dashboard](https://help.tealhq.com/en/articles/9524944-exploring-the-dashboard),
[Huntr board](https://help.huntr.co/en/articles/13413245-the-job-board),
[Simplify tracker](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker)
and [Reactive Resume](https://docs.rxresu.me/getting-started). Their public
guides distinguish finding, saving, tracking and editing. Teal makes sorting
available in the tracker. Huntr lets users organize stages. Simplify
distinguishes saved records from applications. Reactive Resume describes
reviewing edits. We still lack evidence for comparable stage customization
and end-to-end automation. These were documentation comparisons, separate
from the local demos above.

* **Settings.** We grouped display, files and software separately following
  [Windows guidance](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings).
  Find a setting searches the menu by topic, including terms such as
  “password” and “line spacing”. No personal values or document text enter
  the index. Selecting a result clears the filter. Switching sections leaves
  unsaved fields alone. On narrow screens the same links wrap without headers.
* **Reading.** The [Microsoft reader](https://support.microsoft.com/en-us/accessibility/word/use-immersive-reader-in-word)
  illustrates changing the reading surface independently of the original.
  Five display choices affect saved descriptions and ordinary extracted
  text. The preview uses the same CSS. Layout-preserving extraction and PDF
  pages keep their own formatting. Reading, Appearance and Job list reset
  independently. No preference contains the search text.
* **Search.** A [discussion of settings in context](https://ux.stackexchange.com/questions/90065/what-to-do-when-your-application-has-an-unmanageable-number-of-settings/90107)
  suggested keeping frequent actions near their inputs. We moved profile
  suggestions beside the web query. Opening the panel doesn't run the model.
  The suggestion button sits outside the search form. Choosing to run a
  search remains separate.
* **Motion.** Buttons, switches and disclosure arrows use shared timing and
  easing, informed by [Fluent motion](https://fluent2.microsoft.design/motion).
  A drag no longer restarts section entrance animations on release.

The first pass at 320 pixels with enlarged text split “Documents” across
two lines without overflowing its box. We adjusted tab widths, limited the
desktop search field and separated active choices from hover. The next pass
checked label lines as well as widths at 320, 400, 560, 840, 920, 1060 and
1200 pixels. All seven passed. The preview and a fictional extracted document
agreed on font, line height and letter spacing. The description picked up
the new font and the original text stayed unchanged. The separate layout
extraction kept its fixed-width font and no wrapping. The isolated text probe
did not provide the document roles endpoint, so it cannot establish that
workflow. No real documents or outside services were used.

The final local source pass covered 11 widths from 320 to 1440 pixels,
including history, a retained PDF setup edit, job selection and licenses.
The profile suggestions panel opened with the button outside the web form.
Two combined checks had repeated steps from the earlier test, closing an
already open disclosure or trying to reset a hidden page. We corrected the
test sequence and reran it. The final private captures are in
`target/interface-review-fq1pl_uo/design-12geuyz1`. The app and browser
exited and the worker removed its temporary directory.
