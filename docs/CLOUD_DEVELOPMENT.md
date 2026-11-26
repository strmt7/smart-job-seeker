# Cloud development

Open `strmt7/smart-job-seeker` on `main` in your cloud coding environment.
Read [AGENTS.md](../AGENTS.md) and the
[active development queue](ACTIVE_DEVELOPMENT_PLAN.json). Its `next_task`
and `start_requirements` identify the next work. The
[architecture plan](architecture/IMPLEMENTATION_2026-11-21.md) covers
implementation order, and the [readiness review](RELEASE_READINESS_REVIEW_2026-11-20.md)
links the latest measured results and open gates.

The November 26 handoff advances R02 from the employment and résumé
qualification to a multi-family form panel. The retained fictional runs
include a verified manual stop, a six-answer development regression, and a
five-answer held-out case using the preceding employment record. Preserve
their scope and the earlier failures when extending the panel.
[Form evaluation contract](FORM_EVALUATION.md) ·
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
for test in apps/web_app/tests/*-ui.test.js; do node "$test" || exit 1; done
```

Rust formatting uses the toolchain in [rust-toolchain.toml](../rust-toolchain.toml).
Check Windows build, packaging and integration behavior through the
existing Windows CI jobs or on a dedicated Windows runner. Keep Linux
contract results separate from Windows browser and GPU evidence.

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
