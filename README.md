# Smart Jobseeker

[![Codecov](https://img.shields.io/codecov/c/github/strmt7/smart-job-seeker?label=Codecov&logo=codecov)](https://codecov.io/gh/strmt7/smart-job-seeker)
[![cocoindex-code](https://img.shields.io/static/v1?label=&message=cocoindex-code&color=555&logo=github&logoColor=white)](https://github.com/cocoindex-io/cocoindex-code)
[![caveman](https://img.shields.io/static/v1?label=&message=caveman&color=555&logo=github&logoColor=white)](https://github.com/JuliusBrussee/caveman)
[![crawl4ai](https://img.shields.io/static/v1?label=&message=crawl4ai&color=555&logo=github&logoColor=white)](https://github.com/unclecode/crawl4ai)

Smart Jobseeker is a Windows-first prototype for tracking roles, reviewing
listing evidence, and preparing application materials in a local workspace.
It keeps each role's source, application stage, and saved files together so you
can return to the same work after closing the app.

## Start on Windows

From the repository root, build and open the local workspace:

```powershell
./apps/web_app/scripts/build-windows.ps1
./target/debug/waypoint_web.exe
```

The build helper requires Rust and MSVC. It can provision a pinned OpenSSL
SDK in the build cache. The executable opens the local browser workspace and
runs in the Windows notification area. Use the tray menu to reopen it or exit.
If the default browser cannot open, the tray action changes to
**Retry opening Smart Jobseeker**. Check your
[Windows default browser](https://support.microsoft.com/en-us/windows/apps/change-default-apps-in-windows)
and retry from the same workspace.
[Windows development and packaging](apps/web_app/README.md) · [Cloud development](docs/CLOUD_DEVELOPMENT.md)

## Work without a model

1. Save a role from a public listing or import from a supported job board.
   Review the source and compare possible duplicate listings when necessary.
2. Shortlist the role and upload the PDFs you plan to use. **Prepare draft**
   creates a deterministic first draft from the reviewed facts without a model.
   **View draft** reopens its saved body with current evidence readiness; fact
   corrections do not silently replace the original. Prepare a local unsent
   email draft and use application history to check its recipient and reopen
   the saved files. [Draft readback evidence](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-the-deterministic-packet-and-readiness-together)
3. Archive roles to clear the active view while keeping their stage and files.
   Open **Settings → Storage** to download a JSON tracker with the active and
   archived roles. Use the closed-workspace backup tool to preserve the wider
   workspace, including application records and documents.

In **Find jobs**, use **Recover search results** after an interrupted web
search. The app checks the original provider and query instead of issuing
another request; a refused or deferred search retains the earlier saved
result. For one listing, use **Resume listing inspection** or **Recover
previous inspection result**, then **Open saved job**. Use **Resume
inspections** for the selected-listings queue.

For an interrupted employer-board search, use **Resume progress**
to follow the original run. A new search first recovers an earlier saved
receipt, rather than substituting another run. The latest board reports
can be reopened after restarting the app.
[Board discovery recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-board-discovery-to-its-durable-request)

In **Documents**, search by filename or filter for PDFs, convertible files,
or selected templates. Use **Previous page** and **Next page** to browse more
matches while keeping the current preview open.

In saved job details, check Jobicy listing availability or expand **Pay and
match details** to check Greenhouse pay for that posting. Each check records
the available publisher evidence. An open publisher listing is not proof of
an active employer vacancy or a verified application route. [Jobicy availability](docs/g1/JOBICY_AVAILABILITY_2026-12-02.md) · [Greenhouse pay](docs/g1/BOARD_SALARY_2026-12-02.md#selected-posting-check--3-december-2026)

Duplicate review shows saved source-reported posting dates separately
from the dates the workspace observed each listing. Dates and
identifiers alone do not establish vacancy identity. An interrupted
advisory comparison recovers the original pair and revision; use
**Check earlier comparison status** if another pair is open.

An interrupted duplicate search retains its original page for retry;
partial or unrelated results cannot advance the saved cursor.

Interrupted application checks retain the original listing or source
application route and caller. Use **Resume application check** to
collect an earlier result; **Recover earlier queued application check**
collects only that earlier result without advancing another tab's queue.

Interrupted listing inspections recover the original URL and caller.
Use the recovery panel to collect an earlier result without replacing a
different saved inspection or advancing another tab's queue.

For paged search, **Resume search progress** reconnects to the original
ordered request and keeps already collected pages. It does not issue a
new provider request. Restart recovery still depends on the saved checkpoint.

[Saved-job comparison](docs/g1/CPU_DUPLICATE_REVIEW_2026-12-02.md) · [Workspace backup and restore](docs/RUNTIME_SETUP.md#back-up-and-restore-a-closed-workspace) · [Verified workflows](docs/RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

## Use local model assistance

On supported Windows systems, Smart Jobseeker uses [Muse Glimmer through
Strata](docs/RUNTIME_SETUP.md#strata-workspace-profile). Check text and vision
in Settings before use. The workspace can share a running Muse instance with
other projects. If the registered installation is missing or incompatible,
the workspace reports the setup problem.

Review the evidence and any unresolved questions before using a suggestion.
The app stores question drafts with the application record and identifies
changes to their supporting information.
If the search phrase result is interrupted, **Recover search phrases**
reopens the saved plan while its task receipt is available.
For career-history guidance, **Check pending suggestions** reconnects
to the original inspected form and fields while the advice is retained.
Only explicit, freshly checked suggestions are copied into answer editors.
In **Documents**, use **Retry document review** to reconnect to the
original qualification extraction. The app keeps the source receipt without
starting another model request; you choose which excerpts to add.
[Model setup](docs/RUNTIME_SETUP.md#native-model-installation) · [Public page outlines](docs/PUBLIC_FORM_OUTLINES.md) · [Saved question drafts](docs/SAVED_QUESTION_DRAFTS.md)

In **Applications**, use **Retry session check** if the workspace cannot
confirm the current form session after a close or an interruption. If the app
finds an admitted inspection, choose **Resume pending form inspection**. The
queue advances after the recovered review opens. Resume an open review to
finish your work, then close it before inspecting the next queued role.
[Form inspection recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-admitted-form-inspection)

If a page capture is interrupted, use **Capture current page again** in
the open review to check the same task. After a reload, use **Retry page
capture status** when the recovery panel offers it.
[Page capture recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-page-capture-after-an-incomplete-reply)

If the reply to an answer start is lost, the app checks the saved task.
If the result stops loading, use the same field's draft or evidence
control to check it again. After a reload, **Retry answer status** recovers
the answer for reference.
[Answer draft recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-answer-after-its-start-reply-is-lost)

Under **Other links found on this page**, use **Retry link suggestion
status** if a ranking stops loading. After a reload, **Retry recovering
link suggestions** checks the same task when its receipt is available.
Recovered suggestions describe the earlier snapshot. Inspect the current
page and review each destination before opening it.
[Link suggestion recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-link-suggestions-for-the-reviewed-page)

In **Navigation and overlays**, use **Retry control advice status** when
an incomplete reply leaves the existing check pending. Resume the same
review after a reload and reopen the panel to collect it. The app only
shows control suggestions for the current review. The status receipt
identifies the original review even when you resume the panel. A lost
start reply is recovered under the preallocated task ID, not by
starting another ranking.
[Control advice recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-control-advice-without-a-second-ranking)

If **Inspect control visually** stops loading, choose **Retry control
visual status** on the same control. The panel checks the original review, ranking, control index and crop
before displaying the observation. Use the live page to
confirm the control's purpose.
[Focused control recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-focused-control-check)

Use **Retry selected value status** on the same combobox if its check
stops loading. The review checks that the result belongs to that field
and that the displayed selection still matches.
[Selected-value review recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#verifying-the-selected-value-on-the-exact-field)

Under **Inspect custom comboboxes**, choose **Retry option check status**
when an option review is interrupted. The option must have current,
saved evidence before **Select reviewed option** is available again.
[Rendered option review recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-rendered-option-review)

After confirming a selection, use **Retry selection status** if its
result stops loading. The app checks the earlier action for that
field and option.
[Confirmed selection recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-confirmed-choice-selection)

Use **Retry choice check status** or **Retry choice action status**
on the same field when a reply is interrupted. For a scroll, use
the original direction. The app checks the original reviewed action
without repeating it; if the result cannot be recovered, inspect the
live form and review new evidence before interacting again.
[Choice opening and scrolling recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-opening-and-scrolling)

If a radio visual check is interrupted, use **Check question with local
vision** or **Check option with local vision** again on the same group.
Review and change radio selections in the visible browser.
[Radio visual recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-radio-question-or-option-check)

If a visual check, suggestion or reviewed choice action is still running
when the panel returns control, use its retry button to retrieve the
original result. Focused and choice visual checks recover the original
capture rather than taking another screenshot after a lost start reply.
Whole-form visual review reserves the original capture before sending
its request. If the start reply is lost, use **Recover the original
visual result**. The app checks the original segment or field, returns
control during a long wait, and marks unknown capture coverage.
Recovered observations are historical; inspect the live form again.
[Long-running visual recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#returning-control-during-a-long-visual-review)

If option advice is interrupted, use **Suggest a visible option** for a
dropdown or **Suggest an option with local AI** for a radio group. The app
checks the matching request for the same field and answer. A lost direct
exact-label result can also be recovered without starting a model. If you
edit the answer, check the suggestion again before using it.
[Choice advice recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-advice-for-the-exact-answer)

If the reply to a CV, cover-letter or template redraft start is interrupted,
the app checks the exact request for that role. A retained request can also
be reopened when you reload the workspace.

If the generated draft could not be saved, choose **Retry saving generated
draft** in the review area. The app retries saving the generated version.
You can keep editing the text you want to export. Reloading the same tab
can reopen the generated version while the app still has its result.

After reviewing a draft, choose **Save reviewed CV as PDF** or **Save reviewed
Cover letter as PDF**. If its local response is interrupted, **Retry saving PDF**
follows the same reviewed draft. When you reload the same workspace tab, the
recovered export appears under **Applications**, below the active draft editor.
If the PDF is saved and its application record is incomplete, choose **Retry
saving application record** in the export result. This uses the saved PDF.
Saved PDFs stay available in **Documents** when you reopen the app. Check
the PDF layout before attaching it.
[Reviewed PDF workflow](docs/architecture/SOURCE_AUDIT_2026-11-21.md#reopening-a-reviewed-pdf-after-an-app-restart)

If a template suggestion is interrupted, use **Resume replacement
suggestion** or **Resume template advice** in the original document and job.
An interrupted batch retains its earlier reviewed suggestions; after reload,
a pending passage can be recovered without starting the rest of the batch.

If **Convert to PDF** is interrupted, choose **Resume pending PDF
conversion** in Documents. The saved result can be recovered by the
original request even after reopening the local workspace. If the
tab no longer has that request, check Documents for any saved PDF
before starting another conversion. Review the source comparison and
every page of the new PDF.
[Conversion recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf)

If text extraction or PDF preview is interrupted, retry the original
document and extraction mode or page. The app checks the original
read when it is still available; if it expired, open that source
again. Compare extracted text with the page image, especially for
scanned documents or complex layouts.
[CPU document read recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-original-text-extraction-and-pdf-preview)

If PDF transcription is interrupted, reopen the original PDF page,
choose the same **Transcription area**, and use **Transcribe selected
area locally** again. Review the image and unverified text before
transferring any selected text to the qualification editor.
[PDF transcription recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-pdf-transcription-to-the-original-page-and-region)

If visual PDF review is interrupted, reopen the original document and
job, then choose **Resume visual review**. A finished or partial report
remains advisory; inspect the archived PDF and page observations.
If the original task is no longer available, check that job’s saved
application records before starting another review.
[Visual PDF review recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-visual-document-review-to-the-original-archived-attempt)

If saving a reviewed template edit is interrupted, retry the original
reviewed queue or open **Documents** and choose **Resume pending
template edit**. The app checks the original edit rather than replacing
a newer editor selection. If the original task is unavailable, inspect
the library before starting a new edit.
[Reviewed template edit recovery](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-reviewed-template-edit)

When a reviewed template edit saves its files but the job record still
needs to be saved, open **Documents** and choose **Retry saving template
job record**. The app uses the edited files already in the library. You
can reopen the app and retry the latest pending job record in the same
workspace. Documents offers the next pending record after each successful
retry.

To prepare documents for several roles, select up to ten shortlisted jobs
for review in **Jobs**, choose the **Draft type**, then select **Draft
selected with local AI**. The batch works through one document at a time.
It records a skip when a role is archived or its listing is closed or
unverified. Choose **Resume drafting** after an interruption to recover the
saved batch in the same tab.

To assess several roles, select them in Jobs and choose **Assess selected
with local AI**. The batch works through up to 100 roles one at a time. If
the full jobs view reaches its size limit, open **Browse ranked pages** to
select roles and use the same action. [Ranked assessment workflow](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#starting-an-assessment-from-selected-ranked-jobs)

When automatic assessment is enabled in Settings, **Start estimates for
ranked jobs** checks active roles within your saved search criteria. The
queue reuses current estimates and works through missing or stale ones one
at a time. **Stop after the current estimate** lets the active task finish.
Start again after reopening the ranked view if you want to continue.
[Automatic ranked estimates](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#running-automatic-estimates-from-ranked-pages)

After **Inspect and add** or **Inspect selected listings** saves a role,
choose **Open saved job** in the inspection results to review that record.
The action also works in the ranked view when the full jobs view reaches
its size limit.
[Inspection results](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-the-job-named-by-an-inspection-result)

Smart Jobseeker supports local draft preparation. A website can transmit data
or submit a form in response to ordinary interactions, including a button
that appears unrelated to submission. Keep real application pages read-only
when an application must remain unsent. The optional fixed Gmail self-test
is documented separately. [Current limitations](KNOWN_LIMITATIONS.md)

## Release status and development

Smart Jobseeker is in development. In a [matched Muse practice run](docs/g1/MUSE_COMBINED_PANEL_2026-12-27.md#matched-default-comparison)
the default settings reached final review on 12 of 13 eligible forms.
An experimental change recovered the last form. Both settings correctly
paused on seven more. These cases were used during development.
Independent evaluation, verified discovery, complete document packets, installed
setup and delivery qualification remain open. No application was sent.

The 6 December 2026 CPU qualification passed ordinary hosted Windows CI,
coverage and a fresh standard-user installation on source `8f7f8071`.
Those results cover the recorded package and fictional workflows.
[Exact CPU qualification](docs/g6/WORKSPACE_SNAPSHOT_2026-12-02.md#final-exact-source-standard-user-cpu-qualification)

[Readiness review](docs/RELEASE_READINESS_REVIEW_2026-12-27.md) · [Implementation plan](docs/STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md) · [Active queue](docs/ACTIVE_DEVELOPMENT_PLAN.json) · [Historical qualification](docs/g6/RELEASE_READINESS.md)

## Workspace layout

| Area | Source |
| --- | --- |
| Local browser interface and Windows tray | `apps/web_app` |
| Saved workspace operations | `crates/waypoint_workspace`, `crates/waypoint_store`, `crates/waypoint_seal` |
| Discovery, ranking and evidence | `crates/waypoint_connectors`, `crates/waypoint_search`, `crates/waypoint_research` |
| Application records and document preparation | `crates/waypoint_applications`, `crates/waypoint_materials`, `crates/waypoint_lifecycle` |
| Browser and inference adapters | `crates/waypoint_browser`, `crates/waypoint_inference`, `crates/waypoint_net` |
| Domain and policy rules | `crates/waypoint_domain`, `crates/waypoint_policy` |
| Earlier job-scoring library | `crates/smart_job_core` |

Start development with the contributor guide and the current architecture.
The design handoff contains the competitive analysis, interface specifications,
schemas and fixtures. [Contributor guide](AGENTS.md) · [Current architecture](docs/architecture/CURRENT_ARCHITECTURE_2026-11-21.md) · [Interface contract](docs/design/2026-11-smart-jobseeker/README.md) · [Design handoff](docs/waypoint-handoff/README.md)

## License

MIT. The dependency policy is recorded in `deny.toml`. The research handoff
has its own attribution and reuse terms. [License](LICENSE) · [Handoff attribution](docs/waypoint-handoff/README.md)
