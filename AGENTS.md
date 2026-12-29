# Working on Smart Jobseeker

Smart Jobseeker is a Windows-first local job-search and application assistant with a Rust
backend, web workspace and Windows tray. Read this file first and use the references for the
work in scope. The [README](README.md) covers product orientation and quick start. The [cloud
guide](docs/CLOUD_DEVELOPMENT.md) covers a fresh cloud checkout.

## Work order and evidence

- On resumption, compare the local and remote revisions before reusing a handoff. Preserve
  uncommitted work. Check for an existing implementation, verified input files and an owned
  running job before starting a replacement. Reuse explicitly selected read-only model files
  across projects. Keep scratch, process ownership and all writes within this project's scope.
- For an architecture change, trace a complete user action through input, processing, storage,
  failure recovery and the rendered result. Change the narrowest shared boundary that removes
  the cause. Retire a superseded path after equivalent workflows pass and user data can migrate.
  Keep a dated record of gaps instead of adding permanent instructions for each incident.
- Prioritize correctness and the measured rate of complete autonomous application workflows.
  Optimize latency when it prevents completion or threatens bounded host operation. Preserve
  factual, native, visual and authorization checks. Tie limits to correctness, resources or
  authorization. Use verified progress and cycle detection under the shared deadline in place of
  arbitrary step counts. Remove waits and ceilings after qualifying their replacements on the
  same workload.
- Start with the [current implementation plan](docs/IMPLEMENTATION_PLAN_2026-12-29.md) and
  [application run architecture](docs/architecture/APPLICATION_RUNS_2026-12-29.md).
  Retain the [batch targets](docs/DEPLOYMENT_PLAN_2026-12-28.md#batch-testing), [execution
  plan](docs/STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md), [development
  review](docs/DEVELOPMENT_REVIEW_2026-12-28.md), [active
  queue](docs/ACTIVE_DEVELOPMENT_PLAN.json) and [architecture implementation
  plan](docs/architecture/IMPLEMENTATION_2026-11-21.md). Honor `next_task`, `start_requirements`
  and completion dependencies. Prepare independent work where possible. Keep R01–R14 identities
  and unfinished criteria visible. Update the queue at coherent checkpoints and keep dated
  evidence separate. Current source and evidence determine progress.
- The [research and design handoff](docs/waypoint-handoff/) defines product contracts and takes
  priority over older repository plans. Later user instructions select the web workspace and
  tray. Develop in one thread with one worker on `main`. Keep the existing goal and worktree.
  The maintainer ended the temporary multi-agent exception. Use reviewable commits and
  push tested, coherent checkpoints. Batch small or status-only edits unless the user requests
  otherwise. The user decides whether to release.
- Use varied unfamiliar platform families and conditional, repeated, custom and multi-step
  controls. Freeze held-out cases, retain difficult and failed cases, and report
  complete-workflow rates, manual walls and field accuracy separately. Keep generic DOM/visual
  reasoning and typed actions applicable across sites and models. Keep fixture-specific answers
  out of production behavior. For review changes, trace selection, session, saved listing and
  browser identity separately. Start with the shared eligibility check and the nearest existing
  scenario in [rendered qualification](docs/LOCAL_VISION_QUALIFICATION.md#automatic-review-in-the-rendered-workspace)
  before adding a new harness.
- For every problem, including Muse capability, performance and integration issues,
  check recent authoritative online sources and compare discussions across multiple
  relevant forums or issue trackers. Verify version, platform and workload against
  the checkout. Treat community advice as hypotheses. Test locally and report gaps
  when sources are unavailable or disagree. Keep private data out of searches.
- Design for worldwide applications, including Greek and other major languages.
  Qualify varied scripts, locales, writing directions and platform families. Check
  complete workflows, native identities, rendered labels and exact values. Avoid
  site-specific answers and translated button lists as substitutes for evidence.
  Record observed coverage separately from intended support.
- At capability and design checkpoints, review primary sources from leading open-source and
  commercial systems. Apply useful findings generically and evaluate on matched and held-out
  inputs. Preserve provenance and licenses. Support claims with measured product evidence and
  keep runtime tools and APIs free.
- Record measured facts with dates and methods under `docs/g*/`. Keep design targets and old,
  narrow or inconclusive evidence distinct. Keep unmeasured limits visible in
  [KNOWN_LIMITATIONS.md](KNOWN_LIMITATIONS.md).

## Efficient navigation and verification

- In this checkout, all current and future agent tools and skills are optional. This
  supersedes the shared default for mandatory tool selection in this project. Choose the most
  effective approach for the task, including direct inspection or another suitable tool.
  Skip unnecessary installs, indexing and narration. Preserve safety, privacy, evidence,
  licensing and required test coverage regardless of tool choice. When using a tool, respect
  its isolation and resource requirements.
- [Caveman](.agents/skills/caveman/SKILL.md) offers guidance on concise communication. Keep progress and final
  messages brief, direct and useful. Include meaningful failures, uncertainty, permissions and
  required progress. Explain routine tooling when the user asks, a finding or blocker needs it,
  or higher-priority instructions require it.
- Start with changed paths and a concrete question. Options include `rg` for exact names
  and [CocoIndex](.agents/skills/cocoindex-code-search/SKILL.md) for semantic search.
  Confirm matches in live source. Serialize shared index namespaces and preserve other checkouts’ caches and
  registrations.
- [Crawl4AI](.agents/skills/crawl4ai-research/SKILL.md) is one option for web research. Retain source
  results and disclose failures. Use snippets to find pages and retain API/archive bytes through
  their native transports. Follow site terms, robots and source permissions for each fetch.
- Start with `python -B tools/plan_verification.py task` for current scope, dependencies,
  next action and acceptance. Use `task R02 --field steps` or repeat `--field` to read
  specific details. Recheck live sources before relying on a plan or older result. The
  [historical CPU verification archive](docs/g6/CPU_VERIFICATION_ARCHIVE_2026-12-05.json)
  retains older measured records under their original keys; load a record only when relevant.
  Use `python tools/plan_verification.py show KEY` for a compact exact lookup and
  `python tools/plan_verification.py verify` for the archive count and digest. Keep the most
  recent twelve verification records in the active plan; after adding a checkpoint, run
  `python tools/plan_verification.py rotate` to preserve older keys and values in the archive.
- Batch independent reads and checks, inspect every result, and sequence dependent work and
  resource-heavy operations. Reuse running handles after an observation timeout. Choose bounded
  lines and fields before reading. Parse large native JSON for relevant fields. Keep full
  evidence private and return compact results, paths, exit status or a live handle. Narrow a
  truncated query. Reuse existing mechanisms before adding abstractions, dependencies, searches
  or agents.
- Run focused regressions first and the required integration checks once per coherent change.
  Repeat for changed behavior, new failures or unresolved concerns. Reuse evidence only with
  unchanged relevant source, dependencies, inputs and environment. Preserve reasoning depth,
  review, criteria, coverage, privacy and cleanup. Carry forward a short record of source
  identity, paths, results, open failures and owned resources.
- See [agent tools and coverage](docs/agent-tools.md) for setup, private caches, evidence limits
  and scoped validation. Developer tools and their receipts establish development observations.
  Qualify application runtime behavior through application entry points. Check [development
  pitfalls](docs/agent-pitfalls.md) for an affected known workflow.
- Document changed interfaces using the [function contract and documentation
  conventions](docs/agent-tools.md#function-contracts-and-documentation-ownership).

## Product boundaries

- Keep salary, sponsorship and language constraints pass, fail or explicitly unknown. Preserve
  the user’s constraints when results are empty. Report examined and degraded sources with
  denominators. Apply the source permission registry and its operation-specific rules.
- Preserve honest application states `Prepared → Approved → Submitting → Confirmed | Uncertain`.
  Require delivery evidence for confirmation. Preserve uncertain outcomes after ambiguous
  external writes and forbid automatic retry. Bind artifact sentences to candidate claims.
  Propagate corrected facts to all affected documents, answers and pending applications,
  invalidate stale approvals, and keep submitted packets immutable.
- Only explicit user gestures create one-use, hash-bound approval grants. Preserve packet,
  schema and destination bindings. Require fresh sensitive form answers from the user. Keep
  anonymous public research separate from browser contexts with candidate data. Refuse research
  queries carrying PII. Runtime research uses bounded network, privacy and policy tools.
  Retrieved advice cannot create facts, grant authority or weaken the no-send boundary. Validate
  and scope learned corrections before reuse, with expiry, revocation and held-out evidence.
- Preserve local candidate storage and telemetry-free operation. Use private pipes for the
  owned Strata worker. HTTP inference dials only literal `http://127.0.0.1:<port>` and
  verifies listener ownership. Keep general public fetches in
  `waypoint_net` and retain separate authority and lifecycle rules for inference, package,
  Gmail and browser clients. Preserve DPAPI and backend-identified sealed envelopes. Add
  migrations after released versions and retain persisted grant consumption and
  database-enforced append-only journals. [Component boundaries](docs/agent-tools.md#component-boundaries)
- Use isolated, headless development and tests. Visible windows, focus, pointer or keyboard
  automation require explicit user instruction. Bind test listeners to loopback and use
  synthetic records for wildcard listeners. Use fictional fixtures and keep credentials and
  secrets out of code and fixtures. Until prevention of script-triggered external writes is
  verified, keep real employer pages read-only and put all click, type, upload and select tests
  on isolated fictional fixtures. Prefer the verified offline file runner with zero browser
  capabilities and no loopback exemption for script-free controls. Use the dedicated
  loopback harness for fictional server interactions. Report CAPTCHA and login walls for
  manual review.
- Bound loops, research budgets and stopping conditions. Allow at most two drafting repairs. Use
  cheap deterministic filtering before model calls. State-changing features require adversarial
  tests. Keep workspace tests and the [supply-chain
  checks](docs/agent-tools.md#build-test-and-qualification-commands) green.

## Required scope references

- **Models and learned procedures.** Use only Muse Glimmer 1.5 30B through Strata
  for new Smart Jobseeker inference, development and qualification until the
  maintainer changes that choice. Preserve Qwen profiles, history, measurements
  and stored selections. Never switch models to hide a failure. Read native
  settings from the registered, shared Strata controller. Never inject model
  tuning, sampling, output caps or seeds from this project, rebuild a launch
  profile or launch a fallback server. Preserve the private request pipe,
  validation, resource supervision and deadline. Verify the actual sampler,
  drafter and a default-rendered template after changes. Keep the architecture generic. See the [runtime contract](docs/RUNTIME_SETUP.md#strata-workspace-profile)
  and [case selection guide](docs/LOCAL_VISION_QUALIFICATION.md#choose-a-check).
  Verify a 262,144-token maximum in the saved Strata settings and live service.
  Check native rendering, actual use, xhigh reasoning and real text, vision
  and tool responses separately. Run GPU checks apart from other GPU workloads
  and builds. Report transcription, native agreement and completed journeys separately.
- **Sharing Strata.** Reuse the verified local instance. One model copy, one
  generating task and at most two waiting tasks across all projects. Read
  `/v1/telemetry` before sending. Count every reservation, including other clients.
  With 0, 1, 2 or 3 reservations, send at most 3, 2, 1 or 0 new tasks respectively.
  Require one effective slot, `max_queue=2` and `admission_limit=3`. Only Strata
  admits requests atomically. Respect a busy response. Never add a queue, start
  a competing server or unload someone else's instance. Keep at least 10% of
  Windows-visible physical RAM available, rounded up to whole bytes. Read actual
  available and total bytes before and during work. Stop owned work on pressure.
  Keep process commit, system commit and GPU observations separate. Follow the [native evidence
  requirements](docs/agent-tools.md#native-inference-and-form-qualification) and [runtime
  setup](docs/RUNTIME_SETUP.md). See the optional [local model
  qualification skill](.agents/skills/local-model-qualification/SKILL.md).
- **Browser, form and UI.** See [form perception](.agents/skills/form-perception/SKILL.md)
  for labels, groups, controls and rendered values. Bind observations and crops to the current
  frame and grade complete journeys against independent truth. Read the [headless and live
  browser rules](docs/agent-tools.md#headless-and-live-browser-rules) before browser
  qualification. Use the [interface contract](docs/design/2026-11-smart-jobseeker/README.md) for
  Smart Jobseeker. Preserve storage keys, protocols and crate identifiers when changing
  branding. Put shared styles in `workspace-theme.css` and pane sizing and appearance in
  `layout.js`. Use standard mouse-drag grips, functional settings and evidence-based status.
  Review screenshots as well as geometry at narrow widths and browser zoom. Run every
  `*-ui.test.js` after startup or script-global changes in `app.js`.
- **Build and package.** When Cargo.lock changes, regenerate and verify the
  [embedded license inventory](docs/agent-tools.md#embedded-rust-license-inventory)
  before building. Its digest covers even dependency changes with identical package lists.
  Use [the commands and
  boundaries](docs/agent-tools.md#build-test-and-qualification-commands) for Windows/MSVC, the
  verified private OpenSSL SDK, bounded tests and opt-in network suites. Keep WSL and Docker
  outside product requirements. Retain the web workspace and Windows tray as the shipped
  interface.

## Host ownership and cleanup

### Leave the host clean

- Choose storage by workload and the maintainer's preferences. Keep active
  inference models and performance-sensitive development inputs on fast
  storage. Use the designated bulk drive for old installations, archives,
  large test outputs and inactive models. Check where junctions and tool
  defaults actually write. Discover paths on each host. Avoid filling the
  system drive when a bulk drive is unavailable. Use judgment based on the
  workload and current headroom instead of fixed quotas.
- Resolve the checkout once and use the same physical path for builds,
  lint and tests. Alternating between a junction and its destination can
  trigger expensive native rebuilds even when both share one target folder.
  Point temporary files at the chosen work drive for the current process.
- Check what already exists before downloading, extracting or building again.
  Keep working agents, installers, environments, indexes, workflows and verified
  build caches across runs. Rebuilding them to recover a little space wastes
  time and often increases peak usage. Put reusable heavy outputs on the
  chosen bulk drive. Look for existing rollback trees before making another
  copy. Account for each physical tree once, including junction destinations.
  Reuse one verified read-only copy of each model, projector, SDK, browser
  and runtime wherever isolation permits. Never copy a checkout's existing
  build outputs, caches or past runs into a new test workspace. Never hard-link
  files that a test or installer may modify.
- Before a large run, estimate peak space including downloads, unpacking and
  parallel copies. Check actual free space, RAM and other active workloads.
  Treat the host as shared. When other projects are busy, defer heavy builds,
  model loads and benchmarks. Continue lightweight work, then recheck live
  headroom. Keep normal usage well below the 90% stop threshold.
  Reuse completed checks with unchanged inputs and run only one heavy job
  at a time. Never stop another project's processes to make room.
  Start small and review growth before repeating. Stop the owned workload
  if consumption is unexpected or threatens normal use of the computer.
  Keep incremental builds off unless cleanup is planned.
- Use process-local settings and private dependency folders. Do not scatter
  DLLs or tools into Windows folders, change global PATH, or leave background
  workers, services, tasks or startup entries behind during development.
- On success, failure, cancellation and resumption, account for the files and
  processes the run created. Keep the smallest useful evidence, including
  failures. Remove verified disposable copies once their consumers exit.
  Preserve user data, training inputs, checkpoints, unique evidence, shared
  dependencies and anything of uncertain ownership. Report leftovers.
- After large work, compare free space with the starting value. Use
  `python tools/audit_target_storage.py --run NAME` for one output directory
  under `target`. Omit `--run NAME` for the whole tree. Use `--all-sizes` for
  migration accounting. If a previous checkout remains beside a junction, use
  `--rollback ABSOLUTE_PATH --all-sizes` to measure it separately. Never
  add a junction's destination to the original drive's usage. Report the
  active physical path, any remaining rollback
  tree and the measured change in free space separately. Distinguish
  logical file sizes from physical allocation, including compression and hard
  links. Explain significant retained space and fix recurring growth at its source.

### Processes and system state

- Recheck ambiguous host actions against the conversation. Shutdown, restart, sleep, hibernation
  and sign-out each need fresh explicit instruction. Resuming a goal authorizes repository work.
- Record every owned process tree, browser/profile, server, worker, model, timer and background
  task with PID, creation time, executable and parent or containment identity. Prefer Windows
  Jobs with kill-on-close and an aggregate memory limit. Bound runtime, output, concurrency and
  memory, including workers, watchers, queues and caches. Watch host headroom. Release timers,
  listeners, handles, pipes and temporary profiles on success, error, timeout and cancellation.
  Await and verify actual tree exit, including interrupted tests. Retain partial evidence.
- Inventory pre-existing servers and models. Revalidate ancestry and identity before stopping
  servers or unloading models created by the task, including those started through a shared
  service. Process name, age and RAM use alone give insufficient ownership evidence. Hard-stop
  tests need an owned runtime or verified recovery and ownership. Reuse or gracefully stop idle
  repository development daemons. Check owned leftovers before declaring memory unavailable.
  Leave unrelated workloads and other repositories’ registrations intact. Ad-hoc development
  must avoid persistent services, scheduled tasks and startup entries. Installed features need a
  documented lifecycle.
- At checkpoints and after lifecycle changes, check owned survivors, unexpected registrations
  and available RAM. Use the [read-only host
  audit](docs/agent-tools.md#development-host-observations). Report unknown ownership, cleanup
  failures and unverified leaks. Document teardown and longer-running memory measurements
  separately.

## Detector findings

- Keep all security, dependency, secret, static-analysis and quality findings under detector
  control in dashboards, mirrors and local records. This includes suspected false positives,
  duplicates, accepted risks and currently unfixable findings. Never manually close, dismiss,
  resolve, ignore or suppress findings, including via API, edits, ignores, baselines,
  exclusions, analyzer removal or reduced scope.
- Fix the underlying source or configuration and rerun the detector. Use its confirmed automatic
  resolution as the fix record. Preserve historical evidence and reopen earlier manual closures
  when supported. Report inaccessible providers and unsupported transitions. Preserve real
  fixes. Leave unresolved findings visible with evidence and limitations for the user’s release
  decision.
