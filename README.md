# Smart Jobseeker

[![Codecov](https://img.shields.io/codecov/c/github/strmt7/smart-job-seeker?label=Codecov&logo=codecov)](https://codecov.io/gh/strmt7/smart-job-seeker)
[![cocoindex-code](https://img.shields.io/static/v1?label=&message=cocoindex-code&color=555&logo=github&logoColor=white)](https://github.com/cocoindex-io/cocoindex-code)
[![caveman](https://img.shields.io/static/v1?label=&message=caveman&color=555&logo=github&logoColor=white)](https://github.com/JuliusBrussee/caveman)
[![crawl4ai](https://img.shields.io/static/v1?label=&message=crawl4ai&color=555&logo=github&logoColor=white)](https://github.com/unclecode/crawl4ai)

Smart Jobseeker is a Windows-first job-search and application-assistance
prototype. Its Rust backend serves a local web workspace and runs Qwen 3.8 27B
through an owned llama.cpp process for qualification review, search planning,
job-fit assessment, duplicate review, listing extraction and contact advice,
application page assessment and link ranking, initial and post-navigation form
mapping, targeted control review, choice advice, whole-form visual review,
saved-history field advice, answer and document drafting, template tailoring
and PDF review. Saved-form rehearsals share one owned llama.cpp session for
planning, screenshot inspection and final review. The runtime cutover record
links the historical trial code and its results. [Cutover record](docs/g1/NATIVE_QUALIFICATION_CUTOVER_2026-11-25.md)
The [application workflow checkpoint](docs/g1/UNMARKED_ARCHIVED_DROPDOWN_2026-11-20.md)
records review outcomes and the scope of current verification.

The [2 December release status and implementation plan](docs/RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)
records verified workflows, outstanding gates and the Windows qualification
commands. The [execution plan](docs/STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)
and [active queue](docs/ACTIVE_DEVELOPMENT_PLAN.json) retain the full acceptance criteria. The
[architecture review](docs/ARCHITECTURE_REVIEW_2026-12-01.md) explains the
current design decisions and verification priorities. See the
[interface contract](docs/design/2026-11-smart-jobseeker/README.md) for layout and
resizing behavior. Representative workflows, clean-host installation and
[long-context model quality](docs/g1/QWEN_256K_CONTEXT_2026-11-17.md) still need
release qualification.

[Saved-page controls](docs/PUBLIC_FORM_OUTLINES.md) show observed labels and
question groups under a job's page-copy details and application records.
Missing states and incomplete coverage remain explicit; this view does not
enable application filling or submission.

[Answer preparation](docs/SAVED_QUESTION_DRAFTS.md) can use saved text questions
with reviewed qualifications and the existing local-model drafting pipeline.
Drafts retain source bindings and separate files in each application record;
changed supporting information is shown explicitly.

## Quick start

For a fresh checkout in a cloud coding environment, see [Cloud development](docs/CLOUD_DEVELOPMENT.md).

On Windows, build the local web prototype from the repository root:

```powershell
./apps/web_app/scripts/build-windows.ps1
./target/debug/waypoint_web.exe
```

**Using the workspace without a GPU.** Save a job, shortlist it and upload
the PDFs you want to use. Prepare a local email draft for that role. Reopen
its application history to check the recipient and download the saved draft.
Archiving a job keeps its stage and files. In Job details, you can check
availability for saved Jobicy listings, compare two saved jobs and open the
kept listing from a confirmed match. In Settings → Storage, download a
JSON tracker of all saved jobs, including archived roles. These steps
work before model setup.
Fit assessment and AI drafting require a checked local model.
[Workspace backup and restore](docs/RUNTIME_SETUP.md) · [Verified workflows](docs/RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md) · [Saved-job comparison](docs/g1/CPU_DUPLICATE_REVIEW_2026-12-02.md)

The build helper requires Rust and MSVC build tools; when no compatible OpenSSL developer installation is found, it can download and extract a pinned package into the local build cache. See [the web prototype instructions](apps/web_app/README.md) for dependencies, packaging, data storage and limitations. Smart Jobseeker has no application submission or application-email sending feature. However, a website can submit or transmit data in response to form interactions, including a button that does not look like submit. The prototype cannot yet prevent all such behavior; do not interact with real application forms when an application must not be sent. Draft preparation and an explicit fixed Gmail self-test are available.

## Workspace layout

| Crate | Role |
|---|---|
| `crates/waypoint_domain` | Claims, amounts, application-state machine, one-use approval grants |
| `crates/waypoint_policy` | Source permission registry (per-operation: discover/read/prefill/upload/submit/confirm) |
| `crates/waypoint_store` | SQLite store, transactional migrations, backup/restore, reversible alias graph |
| `crates/waypoint_search` | Hard constraints (unknown != pass), identity/dedup, freshness, lexical matching, coverage reports |
| `crates/waypoint_connectors` | Greenhouse/Lever/Ashby public ATS parsers + SSRF-guarded discovery plans |
| `crates/waypoint_research` | Bounded research runs (query/fetch/verification budgets; PII-in-query refused) |
| `crates/waypoint_inference` | Inference trait, capability probe, resource scheduler (13-budget defaults) |
| `crates/waypoint_materials` | Semantic document tree, evidence validation, **correction propagation**, DOCX/Typst export, answer library |
| `crates/waypoint_applications` | Preflight, one-use grants, durable journal, receipt qualification, uncertain-state recovery, typed form mapping, manual fallback |
| `crates/waypoint_lifecycle` | Consent-scoped inbox, timeline reconciliation, calendar checks, CRM, interview practice, offers, analytics, review sharing |
| `apps/web_app` | Local web interface and Windows tray entrypoint |

The earlier native GUI packages were retired in favor of `apps/web_app`; their
source remains in Git history through `b166ea93`. Current builds use the local
web interface and Windows tray, without a separate native GUI.

## Product principles (enforced in code, not prose)

1. **Corrections propagate.** Every artifact sentence cites claims; correcting a fact identifies every affected document, answer and pending application — and never rewrites an already-submitted packet.
2. **No misleading application states.** Prepared is not submitted; a click is not confirmed delivery; a timeout is Uncertain, not failure; automatic retry after an ambiguous external write is structurally forbidden.
3. **Unknown is not pass.** Salary, sponsorship and language constraints fail or stay unknown explicitly; empty result sets never silently weaken constraints.
4. **A model cannot authorize anything.** Only explicit user gestures create grants; grants are one-use and hash-bound to packet + form schema + destination; sensitive form fields require the user's own fresh answers.
5. **Honest coverage.** The app reports which sources it searched, which failed, and what is stale — with denominators.
6. **Local and private.** Local model + local store by default; telemetry does not exist; queries carrying candidate PII are refused at the policy layer.

## Historical quality gates recorded on real hardware

- qwen3.5:9b on AMD RX 9070 XT (16 GB): 13.23 GiB VRAM, zero CPU offload, ~77 tok/s, structured output + reasoning pass — `docs/g1/QUALIFICATION.md`.
- Historical test, audit and dependency results are recorded in `docs/g6/RELEASE_READINESS.md` and its SBOM. These records do not prove the current checkout passes those checks.

## Documentation

- [Development agent tools and measured coverage](docs/agent-tools.md).
- Research/design handoff: `docs/waypoint-handoff/` (competitive atlas, Rust blueprint, 40-screen UI spec, schemas, fixtures).
- Gate evidence: `docs/g0/`, `docs/g1/`, `docs/g6/`.
- Honest limits: `KNOWN_LIMITATIONS.md`.

## License

MIT. Dependencies: permissive licenses only (enforced by `cargo deny`; see `deny.toml`). The research handoff package retains its own attribution and reuse terms under `docs/waypoint-handoff/`.
