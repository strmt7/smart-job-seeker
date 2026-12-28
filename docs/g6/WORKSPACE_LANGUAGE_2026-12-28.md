# Workspace navigation and wording review · 28 December 2026

## Checking an answer that changed

If an earlier answer changes while the app fills another field,
the warning now names the earlier answer first. **Original screenshot**
shows what it looked like before the change. **Last screenshot** shows
the field being filled when autofill stopped. **Where autofill stopped**
opens the later form state. **Back to field** returns to the warning.
The images have different captions. The last field may be empty or
incomplete. Its unverified value never becomes a suggested answer.

The additional shortcut requires an observed text or selection field at
the end of the same conditional path, a unique native control and label,
and matching screenshot metadata. Incomplete archives, stale profile
details, sensitive fields and mismatched observations cannot supply it.
Switching images invalidates an outstanding read. If loading fails,
the active indicator clears. Original diagnostics remain in the record.

We loaded the two fictional [stopped cases](../g1/COMPILED_ENTRY_PAIRS_2026-12-28.md)
from their saved terminal records in a headless Windows component test.
The local server provided the workspace. The test supplied the recorded
preview and the original screenshot bytes through a restricted test
reader. The browser decoded each selected PNG and the test matched its
SHA-256 against the field record. This check is separate from repeating
the whole application with inference and a new archive.

The first attempt used the attempt ID without its folder prefix and
failed before loading an image. The next pass showed too much space
between notes. Checking the built assets exposed uneven button heights
and repeated text about a hidden field at 320 pixels. The final source
pass verified both button heights, selection state and overflow in the
pane and document. Both cases fit at widths of 320, 390, 920 and 1280
for the last screenshot and at 390 and 1440 for the original. Visual
review confirmed the partially entered country and the empty city.
The final private component run was `preview-lkcbz1xg`. Its worker
reported cleanup and the app and browser exited normally.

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

## Job lists and selections

### Comparison

Seven additional trackers were installed as local HTML apps. We selected
small open-source projects that could run without accounts, build scripts
or system changes. This sample favors offline tools. Each copy retained
its MIT license and a content digest on the private work drive. The
headless browser ran each in a fresh context. Requests for external assets
were refused. No tracker code, data or screenshots entered the product.

| Project and pinned source | What we observed |
|---|---|
| [deepaukk/job-application-tracker](https://github.com/deepaukk/job-application-tracker/tree/ac93300e01286af4d9497f4b2474f8ef71c97515) | Added a row and changed the stage in the table. |
| [michelle7s/job-application-tracker](https://github.com/michelle7s/job-application-tracker/tree/4d7503d4219a166f53154c1f2b8b7eb3ea23c7d4) | Reviewed the Chinese job table, entry fields, stage filters and duplicate controls. |
| [ixdon/job_application_tracker](https://github.com/ixdon/job_application_tracker/tree/bae47479be9baf5028ee6dae4f66b8ef06274c75) | Opened the manual entry dialog and compared the required fields. |
| [srijenjgupta/Job-pipeline-tracker](https://github.com/srijenjgupta/Job-pipeline-tracker/tree/948645545c0f28a726ffb251269dcca539972e74) | Four dependencies were unavailable offline. No usable screen. |
| [lozlrc/application-blotter](https://github.com/lozlrc/application-blotter/tree/6f36747e188c643545e58fb3011b879fb14e3ad5) | Reviewed the empty dashboard and filters for follow-up. No mail access. |
| [egregorioproduct/jobhunt](https://github.com/egregorioproduct/jobhunt/tree/38792366db9359ed3e37e852b7f9540068e92249) | Opened an existing card and inspected separate fields for links, status, next step and notes. |
| [minhbuilds/mynextrole](https://github.com/minhbuilds/mynextrole/tree/4cc8ff818e20db829e1f51543214b389dfe5414b) | Saved a fictional wishlist entry with a next step and checked the resulting row. |

We compared these interactions with [Huntr’s job board](https://help.huntr.co/en/articles/13413245-the-job-board)
and [Simplify’s tracker](https://help.simplify.jobs/en/articles/2140179-use-the-job-tracker).
The most useful pattern was to keep the current list visible while
showing the next action on the job itself. A status picker that could
mark an application as delivered would conflict with the requirement to
verify delivery. The picker here only changes which jobs are visible.

### Decisions and checks

- The list picker sits beside the search field. Shortlist uses the same
  eligibility rule as the review selection, including active prepared
  jobs. Clearing an empty search keeps the current list, selected jobs
  and open application. The selected job can be outside the results.
- Selection distinguishes saved and shortlisted jobs. The total includes
  both groups. An additional message tells the user when any checked jobs
  are outside this page. Select-page controls require eligible unchecked
  jobs. A missing list of matching phrases no longer implies zero overlap.
- We shortened labels and help in search, profile, documents, settings
  and application preparation. Review notices now point to the existing
  Salary and match section. Details explain what each score measures.
  See [Microsoft’s guidance on concise language](https://learn.microsoft.com/en-us/style-guide/word-choice/use-simple-words-concise-sentences).
- Four headless workspace passes used current web sources, an existing
  Windows debug server, isolated storage and fictional job responses.
  The first exposed an enabled page action with no eligible jobs. Later
  passes exposed contradictory match details in the fictional response
  and a broken Jobs heading at 920 pixels despite zero page overflow.
  The fixture deliberately retains the incomplete response to check the
  warning. The layout runner now checks the heading’s text rectangles.
- The final pass exercised five views at 320, 390, 568, 768, 850, 851,
  920, 1024, 1120, 1280 and 1440 CSS pixels. All 55 page and pane checks
  passed. The two selection groups, filter reset, focus, shortcuts,
  handoff to preparation, all license sections and the missing-phrases
  warning passed. Each owned browser reported cleanup and zero exit codes.
- Two wording expectations failed in the first full test pass. Updated
  assertions check the corrected section and both constraint notices.
  The final run passed all 204 UI test files, the accessible-name inventory
  test and seven layout controller tests. The live-contact and interrupted
  review scripts received syntax checks only.

Recheck the embedded Windows build, real zoom, display scaling, tray,
screen readers, translated content and rare failure states. These checks
do not establish full interface or release acceptance.

## Starting a search and changing settings

Nine additional open-source interfaces were installed as pinned HTML files
with their licenses in an ignored study directory. Each page ran in a new
offline context inside the isolated Windows browser. We compared the first
screen and then tried individual controls in fresh contexts. Eight showed
controls. No account, external asset, personal document or third-party code
was needed in Smart Jobseeker.

| Project and revision | Scope of observation |
|---|---|
| [ceciliaidangwork-oss/remote-job-tracker](https://github.com/ceciliaidangwork-oss/remote-job-tracker/tree/301a5e0d6f555c10b5b9e867a72347134c1c9665) | Opened Add a job. Required company and title were separate from optional follow-up details. |
| [zhangWJPJ/job-tracker](https://github.com/zhangWJPJ/job-tracker/tree/f93b21efbac16c0b492ee425bda96dc17dde3218) | Read the Chinese record and import menus. Page errors before and after the add action made the result inconclusive. |
| [yaswantkk18/resume-builder](https://github.com/yaswantkk18/resume-builder/tree/8988c561104815d31240a6bf1d3abf4e7710e9b8) | Opened My CVs from the editor and found the new résumé action there. |
| [migcarva/resume-builder](https://github.com/migcarva/resume-builder/tree/e9395080a28445ca67f2b0464c8008e3937adb51) | Compared the work experience controls and tried Add Role. Persistence was outside this check. |
| [miladbasery/Atoresume](https://github.com/miladbasery/Atoresume/tree/f8b03b28a39920066602bbb0fc7572c71d2e54fa) | Opened work experience in the Persian interface. The action to add employment appeared in that section. |
| [lxakshaseth/NeoResume](https://github.com/lxakshaseth/NeoResume/tree/d53424d7f283b01a2f2c8554f66e8764691f8e30) | Tried Experience and reviewed the section links. No export or save check. |
| [Jc-965/PlainResume](https://github.com/Jc-965/PlainResume/tree/e0b53d311315c48ad9d6b36adbb4cfd4367e12a5) | Read the template, sample and download controls. The sample action timed out. |
| [mdistiakislam/ATS-CV-Builder-Pro](https://github.com/mdistiakislam/ATS-CV-Builder-Pro/tree/ce2a91139f0f68bf6ccc0145f6c3827b63a6990a) | Read the personal, work and education sections. The job entry action timed out. |
| [mikemarrotte/resume-engine](https://github.com/mikemarrotte/resume-engine/tree/8b940c091cd3d986620f683c9b701b486936a87c) | No usable controls appeared offline. |

We also compared [Huntr’s job entry](https://help.huntr.co/en/articles/11479680-saving-jobs-to-huntr),
[Teal’s résumé comparison](https://help.tealhq.com/en/articles/12060992-using-the-job-matcher)
and [Reactive Resume’s settings structure](https://github.com/reactive-resume/reactive-resume/blob/main/docs/guides/whats-new-in-v6.mdx)
through public documentation. We used the [GOV.UK details guidance](https://design-system.service.gov.uk/components/details/)
to distinguish occasional options from information everyone needs.

- The empty workspace now offers four routes. A saved document removes the
  CV shortcut. A filtered list still offers a way back to saved jobs.
- Find jobs opens a single search. Search several phrases shares the same
  provider. Choosing a provider only changes the address. Switching to a
  custom address clears the preset highlight. A suggested phrase opens its
  parent sections before focus moves. Search results and the stop action
  remain outside the collapsible phrase editor.
- Listing checks appear when there is a selection or work to recover.
  A failed save and its retry remain visible when the list is collapsed.
- Each settings link shows one page. Other forms stay mounted to preserve
  in-progress work. Local tools covers installation and the converter.
  PDF tools covers setup, custom paths and checks. Local model distinguishes
  the requested configuration from a successful model test.
- The first visual pass showed the model button before the model name and
  custom PDF options squeezed beside the introduction. The second pass
  puts the configuration first and gives options a separate row.

### Verification

The source pass used an existing debug server. The second pass used the
rebuilt Windows debug executable, SHA-256
`f822f03e0b1ce9c13eabe264b7213ebc90f4f335d6e9815c04f73ab3a63aaedd`.
The runner checked served web assets against the checkout and used
temporary local storage, fictional jobs and documents. The zero-capability
headless browser reported complete cleanup. Browser and app exited with
code zero. Local comparison receipts are in `peers-7n4x1w0v` and
`peers-x_chzdz0`. The two workspace runs are `view-bp1ka37v` and
`view-_rwlpd6f` under the same ignored study directory.

Five main views passed at the eleven widths above. Six settings pages
also passed individual visibility and horizontal overflow checks at 320,
851 and 1120 CSS pixels. Back and Forward preserved an unsaved Python
path. Closing and reopening search kept a typed phrase and provider.
All license sections opened. Three test expectations needed updates
for the new action name, search limit wording and model description.
All 204 UI test files and the accessible-name inventory test then passed.
The focused Windows tests passed six setup and four PDF tests, with
three and eleven opt-in cases skipped respectively. A reused log name
interrupted the launcher between groups. The PDF group and workspace
Clippy passed on a new run with separate files.

This check did not install a runtime, send email, load a model or test
an employer site. The packaged build, actual zoom and Windows scaling,
spoken announcements, localized layouts and less common recovery paths
still need separate evidence.
