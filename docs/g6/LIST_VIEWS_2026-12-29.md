# Job list views and settings · 29 December 2026

A job can be worth comparing today and worth checking again next week.
Changing what you see should keep the same jobs, the same selections
and the same review warnings.

## What we compared

We revisited the English and Chinese tracker screenshots and the local
control inventory from the [editor and tracker study](WORKSPACE_PREFERENCES_2026-12-28.md).
The English tracker led with counts for stages and follow-ups. Its
controls combined a search field with short status labels. The Chinese
tracker put stage, employer, dates and job source in a table. We kept
those distinctions but let the user decide which ones fit beside a
document or a job description.

| Published workflow | Decision |
|---|---|
| [Huntr job card](https://help.huntr.co/en/articles/12640406-understanding-the-job-card) and [Teal tracker](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications) | Keep the role and company prominent. Separate a job's stage from the dates a listing appeared. |
| [Simplify tracker](https://help.simplify.jobs/articles/2140179-use-the-job-tracker) | Describe the exact change. Never imply that changing a view applied for a job. |
| [Jobright match](https://jobright.ai/ai-job-match) | Give people a comparison view. Continue to label text overlap separately from assessed fit. |
| [Linear display options](https://linear.app/docs/display-options) | Let people change several visible details together and still edit one at a time. |
| [Fluent motion](https://fluent2.microsoft.design/motion), [Fluent issue](https://github.com/microsoft/fluentui/issues/23193) and [W3C guidance](https://www.w3.org/WAI/WCAG22/Understanding/animation-from-interactions.html) | Use the shared timings and test both system and workspace reduced motion. A visible check still identifies the active view. |

[Job search discussions](https://www.reddit.com/r/jobsearchhacks/comments/1co1kvi/how_do_you_keep_track_of_job_applications/)
illustrate different tracking priorities. They do not measure their
prevalence. We reviewed commercial documentation without signing in.
The local study has incomplete demos and sign-in limits. This sample
does not represent every competitor or establish comparative performance.

## The interaction

* **List settings** opens the same screen as **Settings → Job list**.
  **Overview** shows stage and remote work. **Compare jobs** adds source,
  scores and availability. **Check dates** shows availability and posting,
  first seen and last seen dates when present. Layout and tool choices
  stay unchanged. These controls issue no job commands.
* Undo restores the previous set of visible details, including a custom
  combination. Changing an individual fact, restoring defaults or reloading
  ends that undo opportunity. The resulting preferences last in this tab
  if browser storage is available. The switch labels are searchable.
* The four shortcuts move focus to the relevant heading without changing
  any switches. Job titles, row shading and the open job's outline have
  independent switches. Appearance controls menu icons and border contrast.

## Rendered checks

The first pass exposed ambiguous feedback and a mistaken expectation in
the private test. The three jobs had four valid dates, including two
posting dates. We checked all four UTC values. The second showed a
stranded shortcut at 320 pixels. The third grouped the shortcuts in two
columns and exposed a split Workspace label at 246 pixels. The final
pass gave the longer label more room and checked the number of lines.

The isolated Windows run `views-0_o4b_5i` used current web sources,
fictional jobs and a private local workspace. We checked overflow at
246, 320, 390, 768, 851, 920, 1060 and 1376 CSS pixels with larger text.
Checks included view changes, Undo, retained tool choices, heading
focus, direct search, reload, independent resets and reduced motion.
The browser and server exited with code zero. The browser reported
cleanup of its seven processes. A fifth run, `views-818g3v6a`, replayed
the new layout checks against source assets with enlarged text and
relaxed spacing. All ten temporary firewall rule additions across five
runs had matching removals.

All 204 UI test files passed before the final narrow label adjustment.
The isolated browser checked the revised label. The previous revision
`b86ff720` passed 363 hosted layout and ten accessibility observations.
That count does not cover this change. The updated compiled checks in
[qualify-layout.cjs](../../apps/web_app/scripts/qualify-layout.cjs) still
need their own hosted run. These checks do not qualify spoken feedback,
all Windows scaling modes, or a full redesign of other workspace views.
