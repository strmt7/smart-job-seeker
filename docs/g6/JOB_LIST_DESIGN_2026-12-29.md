# Job list and review menus · 29 December 2026

## What we compared

We revisited the [local tracker screenshots](WORKSPACE_LANGUAGE_2026-12-28.md#comparison-method)
and [editor study](WORKSPACE_PREFERENCES_2026-12-28.md) alongside published
product guides. The tracker put search and sorting beside the rows. The
editor kept the result in view while the user changed a setting.

| Reference | What matters here |
|---|---|
| [Huntr](https://help.huntr.co/en/articles/13413245-the-job-board) and [Simplify](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker) | A job's stage carries meaning. Hiding a label should never move the job. |
| [Teal](https://help.tealhq.com/en/articles/9530119-job-tracker-guidance) and [Jobright](https://jobright.ai/tools/job-tracker) | Distinguish a saved job from the next action on it. Use a short verb for each action. |
| [Local application tracker](https://github.com/sidixhoxhaj/jobs-application-tracker) and [Linear](https://linear.app/docs/display-options) | Put display options near the collection. Separate them from filters that change membership. |
| [Job Log discussion](https://news.ycombinator.com/item?id=39060558) and [tracker maintenance discussion](https://www.reddit.com/r/jobsearchhacks/comments/1urpouq/) | People report fatigue from repeated entry. Reuse existing dates. These anecdotes do not estimate how common the problem is. |

We looked at selected local captures and public documentation. We did
not sign in to commercial products or copy their assets or implementation.

## Three passes through the same flow

1. **Jobs → List settings.** The previous menu took two steps to reach.
   A direct shortcut opens the same settings page. The job list stays
   visible on wide screens. On narrow screens the shortcut moves focus
   to the settings. The five new switches control bold company names,
   a separate location line, dividers, work arrangement and last seen.
   Changes persist in this tab. The reset is separate from Appearance.
   Review warnings remain visible.
2. **Open a job’s options.** The first rendering showed both a chevron
   and three dots. The second kept only the dots and used the full title
   and company for the accessible name. The open state rotates the dots
   and adds an outline. Motion uses the same timing and reduced motion
   preferences as the rest of the workspace. High contrast keeps the
   selected row and menu distinct.
3. **Find duplicates.** The original panel gave three similar actions
   equal weight. The revised panel starts with one common check. More
   search options explains the two wider checks next to their controls.
   Stopping an active search remains outside the nested menu. The
   [comparison](APPLICATION_LINK_REVIEW_2026-12-29.md) explains why an
   exact application link merits a closer look.

## Verification

Isolated Windows Chromium, local source assets and fictional jobs.
The final private run was `link-review-5dknr_fp`. Widths of 246, 320,
390, 851, 920, 1060 and 1376 CSS pixels passed the list and comparison
checks, including enlarged text, menu clearance and page navigation.
The exercise also checked persistence after reload, changes and reset,
device motion preferences and the new layout script's display checks.
We inspected high contrast and a mixed Greek and Arabic example.
An earlier test changed the visible title alone, leaving its accessible
name stale. Loading the changed record through the fixture instead
verified both. The server and browser exited with code zero and private
scratch was removed. All 204 UI test files and the accessible-name
inventory passed separately.

These are selected component checks. Full browser zoom, spoken feedback,
complete right-to-left navigation, installed builds and the remaining
application, document and account workflows need separate qualification.
