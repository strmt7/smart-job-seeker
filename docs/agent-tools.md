# Development agent tools and coverage

## Development host observations

Run `./tools/audit_development_host.ps1` at a completed checkpoint.
It retains a new private JSON snapshot under `target/` and prints compact counts,
available RAM and inspection errors. Use the owned native run receipt for
model teardown evidence. `-ExtraIdentifier` may add a known task-owned private
cache identifier to the repository-path filter. Matching processes are candidates
for ownership review, not proof of staleness. The tool never stops processes,
unloads models or changes services, tasks or startup entries. Raw command lines,
registry values and task actions are used for matching but are not written to
the snapshot. A single snapshot is not a memory-leak qualification.

These tools assist development and research. They are separate from the Rust
application, do not process candidate data by default, and do not submit jobs.

## Retained artifact copies

Use the read-only audit when a private restore receipt lists relative paths and
their lowercase SHA-256 digests in a `files` object. Select the disposable copy
and the retained copy as distinct roots. Pin referenced reports, failures and
licenses with repeated `--keep` arguments.

```powershell
py -3.13 -B tools/audit_artifact_copies.py --inventory <private-receipt> --candidate-root <staging-root> --retained-root <retained-root> --keep <relative-path>
```

`verified_copy` requires both ordinary files to match the recorded digest and
have independent file identities. Linked paths, missing entries, changes and
pairs that exceed the read budget remain visible. The default 1 GiB budget
covers reads from both roots. Set `--max-read-bytes` for a larger reviewed
inventory. The JSON report goes to standard output. The tool leaves both roots
in place. A report exits with status 1 if any requested comparison is
unresolved. Invalid input exits with status 2.

## CocoIndex Code

With CPython 3.13 available, run `py -3.13 -B tools/cocoindex_agent_search.py install`,
then `index`, then `search --limit 5 "question"`. Installation is explicit;
it creates a dedicated environment and may download packages and an embedding
model. The direct package version is pinned, but transitive Python dependencies
are not hash-locked. An existing exact-version executable can instead be named
by absolute path in `WAYPOINT_COCO_CCC`; it is used read-only and does not share
its settings or index. The pinned embedding model is downloaded to an owned
directory without cache symlinks and its files are hash-checked. An existing
model snapshot can be selected read-only via `WAYPOINT_COCO_MODEL_DIR` and is
subject to the same checks. The index uses CPU and keeps its mirror, index and search
receipts under the current user's Waypoint cache. `WAYPOINT_COCO_HOME` may name an
absolute external alternative; it cannot point inside the checkout. Only
tracked eligible source is mirrored. Add new source to Git's index before
indexing it, and never use private data or secrets in a query. Search refuses
source changes until an explicit reindex. The returned paths are candidates;
verify them in the current source.

Authorized review of another checkout can use a bounded tracked scope without
altering that checkout or its providers:

```powershell
py -3.13 -B tools/cocoindex_agent_search.py --repo <absolute-git-root> --prefix docs/catalog/index.md index
py -3.13 -B tools/cocoindex_agent_search.py --repo <absolute-git-root> --prefix docs/catalog/index.md search --limit 5 "relevant question"
```

Use the same root/prefixes for indexing and search. Root and normalized prefixes
select an independent external mirror, lock, configuration and receipt; existing
full-repository indexes keep their namespace. Only selected tracked bytes are
covered. Untracked unfinished files require separately identified exact reads;
do not present this index as their semantic coverage. Missing prefixes, stale
source and unsafe paths are refused.

The application index excludes `third_party/` so upstream amalgamations do not
dominate retrieval or embedding memory. This is an explicit coverage limit.
Use exact paths for dependency inspection and `python tools/verify_sqlite_vendor.py`
to check the reviewed SQLite binding, its file inventory and manifest patch.

On Windows the adapter checks available RAM before launch and limits CPU math
threads; this is admission control, not a hard memory limit on the index daemon.

## Crawl4AI

Use CPython 3.13 or 3.14 and run `py -3.13 -B tools/crawl4ai_tool.py install`.
It creates a dedicated user-cache environment, verifies pinned upstream source,
builds the reviewed portable wheel, installs hash-locked dependencies, checks
the installed package, and installs a private Chromium browser. This requires
network access and disk space. `WAYPOINT_CRAWL4AI_HOME` or `--home` can select
another absolute directory outside the repository; it never reuses or changes
another project's environment. `doctor` checks local extraction. To read a
public page and retain evidence, choose a new output file, for example:

```powershell
py -3.13 -B tools/crawl4ai_tool.py capture https://example.org/ --capture target/research/example.native.json
```

For a client-rendered page, `--settle-seconds 5` adds a bounded wait after page
load; the maximum is 10 seconds and the overall crawl remains time-limited.

Captures include the native result, status, error, provider version and digest.
They are never overwritten. The adapter checks robots, uses a bounded timeout,
and does not enable stealth, personal browser profiles or external LLMs. Keep
queries and URLs free of candidate information and credentials. A successful
crawl is evidence for that page at that time, not permission to use it in the
product: Waypoint's source policy and permission registry still apply. `qualify`
is an explicit multi-site network run, not an installation prerequisite.

## Inert form-structure fixtures

`py -3.13 -B tools/inert_form_fixture.py <local-html> target/<new-file>.html`
creates an inert, local-only approximation of standard controls and labels from
an existing HTML capture. It omits scripts, form submission, network attributes,
entered values and unsupported controls. Output is restricted to `target/`;
captures and fixtures can contain private or third-party text and must not be
committed. This is not a replay of the original site's behavior, styling,
JavaScript, validation, custom widgets or multi-step flow. Use it alongside
other evidence, not as proof that the real application can be completed.
For the headless local browser qualification, set `WAYPOINT_INERT_FIXTURE` to
the generated file and `WAYPOINT_INERT_FIXTURE_SHA256` to its SHA-256, then run
`cargo test -p waypoint_browser --test cdp_live inert_private_form_structure_qualification -- --ignored --exact`.
The test is excluded from CI because the private fixture is not in the repo.

## Coverage

The coverage workflow runs Rust workspace tests under `cargo-llvm-cov` on a
Windows runner and uploads the measured LCOV report to Codecov using GitHub
OIDC, without a stored upload token. Fork pull requests retain the artifact but
skip the authenticated upload. Coverage excludes ignored live-browser and model
tests, JavaScript, Python and runtime behaviors not exercised by those Rust tests.
It is a testing aid, not evidence of correctness or a release qualification.
The Codecov badge may show no data until the hosted integration accepts its first
upload. Local focused collection uses `cargo llvm-cov -p waypoint_domain --lcov
--output-path target/domain.lcov`; full collection uses `--workspace` and the
same SQLCipher/OpenSSL build environment as the application.

## Embedded Rust license inventory

Run `py -3.13 -B apps/web_app/scripts/update-license-inventory.py` after reviewing
Cargo dependency changes, then use `--check` to verify the saved inventory.
The generator uses locked, all-feature Cargo metadata for all resolved target
platforms, records the lockfile digest and keeps complete SPDX expressions.
The UI embeds this inventory; it is separate from the full dependency license
files collected by the Windows packager. CI checks inventory freshness.

The earlier native GUI packages were retired on 2026-11-09. Their source and
tests remain in Git history through `b166ea93`; they are outside the current
workspace and coverage denominator. Historical native-GUI gate records must not
be presented as current web-app coverage or verification.

## Headless layout qualification

Install the pinned free development dependency with
`npm install --prefix target/layout-qa --no-save --ignore-scripts playwright-core@1.65.0`,
build the app, then run `python -B tools/qualify_layout.py`.
Use `--browser <absolute Chromium executable>` for a nonstandard installation,
`--executable <app executable>` for a packaged build, `--quick` for focused drag
checks, or `--source-assets` for an explicitly reported uncompiled design pass.
The default checks compiled assets. `--help` requires no browser or app launch.
On Windows, direct JavaScript execution is refused: the Python controller owns
the complete app/Node/browser tree in a kill-on-close Windows job, capped at
4 GiB committed memory, with a 600-second deadline, 8 MiB log cap and a
3 GiB whole-host RAM reserve checked every 500 ms. Cleanup confirms zero active
processes in that job before returning, including failure and timeout paths.
The outer controller's abrupt exit closes the job and terminates its children.

The tool uses an isolated headless browser/profile and a private Windows app
workspace under `target/`. A temporary test extension controls actual per-tab
browser zoom; its debugging flag is confined to that test browser and is not a
product option. The renderer's external requests are refused. Jobs, documents
and PDF preview responses are fictional; this is layout evidence, not a document
or employer-form completion test. Results bind the binary digest and browser
version. Failures retain their phase, stack and cleanup status rather than
disappearing before the report is written; CI retains JSON observations only.
Missing or unusable geometry still fails after bounded visibility/stability waits.
Local screenshots can include paths
and must not be committed. Available-memory checks are admission checks, not
reservations or peak measurements. Runtime monitoring does not prove absence of
all leaks or protect unrelated workloads from their own resource consumption.
All new repository tools follow the concise
communication rules in `AGENTS.md`.

Use `--flow visual-followups --browser <absolute Chromium executable>` for the
owned rendered closeup workflow. Its default verifies current compiled
JavaScript; `--source-assets` explicitly intercepts the source script in the
renderer and records that narrower scope. The same containment and RAM reserve
apply, and confirmed context/browser/app cleanup is required. The JavaScript
entrypoint refuses direct Windows execution. See [evidence](VISUAL_FOLLOWUP.md).

## Experimental browser qualification

`python -B tools/qualify_history_drafts.py --suite rendered-form-vision
--native-appdata <private-appdata> --browser-bundle <private-Chromium-directory>`
uses an owned llama.cpp session and isolated fictional browser-rendered controls.
The receipt preserves raw transcription and combined review scores separately.
[Visual evidence and limits](LOCAL_VISION_QUALIFICATION.md)

`python -B tools/qualify_document_journey.py --control <absolute-test-owned-runtime-directory-in-target> --flow signature`
checks fixed-body profile signatures, PDF pagination and archived page geometry
using the private Office/PDF tools. It loads no model and needs no browser or
Node runtime. See [evidence and limitations](LETTER_SIGNATURES.md).

`python -B tools/qualify_capture_replay.py --engine <absolute-private-headless-shell-directory> --privacy`
adds a fictional private-URL discovery/refusal case before frozen candidate
entry. It loads no model, uses owned process containment and retains private,
source/engine-bound evidence; see [scope and limits](CAPTURE_URL_PRIVACY.md).

Experimental Windows browser isolation has a separate, fictional-only
[qualification command and explicit limits](ISOLATED_REHEARSAL.md). It runs
headlessly, retains private source-bound evidence under `target/`, and does not
enable employer-form interaction or select an unrestricted fallback.

## Native database dependency provenance

The reviewed SQLite binding is vendored under `third_party/libsqlite3-sys/`.
Its registry archive and original file-map digests are anchored in
`tools/verify_sqlite_vendor.py`; only the normalized manifest changes package
build metadata and advances the SQLCipher source pin. CI verifies those bytes.
The original upstream license and source remain intact. The scoped license
policy exception retains the full compound license expression of the pinned
native-source package; it is not an advisory exemption.

Windows bundles collect normal and build dependencies using Cargo metadata,
including path dependencies outside the workspace and nested native notices.
The bundle license denominator therefore differs from the embedded inventory's
all-platform workspace graph. Do not classify a vendored dependency as an
internal workspace package or omit a C source provider because it is a build
dependency. Current engine-floor and unsigned-integer conversion tests run with
both plain and encrypted store configurations. The three opt-in
`db_compat_qualification` tests require an explicitly selected private directory
inside ignored `target/`; preserve the old test executable before upgrading if
checking backward readability. Those fixtures are fictional and are not user
workspace migrations or a general compatibility guarantee.


## Source-copy workflow qualification

`tools/qualify_source_copy.py` exercises the compiled local web app headlessly
with a disposable control folder and fictional job record. It copies only
explicit test-owned managed browser/PDF runtimes from `target/`, reads one public
technical reference through the native coordinator, and verifies rendered
cancellation, archive records, reload recovery and nine bounded width/zoom cases.
It uses no personal browser profile or employer form. Private evidence stays in
`target/source-copy-ui-*/`; a passing process exit alone does not establish visual
quality or resource qualification. The shared qualification runner checks host
RAM every 500 ms and closes only its own containment below a 3 GiB reserve.
See [scope, evidence and remaining gates](SOURCE_COPY_WORKFLOW.md).

## Private local-model rehearsal

Use `py -3.13 -B tools/qualify_private_rehearsal.py --help` for the launcher.
Give it a fictional saved copy under `target/` and the explicit installed model
manifest and store. A `journey` in the fixture carries independent expected
sections and final-review truth to the grader. The production actor receives the
saved application and model settings.

The launcher defaults to up to 16 GiB of aggregate job commit with a 6 GiB
physical-memory reserve. `--job-memory-gib` and `--host-reserve-gib` adjust the
test envelope, subject to live host admission and a 3 GiB minimum reserve.
The outer timeout includes setup and cleanup. `--trace-native` keeps bounded
private vision receipts and runtime diagnostics in the evidence directory.
Report test counts and confirmed teardown alongside application outcomes.

## ROCm qualification package

Assemble the reviewed Windows x64 `gfx1201` trial into a fresh directory
under `target/`. Use the `app/dependencies/llama-cpp` directory from
the pinned Windows package as the MSVC source.

```powershell
py -3.13 -B tools/assemble_windows_rocm_candidate.py --output target/rocm-qualification --msvc-dir <absolute-pinned-runtime-dir>
```

The assembler reads the pinned llama.cpp archive and AMD wheels as data.
It checks the archive digests, selected wheel records, native inventory and
notice digests, then verifies the staged files again. `--archives <directory>`
reuses the exact filenames from the recipe. `--notices <directory>` reuses
the source files with their path separators replaced by hyphens. For the
additional source repositories, prefix each cached filename with the
repository name and a hyphen, as in `rocm-systems-projects-hip-LICENSE.md`.
Omitting either cache obtains those pinned inputs from the recorded HTTPS
sources.

`candidate.json` identifies the inputs and every assembled file. Run the
compiled device check with private APPDATA and the compatible AMD display
driver. Use the same paths with `--suite grounded-answers` to run the actual
Qwen answer workflow. The Rust test harness verifies the whole native inventory
and matches the adapter's architecture to the bundle before it can start the
model. Model qualification uses the existing physical RAM reserve and verifies
owned shutdown. Production builds continue to select the pinned Vulkan bundle.

```powershell
py -3.13 -B tools/qualify_history_drafts.py --suite rocm-device `
  --native-appdata <private-appdata-under-target> `
  --rocm-candidate <assembled-candidate-under-target>
```

For the paired factual-answer comparison, run `--suite grounded-answers`
with `--rocm-candidate` for ROCm and `--vulkan-device-local` for device-local
Vulkan. Both runs use the same source and fictional inputs, with a 19 GiB
enclosing Job and a monitored 6 GiB host reserve. The runtime receipt binds
the backend, binary inventory, launch arguments and allocator variables.

[Archive recipe](../tools/windows-rocm-candidate.json) ·
[Compiled ROCm evidence](g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md#compiled-rocm-qualification)

## Document workflow qualification

`tools/qualify_document_journey.py --control <test-owned-folder-under-target>
--native-appdata <private-native-appdata-under-target>
--browser <absolute-headless-Chromium-executable>` connects the real HTTP handlers,
compiled client, owned llama.cpp model and private Office/PDF tools.
It saves fictional profile/template inputs, drafts a CV and cover letter,
exports PDFs, checks text and local visual review, verifies archived page hashes
and refuses stale exports. It also exercises one source-citation repair with the
actual model. The development controls require Node and already-provisioned
test-owned runtimes; they do not imply host-installed product dependencies.
All interaction stays in the disposable loopback workspace; application/form
actions and email preparation/sending are refused by the native test allowlist.
Private output stays in `target/`. The document and model processes share a
bounded Windows Job with a monitored 6 GiB host reserve. See
[scope, observations and remaining gates](DOCUMENT_PDF_JOURNEY.md).

Add `--flow template` or `--flow template-letter` to exercise original DOCX
templates through actual passage selection, local rewriting, reviewed queues,
DOCX/PDF export and archived page review. The generated test documents are
fictional; untouched package parts are byte-compared, stale plans are refused,
and responsive controls are checked at 320/768/1440 px. The letter/default draft
flows also retain resident-model identity before and after work. See
[template qualification and limits](TEMPLATE_TAILORING.md).
