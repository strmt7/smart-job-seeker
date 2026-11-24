# Windows runtime setup

Updated 2026-11-23. These mechanisms are implemented in the prototype; a clean
Windows virtual-machine installation is still an acceptance gate.

## Runtime lifetime

A supervisor can start the app with `--headless` and an inherited stdin pipe.
Keep the writer open while the workspace runs. Closing it requests the same
shutdown as tray **Exit**. The flag suppresses the browser, tray and startup
dialogs. The opening and ready URLs are written to stdout.
[Windows shutdown qualification](g1/GRACEFUL_WORKSPACE_EXIT_2026-11-23.md)

Native workflows start llama.cpp as needed through the same app-owned Windows
Job and loopback connection. The owner verifies the process identity and
listener, monitors host memory, and waits for shutdown and listener release.
Saved-form rehearsal uses one owned session for its structured and visual
checks. [Mixed workload and recovery evidence](g1/MIXED_NATIVE_REHEARSAL_2026-11-23.md)

## Native model installation

In Settings, select **Qwen3.8 27B · llama.cpp** to download the model and
vision projector. Select **Reuse existing Qwen files** to copy the reviewed
files from a local model store without downloading the weights again. Choose
**Install selected model** to begin. The copy uses the saved model storage
folder, `OLLAMA_MODELS`, or the default `.ollama/models` folder under your
Windows profile, in that order.

Both options check the size and SHA-256 of both files before activating them
together in the private app cache. Allow for the remaining bytes plus 2 GiB
of free disk space. **Pause setup** retains partial files. Repeat setup to
resume, including after restarting the app. The copy preserves the source
files and the saved model selection.
[Native model installation evidence](g1/LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)
[Local copy qualification](g1/LLAMA_CPP_CACHE_MIGRATION_2026-11-23.md)

**Check native model** verifies the selected pair and starts the pinned Vulkan
server inside an app-owned Windows Job. It checks the actual context, a
structured answer and visual readback. **Stop check** cancels the running check.
The status line shows the last successful check for the current selection,
with its date, effective context and reasoning setting. The app records success
after the process and listener close. The result survives reopening the
workspace. A new check also records the lowest sampled free host RAM and
the Windows process Job's peak committed bytes when available. On supported
Windows hosts, it shows the model process's sampled dedicated and shared GPU
memory after the text and vision checks. The process sample and host RAM
measurements describe that finished check. A new selection requires its own
check. The status query is read-only. [Settings qualification](g1/NATIVE_SETTINGS_CHECK_2026-11-23.md)
[Fresh setup and memory evidence](g1/FRESH_NATIVE_SETUP_AND_MEMORY_2026-11-23.md)
[Process GPU memory evidence](g1/NATIVE_GPU_PROCESS_MEMORY_2026-11-23.md)

Native Qwen uses the verified private copy when present, with read-only access
to reviewed source files available during migration. The reviewed 64K profile
needs at least 23 GiB of free system RAM at startup. The runtime uses a fresh
measurement to set a Windows Job commit limit between 17 and 20 GiB while
keeping a 6 GiB host reserve. Custom model profiles use the existing 26 GiB
startup requirement. Low GPU availability can increase system RAM use and
extend the check. [Memory admission evidence](g1/NATIVE_RAM_ADMISSION_2026-11-23.md)

## Select a local GGUF pair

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
before the RAM check. **Use reviewed Qwen** restores the pinned default and
preserves the comparison model selection.
[Native model selection evidence](g1/LLAMA_CPP_NATIVE_SELECTION_2026-11-23.md)

## Comparison runtime

The **Ollama comparison** section retains model inventory, status and the
explicit runtime start for paired tests. It uses an existing local service
when available. A service the app starts for comparison has its own Windows
Job and closes with the app. Installed comparison models and choices remain
available for migration and matched qualification. [Comparison lifecycle](g1/RUNTIME_OWNERSHIP_2026-11-11.md)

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

The package builder and private repair read the pinned LibreOffice MSI as a
database and extract its embedded cabinet into a private x64 distribution.
They use the Windows data APIs without opening an installation session.
Microsoft C++ DLLs are extracted from standard cabinets in the
hash- and publisher-verified Microsoft redistributable, using Windows' cabinet
utility and read-only MSI file tables. The redistributable installer is not run.
Its DLLs sit beside Smart Jobseeker, LibreOffice and both model runtimes. The original
Microsoft runtime license document is included. No system runtime is replaced.
Redistribution remains subject to the included component licenses and Microsoft's
[runtime terms](https://visualstudio.microsoft.com/license-terms/vs2026-ga-visualcpp-v14-redist-runtime/).

Downloads and archive copies are streamed; large Ollama archives are not loaded
into RAM. Archive extraction has size, entry-count and Windows-path checks.
Provisioning failures remain errors with diagnostic staging where appropriate;
they never trigger a global repair or deletion of an existing installation.
Network access, enough disk space and OS permission to execute the components
are required. Offline packaging accepts exact verified local archives, including
`--llama-cpp-archive` for the pinned native engine.

## PDF setup and repair

Settings > **Local tools and setup > Set up tools** installs missing PDF tools,
Chromium, LibreOffice and llama.cpp in the background. The selector can repair
one private runtime or explicitly set up the comparison engine. Provisioning
uses app-private Python and PDF tools.

Missing default tools can also be provisioned when checking a native model, opening a
browser inspection, saving a [source-page copy](SOURCE_COPY_WORKFLOW.md) or converting a document. PDF operations can bootstrap their
missing default worker; **Check PDF tools** remains a read-only probe. Explicit
custom paths retain precedence and their diagnostics. Installing a private copy
does not replace an override or automatically repeat a form interaction.

In Settings, leave **Custom Python executable** empty and choose **Set up PDF
tools**. A background native installer downloads Python and its PDF wheels into
a fresh per-user staging directory. No existing Python, pip, venv or package
manager is needed. Every archive must match its exact size and SHA-256, and
paths, duplicates, unsupported entries and expansion budgets are checked before
activation. Downloads are bounded to one small artifact at a time.

A hidden, memory- and time-bounded import check must pass before the complete
runtime is moved into place and the active-runtime pointer is replaced. A failed
download, extraction or check preserves the previous active runtime and cleans
the new private staging directory. The existing asynchronous status/recovery
controls remain available. A deliberately supplied Python path instead creates
a separate virtual environment; it never installs into that Python's packages.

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

Settings can set up the optional Ollama comparison runtime. Packaging it is
explicit through `--with-ollama`, `--ollama-archive-dir` or
`--ollama-from-package`. Model weights are separate and selected explicitly.
Existing RAM/GPU admission and
concurrency limits still apply. The application never unloads another workload's
model to make space. Missing-runtime setup and the Settings repair action reuse
the same pinned distributions as packaging. Repair creates a new private version,
verifies its complete file inventory and version command, then atomically changes
its per-user pointer. Prior versions and unrelated installations are preserved.
The browser status display follows the selected private runtime. Models are not
downloaded or loaded by this tool-setup action.

Each setup worker is hidden and limited to 768 MiB of process-tree commit and
20 minutes. Setup requires a reliable observation of at least three GiB of free
host RAM and checks again before each component. This is a snapshot of free host
RAM. The limit covers the setup worker and its children. Disk admission requires
two GiB for browser setup, four for the converter or twelve for Ollama.
Downloads stream to disk, and
archives retain their pinned size/hash, path, count and expansion checks.
Ollama's two compressed runtime archives total about 1.8 GB; weights are separate.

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

Subsequent [live converter/Ollama qualification](RUNTIME_REPAIR_QUALIFICATION.md)
passed actual private downloads, DOCX/PDF conversion and a model-free private
server. It also fixed a first-use worker-lease conflict and isolated version-probe
profiles. Clean-Windows installation, installer-service failure schedules,
restart cleanup, updater servicing and full application first-use recovery
remain open. Rust/MSVC development-toolchain installation remains separate.

`--no-libreoffice`, `--no-chromium` and `--no-llama-cpp` produce minimal
development bundles. Existing scripts can still pass `--no-ollama` to select
the default comparison-runtime policy. Development requires a Rust/MSVC compiler toolchain;
the installed application does not. The build helper provisions its own verified
OpenSSL SDK when needed, without installing OpenSSL system-wide.
