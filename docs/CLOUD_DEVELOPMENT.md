# Cloud development

Open `strmt7/smart-job-seeker` on `main` in your cloud coding environment.
Read [AGENTS.md](../AGENTS.md) and the
[active development queue](ACTIVE_DEVELOPMENT_PLAN.json). Its `next_task`
and `start_requirements` identify the next work. The
[architecture plan](architecture/IMPLEMENTATION_2026-11-21.md) covers
implementation order. The [release status and implementation plan](RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
links current results, reproducible checks and open gates.

For Qwen4 work, start with the [Strata setup](RUNTIME_SETUP.md#strata-search-planning)
and [screenshot results](g1/STRATA_VISION_2026-12-15.md). A checkout includes
fictional images and independent expected fields. It contains no local engine,
model weights or private paths. On a CPU runner, exercise the protocol and
setup with the Python tests below. Native measurements require the Windows
hardware profile. Run one model workload at a time, separately from builds.

The November 30 R02 development panel adds three reproducible fictional
archives across an attachment workflow, a manual handoff and a delayed
locality picker. Each passed independent Linux headless fixture checks.
Run the staged cases through compiled Windows preparation for model evidence.
Keep the earlier employment and résumé grades in their recorded partitions.
[Form evaluation contract](FORM_EVALUATION.md) ·
[Development panel](g1/FORM_DEVELOPMENT_PANEL_2026-11-30.md) ·
[Cloud validation record](g6/CLOUD_VALIDATION_2026-11-30.md) ·
[Employment and résumé results](g1/SCOPED_HISTORY_FINAL_REVIEW_2026-11-26.md)

## Linux cloud checks

Use Python 3.13 and Node 26 to match the development-tool and UI versions
in [CI](../.github/workflows/ci.yml). These checks use tracked code and
fictional inputs and run without a model, browser session or credentials.
Run them from the checkout root.

```bash
python3.13 -B -m unittest discover -s tools/tests
python3.13 -B crates/waypoint_browser/tests/test_rehearsal_worker.py
python3.13 -B crates/waypoint_browser/tests/test_rehearsal_replay.py
node --check apps/web_app/web/app.js
node --test apps/web_app/tests/*.test.js
```

Rust checks use the toolchain in [rust-toolchain.toml](../rust-toolchain.toml).
Some tests require local loopback sockets. The web application still uses
Windows-specific components, including DPAPI for protected candidate storage.
Use Windows CI or a dedicated Windows runner for those integration tests.

```bash
cargo fmt --all -- --check
RUST_TEST_THREADS=4 cargo test --workspace --locked
cargo clippy --workspace --exclude waypoint_web --all-targets --locked -- -D warnings
python3.13 -B apps/web_app/scripts/update-license-inventory.py --check
```

For semantic navigation or public-page research, use the repository
providers in [agent tools](agent-tools.md). On Linux, invoke their
Python scripts with `python3.13 -B`. Provision each provider in its own
cache, verify the index against the current checkout, and keep queries
and source captures free of private candidate data.

## Recreate native qualification inputs

The published evidence identifies the source revision, fixture scope and
measured outcomes. Paths under `target/` refer to the machine that ran the
check. Create fresh fictional inputs and run receipts on the current
runner. Keep real candidate records, credentials, screen captures, model
files and private caches outside Git.

### Check the compiled Linux workspace in Chromium

Build the optimized web app and use a local Chromium executable intended
for isolated testing. The layout runner creates its own fictional workspace
and browser profile under `target/`. The Node script's help lists the
Playwright dependency it expects under `target/layout-qa`.

```bash
cargo build --locked --release -p waypoint_web
node apps/web_app/scripts/qualify-layout.cjs --help
node apps/web_app/scripts/qualify-layout.cjs \
  --browser /absolute/path/to/qa-chromium \
  --executable "$PWD/target/release/waypoint_web"
```

The full matrix uses a development extension for browser zoom. If your
test browser cannot load it, `--geometry-only` checks viewport geometry.
Report which mode ran and verify the exit, executable hash and case count
in the result. The installed Windows app has a separate qualification
runner and covers its own package and workspace behavior.
[Compiled Linux checks](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-selected-assessment-refreshes-scoped) · [Windows build and package guide](../apps/web_app/README.md)

When a Rust browser fixture exits before its debugging endpoint is ready,
check whether Chromium reports **Socket path too long**. Its Unix socket
path includes `TMPDIR` and the Chromium directory name. Use a short,
private temporary directory for that test process. The page recapture
fixture passed all three fictional scenarios with a 21-character `TMPDIR`.
[Page capture and temporary path evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-page-capture-after-an-incomplete-reply)

### Recreate Windows preparation fixtures

On a dedicated Windows runner, use the [Windows build and packaging steps](../apps/web_app/README.md)
to build and extract a new development ZIP. Use the
[runtime setup](RUNTIME_SETUP.md) to provision the reviewed Qwen GGUF and
projector through the app-owned llama.cpp runtime. Keep the reviewed
model directory on the checkout's volume for the qualifier's hard links.
The built-in synthetic preparation case can run directly from a clean
checkout using the extracted `app` directory:

```powershell
npm install --prefix target/layout-qa --no-save --ignore-scripts playwright-core@1.65.0
py -3.13 -B tools/qualify_preparation_ui.py --package $packageApp `
  --node (Get-Command node).Source --playwright target/layout-qa/node_modules/playwright-core `
  --model-directory $reviewedModelDirectory
```

Bind `$packageApp` to the extracted directory containing
`package-manifest.json` and `$reviewedModelDirectory` to the installed
reviewed model directory containing `catalogue.json`. For the next R02
panel, author fresh fictional source archives and freeze independent
schema 6 truth before inference. Use the same qualifier with the case,
corpus and candidate arguments in [Form evaluation](FORM_EVALUATION.md).
Keep interaction tests headless and isolated. Test final review with the
delivery control disabled, and leave real application and email delivery
disabled during development.
