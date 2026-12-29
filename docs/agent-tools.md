# Development agent tools and coverage

Agent tools and skills are optional. Choose what fits the task and use the relevant
section for setup and operating constraints. The [repository instructions](../AGENTS.md)
set the common requirements for development, evidence and resource ownership.

## Development host observations

Run `python tools/audit_target_storage.py` from the checkout when investigating
disk growth. It reports logical lengths for all files and separate allocation
for files of at least 1 MiB, counting hard links once. Small files contribute
only to the logical totals by default. Add `--all-sizes` to include them in
allocation and alias counts. This sets `minimum_large_bytes` to zero, so
the `large_*` counters cover every measured regular file. The subset
`large_unseen_link_bytes` counts allocation once for each file whose link
count exceeds the names seen in the scan. Other names may be outside the
tree or inaccessible. Check errors, skipped links and volume free space.
A live inventory is not an atomic snapshot. The `by_extension` entries show DLLs,
models, databases and debug symbols separately. Each group counts a file
once for allocation even if several names use that extension. A file with
links under different extensions appears in both groups. Use the top-level
allocation for the combined figure. Neither figure estimates space freed
by removing a directory.

The Settings and preparation qualifications record `staging` in the owner
or case receipt. The supervisor releases unchanged private model links and
runtime copies after worker exit. A changed or busy input stays in place.
An unconfirmed exit retains the whole staged set. Investigate retained
inputs before repeating the run. The package, original model, workspace,
answers, screenshots, logs and receipts remain separate from this cleanup.

Run `./tools/audit_development_host.ps1` at a completed checkpoint.
It retains a new private JSON snapshot under `target/` and prints compact counts,
available RAM and inspection errors. Use the owned native run receipt for
model teardown evidence. `tools/tests/test_owned_process_lifecycle.py` covers
native controller shutdown in the agent-tool CI job without browsers, models
or network access. `-ExtraIdentifier` may add a known task-owned private
cache identifier to the repository-path filter. Matching processes are candidates
for ownership review, not proof of staleness. The tool never stops processes,
unloads models or changes services, tasks or startup entries. Raw command lines,
registry values and task actions are used for matching but are not written to
the snapshot. A single snapshot is not a memory-leak qualification.

These tools assist development and research. They are separate from the Rust
application, do not process candidate data by default, and do not submit jobs.

## Component boundaries

The [architecture map](architecture/CURRENT_ARCHITECTURE_2026-11-21.md) and
[source audit](architecture/SOURCE_AUDIT_2026-11-21.md) bind the November 21 review
to its original revision. The [handoff](waypoint-handoff/) contains
`agent/MASTER_PLAN.md`, 50 gated tasks T001–T050 in `agent/backlog.json`, the
handoff AGENTS rules, schemas and fixtures. Consult [implementation status](../IMPLEMENTATION_STATUS.md)
and [known limitations](../KNOWN_LIMITATIONS.md) for current progress. Gate evidence lives in
`docs/g0/` for licenses and permissions, `docs/g1/` for hardware measurements,
and `docs/g6/` for release audits and the SBOM.

- `waypoint_search` enforces explicitly unknown constraints and
  `waypoint_research` refuses private candidate information in queries.
  `waypoint_policy` and `crates/waypoint_policy/data/source_permissions.json`
  govern operations by source.
- `waypoint_net` bounds general public fetches, uses HTTPS and OS-native TLS,
  and validates resolved addresses. Literal-loopback inference, fixed-purpose
  package and Gmail clients, and browser transport have scoped authority and
  lifecycle rules. `crates/waypoint_inference/src/runtime_http.rs` enforces
  the inference address boundary.
- `waypoint_workspace` owns permission checks, bounded fetching, parsing,
  identity and deduplication, storage and ranking. Its `work.rs` coordinates
  candidate facts, prepared packets, one-use approval and DOCX export with
  correction propagation. Surface source degradation explicitly.
- `waypoint_browser` owns the real `BrowserDriver`. It uses Chrome DevTools
  Protocol with a throwaway profile, reads the live DOM, uses native input
  events, attaches files and clicks by box model with bounded inspection.
  Route CAPTCHA and login walls to manual review.
- `waypoint_seal` protects candidate material at rest through the Windows DPAPI
  FFI in its platform module. The three-call boundary checks self-described
  envelopes `magic | version | backend | payload` and refuses a foreign backend.
- `apps/web_app/src/model_listener.rs` uses the native Windows owner table to
  verify TCP ownership and port release for llama.cpp. Bind the FFI call to the
  initialized bounded buffer and check both IP families.
- `waypoint_store` keeps released migrations immutable. Add the next version for
  changes. Version 3 added claims, packets and grants, and version 4 added the
  submission journal. Persist grant consumption so restart cannot restore
  allowance. Keep the journal append-only with SQLite triggers rejecting UPDATE
  and DELETE. `waypoint_applications` defines the application journal,
  uncertain-state recovery and typed form mapping. `waypoint_materials` owns
  correction propagation.
- `apps/web_app` is the web and tray entry point. Keep the retired native GUI in
  Git history. The [README](../README.md#workspace-layout) maps the other crates.

## Native inference and form qualification

- Keep agent augmentation model-agnostic: shared perception, browser/document
  tools, reasoning/validation, bounded internet-assisted repair, validated learning
  and recovery should improve any compatible local model. Qualify capabilities
  explicitly; do not tie the architecture to one model or pretend unavailable
  vision/tools work. Use only the installed [Muse Glimmer profile](RUNTIME_SETUP.md#strata-workspace-profile)
  for new work until the maintainer changes the selection. Keep the Qwen
  installation and its historical results intact. Record workload failures.
- Check the shared server's effective model, context, reasoning, image support
  and admission. No more than three tasks can be outstanding, counting all
  clients. One generates at a time. Use only the native queue. Leave shared
  instances running. A sleeping model reloads on the registered controller.
  The client inherits Strata's default sampler, thinking and output window.
  Verify the live defaults and stop on a conflicting profile. Verify teardown
  of owned workers and listeners. Retain
  10% of the physical RAM Windows reports and monitor it during inference.
  The process commit limit and the GPU placement policy are separate.
  Run the [frozen assessment and changed-fact control](RUNTIME_SETUP.md#job-fit-assessments)
  after fit changes. Keep the independent scorer shared across runtimes and preserve failed
  first attempts. Check saved assessments after restart as well as the generation response.
  Start form perception changes with the [frozen vision checks](RUNTIME_SETUP.md#strata-screenshot-review).
  They isolate the model from browser changes and can run without a browser process.
- For changes to review cancellation or runtime teardown, run the
  [interrupted rescan](LOCAL_VISION_QUALIFICATION.md#stop-a-rescan-during-generation)
  before the longer completed case. Reuse the verified browser bundle, weights and
  projector. Give each run fresh scratch and a separate workspace. Check the first
  token, task settlement, archive reopen and process exit independently. An outer
  launcher removing a directory can hide a worker cleanup failure.
- Use the owned native runtime for development qualification too. The
  [runtime cutover record](g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md)
  identifies the Git revisions with historical comparison code and results.
  Preserve user-owned model files, stored selections and application records.
  The reviewed-model import copies explicitly selected GGUF files without starting a service.
- Keep requested context capacity separate from effective native context and
  measured task quality. Larger windows/cache quantization need actual allocation,
  host-headroom and long-input outcome evidence. Keep cache, context, effort,
  task budgets and ownership consistent across consumers; changing one constant
  is not product integration. Never modify an unrelated shared daemon to make a
  profile fit.
- Record device enumeration, backend loading, layer placement, process GPU use,
  memory accounting and native decode as separate observations. Report a failed
  runtime probe at the stage that failed. Compare speed with matching model
  bytes, context, cache and reasoning, using native generation time and token counts.
  Attribute published measurements to the specific adapter, model and conditions
  in the original result. Preserve unresolved differences in a local reproduction.
- When changing local-model capabilities, prompts, inference profiles or learned
  procedures, use [local model qualification](../.agents/skills/local-model-qualification/SKILL.md).
  Verify the effective native renderer/parser, actual visual/tool responses and
  advertised reasoning effort. A successful request or a correct final answer
  alone does not establish enabled thinking. Developer guidance is not runtime
  prompt wiring or evidence of a measured model improvement.
- For label, group, control or rendered value recognition, use
  [form perception](../.agents/skills/form-perception/SKILL.md). Bind native
  observations and crops to the same current frame. Keep expected answers out
  of visual reading prompts, and grade completed journeys with independent truth.
- Use the highest effort the selected runtime advertises for every local model
  generation, including structured text and visual readback. Preserve native
  reasoning evidence and explicit token, runtime and host-resource bounds.
  If a model has no reasoning control, report its actual capability. If a
  model advertises named levels whose order is unknown, require verified
  metadata before selecting an effort.

## Build, test and qualification commands

Run from the repository root. CI on `main` runs formatting, strict Clippy,
workspace tests, the web/tray release build, audit and dependency policy checks.
Preserve the policy in `deny.toml`. Keep at least the handoff’s 115-test floor
and add adversarial tests for each state-changing feature.

```bash
cargo test --workspace                 # ignored live tests require explicit selection
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
./apps/web_app/scripts/build-windows.ps1 -Release # canonical Windows web/tray binary
cargo deny check licenses bans sources
cargo audit --deny warnings
# Browser fixtures on a dedicated CI runner (Edge/Chrome required).
cargo test -p waypoint_browser --test cdp_live -- --ignored --test-threads=1 --skip public_listing_navigation_probe --skip identified_public_navigation_probe --skip generic_click_can_trigger_scripted_form_submission_on_loopback --skip inert_private_form_structure_qualification
#   set WAYPOINT_BROWSER_NO_SANDBOX=1 when the Chromium sandbox is unavailable (containers)
# live ATS board fetch tests (network):
cargo test -p waypoint_connectors -- --ignored
```

Pushes that only update the active plan, dated release status, architecture
Markdown or workspace evidence skip the build and Rust coverage workflows.
Mixed source and evidence updates run on `main`. Pull requests and manual
dispatches can also run coverage.
[Coverage workflow](../.github/workflows/coverage.yml) · [GitHub path filters](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#onpushpull_requestpull_request_targetpathspaths-ignore)

Qualify the current default model through the owned production path described in
[local model qualification](../.agents/skills/local-model-qualification/SKILL.md).
Select a specific owned native qualification case. Keep its declared
denominator, independent expected results and actual runtime exit evidence.

The browser command above matches the fixture-only CI selection. `--ignored`
alone also selects public-navigation probes, a private-input qualification and a
scripted-submit diagnostic that demonstrates an open limitation. Those require
separate inputs and evidence; never count the diagnostic as a passing no-send
check. Keep their tests and historical results intact. Use the configured
packaged headless engine as well as supported installed browsers where relevant;
process observers must bind profile identity, creation time and ancestry rather
than assume executable names. A failed run is not permission to stop unrelated
processes or delete unverified profiles.

For Windows workspace validation, prefer
`./apps/web_app/scripts/build-windows.ps1 -Workspace -Test` and
`./apps/web_app/scripts/build-windows.ps1 -Workspace -Clippy`. These resolve or
provision the same private OpenSSL SDK as the app build. Do not infer its library
subdirectory from the host or set an unverified `OPENSSL_LIB_DIR`; the helper
checks supported layouts. Set `RUST_TEST_THREADS=4` for a bounded workspace test
run; ignored live tests still require explicit selection.

For browser library tests use the same helper with `-BrowserLibrary -Test`
and an optional `-TestFilter`. For example, `-TestFilter paired_text_`
checks scope identity. A configured isolated replay can select
`-TestFilter recorded_select_only -Ignored` with its private rehearsal
configuration, digest and interpreter. Avoid reconstructing the SDK environment
in a separate shell. Even a trailing path separator in `LIB` can invalidate
[Cargo build script inputs](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-env-changed).

The Windows helper keeps Cargo scratch under `target/build-temp` when
`TEMP` or `TMP` is missing or points to the standard local profile Temp
directory. It preserves custom scratch paths, job counts, target locations
and explicit incremental settings. It defaults `CARGO_INCREMENTAL` to
`0` and reuses compiled dependencies. It restores the calling process's
environment after Cargo returns or throws. Test success, failure and
explicit overrides with `apps/web_app/scripts/test-build-paths.ps1`.
See [Cargo variables](https://github.com/rust-lang/cargo/blob/master/doc/book/src/reference/environment-variables.md)
and [PowerShell process scope](https://github.com/MicrosoftDocs/PowerShell-Docs/blob/main/reference/7.5/Microsoft.PowerShell.Core/About/about_Environment_Variables.md).

Windows/MSVC is the primary toolchain. The web interface uses JavaScript; document
operations may use the configured local Python worker. Python and Node are also
used by development tools and tests. Do not add WSL or Docker as product requirements.

## Function contracts and documentation ownership

Begin a boundary function's description with the action it performs. Name the
meaning of inputs that a type alone cannot express. Include units, optional
values, expected identifiers, ordering, and ownership when they affect the
caller. Explain the returned result, including empty and partial outcomes,
and record observable side effects such as a persistent write or worker
startup. Describe conditions under which a caller must retry, refresh, or
retain the original selection.

Use each language's native documentation format:

| Source | Format |
| --- | --- |
| Rust | Use `///` and name arguments with backticks. Use `# Errors`, `# Panics`, or `# Safety` when the contract calls for them. Link to the owning type or function. |
| JavaScript | Use JSDoc with one block tag per line: a named `@param` for each input, `@returns` even for `void` or `Promise<void>`, plus applicable `@throws` and `@yields`. Document resolved promises, yielded values, and observable events or storage changes. Use named options and property descriptions for destructured arguments. |
| Python | Use a summary docstring followed by `Args`, `Returns` and applicable `Raises` sections when those details need explanation. Prefer a typed signature for simple helpers. |
| PowerShell | Use comment-based help with `.SYNOPSIS`, `.PARAMETER` and `.OUTPUTS`. Describe path prerequisites, files created, and relevant failure or recovery behavior. |

Apply the format first to HTTP routes, public Rust APIs, background task
lifecycle functions, storage transactions, and scripts people run. Use the
same structure for important private functions when a caller could otherwise
miss an invariant. Keep stable policy at its owner and link to it from callers.
Check prose against normal entry points and saved-data compatibility.
The [measured named contracts checkpoint](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#complete-measured-named-function-contracts) records the
completed presence inventories separately from semantic review; do not
interpret counts as proof of all private helpers or callback semantics.
[Rustdoc conventions](https://doc.rust-lang.org/rustdoc/how-to-write-documentation.html) · [JSDoc parameter syntax](https://jsdoc.app/tags-param) · [Python docstrings](https://peps.python.org/pep-0257/) · [PowerShell comment-based help](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_comment_based_help)

The root README explains what a candidate can do. The app README owns build
and package steps. Runtime setup owns installation and recovery procedures.
Current architecture explains ownership and data flow. The release plan owns
active criteria, and dated evidence records exact tested source and workloads.
When a workflow moves or changes, update its owning guide and check inbound
links and references to its labels, endpoints, or commands. Record semantic
review by file or workflow and report structural coverage separately.
[Product README](../README.md) · [Windows guide](../apps/web_app/README.md) · [Runtime setup](RUNTIME_SETUP.md) · [Current architecture](architecture/CURRENT_ARCHITECTURE_2026-11-21.md) · [Release plan](RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

## Headless and live browser rules

Use the headless boundaries in the repository instructions for every development
session. Follow this browser procedure on the affected runners.

- Windows can show firewall permission dialogs for an unrestricted headless
  browser. Use private pipes and the isolated headless engine for local
  rehearsals, including unattended runs. Unrestricted network comparisons
  require explicit selection on a dedicated non-interactive Windows runner.
  Preserve the separate test counts. Compare Windows firewall event records
  before and after live desktop qualification and investigate new records tied
  to the owned runtime. Leave host firewall settings intact.
- Run the unrestricted `cdp_live` suite on a dedicated runner. On a Windows
  desktop, use the build helper or owned qualification launcher. The build helper
  requires an isolated browser for all test children. Use saved-copy,
  recorded-frame or [isolated rendered-form vision checks](LOCAL_VISION_QUALIFICATION.md)
  on the desktop.
  Use Playwright's existing pipe connection for interface and browser-zoom
  checks, including extension setup. Keep those checks in owned headless jobs.
- For page review UI changes, use the [isolated workspace replay](LOCAL_VISION_QUALIFICATION.md#replay-a-stopped-review-in-the-compiled-workspace).
  Start with synthetic replies for layout work. Reuse a matching cancellation
  run for contract checks. The browser worker can carry Playwright's CDP
  transport directly, so this check needs no debugging port or loopback exemption.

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
then `index`, then `search --limit 5 --locations-only "question"`.
This prints paths, line ranges and scores with a full private search receipt.
Use `search --limit 5 "question"` when excerpts would help. Installation is explicit;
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
py -3.13 -B tools/cocoindex_agent_search.py --repo <absolute-git-root> --prefix docs/catalog/index.md search --limit 5 --locations-only "relevant question"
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

## Active plan verification history

The active development plan retains the twelve most recent CPU verification
records. The [historical archive](g6/CPU_VERIFICATION_ARCHIVE_2026-12-05.json)
retains older records under their original keys. Keep task requirements and
measured history separate; use the standard-library maintenance helper rather
than loading the full archive into an agent context.

```powershell
python tools/plan_verification.py verify
python tools/plan_verification.py show template_context_snapshot
python tools/plan_verification.py rotate
```

`verify` checks the archive schema, count, SHA-256, key overlap and recent
record limit. `show` prints exactly one keyed record without changing files.
After inserting a newer record at the front of `latest_cpu_verification`,
`rotate` moves the excess oldest records to the archive, preserving the
combined original order, values and unrelated plan fields. It validates
the existing archive first and restores the old archive if the second
document write fails. Both files use tracked LF line endings so the
archive digest is stable on Windows and Linux. A validation failure
requires checking the original tracked records before another rotation.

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
The full layout or viewport-only matrix also reads Chromium's native
accessibility tree at 320×568 and 1280×960 for the five primary views.
Each observation must contain enabled focusable controls with accessible
names. The controller requires all ten distinct observations and reports
their count. Quick mode intentionally has none. This is a semantic
browser check, not a complete accessibility or screen-reader certification.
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

For employment and education mapping, use the [history advice check](LOCAL_VISION_QUALIFICATION.md#career-history-suggestions).
It covers selected, automatic and whole-form requests with one launch command.
Verify exact saved components and the recheck of the browser document before
reusing a result. Run screenshot tests when the change also affects visual review.

For a repeated-label change, use the [rendered contact procedure](LOCAL_VISION_QUALIFICATION.md#automatic-review-in-the-rendered-workspace)
after the geometry checks. Reuse a recorded response for display changes.
Use `--workspace-closeups` to isolate the handlers and `--workspace-ui`
when the scheduling or persistence contract changes. The latter runs
the compiled UI with live Strata inference and verifies the archive
after exit. Run each layout on its own. A resource stop is a failed
run even if a separate repeat succeeds.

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
