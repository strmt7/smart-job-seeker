# Repository source and assumptions audit

## Source inventory and review scope

The audit started from `bc9609025153ca41999b9c8eaad47e1e4b82c68d`. The private
inventory binds tracked paths, content hashes, physical line counts and Cargo
dependencies to that source. Its SHA-256 is
`aff3727a9cbd01f36a439ebee60c362bae0aa38d62e98af0fedb0719c738f4b6`.

| Scope | Files | Physical lines |
| --- | ---: | ---: |
| Whole tracked repo, including docs and assets | 1,269 | — |
| First-party source and configuration inventory | 824 | 250,442 |
| Vendored source and configuration inventory | 19 | 315,806 |
| Rust workspace packages | 16 | — |

The line counts include inline tests and machine-readable schemas. The
inventory covers the repository. Detailed reading and verification have
different levels of coverage. This checkpoint traversed the critical paths
in the current architecture and read the three policy package files in full.
The remaining first-party files have partial or pending line review. The
vendor files have separate integrity, license and integration obligations.
The inventory and passing checks alone do not establish line-by-line review
or release readiness. [Current architecture and source links](CURRENT_ARCHITECTURE_2026-11-21.md)

### November 26 runtime recheck

Commit `4d2c8091` has 1,432 tracked files. Since the initial audit, 127
commits changed 358 tracked paths, including 146 in the app, 27 in the
browser and 11 in inference. The full semantic index rejected its stale
snapshot. The refreshed 22-file runtime scope supplied current search results,
and exact source reads confirmed the relevant paths. The Git inventory
covers the wider change set. The rest of the line review remains in the
ledger below.

| Contract examined | Current result and review consequence |
| --- | --- |
| Windows hardware and native package | The RX 9070 XT ran Vulkan and the compiled ROCm qualification path. The latter verifies all runtime bytes and requires the native `gfx1201` identity before loading. The stock ROCm ZIP's dependency failure belonged to that runtime bundle. Keep the package diagnostic distinct from the card inventory. |
| Launch, memory and candidate identity | The owned process verifies its listener, model, projector and binary inventory. The launch receipt records backend and the argument hash. Native layer placement, Windows process memory and engine activity are separate observations. A production allocator profile also needs to bind its environment and preserve the qualified lifecycle. |
| Acceleration and native generation | Native timing validates token counts against each response. The short standalone benchmark reproduced the large speed gap on the community build, and the paired 64K runs established the device-local gain. Use the native rate for decode and the workflow duration for browser and document work. |
| Browser evidence and document scope | A wide chooser triggered a second read of the same overview. The separate current crop preserved control identity, one section caption and the full chooser. Independent final review still verified the same four entries and exact PDF. |
| Portability and ownership | Windows rejected the same verified runtime from a deeper install path. The launcher now recognizes that status and selects a shorter private location for the verified copy. The capture worker's own temp path can be deeper than the app-data directory. ROCm package assembly and supported installations still need clean-host evidence. |

Review new changes by boundary. Close R01 with an active-window residency
comparison at a different natural GPU load, matched native timings and
representative text, vision and final-review outcomes. Verify R02 and the
saved-form review gates on disjoint cases, including manual handoff. Use
the migration, discovery, installer and release sections of the execution
plan for the remaining package-wide pass. Keep the changed ranges, original
benchmark hardware attribution and unreviewed paths explicit.
[Radeon evidence](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md#same-build-public-reference-recheck) ·
[Scoped browser replay](../g1/SCROLLED_TEXT_READBACK_2026-11-25.md#wide-file-detail-follow-up) ·
[Implementation and review order](IMPLEMENTATION_2026-11-21.md)

The retained review ledger records full or traced line ranges and current
file digests for the initial 12 files. It is available at
`target/architecture-review-bc960902/source-ranges.private.json` in the audit
workspace. Its SHA-256 is
`46fdcaabea37cf718a6653e51b060c63679e2a1347a6009bb6f768174eb70b08`.

## Findings tied to current source

The table records the November 21 review. The native cutover supersedes its
shared-inference description. The later source review followed setup,
bundle and model verification, device selection, process ownership,
effective context and reasoning, native timing, saved-form session reuse,
Settings persistence and independent Windows GPU samples. The full source
inventory remains a coverage map for the unfinished component review.
[Updated runtime paths](CURRENT_ARCHITECTURE_2026-11-21.md#local-inference-and-evidence) ·
[Radeon source and measurements](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md#production-path-reviewed)

| Assumption examined | Observed result | Consequence for the redesign |
| --- | --- | --- |
| Each source has one effective permission row | The loader deserialized a vector and `lookup` returned the first match. The shipped entries were unique. In a conflicting registry, ordering could determine authority. The baseline package also declared a domain dependency its code never used. | The audit change rejects duplicate source IDs in either order and removes the unused dependency. A future reviewed permission should bind source, operation, route, evidence and policy version in one type. |
| One generic public HTTP gateway accounts for all outbound communication | `waypoint_net` handles public web fetches. Gmail and local model installation use narrow clients, inference has its literal loopback transport, and browsers have native request paths. | Inventory outbound permissions per lane. Review changes to each authority boundary. Keep arbitrary public fetches behind the shared gateway. |
| A responsive socket poller keeps all workspace requests responsive | The transport is bounded and nonblocking. The owner invokes a 6,901-line synchronous dispatcher and collects feature workers. Model inventory already uses a separate deferred path. | Keep the proven transport and shorten owner work. Extract feature contracts and move blocking operations off the fast control path with measurable admission and teardown. |
| A task ID provides restart recovery | Long-running features use different worker slots and completion stores. Wide search has checkpointed recovery. The reviewed form session is an in-memory owner value. | Persist an explicit run and input identity, leases, confirmed local progress and recoverable terminal evidence. Publish feature-specific recovery truth. |
| A registry permission or approved gesture is proof of browser containment | The reviewed fill and attachment routes have binding checks. They also inspect some network activity after a browser interaction. The isolated replay has a different egress boundary. | Distinguish public capture, offline candidate actions and future authorized delivery at the executor boundary. Retain manual handoff when isolation or state is unproved. |
| An archived document or completed model call proves the application is ready | The recorded flow needs native request/response and document identity, stable controls, readbacks and a final-row comparison. The latest runs establish completion on two recorded cases. | Keep independent unit, field and complete-workflow evidence. Extend the panel before promoting behavior across employers or templates. |
| Every task uses the same effective model context and reasoning | The private inference path checks ownership and effective runtime configuration. Other app work borrows a resident service. The current evidence binds particular profiles and workflows. | Publish one effective capability record across consumers. Qualify resource admission, cancellation and output with actual native settings. |
| Encrypted workspace storage makes all artifacts portable and private | The default Windows database uses SQLCipher and a DPAPI key envelope. Data directories include readable attempt evidence and may retain an old plaintext database. | Document each custody domain. Recover keys and workspaces explicitly. Test backup, migration and artifact reconciliation under interruption. |
| The launch URL is safe ordinary diagnostic text | The startup line carries the random workspace capability in its fragment. The UI needs the launch capability. Diagnostics can be retained. | Separate the sensitive handoff from ordinary logging and preserve compatibility for headless callers through an explicit launch channel. |
| A build or library test establishes the corresponding feature in the product | Two workspace packages have no direct or transitive normal dependency from `waypoint_web`. Packaged build evidence is separate from clean-host installation and complete user journeys. | Require normal-entry-point evidence for each advertised feature. Keep hosted, clean-host and release-candidate gates identity-bound. |

Evidence for the permission, transport and owner findings comes from the
registry, API authorization parser and main loop. The source audit records
design debt and observed properties. It does not dismiss or change any
detector finding. [Policy source](../../crates/waypoint_policy/src/lib.rs) · [Protocol parser](../../apps/web_app/src/http_server.rs) · [Owner loop](../../apps/web_app/src/main.rs#L9841) · [Gmail transport](../../apps/web_app/src/gmail_net.rs) · [Native loopback inference](../../crates/waypoint_inference/src/llama_cpp.rs)

## Review ledger

| Slice | Reviewed in this checkpoint | Remaining depth |
| --- | --- | --- |
| `waypoint_policy` package | All tracked manifest, source, tests and shipped permission rows. Callers of the loader were located and the built-in registry remains unique. | Continue auditing how callers bind site review to route and effect. |
| App startup, local protocol and scheduling | Startup, request parser, dispatcher extent, owner maintenance, inventory and shutdown entry points. Began auditing workspace capability exposure. | Review every route contract and its UI caller, each task and cancellation branch, buffer/error paths and every startup platform branch. |
| Domain, applications, browser and rehearsal | State transition and grant fields, library submission entry point, reviewed form and Gmail route boundaries, browser declarations, selected source and rehearsal process boundaries. Existing native and local-model evidence ties specific cases. | Continue per-module review of field/action identity, transport replays, extraction, adapters, submission recovery, learning and all grading branches. |
| Store, sealing and workspace | Main schema groups, encrypted open and migration, workspace lock, restricted DB workers, typed approval and correction entry points. | Review full migration history, DB operations, backups, path ownership, schema compatibility, attempt commit and recovery at each interruption point. |
| Discovery connectors, network, research and ranking | Actual provider routing, public gateway and policy callers, discovery/ranking/fit boundaries and duplicate indexing ownership. | Review all network adapters and privacy paths, stale/degraded state accounting, exact evidence admission, hard constraints and false merges. |
| Documents and inference workers | Ingestion and converter boundaries, independent local document checks, candidate snapshots, private and borrowed inference, runtime ownership and effective configuration evidence. | Verify all edit, conversion, render, ATS, attachment, typed model and process cleanup paths. Extend source-to-artifact comparison to unfamiliar documents. |
| User interface, packaging and release | Sidebar/API wiring sample, app asset layout, Windows build/installer/runtime entry points, workspace and hosted validation contracts. | Read all feature modules, settings, UI state and resize paths. Review every installer action, license delivery, dependency check and hosted proof. |
| Other workspace packages, tests, scripts and vendored sources | Tracked inventory, direct-dependency graph and build scope. Examined selected fixtures used by current runs. | Review reusable package contracts, all fixture expectations and build/verification scripts. Check vendor pin, patch, license and supported-build evidence separately. |

Record a file or range as reviewed only after reading the current code and
checking its callers, failure behavior, owned resources and tests. Store the
range and content digest. Tests, generated indexes and semantic search can
route and verify work. They do not replace source review. Newly changed
source invalidates the corresponding recorded range until rechecked.
[Implementation and review order](IMPLEMENTATION_2026-11-21.md)

## First migration boundary

The current source-copy and recorded-preview routes share a start block.
It validates a new task ID, the selected job and the relevant user options.
The worker path stages selected inputs and records `source_capture_started`
in an attempt before spawning. Keep that evidence and the existing stale
profile and fact checks when adding a durable run. `TASK` and `COMPLETED`
are process-local slots. `pending` projects them and `cancel` sets a signal.
The current caller of `job_capture::poll` is the status route. `poll` collects
the result and calls `finalize`. This makes unattended terminal collection and
lost-client recovery specific cutover tests. An acknowledgement of the stop
signal remains distinct from a worker exit and durable terminal commit.
[Start and status routes](../../apps/web_app/src/main.rs#L3444) · [Worker launch and collection](../../apps/web_app/src/job_capture.rs)

The follow-up review traced the original attempt snapshot, create-only summary publication, history and details readers, replay admission, workspace lock and migration boundary. These paths share the requirements in the [saved-form cutover](SAVED_REHEARSAL_CUTOVER_2026-11-21.md). That plan is pending implementation and qualification.

## Checks in this checkpoint

The duplicate-registry regression passed for both orderings. The Windows
workspace passed 1,519 tests, with 656 ignored. Formatting, warnings-denied
Clippy and the Windows build passed. The changed package no longer declares
an internal domain dependency. Local links and the existing R01–R14 IDs
passed validation.

Ten current-state diagrams and three target diagrams parsed with Mermaid
12.2.0 and rendered in an owned headless browser with zero external
requests. The initial renderer checks exposed a narrow preview container.
The final verification used the full document viewport and a vertical flow
for the longer process maps. The final host audit found zero matching
processes or registrations and zero shared resident models. Windows boot
time stayed unchanged, and no new firewall event matched the tested work.

| Private evidence | SHA-256 |
| --- | --- |
| Windows workspace and policy regression | `0bd0da276bb06160bd9577ed9565646f1109509f8634e6e6568dc1dedfc77ce7` |
| Diagram syntax checks | `a95ade6e8a5681dcc4f7892b9bf215bc3c136ff94e06725010c7935a7289f0bb` |
| Headless diagram render receipt | `07c5a0f4f211e81770a5cdadc18b66b9ca345413c242ab92b4ee5769ec2be564` |
| Final host inventory | `872397d2edffdd59286b95b6a1cfa3451fba2ba8d74679fda5f3866c5ef15b7a` |

## Primary research and decisions

These pages were read successfully through the isolated public research
provider. Captures retain the exact URL, HTTP status, source text and
provider version. The evidence below supports the listed design decisions.
It does not qualify the app's implementation. The capture index SHA-256 is
`a04c8597c850decdfc9c2163fa08cf639e54f63e70be72d799d910d8c830eeb2`.

| Reference | Applied design decision | Native capture SHA-256 |
| --- | --- | --- |
| [C4 diagrams](https://c4model.com/diagrams) | Keep system, process and dynamic workflow views at useful levels. | `79f0b3565d232e6bb0439b7343dca5161d8c3a38d5b57266f1f6f8cdfbab9337` |
| [HTTP semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.1) | Safe-method semantics do not prove the absence of server-side effects. Keep delivery authority separate from public reads. | `5090a871a33a7b8c3614b5bd5875a1867565d7724745b6efb446cda28b97ac7a` |
| [Playwright network guidance](https://playwright.dev/docs/network) | Treat interception, including service-worker visibility, as observation with a limited scope. Require isolation evidence for candidate actions. | `38a8541aec1349f6e40248a195a8fdb6e0db77225e5f90de29dd5afc5cb6c8c2` |
| [AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) | Constrain Windows resource and network capabilities independently of the browser action classifier. | `13ae91b8afee628768f67825a7fa5b0d2931c5a4184fb8730af0fcd39c2a4835` |
| [Durable activities](https://docs.temporal.io/activities) | Use explicit idempotency and retry rules in the local workflow ledger and keep uncertain effects in review. | `a1528af09fe4123200811148429a2eb85915498f90c0eb534f706312fe392f26` |
| [SQLite WAL](https://sqlite.org/wal.html) | Bind concurrency and backup design to the actual journal mode, one-writer constraint and supported local volume. | `90a2d0b026ffe38fa60e5cad0a3e7439bfaa7e6cb0df737b9a73cfb3ee08bf7d` |
| [Tokio blocking work](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) | Treat cancellation of a Rust waiter and exit of the underlying blocking workload as separate evidence. | `e82cff53a7465d84e9ed8febf2da1a512ac96456106a59e5e712e46f1afea9d4` |
| [Ollama context length](https://docs.ollama.com/context-length) | Record effective allocation and placement before interpreting a context setting as a usable or higher-quality default. | `b60d53b07782e6a639b5e9a4e217e37870644417d73418265f8805d9cf2d87a1` |
| [BrowserGym](https://arxiv.org/abs/2412.05467) | Standardize observations and actions so comparative cases measure the same tasks. | `b216460d2ce0219ed439449f8d47dc92fa0559ceb77695ac4c2b88c5f2bcc6f1` |
| [WebArena-Pro](https://arxiv.org/abs/2611.17955) | Include varied, stateful and multimodal workflows in a reproducible held-out panel. | `3fab6223e53d54e4483ba4c2f578afb82eb1f740a0f08a40a1a4a13b3d126a4c` |
| [JobPosting guidance](https://developers.google.com/search/docs/appearance/structured-data/job-posting) | Use publisher fields as signals. Verify the current listing and application channel separately. | `b136170ffdbd8088f37981c3d30de0f424bb8030783dc8161552f952fec12f7c` |
| [DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) | Qualify workspace storage and portable backup under different key and user assumptions. | `ecaf4676f1ca7c500ff4308b8e7d9057f3ac90b9c20f88a8cc255167ee5499f8` |
| [Mermaid validation](https://mermaid.js.org/config/usage) | Verify graph syntax independently of visual presentation. | `5a6819c667101c79c1225b0ac34675511de35ed946982ec817b7fbbffb1eb64d` |
