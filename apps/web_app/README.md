# Windows workspace development and packaging

Run commands from the repository root. This guide covers the Rust web
workspace, its Windows tray, and creation of a local development package.
[Cloud validation commands](../../docs/CLOUD_DEVELOPMENT.md) · [Current release gates](../../docs/RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

## Build and launch

```powershell
./apps/web_app/scripts/build-windows.ps1
./target/debug/waypoint_web.exe
```

Install the MSVC build tools and Rust first. The selected Rust version is in
`rust-toolchain.toml`. The helper prints the executable path, which may be
under a custom Cargo target directory. Add `-Release` for an optimized
build. Use the tray icon to reopen the workspace or exit.

The helper honors `-OpenSslRoot` and `OPENSSL_DIR`. With neither specified,
it verifies the pinned OpenSSL installer and extracts the SDK under `target/`.
The current download takes about 58 MiB and provisioning requires at least
1 GiB free. For an offline build, pass `-OpenSslInstaller <path>` with the
pinned installer. A validated cache is reusable.

The resulting executable, OpenSSL DLL, and build receipt appear together.
The helper replaces an older runtime DLL only when the previous build receipt
identifies it and retains the old file in `waypoint-openssl-backups`. A release
build requests static CRT by default. `-StaticCrt` and `-StaticCrt:$false`
select the helper's behavior explicitly. The build receipt records the
requested setting. [Windows CRT evidence](../../docs/g1/WINDOWS_STATIC_RELEASE_2026-11-01.md)

## Run development checks

```powershell
./apps/web_app/scripts/build-windows.ps1 -Test
./apps/web_app/scripts/build-windows.ps1 -Clippy
node --test apps/web_app/tests/*.test.js
```

Add `-Workspace` to the build helper's test or Clippy command to check all
Rust crates. Use `-TestFilter <name>` to scope a test run. Add `-Ignored`
only for a named qualification whose prerequisites you have checked. Some
ignored cases need a local browser, a fixture service, or explicit network
access. [Build and qualification recipes](../../docs/agent-tools.md#build-test-and-qualification-commands)

## Workspace data and local tools

The Windows default uses a SQLCipher database with its key protected by the
current account's DPAPI. A migrated plaintext database remains at its original
path and the app reports its presence. Application-record folders retain
readable files for review. In **Settings → Storage**, the JSON tracker exports
saved job fields. To recover documents, application records and the database
together, use the closed-workspace backup and restore procedure on the
original Windows account. [Backup and restore](../../docs/RUNTIME_SETUP.md#back-up-and-restore-a-closed-workspace) · [Known limitations](../../KNOWN_LIMITATIONS.md)

In **Settings → Local tools**, choose **Set up tools** to provision
missing PDF tools, Chromium, LibreOffice, and llama.cpp in private folders. The
selector can repair an individual tool. Explicit custom paths stay selected.
In **Settings → PDF tools**, **Set up PDF tools** can verify the bundled interpreter or provision a
private environment. **Check PDF tools** reports versions from a local
interpreter. After an interrupted check, select the same action to collect
its status. Check the configured model in **Settings → Local model**. Wider web search
uses a user-configured SearXNG-compatible provider.
[PDF setup, checks and repair](../../docs/RUNTIME_SETUP.md#pdf-setup-and-repair) · [Model setup](../../docs/RUNTIME_SETUP.md#native-model-installation)

For application inspection, the engine selection checks `WAYPOINT_BROWSER`,
bundled headless Chromium and supported installed browsers in that order. The
local workspace opens in your regular browser. The pinned Chromium is
qualified with fictional local fixtures. Use a supported, maintained browser
for public-site inspection. A site can send data in response to ordinary form
interactions, so keep real application forms read-only whenever no data should
be transmitted. [Browser runtime and scope](../../docs/RUNTIME_SETUP.md#browser-and-model-runtime)

## Review activity and resume work

Open the three dots on a job and choose **Page copy**. If several jobs
share an application page, Smart Jobseeker starts from the individual listing.
**Save page copy** keeps the public page and
available resources in a separate application record. It runs in the
background, supports stopping and can resume review after reload. Missing
resources and unopened sections remain review gaps. Document and form images
open in a shared viewer with wheel zoom, drag to pan and a resize grip.
[Source-copy workflow](../../docs/SOURCE_COPY_WORKFLOW.md)

Within an application record, choose **View answer history** or **View saved
screenshots**. Use **Next history page** or **Next capture page** when
more evidence is available. **First history page** or **First capture page**
returns to the beginning. If a page read fails, the previous page remains
visible with the error; use the same page control to retry.
[Archive review and paging evidence](../../docs/ATTEMPT_REVIEW_SUMMARY.md#december-nested-archive-paging-and-recovery)

Board results save as they arrive. A web search batch normally checkpoints
every five seconds and at normal shutdown. If interrupted, the batch opens
with its saved results and an incomplete status. An unplanned stop can lose
work since the last checkpoint. The app reports failures to save a checkpoint
or completed history. Up to 100 selected search links persist. Reload if
another window changed the saved selection.

Use the list next to **Search saved jobs** to switch between active jobs,
your shortlist, archived jobs, closed or unverified listings and all jobs.
The shortlist includes active jobs with a prepared draft. Search and filters
apply within that list. Clearing them keeps the list and any selections.

Tick jobs, then open **Selection**. Use **Shortlist selected** for saved
jobs. The tab remembers up to 10,000 of these selections across reloads.
Shortlisted jobs have separate controls for reviewing forms and creating
drafts. Each action includes its group’s selections on other pages and
behind filters. Check the counts before continuing.

For one job, choose **Shortlist**, then **Prepare application**. Opening
the application panel doesn’t create a draft or send an application.

During some upgrades, the app rechecks legacy requisitions in the background.
It checks one eligible job or skips a page of 64 at a time. Progress survives
interruption and retains existing duplicate decisions. New duplicate search
waits until the recheck completes. [Saved-job comparison](../../docs/g1/CPU_DUPLICATE_REVIEW_2026-12-02.md)

## Assemble and maintain a local package

Use Python 3.11 or newer. Choose a new output file inside the repository.

```powershell
./apps/web_app/scripts/build-windows.ps1 -Release
python ./apps/web_app/scripts/package-windows.py --release --output ./prototype-local/waypoint-release.zip
```

Packaging verifies the build receipt, dependency inventory, and bundled
bytes. The default development ZIP includes the OpenSSL DLL, pinned llama.cpp,
Python and PDF libraries, Chromium, LibreOffice, and the required Microsoft
runtime DLLs. Install model weights separately. The ZIP is unsigned. If you
built with a custom target directory, pass `--build-dir <directory>` to the
packager using the profile directory reported by the build helper.

The packager accepts verified offline inputs through `--python-package`,
`--wheel-dir`, `--chromium-archive`, `--llama-cpp-archive`, `--vcrt-installer`
and `--libreoffice-msi`. An existing complete LibreOffice distribution can
be passed with `--libreoffice-dir`. Allow at least 4 GiB free for default
LibreOffice provisioning. An interrupted package run can leave a sibling
`.waypoint-package-*` staging directory. Retry after checking that the final
output path is free. [Default installer steps](../../docs/RUNTIME_SETUP.md#default-installation)

The installer checks the manifest and staged files before publishing the
program directory and requires a 512 MiB reserve beyond the extracted program.
Exit from the tray before repair. Run the original package's `install.ps1`
with `-Repair` and the selected `-InstallDirectory`. Repair retains the
previous program copy in an adjacent `.smart-jobseeker-install-*` folder.
If interrupted after the old program directory moved, use `-RestoreFrom` with
that recovery folder while the original install path is free. Move workspace
data out of the program directory before repair. Keep the executable and its
OpenSSL DLL together.
[Installation, upgrade and repair](../../docs/RUNTIME_SETUP.md#default-installation) · [Verified package and recovery scope](../../docs/RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
