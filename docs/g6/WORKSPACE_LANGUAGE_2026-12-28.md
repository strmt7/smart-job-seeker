# Workspace navigation and wording review · 28 December 2026

## What changed

1. **Start a search or add a link.** The old sidebar offered Find jobs but
   buried manual entry. Both actions now open the requested form and focus
   its first field.
   Back to jobs keeps the draft intact. Selecting a search provider fills
   its address without running a search. A new workspace also offers a
   shortcut to CV upload.
2. **Choose a job.** In a 1376 × 900 fixture with three roles, the first
   job previously started around 444 pixels down the screen. It now starts
   around 305 pixels down. Filters show how many restrictions are active.
   Unverified availability stays visible. Text overlap remains distinct
   from assessed fit. Shortlisting and preparing a draft are separate steps.
3. **Check a document.** Preview, conversion and download stay on the file.
   Document checks separates CV comparison, visual inspection and previously
   saved results. Showing existing results does not run a new inspection.
4. **Review settings.** Gmail shows the connection state before account
   actions. A missing, malformed or outdated status cannot enable them.
   The test email still requires an app password and an explicit action.
   The server reports credential presence, not a live authentication check.
   The two types of account are not distinguished in that status.
5. **Use a narrow window.** Selecting a tab scrolls the stacked workspace
   into view. Profile values have their own line. The license dialog keeps
   the Close label on one line.

## Comparison method

Six single-page trackers were installed as private, pinned test copies on
the work drive with their licenses. Each opened in a separate headless
browser context without external network access. No external accounts,
file pickers, candidate data or third-party code were used in the product.

| Project and revision | Observed scope |
|---|---|
| [Job tracker](https://github.com/hmwheele/job-tracker/tree/c0dd56ad3571dbaf71bb3c66baf902ca8ac55822) | Board, stage actions and job entry |
| [Application tracker](https://github.com/Deep7285/application_tracker/tree/57cbf54813eeeca28bafaed421e6ff4396e53ac9) | Jobs tab and job entry |
| [Job application tracker](https://github.com/MarioZhang420/Job-Application-Tracker/tree/c721bf7c1986b9a0b43a4d1f91322d8648b96a26) | Chinese dashboard and entry dialog |
| [JobTracker Pro](https://github.com/prafulljondhale/JobTracker_Pro/tree/35770922a67498db53e88f17df20fa07eee00840) | Sign-in screen only |
| [Get a Job](https://github.com/giuliocgraziani/get-a-job--applications-tracker/tree/94335831a4a2a51ace85952a056918dd26c77ff4) | External scripts unavailable offline, no usable screen |
| [Job tracker](https://github.com/juanaranguren/job-tracker/tree/2665a62c957370b94483e699293da5c5a4adf323) | File selection screen only |

We also reviewed the documented workflows in
[Teal](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications),
[Huntr](https://help.huntr.co/en/articles/13413245-the-job-board) and
[Simplify](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker).
The useful pattern was to let people save a job first and add context later.
These were documentation comparisons. No commercial accounts were installed.

## Verification and remaining work

The existing local Windows debug server provided a new, empty workspace
on the work drive. The browser loaded current web sources directly.
Populated screens used fictional records and a substitute folder label.
The isolated browser saw only local test responses and approved read routes.
The four license sections loaded distinct local text. The runner verified
search and job entry focus, return navigation, a retained query, provider
selection, a filter count, CV upload navigation and the disconnected state.

All five main views fit the page and pane widths at 320, 390, 768, 851,
920, 1120 and 1440 CSS pixels. Screenshot review caught a split Close label
that did not affect measured overflow. A repeat confirmed the fix.
See the [W3C reflow guidance](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html).
These viewport checks do not certify actual browser zoom or accessibility.

All 204 web UI test files passed serially, along with the accessible-name
inventory test. Three updated browser journey scripts passed syntax checks.
Rerun the journeys with rebuilt embedded assets, real browser zoom and
long translated content before treating the interface as qualified. Check
account-specific options, recovery messages and the remaining Windows
tray and installer surfaces separately. No mail or applications were sent.

## Form review notes

The second pass compared [Teal's notes](https://help.tealhq.com/en/articles/9530145-job-tracker-taking-notes)
and [Huntr's job card](https://help.huntr.co/en/articles/12640406-understanding-the-job-card)
with the actual reuse rules here. A note can inform future forms across
jobs. The editor now explains that scope and separates the choices the
model can use from optional permission to share written details.
Saved and similar notes reuse the editor's exact wording. Editing controls
open under the selected note. Changes require a fresh check before saving
a new note. Saving locks the draft until the request settles.

The isolated Windows browser used current web files, a new empty workspace
and fictional note responses. The open editor and its saved and similar
notes fit at 1376, 920, 768, 390 and 320 CSS pixels. A first pass showed
a clipped option at 320 despite no page overflow, also a concern in the
[GOV.UK select discussion](https://github.com/alphagov/govuk-design-system/issues/6008).
A repeat showed the shorter text and wrapping details. An earlier runner
attempt failed Windows known-folder discovery before launch. The successful
runner kept workspace paths private to the app process and let the browser
owner locate its normal recovery directory. The browser reported cleanup
and both owned processes exited.

All 204 UI test files and the accessible-name inventory passed on this
revision of the web files. Simulated responses exercised repeat saves,
Greek details, consent, expiry, stale results and focus after edits.
Reopening real persisted notes after an upgrade remains separate work.

## Saved page preview and autofill

The page preview now comes before the personal details and PDF choices.
The separate autofill group explains when the app uses sample data. Its
primary distinction is the action the user will take on a saved page.
This follows the [GOV.UK button guidance](https://design-system.service.gov.uk/components/button/).
The controls read **Preview saved page**, **PDFs to attach** and **Try
autofill offline**. Stop distinguishes a preview, preparation and page
copy. Moving to a different job keeps the original task and shows
whose work would stop without displaying its selected files there.

The first panel screenshots exposed a misleading state. A preview
could already be running while both launch controls appeared available.
The new test failed on that state before the fix. History and newly
opened controls now follow the same running and recovery state.
The final isolated browser run used the actual stylesheets and script
with fictional responses. It verified that both controls were disabled,
stopped a preview, checked both controls became available and opened
the PDF picker. The panel fit at 768, 460, 390 and 320 CSS pixels.
The picker also fit at 320. This was a component check at those widths,
separate from the [compiled API run](../g1/FIELD_INSPECTION_STOP_2026-12-28.md).

The first test setup lacked the browser configuration file. A later
run reached its session deadline without a clean exit receipt and a
diagnostic repeat located the wait in stylesheet injection. The
[Playwright discussion](https://github.com/microsoft/playwright/issues/18207)
describes similar symptoms without establishing the cause here.
The fixture now uses normal stylesheet links with local responses.
It needed an explicit UTF-8 declaration for the exact text check.
The final worker reported cleanup and exited successfully. All 204
UI test files, the accessible-name inventory and the updated preparation
script's syntax check passed. The full model journey remains open.

## What goes into a saved application

The application panel now names the selected inputs and groups them
into one sentence. If a PDF name is missing, the panel shows a count.
The user can expand **Record details** to find the original page ID
or the saved file list. Profile changes, missing evidence and unfinished
checks remain visible with the section closed. The job being prepared
keeps its own details when another job is open.

The design follows [GOV.UK guidance on optional details](https://design-system.service.gov.uk/components/details/)
and [W3C guidance on status updates](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html).
The tracker comparison also included [Teal's saved job workflow](https://help.tealhq.com/en/articles/9524931-bookmarking-a-job).
An unchanged poll no longer replaces text in the live region. A DOM
observer confirmed that the open record remained in place while the
status stayed unchanged. This check covers DOM updates. It does not
establish what a particular screen reader announces.

The final isolated component run used the current script and styles
with fictional job responses. No horizontal overflow was observed
at 320, 390, 460 or 768 CSS pixels. At 320 the saved page ID fit,
Stop remained available, and the changed-profile and missing-preview
warnings were visible with Record details closed. Stop cleared the
running record ID. The worker confirmed cleanup. All 204 UI test
files and the accessible-name inventory passed. The full visual
follow-up script passed syntax checking only.
