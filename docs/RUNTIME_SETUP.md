# Windows runtime setup

On 6 December 2026, hosted Windows qualified the CPU bundle on a fresh
standard account at source `8f7f8071`. The exercise verified installation,
the Start Menu shortcut, bundled browser and PDF tools, LibreOffice conversion,
repair, interrupted replacement recovery, workspace restore and uninstall.
Earlier exact-source runs separately qualified cross-version package upgrade
and offline PDF setup; the latest fresh installation did not repeat them.
Testing actual display scaling, keyboard, Narrator and tray interaction on
the intended PC remains open. No release has been created.
[Fresh CPU qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#final-exact-source-standard-user-cpu-qualification) · [Upgrade receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884226) · [Offline PDF receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47588584673) · [Current release plan](RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

## Back up and restore a closed workspace

The repository includes a local backup tool for Python 3.13 or newer. Exit Smart
Jobseeker, including its tray process, and close other editors of workspace files.
Choose an existing private destination folder outside the workspace. The tool
takes the app's workspace lock, copies the directory tree, hashes each file and
checks the copied and original bytes before writing the manifest. Each command
prints a JSON result. Save the manifest SHA-256 separately from the copy.

```powershell
$workspace = Join-Path $env:APPDATA 'smart-job-seeker'  # or the folder shown in Settings
$destination = Read-Host 'Existing private backup folder'
$copy = py -3.13 -B tools/workspace_backup.py create --workspace $workspace --parent $destination | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Workspace backup failed' }
py -3.13 -B tools/workspace_backup.py verify --backup $copy.backup --manifest-sha256 $copy.manifest_sha256
if ($LASTEXITCODE -ne 0) { throw 'Workspace backup verification failed' }
$restoreParent = Read-Host 'Existing private folder for a new restored workspace'
$restored = py -3.13 -B tools/workspace_backup.py restore --backup $copy.backup --parent $restoreParent --manifest-sha256 $copy.manifest_sha256 | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw 'Workspace restore failed' }
$restored.workspace
```

Open the returned workspace folder from Settings on the original Windows account.
Review one saved role, candidate fact, document and application attempt. Restore
creates a fresh folder on every invocation. It preserves empty directories,
archived evidence, the database and any adjacent DPAPI key. A remaining SQLite
WAL, shared-memory or rollback file requires a clean reopen and close of the
source. Keep those files with the original database throughout recovery.
The default input limit is 8 GiB per verification pass. Use `--max-bytes` for
a larger workspace. Each pass accepts up to 65,536 files and directories
combined, with a separate 8 MiB limit for the recorded manifest. Allow space
at the destination for the complete tree and its manifest.

For a portable list of roles, use **Settings → Storage → Download saved jobs
(JSON)**. It exports the saved job ID, title, employer, location, listing address,
source, application stage, archive flag and requisition ID in versioned JSON.
Use the closed-workspace procedure above to preserve application documents,
candidate facts, original drafts and review records.
[Tracker evidence and limits](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#measuring-the-shape-of-a-portable-job-tracker--3-december-2026)

The backup includes private evidence and any legacy plaintext database inside
the workspace. Store it in a location with appropriate Windows access controls.
External models, converters, browser binaries, user-selected original files
outside the workspace, the global workspace pointer and Windows account keys
have separate lifecycles. DPAPI normally needs the same user credentials and
computer to unwrap the copied workspace key. The app can verify the retained
unsent email and open the stored PDFs after restoration. [SQLite WAL files](https://www.sqlite.org/wal.html#the_wal_file) · [Microsoft DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)

If the app closed during a large archive rebuild, open the role's application
history and choose **Rebuild saved order** to continue the saved checkpoint.
The previous order remains available while the new order is prepared.
[Large archive restore evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#restoring-a-paused-large-archive-rebuild)

For a development migration check, pass `--previous-executable` to
`tools/qualify_workspace_backup.py`. The earlier binary creates the fictional
workspace and the current binary opens the restored copy. The receipt binds
both executables and independently checks the profile, tracker, PDFs and
unsent draft. The optional `previous_workspace` CI input runs this on Windows
with the earlier schema's executable. `previous_install_upgrade` also
installs and upgrades compiled packages under a disposable standard account.
Enable `installed_workspace` in the same dispatch to upgrade between two
packages with bundled Chromium, LibreOffice and PDF tools. The receipt binds
the previous browser and converter to the retained installation and checks
document operations with the upgraded package.
[Migration evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-previous-version-workspace)

## Runtime lifetime

A supervisor can start the app with `--headless` and an inherited stdin pipe.
Keep the writer open while the workspace runs. Closing it requests the same
shutdown as tray **Exit**. The flag suppresses the browser, tray and startup
dialogs. The opening and ready URLs are written to stdout.
[Windows shutdown qualification](g1/GRACEFUL_WORKSPACE_EXIT_2026-11-23.md)

## Strata workspace profile

Smart Jobseeker uses **Muse Glimmer 1.5 30B** on the qualified Windows HIP
system. Earlier Qwen measurements and saved model choices remain intact.
The app stops if the registered Muse installation is missing or incompatible.

The [29 December check](g6/DOCUMENT_PREPARATION_2026-12-29.md#updated-windows-runtime)
used Strata Desktop 0.2.45 with Control and Windows HIP Glimmer 0.1.97.
The [embedded build list](../apps/web_app/data/muse-builds.json) also
retains the earlier Control 0.1.96 and Glimmer 0.1.94 pair. The app
matches Control by file digest before launching its client. It checks
the corresponding engine inventory and reports the verified pair in
each receipt. A new combination needs independent artifact verification
and text, image and application checks. Keep benchmark inputs and results
separate across versions.

The app reads `strata-glimmer-gsq-rco-iq3_xxs.json` in
`%LOCALAPPDATA%\Strata\install`. For a relocated installation, set
`SJS_STRATA_INSTALL` to the registration directory before launch. Clear
earlier Lite path overrides. The bundled Python, engine, weights, DFlash
drafter, tokenizer, template and CPU projector are checked locally.

Use a single Strata instance per computer. For multiple projects, start the
named Muse profile through Strata Control before using the workspace.
The saved offline profile must use the registered loopback port, one serving
slot, `max_queue=2` and a 262,144-token maximum (256K). The workspace checks the
listener, user, executable, launch arguments and live service identity.
It checks server admission before each turn and reports a busy server at
three total reservations. Strata handles competing arrivals. A shared
server remains available when the workspace closes. The tested profile
unloads idle weights after 900 seconds and can reload on demand.

Set the maximum in Strata's saved model settings. The installed Glimmer
engine uses `--ctx 262144`. The independent Qwen4 Compact registration
uses `--max-context 262144`. Validate the effective launch plan and
verify the loaded model's reported capacity. A profile name or a chat
output limit does not establish capacity. Keep existing identifiers when
other clients use them. Strata Desktop stores its registrations per Windows
account. Clients using the same service share its live settings. A separate
account or another registration can have different settings. See the
[profile and runtime checks](g1/STRATA_CONTEXT_2026-12-29.md).

Count all clients, including other projects, using the live
`work.admission_reserved` value from `/v1/telemetry`. The workspace sends
one generation at a time. Two reservations leave room for one more.
Three leave none. Strata makes the final admission decision because
another client may arrive between the check and the request. A full
queue is a reason to defer work. It never authorizes a second server,
a different port, an unload or another queue. Only clients connected
to that same server share its queue.

When Strata has unloaded idle weights the registered controller reloads
them on demand. A stopped controller needs the named Muse profile started
in Strata. The workspace reports the missing listener without opening a
second port. The client and its private pipes exit after inference. The
registered controller stays available to other projects.

The qualified Muse profile uses xhigh reasoning, Q8_0 KV, elastic allocation
from 4,096 positions, DFlash Q4_K with a draft width of 15 and the CPU
image encoder. Strata supplies temperature 1, top-p 0.95 and top-k 64.
The client sends messages and a structured response format. Strata sets the
reasoning level, sampler and output allowance. The app compares the live
`/props` and `/settings` defaults, tokenizes a short example with both the
default and the independently rendered saved template, and checks the
running executable, assets and arguments. A mismatch needs correction in
Strata before retrying. No application preference changes the model plan.

Physical RAM usage must stay at or below 90% of the total Windows reports.
The host guard samples available bytes and rounds the 10% reserve up.
Cold admission budgets the model separately. An already-loaded shared
model only needs client headroom. Installed sessions normally use a
22 GiB process Job cap. For workspace text, if less than 22 GiB remains
after the physical reserve, the client uses the existing 16 GiB tier.
Cold admission still requires that tier plus the reserve and free system
commit of at least the larger of 24 GiB or the tier plus 8 GiB. The Job
covers owned processes. A shared server is outside it. While supervising
inference, the Python worker checks physical and commit headroom every
100 ms. The host can lose more available physical memory than the process
commit limit without reaching 90% usage. The supervisor uses the current
available bytes and total physical memory for this decision. See the
[measured cold load](g6/LISTING_REQUIREMENTS_2026-12-29.md#host-limits).
A sampled check cannot prevent instantaneous spikes or govern other programs.

After validating the registration and interpreter, the client checks
capacity before reading the large model files. On a shared listener it
reads telemetry and status without reserving any space. A full queue,
insufficient cold-load memory or a competing engine during reload ends the
attempt early. The worker still verifies the complete file set, checks
that listener ownership stayed the same and checks current capacity
again before generation. Only Strata can admit a request. A successful
early check cannot guarantee a place in the queue.

The context setting is a token maximum. The workspace sends one complete
UTF-8 request at a time, up to 4 MiB including the JSON envelope and newline.
Control returns all rendered token IDs. Only the tokenizer response gets
space for the full ID list. The worker checks the actual token count and
image expansion. Verified Control builds reserve eight positions beyond
the expanded prompt and answer. The response must end naturally inside
that window and pass the schema checks. It rejects oversized or
incomplete requests without trimming text. A transport test at this limit
does not qualify end-to-end inference at the maximum context.

Settings reads the active engine before showing file management. With
Strata active, use **Check text and vision** to verify the configured
model. The check uses fictional data. A shared server stays available
when the client disconnects, including after this check.
**Set up tools** handles the private browser and document converter.
It does not download another inference engine or model. Existing model
file preferences and past receipts stay in storage. Stale pages cannot
reset them or start a competing model installation.

The browser and model checks use the same physical RAM ceiling. The
capture worker needs at least 2 GiB beyond the reserve at launch. Tool
setup requires at least 3 GiB available and the same percentage reserve.
A cold model load has its own physical and commit checks. An isolated
replay with no editable fields can stop for review before any inference.
Only a matching frozen development case can count that result as a
correct manual stop. It contributes no model completions.

Check the compiled Settings workflow with
`python tools/qualify_search_model.py --installed --case workspace`.
Use `--case workspace-unconfigured` for the missing-profile control and
`--case backend` for a fictional search plan. The
[qualification report](g1/STRATA_QUEUE_2026-12-26.md) distinguishes observed
results from the remaining work.

> **Historical reference below.** The earlier Lite, Qwen and native GGUF
> instructions record previous workflows. Do not apply their model choices,
> path overrides, queue or memory settings to the current project. For current
> Strata checks use the installed profile above. PDF and browser setup are
> independent of the model.

### Replaying the earlier Lite measurements

These examples describe historical checkouts. The current Windows client
requires the saved Muse registration and rejects Lite paths. Keep them
unset. In the archived setup, the engine was the directory containing
`engine-component.json`. The vision directory contains the projector itself.
You can use the pack directory for both if the projector is already there.

```powershell
$env:SJS_STRATA_ENGINE = (Resolve-Path -LiteralPath $engine -ErrorAction Stop).Path
$env:SJS_STRATA_PACK = (Resolve-Path -LiteralPath $pack -ErrorAction Stop).Path
$env:SJS_STRATA_VISION_DIR = (Resolve-Path -LiteralPath $vision -ErrorAction Stop).Path
$env:SJS_STRATA_PYTHON = (Resolve-Path -LiteralPath $python -ErrorAction Stop).Path
$env:SJS_STRATA_PROFILE = '1'
./target/debug/waypoint_web.exe --headless
```

In **Settings → Local model**, choose **Test the model**. A successful check
requires exact text and image answers from one worker and confirmed
shutdown. This check is specific to the session. It does not certify the
saved model or a complete application. A saved selection conflicts with
the workspace override. Use a fresh shell without the override to return
to that selection. Never clear a saved choice to run a test.

The profile covers search, matching, advisory tasks, page and form checks,
saved form rehearsal, answers, drafting, template work and PDF review.
Each workflow keeps its own validation rules. Image-capable workflows load
the pinned projector. Text-only jobs do not need it. A failure cannot start
a second engine. The individual switches below remain available to isolate
one workflow for comparison. Entry order and detail zoom remain independent
experiments. Neither the profile nor the check grants delivery permission.

See the [routing and qualification record](g1/STRATA_WORKSPACE_2026-12-26.md)
before interpreting a result. The installer does not provision this profile.

For isolated checks of a current Windows build, run these from the
repository root. The first command checks missing-path behavior without
starting a model. Run the others separately with the GPU available.
The second compares the image digest with the source fixture. The third
uploads a fictional bilingual document to the local workspace, checks the
excerpts against the source and reopens the original task.

```powershell
py -3.13 -B tools/qualify_search_model.py --case workspace-unconfigured
py -3.13 -B tools/qualify_search_model.py --case workspace --engine $engine --pack $pack --vision $vision --python $python
py -3.13 -B tools/qualify_search_model.py --case workspace-document --engine $engine --pack $pack --python $python
```

## Strata search planning

For the active configuration see [Muse Glimmer](#strata-workspace-profile).
The following sections document earlier comparison runs.

The development profile runs Qwen4-35B-A3B Unbound Compact locally for **search
phrases**, **job-fit assessments**, **contact mapping** and **form screenshot review** on Windows
x64 with one RX 9070 XT.
It has no network listener. The
worker reads a selected engine and pack in place. Do not copy model files into
the repository. No other project, model service or background task is required.

1. Select the unpacked Strata Windows HIP Lite 0.1.83 directory containing
   `engine-component.json` and `strata-q4-lite.exe`. Select the [pinned model
   pack](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata/tree/f8dbaf25e718a8d18cd386de8bc4e103eba79b3e)
   directory with `Qwen4-35B-A3B-Unbound-Compact.strata`,
   `Qwen4-35B-A3B-PLE-Q4.gguf` and `tokenizer/tokenizer.json`. The app verifies
   both inventories before loading. Use local absolute paths without junctions.
2. From the repository root, build and run a fictional test. In the example,
   `$engine` and `$pack` are the two directories above. Pass `--python` with
   a trusted interpreter containing tokenizers 0.23.3 to work offline. If omitted,
   the tool uses 64-bit CPython 3.13 with pip and venv to install the locked
   wheels in a private environment under `target` on first use. The tool prints
   a private result directory. Check its grade before proceeding.

   ```powershell
   ./apps/web_app/scripts/build-windows.ps1
   py -3.13 -B tools/qualify_search_model.py --engine $engine --pack $pack --case backend
   ```

3. Set `$result` to that printed directory. In a dedicated PowerShell session,
   use the tested configuration for the next app launch.

   ```powershell
   $tested = Get-Content -Raw (Join-Path $result 'inputs.private.json') | ConvertFrom-Json
   $env:SJS_STRATA_ENGINE = $tested.engine
   $env:SJS_STRATA_PACK = $tested.pack
   $env:SJS_STRATA_PYTHON = $tested.python
   $env:SJS_STRATA_SEARCH = '1'
   ```

   Only apps launched from that session inherit the override. Close the app and
   use a fresh shell to return to the saved selection. No settings are rewritten.
   The installed app does not yet provision this profile. Keep the environment
   available while using it. Cleaning `target` removes the automatic environment.

The previous pinned Lite 0.1.79 engine remains selectable. The worker verifies
the manifest and executable as a pair and checks the context reported at startup.
The profile allocates a 65,536-token context with up to 4,096 generated text tokens,
including reasoning. It checks for 24 GiB free physical RAM and commit capacity
at startup. It monitors an 8 GiB host and 1 GiB dedicated GPU reserve.
If available system commit falls below 24 GiB, a drop of more than 16 GiB
from startup also stops the worker. Windows counts other workloads in this
measurement. Physical RAM and process memory checks apply independently. Model
loading, cancellation and exit share a ten-minute worker deadline. A failed
check stops planning and leaves manual search available. This text path has no
vision or tool qualification. Search execution still requires review.
[Measurements and limitations](g1/STRATA_SEARCH_2026-12-15.md)

The [isolated rendered form runner](g1/STRATA_REPEATED_CONTACTS_2026-12-15.md)
can use a smaller Windows Job for testing. It still requires 24 GiB
of available system commit capacity and 8 GiB of host reserve. Its
worker reports available RAM and commit separately at startup and
at their sampled minima. The opt-in Strata rehearsal selects its limit independently as described below.

| Available physical RAM at launch | Outer Job cap | Worker cap |
| --- | ---: | ---: |
| Below 20 GiB | Refuse launch | No worker |
| 20 to below 21 GiB | 12 GiB | 10 GiB |
| 21 to below 22 GiB | 13 GiB | 10 GiB |
| 22 to below 23 GiB | 14 GiB | 12 GiB |
| 23 to below 24 GiB | 15 GiB | 12 GiB |
| 24 to below 28 GiB | 16 GiB | 12 GiB |
| 28 GiB or more | 20 GiB | 16 GiB |

The worker runs inside the outer Job, which also covers compilation,
the application and isolated browsers. The worker checks headroom
again at launch. Host activity can still stop a run. Memory limits do
not change context length, reasoning effort or quantization.

### Job-fit assessments

Use the same engine, pack and tokenizer as above. Run the independent fit
fixture before enabling this second override. The extra lifecycle check
adds one fictional qualification and scores the job again.

```powershell
py -3.13 -B tools/qualify_search_model.py --engine $engine --pack $pack --case fit --lifecycle
```

In the configured shell, set `$env:SJS_STRATA_FIT = '1'` for local fit
assessments. Each switch is independent. The fit worker keeps one process
for all calls in an assessment under a shared 24-minute deadline. Each
call receives its own prompt. Only the reviewed facts and cited listing
passages accepted by the existing rubric can affect the score. The model
does not choose the percentage. A result becomes stale when the evidence
changes. [Fit evaluation](g1/STRATA_FIT_2026-12-15.md)

### Strata contact mapping

In the configured shell, set `$env:SJS_STRATA_MAPPING = '1'` to use Qwen4
for contact suggestions during form inspection. This is separate from
the screenshot switch. The model chooses among supplied profile keys,
review categories and unresolved decisions. The app checks returned
selectors and decisions and resolves the keys locally. The existing
manual review and sensitive-field rules still apply. The model has no
browser commands. One worker serves the mapping batches under a shared
15-minute deadline. An interrupted worker cannot return an accepted plan.

### Strata career history

After [configuring the local pack](#strata-search-planning), set
`$env:SJS_STRATA_HISTORY = '1'` in the shell that starts Smart Jobseeker.
In a form review, open **Suggest answers from career history**. You can
check the whole form, ask for a single section or choose a saved record.
Only entries you have reviewed can supply answers.

One worker handles a request, including the independent answer check
for whole-form suggestions. It uses the same pack and memory controls as
the other Strata tasks, with a ten-minute deadline. Stopping an active
generation discards its output. The app checks the form again when you
retrieve suggestions. After a reload, inspect the page again. Suggestions
require a separate decision before any field entry. This setting leaves
the saved model selection and screenshot configuration unchanged.

### Strata screenshot review

Vision requests use the same 65,536-token context. Before generation the
worker reserves room for the image to expand from one placeholder to as
many as 1,024 tokens. It permits up to 8,192 generated tokens, including
reasoning, within the remaining context. It rejects a prompt that would
leave fewer than 4,096 tokens. Text requests retain the 4,096-token limit.
Neither path accepts a partial generation. A missing terminal token, a
non-stop finish and mismatched token counts each stop the review.

The [runtime audit](g1/QWEN_RUNTIME_2026-12-18.md) checks the xhigh
template, token counts, sampling and image limits. Runtime receipts
include the decoding parameters and total reasoning token count.
Vision frames also report individual counts. Standalone screenshot review
retains greedy decoding. The [offline comparison](LOCAL_VISION_QUALIFICATION.md#cross-origin-frame-classification-and-recorded-entry)
allows seeded sampling in a qualification build.

Start with the configured PowerShell session above. The additional
`Qwen4-35B-A3B-Vision.strata` file is 893,190,144 bytes. Setup verifies the
selected folder first. You can point `--pack` at a different directory
containing the projector without moving the other files. If the file is absent,
`--download` resumes a pinned download into a separate cache under `target`.
Omit that flag for offline use. A failed verification preserves the original
file and stops setup.

```powershell
$vision = py -3.13 -B tools/prepare_strata_vision.py --pack $env:SJS_STRATA_PACK --download
if ($LASTEXITCODE -ne 0) { throw 'Vision setup failed' }
$env:SJS_STRATA_VISION_DIR = $vision
$env:SJS_STRATA_VISION = '1'
./apps/web_app/scripts/build-windows.ps1 -Test -Ignored -TestFilter source_vision_qualification::strata_ -NoCapture
```

The tests use fictional screenshots from the repository. They run sequentially
without opening a browser. Let them finish before launching the app. Each
review uses the HIP language model and a CPU vision encoder. The review fails
if the engine does not confirm the image, the review session ends or the
worker cannot verify a complete response. A matching transcription still
requires independent live readback and screenshot freshness checks. Set this
override only for development. It covers interactive screenshot review.
Document layout retains its existing runtime.
[Measured scope](g1/STRATA_VISION_2026-12-15.md)

### Experimental Strata rehearsal

With the same verified pack and vision directory, set
`$env:SJS_STRATA_REHEARSAL = '1'` in the launching shell to try a saved
offline form. Leave it unset for normal operation. This option is separate
from the interactive review override. A custom native selection conflicts
with it. It does not change saved preferences or authorize delivery.

The experimental rehearsal starts with greedy decoding. If an image
request exhausts its output while still reasoning, the worker may read
the same held image again. It requires a complete native length receipt,
valid timings, no terminal or closing reasoning token and an exact periodic
suffix covering more than half the budget and at least three full cycles.
These are experimental criteria. The second read uses the unchanged
prompt and the seeded thinking sampler (137). It cannot repeat a browser
action. Normal review requirements still apply to the fresh answer.
There is no further retry for that request. Explicitly seeded trials,
text requests and standalone vision checks do not use this recovery.

For recovered reads, `sampling` describes the starting profile and
`recoveries` records discarded generation counts, timings, image and
prompt hashes, and the replacement sampler. The corresponding frame
contains the same record. The ordinary totals cover finished generations.
Include discarded work when comparing costs. Count recovered journeys
separately from first-read successes.

Before launching the rehearsal worker, the app samples available physical
memory. It assigns a 16 GiB Job at 25 GiB free or more, 12 GiB at 21 to
under 25 GiB and 10 GiB below that. The worker checks again before loading
weights and needs its budget plus 8 GiB of physical RAM and at least 24 GiB
of available system commit capacity. Below 18 GiB of free RAM no model
loads. This leaves idle rehearsals able to return a manual review outcome.
The model, context, reasoning effort and visual checks stay the same.

For browser rehearsals, the worker requests a GPU placement reserve of
the initial dedicated usage rounded up to MiB plus 3,072 MiB. Other
Strata tasks keep the 2,304 MiB margin. The app checks the reported
request at session close. This influences the split between device and
host memory without guaranteeing free space. During inference the app
still stops below 1 GiB of free dedicated memory. A busy desktop or a
second inference process can trigger this stop. See the [paired
replay results](g1/QWEN_RUNTIME_2026-12-18.md#rechecking-the-enclosing-document).

For a compiled cancellation check, configure the four Strata paths above
and run the following in a Windows development shell. The package supplies
the bundled Python and isolated browser. The test builds the app from this
checkout and uses its loopback API with a fictional saved form. It starts
no separate UI browser.

```powershell
py -3.13 -B tools/qualify_preparation_ui.py --strata-cancel --package $extractedApp
```

To exercise the rendered controls, supply Node and Playwright Core as
well. Use the versions in [isolated workspace replay](LOCAL_VISION_QUALIFICATION.md#replay-a-stopped-review-in-the-compiled-workspace).
The UI browser uses a separate Windows AppContainer, admission lock and
recovery directory. Each browser retains zero network capabilities.
The controller forwards a restricted set of workspace reads and one
preparation and stop pair to the compiled app. After restart it permits
reads only. This check uses fictional data and never authorizes delivery.

```powershell
py -3.13 -B tools/qualify_preparation_ui.py --strata-cancel --package $extractedApp --node (Get-Command node.exe).Source --playwright $playwrightCore
```

The rendered check sets `WAYPOINT_OBSERVE_RECOVERY=1` for the headless
debug workspace. Each clean shutdown prints a single JSON count summary.
Only process totals are collected. The verifier expects one start, one
worker admission and one cancellation in the first workspace and zero
activity at the observed boundaries in the second. It rejects missing,
extra or non-integer counters. The report covers the workspace process.
Child model calls during the original rehearsal belong to the separate
capture process. This diagnostic is absent from release builds.

The Windows rehearsal borrows one private worker for structured text and
PNG requests. Each turn has its own prompt, response and sequence number.
Only image turns pass a screenshot and consume image tokens. The worker
shares the rehearsal deadline and stores temporary frames inside the
attempt's owned model directory. Errors stop the session. Do not retry
automatically with another model. The compiled panel still requires its
original runtime evidence and cannot qualify this profile.

Before sending the worker its configuration, the rehearsal records its
PID, creation time and capture parent in the attempt's `model-session.json`.
The initial `starting` state identifies the worker even if no weights load.
A clean drain and scratch removal allow `runtime_closed`. After a crash,
workspace recovery checks the original process identities before cleanup.
Read the interrupted attempt's saved answers separately from final results.

For development, `tools/form_corpus.py` can grade a schema 5 or 6
saved journey from Lite 0.1.83 via `evaluate_saved_preview`. Use the
checkout that built the worker and the private evidence directory.
The grader checks the worker fingerprint, model assets, generation
counts, reasoning and image budgets, retained screenshots and native
answers. Results carry `development_only: true`. Standalone field
reports and release panel admission remain separate.

For an isolated Windows browser run, set the absolute paths
`SJS_STRATA_ENGINE`, `SJS_STRATA_PACK`, `SJS_STRATA_PYTHON` and
`SJS_STRATA_VISION_DIR` as above. Select a fictional archive with a
verified headless engine inventory and frozen inputs under `target`.
The launcher sets the rehearsal override in the child and provides
private application settings. It preserves at least 8 GiB of host RAM.
Use a job allocation that accommodates the worker, browser and harness.

```powershell
py -3.13 -B tools/qualify_private_rehearsal.py --strata --fixture $fixture --corpus $truth --case-id $caseId --candidate-snapshot $snapshot
```

Omit `--candidate-snapshot` for schema 5. Keep the candidate's exact
serialized bytes frozen for schema 6. Keep the journey oracle out of
the fixture. A successful process exit alone does not establish a
successful application. Read the independent evaluation in the private
result. An outcome gate failure returns a nonzero launcher status.

Schema 6 accepts checked employment history or a frozen contact-only
profile. For contacts, use a fictional HTTPS entry on a `.invalid` host
and a candidate snapshot with schema 5 and no documents. Omit
`checked_history` and `include_fictional_contacts`. The launcher verifies
the original contact and corpus digests and derives the expected native
snapshot for this job before starting the browser. The private grading
copy changes only the candidate snapshot digest. The Rust application
must produce the same bytes from the selected contacts. The original
inputs remain unchanged.

Strata loads model assets on the first rehearsal request. When a
browser stops before any inference, a successful idle session carries
`mode: unused` and no model identity or verification credit. A setup
error retains its original reason. If a browser bundle fails inventory
validation, select an exact verified directory with `--browser-bundle`.
Unlisted files such as browser logs also invalidate the directory.

To exercise the adapter without a browser or candidate files, use a
configured Windows development shell with the rehearsal option enabled.

```powershell
./apps/web_app/scripts/build-windows.ps1 -Test -Ignored -NoCapture -TestFilter strata_rehearsal_alternates
```

## Native model installation

This section records the earlier GGUF installation flow for existing
workspaces. These stored selections cannot replace the active
[shared Muse profile](#strata-workspace-profile) on Windows.

In Settings, select **Qwen3.8 27B · llama.cpp** to download the model and
vision projector. Select **Copy local Qwen files** to reuse the reviewed
bytes from disk. Enter the full paths to the weights and vision projector,
then choose **Install selected model**. The files can be in separate folders
and may have different names from those in the catalogue.
[Reviewed file sizes and hashes](../apps/web_app/native-model.json)

Both options check the size and SHA-256 of both files before activating them
together in the private app cache. Allow for the remaining bytes plus 2 GiB
of free disk space. **Pause setup** retains partial files. Repeat setup to
resume, including after restarting the app. The copy preserves the source
files and the saved model selection.
[Native model installation evidence](g1/LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)
[Runtime cutover and file reuse](g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md)

**Check native model** verifies the selected pair and starts the pinned Vulkan
server inside an app-owned Windows Job. It checks the actual context, a
structured answer and visual readback. **Stop check** cancels the running check.
The status line shows the last successful check for the current selection,
with its date, effective context and reasoning setting. The app records success
after the process and listener close. The result survives reopening the
workspace. A new check also records the lowest sampled free host RAM and
the Windows process Job's peak committed bytes when available. On supported
Windows hosts, it shows the model process's sampled dedicated and shared GPU
memory after the text and vision checks. The selected Vulkan device comes
from the native device listing, and Windows memory counters are a separate
observation. The saved check includes the native bundle and launch argument
fingerprints. The process sample and host RAM measurements describe that
finished check. A new selection requires its own check. The status query is
read-only. [Settings qualification](g1/NATIVE_SETTINGS_CHECK_2026-11-23.md)
[Fresh setup and memory evidence](g1/FRESH_NATIVE_SETUP_AND_MEMORY_2026-11-23.md)
[Process GPU memory evidence](g1/NATIVE_GPU_PROCESS_MEMORY_2026-11-23.md)
[Current native GPU and throughput evidence](g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md)

Native Qwen uses the verified private copy when present, with read-only access
to reviewed source files available during migration. The reviewed 64K profile
needs at least 23 GiB of free system RAM at startup. The runtime uses a fresh
measurement to set a Windows Job commit limit between 17 and 20 GiB while
keeping a 6 GiB host reserve. Custom model profiles use the existing 26 GiB
startup requirement. Low GPU availability can increase system RAM use and
extend the check. [Memory admission evidence](g1/NATIVE_RAM_ADMISSION_2026-11-23.md)

## Select a local GGUF pair

The Windows qualification commands accept a reviewed model directory on
another drive. On the same volume they hard-link the two files into the
private run directory. Across volumes they check destination space, copy
each file and verify its catalogue SHA-256. A failed transfer removes its
incomplete model revision so the selection can be retried. The shipped
catalogue pair occupies 14,077,539,936 bytes. For a series of rehearsals,
point subsequent runs at the completed managed revision under the first
run's `appdata/smart-job-seeker-control/native-models` on the target volume.

In Settings, open **Use a local GGUF pair**. Enter a name, the full Windows
paths to the local weights and matching vision projector, and the context
size. The available profiles request 65,536 and 32,768 tokens.

**Check and select** fingerprints both files and launches a private native
session. The session must allocate the selected context, produce a valid
structured answer and read a known value from a fictional form. The check uses
the model's verified reasoning controls. After the process and listener close,
collecting the result saves the choice and verification together for the same
settings revision in the encrypted workspace. **Stop check** cancels the check
and keeps the previous choice active.

Keep the selected files available at their saved paths. Each launch verifies
their size and fingerprints. A missing or wrong-size saved file is reported
before the RAM check. **Use reviewed Qwen** selects the pinned pair in the
app's private model cache.
[Native model selection evidence](g1/LLAMA_CPP_NATIVE_SELECTION_2026-11-23.md)

## Existing installations

The workspace keeps its previously saved model choice during an upgrade.
If that choice requires a different model, select its local GGUF pair or
explicitly choose **Use reviewed Qwen**. Install or copy the reviewed pair if
the app's native model cache is empty. The native runtime verifies the selected
model in its own process.

## Default installation

The default Windows x64 package includes its own Python and PDF libraries,
headless Chromium, LibreOffice, llama.cpp, OpenSSL and Microsoft C++ runtime
DLLs. Packaging automatically downloads missing pinned distributions, verifies
them and bundles their notices. It does not depend on finding these applications
on the build host. An explicit `--libreoffice-dir` or `--chromium-dir` can reuse
a distribution chosen by the packager; implicit host discovery does not choose
the default converter or application browser.

`install.ps1` verifies the package inventories before copying and verifies the
installed dependency files again. The default destination is the current user's
Programs folder. It creates no machine-wide package installation, service, PATH
entry or replacement of another application's files. Choose a new directory for
a side-by-side installation. Use `-Repair` with the original package to replace
damaged program files at the existing location.

To upgrade, exit Smart Jobseeker and extract the old and new packages into
separate folders. Run `install.ps1` from the new package with `-InstallDirectory`
pointing to the installed program and `-UpgradeFrom` pointing to the folder
containing the previous package's installer. The installer verifies both the
existing program and the staged update. It retains the previous program files
in the adjacent recovery folder. Your workspace and Start Menu shortcut stay
at their existing paths.

If a replacement is interrupted and the installation path is free, run the
previous package's `install.ps1` with the original `-InstallDirectory` and
`-RestoreFrom` pointing to the recovery folder. Use the reported recovery path
to identify the correct program copy.

To uninstall a per-user copy, exit Smart Jobseeker and run `install.ps1` from
its original package with the installed `-InstallDirectory` and `-Uninstall`.
The installer removes verified program files and the matching Start Menu
shortcut. It keeps the workspace, model data and earlier program recovery
copies. If a removal is interrupted, repeat the same command with the original
package before installing at that path again. The installer reports unrecognized
files, modified content and links while preserving them.

Repair, upgrade and uninstall can also preserve older bytecode caches from the
bundled Python library. The installer moves recognized caches to a separate
folder and prints its location. This keeps the previous program usable by its
original recovery installer.

When upgrading an earlier dual-runtime installation, supply its exact extracted
package with `-UpgradeFrom`. The installer verifies and retains that previous
program tree for recovery. The installed replacement contains llama.cpp. Use
the original installer if you need to restore the retained program.

The package builder and private repair read the pinned LibreOffice MSI as a
database and extract its embedded cabinet into a private x64 distribution.
They use the Windows data APIs without opening an installation session.
Microsoft C++ DLLs are extracted from standard cabinets in the
hash- and publisher-verified Microsoft redistributable, using Windows' cabinet
utility and read-only MSI file tables. The redistributable installer is not run.
Its DLLs sit beside Smart Jobseeker, LibreOffice and llama.cpp. The original
Microsoft runtime license document is included. No system runtime is replaced.
Redistribution remains subject to the included component licenses and Microsoft's
[runtime terms](https://visualstudio.microsoft.com/license-terms/vs2026-ga-visualcpp-v14-redist-runtime/).

Downloads and archive copies stream to disk. Archive extraction has size,
entry-count and Windows-path checks.
Provisioning failures remain errors with diagnostic staging where appropriate;
they never trigger a global repair or deletion of an existing installation.
Network access, enough disk space and OS permission to execute the components
are required. Offline packaging accepts exact verified local archives, including
`--llama-cpp-archive` for the pinned native engine.

## PDF setup and repair

Settings > **Local tools > Set up tools** installs missing PDF tools,
Chromium, LibreOffice and llama.cpp in the background. The selector can repair
one private runtime. Provisioning uses app-private Python and PDF tools.

Missing default tools can also be provisioned when checking a native model, opening a
browser inspection, saving a [source-page copy](SOURCE_COPY_WORKFLOW.md) or converting a document. PDF operations can bootstrap their
missing default worker. **Check PDF tools** reports the versions of local
dependencies and can recover the same check after an interrupted response.
Explicit custom paths retain precedence and their diagnostics. Installing a private copy
does not replace an override or automatically repeat a form interaction.

1. Open **Settings > PDF tools > Custom installation**. To use the tools
   supplied with the app, clear **Path to Python**
   and leave **Download a fresh copy** clear. Select **Set up PDF tools**. The
   app checks the existing private interpreter, then the bundled interpreter.
   Either can finish setup without a download. The result identifies the exact
   interpreter.
2. With no working local copy, setup downloads the pinned Windows Python
   and its PDF packages one artifact at a time. Select **Download a fresh copy**
   if you want to provision a new managed runtime. The app verifies archive
   size, digest and contents, then runs a bounded import check before using
   the runtime.
3. If a download or check fails, the previous active interpreter stays selected.
   The failed managed setup cleans its own files. If cleanup itself fails, the
   status identifies the remaining path. After restoring connectivity, select
   **Set up PDF tools** again. If a response was interrupted, reopen Settings
   in the same running workspace to collect the pending setup result.
4. To use a supplied Python, enter its absolute executable path and select
   **Set up PDF tools**. This option takes precedence over the fresh-copy
   checkbox and installs packages in a separate private virtual environment.

If a text recheck is interrupted, reopen the document's application record in
the running app and select **Recheck saved PDF text** again. The app resumes
an uncollected check for the same PDF and reviewed draft. Check the saved
PDF's layout separately before attaching it.

[Packaged setup and retry evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup) · [Python embeddable distribution](https://docs.python.org/3.13/using/windows.html#the-embeddable-package)

## Browser and model runtime

An explicit browser override takes precedence, followed by bundled headless
Chromium and optional installed browsers. The bundled engine runs application
automation in the background. It does not replace the user's default web browser.
The local web workspace still opens in the user's chosen browser.

Pinned browser builds do not update themselves. The bundled testing engine is
currently qualified for fictional local fixtures, not unrestricted hostile web
content. Use a supported, up-to-date browser override for public-site inspection;
development must not interact with real application forms.
Browser update/serviceability and clean-host compatibility remain open gates.

Select and install model weights separately. Runtime setup and the Settings
repair action reuse
the same pinned distributions as packaging. Repair creates a new private version,
verifies its complete file inventory and version command, then atomically changes
its per-user pointer. Prior versions and unrelated installations are preserved.
The browser status display follows the selected private runtime. Models are not
downloaded or loaded by this tool-setup action.

Each setup worker is hidden and limited to 768 MiB of process-tree commit and
20 minutes. Setup requires a reliable observation of at least three GiB of free
host RAM and checks again before each component. This is a snapshot of free host
RAM. The limit covers the setup worker and its children. Disk admission requires
two GiB for browser setup, four for the converter or one for llama.cpp.
Downloads stream to disk, and
archives retain their pinned size/hash, path, count and expansion checks.

There is one automatic runtime installer at a time. Page reload can recover the
in-process task. Terminal status can be polled repeatedly. Failed stages remain
available for diagnostics, including cases where worker exit could not be
verified. Setup publishes a complete runtime only after verifying its inventory
and version. A later setup uses a separate directory and starts a fresh transfer
after app restart. Provisioning uses private extraction for both LibreOffice and
the Microsoft redistributable. It keeps the runtime local to Smart Jobseeker.
New private LibreOffice repairs use a shorter executable path. Existing
verified Office layouts remain readable.
[Private extraction and recovery results](g1/OWNED_CONVERTER_SETUP_2026-11-23.md)

## Recovery qualification, 2026-11-09

The explicit ignored native test downloaded pinned private Python/PDF libraries
and the browser, activated a complete 288-file browser distribution, opened an
owned fictional file page through the real CDP driver and captured it. It passed
inside a four-GiB outer Windows job, in 17.432 seconds including the test command.
The browser reported `Google Chrome for Testing 157.0.8103.38`.

Private evidence: `target/runtime-repair-9Rb8dc/qualification.private.json`,
SHA-256 `7bb2682945907e431514b52236b5cbf632680f14162e1c51d66969e85525cca3`.
Its source digests bind the installer version used; a later status-only getter
was added afterward. The subsequent rendered qualification binds the updated
executable. Both are scoped observations rather than qualification on a clean VM.

The actual Settings page then downloaded and activated PDF/browser tools through
production endpoints, without substituted responses. One setup request passed
five widths (320, 390, 768, 1440 and 1920 pixels) and six actual browser zoom
factors (80, 100, 125, 150, 200 and 400 percent). The selected browser status
matched the installed path, and no UI script errors or external UI requests were
observed. The outer four-GiB job run took 19.048 seconds; worker allocations and
host/GPU peaks were not measured. Screenshots were inspected. This also exposed
an older PDF recovery GET/POST mismatch, corrected with a transport assertion.

Final private rendered evidence:
`target/runtime-setup-ui-lBQwBZ/result.private.json`, SHA-256
`f916f8f7603c6cac3684fac75616dc15906e5c7895ebd1f4b8486ad39af6248a`.
The development script is `apps/web_app/scripts/qualify-runtime-setup.cjs` and
requires an explicitly chosen `--browser` executable plus the existing private
Playwright development dependency. The measured invocation used the repository's
`qualify_rehearsal.run` Windows process-tree containment. All generated workspaces,
profiles, receipts and downloaded runtimes stayed under ignored `target/`.

Seven offline Python tests use fictional files with the actual packager's sink,
archive, runtime-DLL and license paths. They cover corruption, missing/extra
members, traversal/Windows aliases, duplicate paths, disk refusal, failed probes
and refusal to overwrite an existing output directory. Native tests cover
pointer traversal, incomplete versions, prior-pointer preservation, missing
files, RAM boundaries and retryable status. Ordinary Rust tests cannot implicitly
download a missing dependency. The existing package checks also passed.

Historical private repair trials exercised real downloads, DOCX/PDF conversion
and isolated version probes. They also exposed a first-use worker-lease conflict
that was fixed before the native cutover.
[Repair evidence](RUNTIME_REPAIR_QUALIFICATION.md)

Fresh Windows standard-account runs passed the default install and shortcut,
repair, package upgrade, and encrypted workspace recovery. The CPU bundle
run also verified the exact packaged Python and used it to render a PDF.
The opt-in `offline_pdf_setup` run verified the retryable failure with HTTPS
blocked for a disposable copy of the installed app. After restart it selected
the restored packaged interpreter with HTTPS still blocked. To run that
qualifier from a disposable Windows VM,
build the release executable and run the standard-user driver from an
administrator PowerShell session. The app itself runs as a standard user.

```powershell
./apps/web_app/scripts/qualify-standard-user.ps1 -OfflinePdfSetup
```

Clean-host installer-service interruptions, updater servicing and broader
first-use recovery remain open. The Windows development guide covers the
Rust/MSVC toolchain separately.
[Installed tools evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup) · [Package upgrade evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-previous-version-workspace) · [Offline setup receipt](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-pdf-setup-with-downloads-blocked) · [Windows development guide](../apps/web_app/README.md)

`--no-libreoffice`, `--no-chromium` and `--no-llama-cpp` produce minimal
development bundles. The development toolchain uses Rust and MSVC. The build
helper provisions its own verified
OpenSSL SDK when needed, without installing OpenSSL system-wide.
