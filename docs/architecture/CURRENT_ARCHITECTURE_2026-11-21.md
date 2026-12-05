# Smart Jobseeker architecture at the November 21 checkpoint

Historical line-specific references in this evolving document point to
the reviewed commit; current owner links use file paths.

This map was drawn from `bc9609025153ca41999b9c8eaad47e1e4b82c68d`.
The native runtime and durable saved-form paths below were revised on
November 26 after checking their normal entry points.
Qualification scope and the remaining source review are recorded separately.
[Source and assumptions audit](SOURCE_AUDIT_2026-11-21.md) ·
[Windows runtime setup](../RUNTIME_SETUP.md#runtime-lifetime) ·
[December workspace update](#december-2-workspace-architecture)

## System context

```mermaid
flowchart TB
    User[Applicant]
    subgraph Host[Windows user session]
        Tray[Smart Jobseeker tray]
        UI[Workspace in default browser]
        App[waypoint_web local control process]
        Store[(Encrypted workspace)]
        Records[(Application evidence folders)]
        Workers[Owned browser and document workers]
        Model[App-owned llama.cpp process]
        Tray -->|Open workspace or exit| App
        UI -->|Authenticated loopback API| App
        App --> Store
        App --> Records
        App -->|Scoped inputs and work requests| Workers
        App -->|Literal loopback inference| Model
        Workers -->|Private rehearsal inference| Model
    end
    Public[Public employers ATS boards and web search]
    Mail[Gmail account endpoints]
    Packages[Pinned runtime distribution sources]
    User --> Tray
    User --> UI
    App -->|Public reads through policy and fetcher| Public
    Workers -->|Public capture lane only| Public
    App -->|Account setup inbox and fixed self-test| Mail
    App -->|Approved runtime setup| Packages
```

The executable owns the loopback workspace and can open the default browser.
The Windows tray reopens the workspace or signals exit. The product's
automatic form workflow acts on saved copies. The app exposes separately
reviewed fill and attach routes, and a website's scripts can have side
effects during those interactions. Keep real application forms outside
development action tests. The Gmail application path creates a local packet
and can rehearse SMTP with a simulated transport. The real connectivity test
requires an explicit gesture and sends a fixed message to the connected
account itself. [Entrypoint and routes](../../apps/web_app/src/main.rs) · [Tray](../../apps/web_app/src/tray.rs) · [Self-test](../../apps/web_app/src/gmail_self_test.rs)

## Processes and ownership

```mermaid
flowchart TB
    subgraph App[Smart Jobseeker executable]
        Main[Main thread startup tray shutdown]
        Owner[Workspace owner thread]
        Mio[Mio poll and bounded HTTP transport]
        Router[serve_request dispatcher]
        Poll[Background collection and idle maintenance]
        Pending[Deferred model inventory waiters]
        Slots[Per-feature task slots]
        Index[Duplicate index background connection]
        Main -->|Spawn and join| Owner
        Owner --> Mio
        Owner --> Router
        Owner --> Poll
        Owner --> Pending
        Owner -.->|Dedicated restricted connection| Index
        Router --> Slots
        Poll --> Slots
    end
    DB[(Workspace database)]
    subgraph Owned[Owned child workloads]
        Capture[Same executable page-copy worker]
        Browser[Headless Chromium controlled by CDP]
        Isolated[AppContainer replay with private pipes]
        Documents[Private Python and Office workers]
        PrivateModel[Verified llama.cpp process in Windows Job]
        Capture --> Browser
        Capture --> Isolated
        Capture -->|One model session per rehearsal| PrivateModel
    end
    Slots --> Capture
    Slots --> Documents
    Slots -->|Native Settings check and other model work| PrivateModel
    Owner --> DB
    Index --> DB
    Isolated -->|Typed results and archived evidence| Capture
    Capture -->|Result file and bounded receipt| Slots
```

The workspace binds `127.0.0.1` on an ephemeral port and creates a random
32-byte capability. The startup URL exposes that token in a fragment. The
client sends `X-Workspace-Token` and the server checks the exact Host and any
nonempty Origin for protected requests. Static GET assets use a separate
allowlist. The transport allocates bounded connection, request, response and
I/O budgets. It validates headers before assigning a connection to ordinary
work or to the two reserved control slots. Workspace status and small Stop
commands have their own response budget inside the overall 96 MiB buffer
cap. One owner thread invokes handlers and collects task results.
Dedicated workers own some longer operations and restricted database
connections. The file worker reads dashboard snapshots and document downloads
on a read-only connection. It also seals and atomically commits authenticated
document uploads on a scoped writer while the owner keeps the workspace lock.
Duplicate reviews use the same file worker to page saved pairs by listing ID.
The owner has explicit shutdown calls for feature workers.
[Startup and owner loop](../../apps/web_app/src/main.rs) · [HTTP transport](../../apps/web_app/src/http_server.rs) · [Deferred inventory](../../apps/web_app/src/inventory_read.rs)

The source-copy worker is a subprocess of the same executable. Its framed
request arrives on stdin, and stdout carries a bounded result receipt. The
worker selects the public capture or recorded rehearsal path and the parent
rechecks the result's identity. The worker starts its own limited llama.cpp
process tree for a model-enabled rehearsal. The manual-review pathway can
retain browser evidence when inference admission fails. Settings and other
model tasks also use their own verified native session. Whole-product shutdown
and busy-host coverage remain release gates.
[Worker](../../apps/web_app/src/job_capture.rs) · [Runtime start and stop](../../apps/web_app/src/runtime_start.rs) · [Recorded preview](../../apps/web_app/src/recorded_preview.rs)

### Local inference and evidence

```mermaid
flowchart LR
    Selection[Sealed model selection and pinned runtime catalogue]
    Setup[Verify runtime inventory and GGUF pair]
    List[Bounded llama.cpp device probe]
    Job[Owned model process with Job commit cap and host RAM guard]
    Request[Text and image requests]
    Native[Owned loopback listener and verified native context]
    Windows[Windows process GPU memory sample]
    Finish[Verify process exit and port release]
    Result[Bound result and historical Settings check]
    Selection --> Setup --> List --> Job
    Request --> Native
    Job --> Native
    Native -->|Reasoning and native decode timings| Finish
    Job -->|PID and creation identity| Windows
    Windows -->|Optional observation| Finish
    Finish --> Result
```

The device listing supplies the selected adapter and its startup capacity
estimates. Settings reports that selection and a Windows GPU memory sample
separately. Workflow receipts bind the verified bundle and stable launch
arguments as well as the weights, projector and effective profile. The
runtime path uses a private environment. Controlled allocator comparisons
also retain their test source and environment because the argument hash alone
does not identify environment settings. GPU activity and model layer placement
have independent native and Windows evidence in the Radeon benchmark.
[Native owner and receipt](../../apps/web_app/src/llama_cpp_runtime.rs) ·
[Native request and timing validation](../../crates/waypoint_inference/src/llama_cpp.rs) ·
[Radeon evidence](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md)

## Crate boundaries

The graph highlights runtime layering. The table lists all direct internal
runtime dependencies reported by Cargo metadata, including declared optional
dependencies. Development dependencies have their own scope. [Workspace manifest](../../Cargo.toml)

```mermaid
flowchart TB
    Web[waypoint_web]
    Workspace[waypoint_workspace]
    Browser[waypoint_browser]
    Research[waypoint_research]
    Store[waypoint_store]
    Apps[waypoint_applications]
    Materials[waypoint_materials]
    Discovery[waypoint_connectors and waypoint_search]
    Policy[waypoint_policy]
    Net[waypoint_net]
    Inference[waypoint_inference]
    Seal[waypoint_seal]
    Domain[waypoint_domain]
    Lifecycle[waypoint_lifecycle]
    Core[smart_job_core]
    Web --> Workspace
    Web --> Browser
    Web --> Research
    Web --> Inference
    Workspace --> Store
    Workspace --> Materials
    Workspace --> Apps
    Workspace --> Discovery
    Workspace --> Net
    Browser --> Apps
    Browser --> Net
    Browser --> Policy
    Research --> Inference
    Research --> Policy
    Materials --> Inference
    Net --> Discovery
    Discovery --> Policy
    Store --> Seal
    Apps --> Domain
    Materials --> Domain
    Store --> Domain
    Policy --> Domain
    Lifecycle --> Domain
```

| Package | Direct internal runtime dependencies |
| --- | --- |
| `smart_job_core` | None declared |
| `waypoint_domain` | None declared |
| `waypoint_inference` | None declared |
| `waypoint_seal` | None declared |
| `waypoint_policy` | Domain |
| `waypoint_search` | Domain |
| `waypoint_store` | Domain, seal |
| `waypoint_connectors` | Domain, policy, search |
| `waypoint_net` | Connectors |
| `waypoint_research` | Domain, inference, policy |
| `waypoint_materials` | Domain, inference |
| `waypoint_applications` | Connectors, domain |
| `waypoint_browser` | Applications, domain, net, policy |
| `waypoint_workspace` | Applications, connectors, domain, inference, materials, net, policy, seal, search, store |
| `waypoint_lifecycle` | Domain |
| `waypoint_web` | Applications, browser, connectors, domain, inference, net, policy, research, search, store, workspace |

`smart_job_core` and `waypoint_lifecycle` have no incoming edge from the app's
runtime dependency graph. Their workspace tests establish library behavior.
Product integration needs evidence from an app command, its state, and UI.

## A workspace request

```mermaid
sequenceDiagram
    participant UI as Workspace browser
    participant IO as Bounded HTTP transport
    participant Owner as Workspace owner
    participant Task as Feature worker
    participant Store as Workspace and attempt records
    UI->>IO: Load allowed assets from the loopback origin
    UI->>IO: API request with workspace token
    IO->>IO: Check Host frame size token and Origin
    IO->>Owner: Complete authenticated request
    alt Immediate handler
        Owner->>Store: Read or update current workspace state
        Owner-->>IO: Result independently bounded by transport
    else Background operation
        Owner->>Task: Start relevant worker with selected inputs
        Owner-->>IO: Task identifier and current status
        Task-->>Owner: Result through task-specific channel or file
        Owner->>Store: Collect and persist where that path supports it
        UI->>IO: Poll status or request cancellation
        IO->>Owner: Locate the task and current authority
        Owner-->>IO: Running completed stopped or failed
    end
    IO-->>UI: Same-origin response
```

The main dispatcher contains 216 distinct literal API path strings across
6,901 physical lines in this source snapshot. Those strings include repeated
references and aliases. The measurement locates a change boundary and does
not count product capabilities. The UI assembles shared state through local
JSON requests and follows separate task IDs. Several workers implement their
own polling, cancellation, persistence and restart rules. The documented
wide-search checkpoint recovers incomplete state after a restart. [Dispatcher](https://github.com/strmt7/smart-job-seeker/blob/c51531e8debf5affb5a21d95b446bab0c1b3f203/apps/web_app/src/main.rs#L2785) · [Web client](../../apps/web_app/web/app.js) · [Search batch](../../apps/web_app/src/web_search_batch.rs)

## Data and custody

```mermaid
flowchart LR
    Settings[Per-user control directory]
    Profile[Workspace directory selector]
    Secret[Windows DPAPI]
    Key[workspace-key.dpapi]
    Lock[Exclusive workspace lock]
    subgraph Database[Default Windows SQLCipher database]
        Jobs[Jobs observations aliases duplicates]
        Facts[Candidate profile documents claims]
        Records[Packets grants submission and mail journals]
        Search[Ranked fit capture and search metadata]
    end
    Old[(Retained legacy plaintext database if migrated)]
    Files[(Local application evidence folders)]
    Settings --> Profile
    Profile --> Lock
    Secret -->|Protect per-workspace key| Key
    Key -->|Open workspace database| Database
    Old -->|Validated staged migration| Database
    Jobs --> Records
    Facts --> Records
    Facts --> Search
    Records -->|Bind selected artifacts and evidence| Files
```

The default workspace and control directories sit under the Windows user
profile. The default Windows SQLCipher build checks the workspace lock, opens
the key through DPAPI and refuses an existing encrypted database with a
missing key. The plaintext migration validates a staged encrypted database
before it selects the new path. It retains the original file. Some sensitive
rows also have an authenticated, versioned sealing envelope. The attempt
folders include user-readable files and therefore have a different custody
requirement from the database. [Workspace selection](../../apps/web_app/src/storage_settings.rs) · [Encrypted open and migration](../../crates/waypoint_workspace/src/encrypted.rs) · [Migrations](../../crates/waypoint_store/src/lib.rs) · [Sealing](../../crates/waypoint_seal/src/lib.rs) · [Attempt records](../../apps/web_app/src/attempt_record.rs)

## Finding and ranking jobs

```mermaid
flowchart TB
    Intent[User search and constraints]
    Planner[Local query planning]
    Boards[Public ATS board connectors]
    Web[Configured wider-web provider]
    Fetch[Policy bounded fetching and verification]
    Normalize[Posting and route observations]
    Store[(Jobs aliases and duplicate candidates)]
    Rank[Constraints and deterministic ranking]
    Fit[Separate local-model fit assessment]
    List[Ranked job list and source status]
    Intent --> Planner
    Intent --> Boards
    Planner --> Web
    Boards --> Fetch
    Web --> Fetch
    Fetch --> Normalize
    Normalize --> Store
    Store --> Rank
    Rank --> List
    Store --> Fit
    Fit --> List
```

Board discovery and wider-web search are separate observed paths. The wider
path accepts an explicit provider, retains pauses and failures, and supports
recoverable batch progress. A job observation can be fresh or stale and its
actual application route can still need verification. Hard constraints
preserve `Unknown`. The duplicate index and possible-duplicate holds affect
job selection independently of fit. The model-based fit task supplements
ranking with scoped evidence. Product-wide calibration and duplicate recall
remain open. [Search planning](../../apps/web_app/src/search_planner.rs) · [Web search](../../apps/web_app/src/web_search.rs) · [Workspace discovery](../../crates/waypoint_workspace/src/lib.rs) · [Search predicates](../../crates/waypoint_search/src/lib.rs) · [Fit task](../../apps/web_app/src/fit_task.rs)

### Search and listing task contracts

Each asynchronous start returns a task ID when work is admitted. Status
requests carry that exact ID. The browser keeps it through an interrupted
reply and can collect the existing result again. In-memory receipts remain
available for the lifetime of the app process and the owner's cache entry.

| Workflow | Start inputs | Status and recovery |
| --- | --- | --- |
| Search phrase planning | The owner reads the saved profile and reviewed qualifications in one snapshot. | `running`, `complete`, `cancelled`, `failed`, or `stale`. A complete plan carries its input digest and evidence coverage. A stale plan's saved inputs changed, so the browser clears that task reference and asks for fresh phrases. [Planner HTTP owner](../../apps/web_app/src/search_plan_routes.rs) |
| Single web search | Provider and query, with an optional freshness preference and plan digest. Admission can defer a query while its provider is paused. | `running`, `complete`, or `failed`, with provider pause details when applicable. Pending lookup can discover a running or unread search. An exact saved task can replay its current result. [Web search HTTP owner](../../apps/web_app/src/web_search_routes.rs) |
| Board discovery | An ordered list of source and board pairs, with an optional plan digest or a saved role tied to one board. The tab serializes start and recovery. | `running`, `complete`, or `failed`, with board reports and counts. The owner saves progress with each import. On reload, the tab first tries its saved task. The tab saves an admission ID before the first request, follows that exact ID on an interrupted acknowledgement, and recovers an earlier saved receipt before another start. A version-three checkpoint binds the ordered targets, plan and selected listing to the latest durable admission. Legacy version-one and version-two checkpoints remain readable. Stop is bound to the displayed task and lets the current fetch deliver its report within the existing deadline. Status collection proceeds during dashboard reads, and overlapping updates share a follow-up refresh. Ranked pages proceed without a full snapshot. [Board HTTP owner](../../apps/web_app/src/discovery_routes.rs) |
| Listing inspection | Public HTTPS listing URL and optional search context. | `running`, `complete`, or `failed`. A complete receipt names a saved role or explains why the page needs manual review. The tab can collect the retained receipt after the active slot clears. [Listing inspection HTTP owner](../../apps/web_app/src/listing_inspection_routes.rs) |
| Application route check | Exact saved job ID, optional original-source route selection, and optional permission to follow one external destination. | `running` or `complete`. A complete receipt can report `current: false` when the saved role or route changed. Only current evidence carries the listing identity and revision. The selected-listings queue owns its own check during reload. [Application check HTTP owner](../../apps/web_app/src/application_check_routes.rs) |

## Documents and candidate material

```mermaid
flowchart TB
    Input[Profile instructions and uploaded documents]
    Extract[Local DOCX PDF or text extraction]
    Facts[Reviewed candidate claims and career history]
    Job[Selected job and retained source]
    Draft[Template or document draft and edits]
    Convert[Local PDF conversion or PDF edit]
    Read[PDF extraction ATS and visual checks]
    Evidence[Versioned artifacts and review state]
    Select[Explicit candidate snapshot and selected PDFs]
    Input --> Extract
    Input --> Facts
    Extract --> Facts
    Facts --> Draft
    Job --> Draft
    Draft --> Convert
    Convert --> Read
    Read --> Evidence
    Evidence --> Select
    Facts --> Select
```

These components are available through several preparation routes. DOCX and
PDF editing, conversion and visual inspection have separate evidence and
failure states. The automatic rehearsal admits selected, checked artifacts
and a candidate snapshot with scoped reviewed facts. Changes to supporting
information invalidate applicable drafts and approvals. Representative
source-to-PDF-to-application testing is still needed across templates,
languages, scanned inputs and cover letters. [Extraction](../../apps/web_app/src/document_extract.rs) · [Conversion](../../apps/web_app/src/document_convert.rs) · [Visual review](../../apps/web_app/src/document_visual.rs) · [Candidate snapshot](../../apps/web_app/src/rehearsal_candidate.rs) · [Correction propagation](../../crates/waypoint_materials/src/propagation.rs)

For standard Latin PDF fonts with explicit encoding differences, the
stream editor checks the glyph names for the selected replacement bytes
before writing. A known mismatch with a requested ASCII letter or digit
returns manual review. The post-edit render and text checks still cover
the affected page and verify the surrounding area. [Stream editor](../../apps/web_app/src/pdf_stream_edit.py) · [PDF edit verification](../../apps/web_app/src/pdf_edit.py)

## Archived application workflow

```mermaid
sequenceDiagram
    participant UI as Workspace user
    participant Capture as Public source capture
    participant Archive as Saved resources and receipts
    participant Runner as Isolated replay browser
    participant Planner as Local planning
    participant Vision as Blind visual inspection
    participant Review as Attempt evidence and final review
    UI->>Capture: Select a job and save a public page copy
    Capture->>Capture: Check source permission URL and observations
    Capture->>Archive: Save observed resources and request identities
    UI->>Runner: Rehearse with selected saved inputs
    Archive->>Runner: Serve the recorded origin and document resources
    Runner->>Planner: Native controls current scope and selected facts
    Planner-->>Runner: Typed suggestion or need for review
    Runner->>Vision: Inspect target image without expected answer
    Vision-->>Runner: Observed label scope and widget
    Runner->>Runner: Recheck identity apply locally and reread values
    Runner->>Vision: Transcribe visible value for independent comparison
    Runner->>Review: Retain field and image evidence
    alt Recorded transition is proved
        Runner->>Archive: Match archived response and native document commit
        Runner->>Planner: Inspect the next document or section
    else Missing state or unsupported control
        Runner->>Review: Stop with specific manual review status
    end
    Runner->>Review: Compare declared final rows with verified entries
```

The supported archived route checks matching resource hashes, native document
identity and visual evidence. Conditional replacements require a new schema.
The actor can reuse verified career context at a proved transition. The final
review independently compares the displayed terminal and stored entries. The
scope includes fictional qualifications for multiple layouts and real public
capture observations. It leaves arbitrary employer-side behavior and live
completion unqualified. [Recorded supervisor](../../apps/web_app/src/recorded_preview.rs) · [Native form binding](../../crates/waypoint_browser/src/captured_frame.rs) · [Delivery-free capture scope](../SOURCE_COPY_WORKFLOW.md) · [Latest grouped layout qualification](../g1/ARIA_GROUP_CAPTION_EVIDENCE_2026-11-21.md)

### Durable saved-form run

```mermaid
sequenceDiagram
    participant UI as Local workspace
    participant Owner as Workspace owner
    participant DB as Encrypted source run table
    participant Worker as Owned replay worker
    participant Files as Attempt folder
    UI->>Owner: Start with job and operation key
    Owner->>DB: Reserve run and command digest
    Owner->>Worker: Start bounded work
    Owner-->>UI: Durable run identity
    Worker->>DB: Bind request digest
    Worker->>Worker: Replay and verify fields and terminal state
    opt Applicant requests Stop
        UI->>Owner: Stop this run
        Owner->>Worker: Signal cancellation
    end
    Worker->>Files: Finalize verified evidence and summary
    Worker->>DB: Commit bound result and cleanup state
    Owner->>Owner: Collect the worker on the background tick
    UI->>Owner: Read run status
    Owner->>DB: Read durable projection
    Owner-->>UI: Running result or specific recovery status
```

The source run can finish after the tab closes. The worker rechecks inputs
before publication. It records a failed outcome and pending cleanup when it
cannot verify native exit. Reopen uses the exclusive workspace owner to
reconcile interrupted runs. The DB source-run state describes local work
and may carry a manual-review outcome in its report. The delivery model
below tracks a different operation. [Start and worker](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/job_capture.rs#L429) · [Bound terminal update](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/source_runs.rs#L244) · [Collection](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/job_capture.rs#L1233)

## Approval and delivery states in the library

```mermaid
stateDiagram-v2
    [*] --> Discovered
    Discovered --> Shortlisted
    Shortlisted --> Prepared
    Prepared --> Approved: explicit bound approval
    Approved --> Prepared: expire or cancel
    Approved --> Submitting: reserve, spend and journal atomically
    Submitting --> Confirmed: receipt passes the library parser
    Submitting --> Uncertain: ambiguous or interrupted handoff
    Uncertain --> Confirmed: reconciliation evidence
    Uncertain --> Approved: deliberate reviewed recovery
```

The submission library verifies current job, packet and approval identity
inside an immediate write transaction. The transaction checks existing
attempts across resolved aliases, spends one pending explicit grant, appends
the intent and records `Submitting` before candidate-bearing calls. The
result or a user reconciliation appends a journal entry and updates the
projection together. The current receipt parser and startup still need
attempt-bound evidence and interruption recovery.

The web app supports unsent email preparation, approval records and rehearsal
through local review. The reviewed prefill and attachment routes inspect some
requests after interaction. A production delivery executor requires verified
before-effect authority and an independent destination and receipt binding.
[Domain state](../../crates/waypoint_domain/src/lib.rs) ·
[Submission transaction](../../crates/waypoint_workspace/src/submit.rs) ·
[Recovery](../../crates/waypoint_applications/src/recovery.rs) ·
[Reviewed routes](../../apps/web_app/src/main.rs)

## Build and installation

```mermaid
flowchart TB
    Source[Pinned source and Cargo lock]
    Build[Windows Rust and MSVC build helper]
    TLS[Verified private OpenSSL development package]
    Tests[Local tests and hosted validation]
    Package[Windows package manifest and ZIP]
    Install[Per-user install script]
    Runtime[Verified private runtime setup]
    App[Tray and local web workspace]
    Source --> Build
    TLS --> Build
    Build --> Tests
    Build --> Package
    Package --> Install
    Install --> App
    App --> Runtime
    Runtime -->|Browser PDF Office and model tools| App
```

The build helper provisions or accepts a verified developer SDK and copies
owned runtime files beside the executable. The packaged installer and runtime
setup handle different artifacts. Local validation depends on the exact
runtime and required tool state. Clean-host installation, import verification,
upgrade and recovery still need release evidence. [Build helper](../../apps/web_app/scripts/build-windows.ps1) · [Package builder](../../apps/web_app/scripts/package-windows.py) · [Installer](../../apps/web_app/scripts/install-package.ps1) · [Runtime setup](../RUNTIME_SETUP.md)

## December 2 workspace architecture

This update follows the running workspace through `08ae09f9`. The earlier
diagrams provide the system context and crate boundaries.

```mermaid
flowchart LR
    Provider[Public board response] --> Connector[Typed source connector]
    Connector --> Import[Workspace import transaction]
    Import --> Store[Workspace SQLite or SQLCipher]
    Profile[Revisioned profile or archive edit] --> Store
    Store --> Read[Coherent workspace read]
    Read --> Rank[Deterministic ranking and evidence projection]
    Rank --> Page[Bounded local workspace response]
    Store --> Details[Profile listing and document reads]
    Page --> UI[Saved jobs and active view]
    Details --> UI
```

| Boundary | Current responsibility |
| --- | --- |
| Source connector | Parse a permitted board response into listing facts and source identities. Greenhouse counts and posting IDs must agree across the batch. A company display name can change without changing the saved identity. [Connectors](../../crates/waypoint_connectors/src/lib.rs) |
| Workspace import | Resolve the publisher identity and atomically update the job, source revision, exact route and discovery receipt. Keep the application stage and existing records when the publisher moves a listing. [Import transaction](../../crates/waypoint_workspace/src/lib.rs) · [Listing identity](../../crates/waypoint_workspace/src/listing_identity.rs) |
| Availability observation | Store Jobicy's check time and result against the checked listing address. A later address and a newer observation take precedence. Saved history stays addressable by the local job ID. [Observation storage](../../crates/waypoint_store/src/jobicy_observations.rs) |
| Personal details and archive writes | Compare the persisted profile digest or the row's archive revision before writing. The UI can rebase a stale profile edit and keep newer unsaved text visible during a save. Archiving changes workspace visibility while retaining the application's stage. [Profile and archive writes](../../crates/waypoint_workspace/src/lib.rs) · [Workspace interface](../../apps/web_app/web/app.js) |
| Listing pay and contact evidence | The import transaction replaces board pay for the exact saved job, source, address and content digest. An open workspace submits the title, employer, source, address and digest that it displayed. A single SQLite read snapshot checks those fields and loads the pay and listing captures. A changed listing returns a refresh action before the UI displays its pay or uses its contact. [Evidence reader](../../apps/web_app/src/saved_listing_evidence.rs) · [Matched board responses](../g1/BOARD_SALARY_2026-12-02.md) |
| Selected Greenhouse pay | An explicit action reserves the displayed job revision and checks one public posting off-thread. The workspace owner replaces the saved observation only if the reservation and displayed revision still agree. Failed lookups leave the previous observation available. A complete empty response has its own check time. [Selected pay task](../../apps/web_app/src/greenhouse_pay_task.rs) · [Pay storage](../../crates/waypoint_store/src/greenhouse_pay.rs) |
| Public check recovery | Jobicy availability and Greenhouse pay share the local admission ID contract and use the same bounded browser status collection. Each backend retains its own latest task. A repeated admission verifies the originating saved listing before reusing its task ID. The workspace owner can finish saving a public observation after the initiating browser tab closes. [Task state](../../apps/web_app/src/public_check.rs) · [Jobicy task](../../apps/web_app/src/jobicy_status_task.rs) · [Greenhouse task](../../apps/web_app/src/greenhouse_pay_task.rs) |
| Dashboard read | Use one database snapshot to assemble the typed ranked rows and metadata. The browser requests a shared representation for repeated ranking evidence and validates every array reference. Enforce separate compressed and decoded bounds. Fetch the exact revisioned profile and selected listing evidence independently. [Read routes and response projection](../../apps/web_app/src/workspace_read.rs) |
| Ranked job details | Exact refreshes from a page update or a manual action share the same selected-job reader. A newer selection, render or request supersedes the earlier read. Archive receipts update the current displayed row when their revision is newer, preserving any current review evidence. [Workspace interface](../../apps/web_app/web/app.js) · [Compiled archive revision checks](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retaining-the-newest-archive-revision-of-the-selected-job) |
| Application history | A finished per-job scan publishes the readable order, known unreadable count and ordinals in one database transaction. A pinned page uses that order and reopens the corresponding archive files. A fresh request can replace the order. The browser offers Refresh to a reader holding the preceding revision. Direct attempt reads remain available. [Order storage](../../crates/waypoint_store/src/archive_history.rs) · [History reader](../../apps/web_app/src/attempt_record/history.rs) · [Compiled recovery from a gap](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#paging-through-readable-history-after-an-archive-gap) |
| Form review selection | The dashboard reconciles only selected job IDs and keeps their checkbox order. Queue creation follows the saved-job row order. Both share the same eligibility rule for archive, availability and stage, and the queue checks each saved ID independently before inspection. [Workspace interface](../../apps/web_app/web/app.js) · [Compiled queue comparison](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#maintaining-selected-jobs-for-the-form-review-queue) |
| Rendered form labels | The browser scopes each caption to its native associated control before deriving a label or a required marker. A nearby unbound caption can supply a review hint when its text identifies one placeholder. [Native label evidence](SOURCE_AUDIT_2026-11-21.md#keeping-labels-with-their-native-form-controls) |
| Document evidence | PDF review lookup compares the requested digest before filling its result slots. It streams the archived file through the shared verifier and reports unreadable or incomplete evidence. The library reads file metadata and saved template choices separately. Its three job actions share a 50-row selector with a revisioned cursor and an exact selection outside the page. The saved evidence panel renders only the current PDF and role request. Changing the role clears the previous findings and actions. [Exact PDF lookup](../../apps/web_app/src/attempt_record/document_reviews.rs) · [Current role evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-saved-document-checks-with-the-selected-job) |
| CV readability check | One HTTP owner admits, resumes and collects the literal text comparison. It reads the exact document and saved posting with the reviewed qualifications in one snapshot. The browser releases a pending check by its task, document and role identities. [HTTP owner](../../apps/web_app/src/ats_check_routes.rs) · [Read and recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-and-resuming-the-exact-cv-check) |
| Local document tools | Conversion, page preview and text extraction share an HTTP owner. It reads the selected name and bytes together and closes the snapshot before processing. Stable reads bind the original document, extraction mode or PDF page and source digest. Extraction retains its 60-second completed result; preview retains its latest result until replaced. The shared browser collector validates scoped evidence and keeps bounded explicit retry and accepted view ownership. [HTTP owner](../../apps/web_app/src/document_read_routes.rs) · [CPU read qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-original-text-extraction-and-pdf-preview) |
| Advisory document model routes | Template planning and passage suggestions, PDF transcription, visual review and qualification excerpts share one HTTP owner, not a worker. It verifies the original scope before replay, collection or cancellation and delegates existing context freshness and archive checks. CPU reads and reviewed edits retain their own owners. [HTTP owner](../../apps/web_app/src/document_model_routes.rs) · [Paired route qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#separating-the-document-model-http-owner) |
| Reviewed template edits | A stable digest binds the exact reviewed queue, document, optional saved job and suggestion evidence before preparation. Linked suggestions use the selected source bytes and transfer the exact captured job binding to preparation in the same snapshot. The source digest is prepared before the worker lock. Collection independently checks scope and current inputs before committing edited files and a keyed receipt together. A storage error keeps rendered files available for retry; the compact original browser reference enables explicit recovery without retaining edit text. [HTTP owner](../../apps/web_app/src/document_edit_routes.rs) · [Scope owner](../../apps/web_app/src/template_edit_admission.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-captured-binding-during-reviewed-edit-preparation) |
| Shared document evidence | The document context owner captures the selected template and one saved role/candidate projection per read snapshot. Planning retains full instructions; advice and the saved edit binding retain their original bounded instructions and legacy fit projection. Reviewed editing lazily shares that evidence across its linked queue and preserves independent publication/archived-record rechecks. [Context owner](../../apps/web_app/src/document_context.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-saved-role-and-candidate-context-for-template-tools) |
| Reviewed form experiences | Eight lesson reads and mutations share one HTTP owner, including explicit confirmation, current review guard, expected revision and model-note permission. Saved observations are hints, not executable actions. Sealed storage remains required. [HTTP owner](../../apps/web_app/src/form_experience_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-form-experience-routes) |
| Saved job mutations | Manual add, archive visibility, single/batch shortlist and manual-review routes share an HTTP owner. Observed revisions and per-ID batch results remain explicit; current form reasons cannot be cleared prematurely. [HTTP owner](../../apps/web_app/src/job_mutation_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-saved-job-mutations-and-review-reasons) |
| Deterministic packet | First-draft admission and readback share the draft HTTP owner. The first write remains atomic and refuses overwriting or inactive jobs; readback returns the original body and current readiness from one captured packet snapshot. Preparation and readback share one evidence projector; citations are captured as spans are built. Validation adapts from first-match scans to a borrowed index without changing citation order. [Projection qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-evidence-projector-for-packet-preparation-and-readback) · [HTTP owner](../../apps/web_app/src/draft_routes.rs) · [Workspace owner](../../crates/waypoint_workspace/src/work.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-the-deterministic-packet-and-readiness-together)  · [Claim lookup](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adaptive-first-match-claim-validation) |
| Domain, materials and inference contracts | Visible API contract descriptions distinguish validation/access observations from proof, local scheduler admission from physical reservations and model proposals from permission. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#domain-materials-and-inference-function-contracts) |
| Smaller libraries and persisted evidence | Documented input, return and error contracts preserve the distinction among parsed source evidence, current saved bindings, historical receipts and verified live outcomes; earlier core/lifecycle components remain separate from the current app. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#small-libraries-and-persisted-evidence-function-contracts) |
| Remaining library and core app contracts | Browser, workspace and store descriptions complete the visible library presence inventory; core app owners describe retained task, evidence and runtime contracts. Native observations, current saved bindings, retained receipts and actions remain distinct. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-library-and-core-app-function-contracts) |
| Runtime and workspace Settings | One GET/POST owner for current native model, owned task start/status/cancel and workspace pointer. Saves never move data or change the active path before restart. [HTTP owner](../../apps/web_app/src/runtime_settings_routes.rs) · [Storage owner](../../apps/web_app/src/storage_settings.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#local-runtime-model-and-workspace-settings-owner) |
| Reviewed history advice | Exact saved value/source link, original scoped admission and status/cancel settlement share one owner. Job, destination and raw profile share one read snapshot per admission/publication check. [Snapshot qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-snapshot-for-reviewed-history-context) · [HTTP owner](../../apps/web_app/src/history_advice_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-history-advice-and-values) |
| Live form answers | Scoped admission and settlement, exact field/page/context and retained evidence provenance share one owner with navigation and fill. Checkbox advice does not consume a text provenance slot. [HTTP and evidence owner](../../apps/web_app/src/form_answer_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-live-form-answers-and-exact-provenance) |
| Existing-value snapshots | One reader owner shares field/session/page validation and dispatches only to the original compatible native reader. The digest describes the current value; no field is changed. [HTTP owner](../../apps/web_app/src/form_value_snapshot_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-existing-value-snapshots) |
| Reviewed fill | The reviewed-fill request owner preserves existing confirmation, attempt and field outcomes, and session restoration. [HTTP owner](../../apps/web_app/src/form_fill_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-fill-request) |
| Reviewed attachment | The request owner preserves exact reviewed document, staged-file identity, attempt outcome, non-read request observation and file readback. [HTTP owner](../../apps/web_app/src/form_attachment_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-attachment-request) |
| Form advisory / recapture | Visual-focus shares the visual owner; recapture has one settlement across background and HTTP collection, and link ranking retains scoped advisory receipts. [Visual](../../apps/web_app/src/form_visual_routes.rs) · [Recapture](../../apps/web_app/src/form_recapture_routes.rs) · [Ranking](../../apps/web_app/src/form_link_rank_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-focus-recapture-and-link-ranking-owners) |
| Native form inventory | A static owner collects observed DOM structure in document order. A rendered owner resolves navigation references and checks native visibility, selectors and review barriers before final field mapping. [Static](../../crates/waypoint_browser/src/form_tree_scan.rs) · [Rendered](../../crates/waypoint_browser/src/rendered_form_inventory.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-rendered-form-inventory) |
| Native field reference context | Pure bounded name/error-reference selection and selector/radio-owner indexing feed the remaining live field mapping. [Context owner](../../crates/waypoint_browser/src/form_field_context.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-field-reference-and-selector-context) |
| Native label and section context | Borrowed label inventory and shared native budgets feed final field mapping; section resolver retains verified group identity and refuses partial selectable paths. [Label owner](../../crates/waypoint_browser/src/form_label_context.rs) · [Section owner](../../crates/waypoint_browser/src/form_section_context.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-label-section-context-and-application-contracts) |
| Native validation context | One owner retains native error-message cache and required-marker checks, preserving independent deadlines and review walls. [Validation owner](../../crates/waypoint_browser/src/form_validation_context.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-function-contracts-validation-and-worker-launch) |
| Native radio projection | Ordered aggregation owns first selector, native identity and section conflict evidence; shares the existing question budget and conservative walls. [Projection owner](../../crates/waypoint_browser/src/form_radio_projection.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-radio-projection-recoverable-workers-and-web-contracts) |
| Static group observations | Ordered DOM-only section and radio requirement evidence owns the original shared traversal budget, ambiguity and nearest-group precedence. Rendered visibility and native projection stay separate. [Group scanner](../../crates/waypoint_browser/src/form_group_scan.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#static-group-scan-and-complete-named-web-contracts) |
| Detached and recoverable task launch | Fallible slot admission restores earlier results; recoverable owned-input creation returns the original session on refusal. Normal worker execution and external review authority remain separate. [Task slot](../../apps/web_app/src/task_slot.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-radio-projection-recoverable-workers-and-web-contracts) |
| Local PDF input and archived review failure | Linux child input admission and transfer fail explicitly; document visual archive retains a failed report on refused startup, without publishing a completed review. [PDF worker](../../apps/web_app/src/pdf_extract.rs) · [Review owner](../../apps/web_app/src/document_visual.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-app-worker-launch-and-web-contracts) |
| Remaining direct HTTP owners | Gmail connection and mailbox, unsent reviewed email and reconciliation, job-source page copies and question evidence, and read-only custom inventory retain their original underlying operation owners. [Gmail](../../apps/web_app/src/gmail_routes.rs) · [Email review](../../apps/web_app/src/email_review_routes.rs) · [Job source](../../apps/web_app/src/job_source_routes.rs) · [Inventory](../../apps/web_app/src/form_choice_inventory_routes.rs) · [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-direct-http-route-owners) |
| Selected document inputs | Template planning, transcription, visual review, document suggestions and form attachment staging read the selected name and bytes through the document reader. The caller keeps its format checks and uses the captured file for the next step. [Shared reader](../../apps/web_app/src/document_read_routes.rs) · [Exact file admission](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-selected-files-in-job-specific-document-tools) |
| Reviewed exports | A completed CV or letter is saved in the same SQLite writer reservation that checks its draft context. The application record uses the selected template captured during that check. A busy writer leaves the converted PDF ready for retry. [Export owner](../../apps/web_app/src/letter_export.rs) · [Collection and replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#saving-a-reviewed-export-with-its-current-context) |
| Saved document cards | The library receives metadata and selected template IDs together. The renderer filters the complete order and mounts one page of 50 cards. Preview and review panes retain their own selected document. [Library read](../../apps/web_app/src/workspace_read.rs) · [Rendering and exact PDF evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-a-large-document-library) |
| Partial document metadata | The scoped library and both dashboard responses use the same projection of readable rows and unreadable count. A failed database query stays a request failure. The browser applies the count and rows from the same response. [Metadata owner](../../crates/waypoint_store/src/documents.rs) · [Recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-readable-files-in-a-partial-document-library) |
| Conversion and recovery | A stable conversion reserves the original source ID and hash. Collection matches scope before atomically publishing the saved PDF and typed schema 75 receipt. Durable status verifies the stored output and preserves the text comparison after reopen. Legacy task-only and failure receipts remain bounded to eight in memory. The browser keeps a small preallocated reference, prefers saved work and offers explicit bounded resume. [Worker](../../apps/web_app/src/convert_task.rs) · [Receipt storage](../../crates/waypoint_store/src/conversion_receipts.rs) · [Durable conversion qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf) |
| Profile template choices | Both template selectors share an eligible metadata projection. Refresh retains the selected ID and preserves matching option nodes. An unavailable selection remains identifiable while the profile edit is open. [Selector qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-profile-template-choices-across-refreshes) |
| Application history order | The archive scan carries the previous published revision with its result. The store changes the revision and ordinal rows together if the previous revision still matches. A later completion can accept the same published order, or ask the browser to refresh when another scan published a different order. The attempt folders own the underlying evidence. [Page owner](../../apps/web_app/src/attempt_record/history.rs) · [Store publication](../../crates/waypoint_store/src/archive_history.rs) |
| Application history rebuild | Reopen sorted archive membership independently of directory enumeration order. A bounded read-only worker supplies candidate metadata. The owner commits against the observed checkpoint and published revision. When the current membership is complete, one transaction publishes its order and completion receipt. [Rebuild storage](../../crates/waypoint_store/src/archive_rebuild.rs) · [Native resume evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-large-application-history-rebuild) |
| Generated CVs and letters | The draft owner resolves a live task or sealed result by job and draft identity. A coherent read supplies the visible job and whether its draft inputs are current. A metadata page seeks the stored creation time and ID. Revisiting a page uses its original first row. [Draft review owner](../../apps/web_app/src/draft_review.rs) · [Compiled recovery and paging](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-completed-document-independently-of-the-jobs-list) |
| Saved application and restore | Bind archived materials to exact file digests. The compiled recovery check reopens a relocated copy and compares both history and packet bytes. Windows evidence uses SQLCipher with the original account's DPAPI key. [Recovery qualifier](../../tools/qualify_workspace_backup.py) |

The full workspace read still supplies the list and selection reconciliation.
The email composer reads its selected role and PDF names in one SQLite
snapshot. The answer worker binds each live and replayed result to its
producing workflow. Email suggestion polls also bind the displayed job.
[Composer recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-an-email-suggestion-and-its-attachments)
The indexed page design moves selected job and
pending work to explicit revision-bound reads first. Then the jobs list can
request a small ranked page with stable tie-breaks and exact archive and
text-filter semantics. A stale page cursor must let the browser refresh the
result and keep the selected saved job accessible by ID.
[Scale experiments and page design](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#next-steps-for-large-workspaces)

## December 3 ranked pages and email recovery

| Boundary | Ownership and invariants |
| --- | --- |
| Large-workspace ranking | One read snapshot evaluates the stored listings against the effective campaign and reviewed qualifications. The evaluator preserves strict and excluded ordering. A short write rechecks those inputs and atomically replaces the rebuildable positions and search text. The main listing table owns titles, stages, archive and availability. [Ranked page route](../../apps/web_app/src/workspace_read/ranked_pages.rs) · [Rank storage](../../crates/waypoint_store/src/ranked_pages.rs) |
| Saved shortlist selection | The regular and ranked views share the 10,000-role limit and save the chosen IDs in order in the current tab. A full snapshot removes stale selections and stops scanning once every selected ID is accounted for. Ranked selection uses the current page and checks selected IDs in the transactional shortlist write. [Browser selection](../../apps/web_app/web/app.js) · [Capacity and reload evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-full-shortlist-selection-after-reload) |
| Selected assessment batch | The browser checks the exact role through the scoped shortlist context and keeps the selected order and task IDs. Batch admission verifies saved availability in the snapshot used for assessment inputs. The result updates its job badge. The regular view refreshes once after collection, and the ranked view keeps its bounded data reads. [Assessment route](../../apps/web_app/src/fit_routes.rs) · [Browser controller](../../apps/web_app/web/app.js) |
| Cursor and selection | The cursor binds the publication and view. Observation-only views also bind one clock for forward and backward navigation. Ranking input changes expire the order, while archive, availability and review membership changes expire the view and reuse the order. A ranked refresh rechecks the open detail by exact ID and applies the response while its selection is current. The shortlist review rechecks the exact selection before its transactional write. [Browser paging and shortlist evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-durable-ranked-pages--3-december-2026) · [Two-tab evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-selected-listing-current-across-tabs) |
| Windows worker | A contained ranking worker opens the active workspace selected by the owner. Its requests use a separate lane from document and application archive requests. The schema migration and encrypted reopen test exercise the derived positions through the normal database configuration. [Worker dispatch](../../apps/web_app/src/archive_read.rs) · [Schema migration](../../crates/waypoint_store/src/ranked_pages.sql) |
| Email preparation | Recovery and explicit preparation open the saved job, available PDF names and unreadable metadata count from one snapshot. The browser applies the response while the original request, selected job and composer are current. An older response leaves its pending task available for explicit recovery. [Email context](../../apps/web_app/src/email_answer.rs) · [Compiled race evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-newer-email-composer-open--3-december-2026) · [Partial attachment library](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preparing-an-email-with-a-partial-attachment-library) |
| Email attachment picker | Mount one page of at most 50 available PDFs and keep selected rows attached to the composer across search and paging. The original metadata order determines attachment order. A selected row keeps its own linked review and acknowledgement. [Compiled attachment selection](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-attachments-in-a-large-pdf-library) |
| Form attachment picker | The context returns available PDFs and the unreadable count when the current form has a reviewable upload field. Context selection and attachment staging share the eligibility rule. Each file field owns its search, selected ID, expected destination name and review controls. [Context and selection evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-form-review-and-finding-a-saved-pdf) |
| Assessment lifecycle | The input owner captures the saved listing, reviewed qualifications and instructions together. Its digest binds the complete role header when the prompt excerpt omits part of it. The task owner registers the exact job and digest. Browser controls bind polling, cancellation and discard to both identities. First collection reserves the workspace writer before checking current inputs and the previous review. The assessment and fit revision commit together. Saving a user's review uses the same boundary. A completed task reopens its saved review in a read snapshot while a paused batch retains its current selection and exact job index. [Inputs](../../apps/web_app/src/fit_input.rs) · [HTTP routes](../../apps/web_app/src/fit_routes.rs) · [Task owner](../../apps/web_app/src/fit_task.rs) · [Recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-recovered-assessment-with-its-saved-job) |
| Automatic ranked estimates | The browser can opt into the fixed active assessment view after the profile and qualifications load. Candidate pages contain up to 50 rows in published order. Crossing the eligible stage boundary expires candidate cursors through a separate revision. The browser checks results in batches of 20, recovers exact owned tasks and restarts a changed cursor once. The start route rechecks saved settings and job eligibility before each task. [Candidate view](../../apps/web_app/src/workspace_read/ranked_pages.rs) · [Stage revision](../../crates/waypoint_store/src/ranked_fit_candidates.sql) · [Assessment controller evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#running-automatic-estimates-from-ranked-pages) |
| Search and discovery | Phrase planning captures the saved profile and facts in one read and binds results to their source inputs. Employer-board discovery verifies a saved role's board before collection. Single and batch web search share one HTTP owner for task outcomes, saved checkpoints and the revisioned candidate selection. Web results stay unverified until the user requests listing inspection. [Search plan](../../apps/web_app/src/search_plan_routes.rs) · [Employer boards](../../apps/web_app/src/discovery_routes.rs) · [Web search](../../apps/web_app/src/web_search_routes.rs) |
| Listing inspection queue | The browser retains ordered search results, the exact current task and the saved job for a subsequent application check. It checkpoints individual outcomes and refreshes the dashboard once after a completion, pause or stop that changed saved-job evidence. The ranked view can advance the queue from exact task receipts, and an incomplete application receipt keeps its task available for retry. [Queue regression](../../apps/web_app/tests/web-candidate-queue-ui.test.js) · [Receipt recovery](../../apps/web_app/tests/application-check-batch-ui.test.js) · [Dashboard transfer evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#refreshing-saved-jobs-after-an-inspection-batch) |
| Desktop tool setup | One HTTP owner handles the read-only tool inventory, saved converter path, private setup and PDF check. A shared settings controller tracks exact tasks for the two setup forms. The PDF owner verifies the installed or bundled interpreter and cleans up a failed managed activation. [HTTP owner](../../apps/web_app/src/tool_setup_routes.rs) · [Settings controller](../../apps/web_app/web/runtime-setup.js) · [User setup guide](../RUNTIME_SETUP.md#pdf-setup-and-repair) |
| Form inspection and queue recovery | One HTTP owner starts, cancels and collects inspections, reads the current review and closes its session. The inspection task retains the job and queue origin through an interrupted start reply. The scoped review context binds both task IDs. The browser advances the queue only after mounting the review for its matching head job. Closing an unopened review resolves its pointers and keeps the queued role. [HTTP routes](../../apps/web_app/src/form_inspection_routes.rs) · [Scoped review context](../../apps/web_app/src/form_review_context.rs) · [Mounted queue evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#advancing-the-queue-after-the-saved-review-opens) |
| Advisory answers and document review | Each prompt captures the saved role and candidate evidence in one workspace snapshot. An answer also binds the inspected destination or saved question. The visual review digest includes the full saved listing description. Archived saved questions reopen for review. Starting a new draft for a saved question checks the current archive state. [Live and visual evidence](../../apps/web_app/src/main.rs) · [Saved question owner](../../apps/web_app/src/source_answer.rs) · [CPU qualification](SOURCE_AUDIT_2026-11-21.md#shared-candidate-and-document-evidence) |
| DOM field projection | DevTools observes the document and resolves field identity, accessible labels, choice evidence and repeated sections. The projection uses those observations to build the ordered schema fields, including native constraints and editing modes. The application preview uses the same schema for reviewed values and retained evidence. [Field projection](../../crates/waypoint_browser/src/document_field.rs) · [Schema](../../crates/waypoint_applications/src/form_mapping.rs) |
| Tracker interchange | The saved job store defines the portable fields. The loopback read owns the response version and one snapshot. The downloaded JSON carries active and archived job rows in ID order. A closed-workspace backup preserves files and database state. [Tracker query](../../crates/waypoint_store/src/job_tracker.rs) · [Cold restore evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#portable-tracker-after-a-closed-workspace-restore) |
| Document batch | The browser retains the exact job order and kind of each draft. It reads current review eligibility by ID before asking to start each new document. Admission rechecks eligibility in the same snapshot used for the draft inputs. A known refusal advances the saved progress, and an ambiguous reply keeps the original request for recovery. The collector checks task, job and kind when reopening an admitted result. [Draft admission](../../apps/web_app/src/draft_start.rs) · [Draft review route](../../apps/web_app/src/draft_review.rs) · [Ranked document batch evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-an-exact-document-batch-from-ranked-pages) |
| Draft startup | The request reads the saved role, candidate facts, profile, and exact template in one snapshot. The captured content becomes the draft input and the original review digest. Review independently computes the digest of the current data. [Draft startup](../../apps/web_app/src/draft_start.rs) · [Template lookup evidence](SOURCE_AUDIT_2026-11-21.md#draft-startup-and-template-snapshot) |
| Reviewed PDF export | Five HTTP routes handle admission, recovery, collection and saved PDF text rechecks. Collection validates the draft context from one saved workspace snapshot and uses the captured template in the receipt. Retrying a recheck start recovers an uncollected task for the same saved PDF, reviewed text and export attempt. The receipt persists in the application record. [HTTP owner](../../apps/web_app/src/letter_export_routes.rs) · [Collection evidence](SOURCE_AUDIT_2026-11-21.md#reviewed-export-collection) · [Retry evidence](SOURCE_AUDIT_2026-11-21.md#recovering-a-pdf-text-recheck) |

The regular ranked view uses the shared snapshot. The bounded fallback
covers browsing, selected details, observation filters, shortlist changes,
saved fit review and the form review queue. If the full response reaches
its limit and the user opens ranked pages, a tab reload opens the bounded
first page and the selected job independently. A successful explicit full
read restores the regular view. The ranked worker passed the opt-in native
120,000-job check. The release plan tracks the remaining scoped workflows
and installed Windows evidence required for a default-view change. [Implementation steps](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md)

### Assessment request contracts

| Request | Inputs | Response and workspace effect |
| --- | --- | --- |
| `POST /api/fit/start` | Saved job `id` and optional `automatic` mode | Returns the task ID for the captured inputs. Automatic requests can return a skip reason before starting a worker. |
| `POST /api/fit/status` | `task_id` and its saved `job_id` when available | Returns progress, an explicit failure, or the committed result and review revision. A stale input digest fails the task. HTTP 503 retains the completed task for a retry with the same IDs. |
| `POST /api/fit/review` | Saved `id`, displayed `revision`, `reviewed: true`, and criterion `decisions` | Rechecks the assessment and review revision before writing. Returns the saved review and its new revision. A concurrent change calls for reopening the current review. |
| `POST /api/fit/read` and `/api/fit/batch` | One saved `id`, or up to 20 `ids` and an optional fit sort revision | Reads a consistent snapshot and reports current, stale, or missing assessments. Batches can report unavailable entries. A changed sort revision returns HTTP 409 so the browser can refresh the ordering. |
| `POST /api/fit/pending`, `/api/fit/cancel`, and `/api/fit/discard` | Pending takes an empty object. Cancellation and discard take `task_id` and its saved `job_id` when available. | Pending identifies the owned job and task. Cancellation asks the worker to stop. Discard removes a finished task or replay while preserving saved reviews. |

The input helper used at admission owns its read snapshot. Collection and
review use the variant that reads inside the caller's existing transaction.
The store commits the sealed assessment bytes and the shared fit revision
together. The browser keeps a paused task available until it receives a
terminal result or explicitly discards it.
[Route handlers](../../apps/web_app/src/fit_routes.rs) · [Task controls](../../apps/web_app/src/fit_task.rs) · [Input contract](../../apps/web_app/src/fit_input.rs) · [Store contract](../../crates/waypoint_store/src/fit_assessments.rs)

Saved-question previews share the omitted-header check. The advisory input
keeps the archived question, saved source and selected facts. When sampling
excludes role fields, their complete values enter the freshness digest. An
earlier preview must be reopened after such a change before a draft can start.
[Saved-question input and admission](../../apps/web_app/src/source_answer.rs) · [Browser-independent regression](SOURCE_AUDIT_2026-11-21.md#expiring-saved-question-previews-after-a-listing-edit)

## December 4 generated document lifecycle

```mermaid
flowchart LR
    Action[Start a CV, cover letter or template redraft] --> Scope[Retain request ID and saved job in the tab]
    Scope --> Start[Admit from a current workspace snapshot]
    Start --> Result[Local worker returns a scoped result]
    Result --> Review[Check the current review context]
    Result --> Save[Save the generated draft in the workspace]
    Save -->|Write failed| Retry[Retry the same result while the task is available]
    Retry --> Save
    Save -->|Confirmed| History[Reopen from saved drafts by task and job]
    Review --> Editor[Review and edit the generated text]
    Editor --> Export[Save the reviewed text as a separate PDF]
```

| Function boundary | Inputs and output |
| --- | --- |
| Draft admission | Receives a saved job, document kind, reviewed qualification priorities and a request ID. A template redraft can include the source draft ID, a style passage or reviewed scan fields. The owner captures the source inputs and returns the admitted task ID. [Admission](../../apps/web_app/src/draft_start.rs) |
| Collection and save | Receives the task ID and optional expected job and kind. It returns progress or the exact terminal result. The status route checks the current workspace digest and reports save confirmation separately. A failed write is retried against the same result. [Task owner](../../apps/web_app/src/draft_task.rs) · [Status route](../../apps/web_app/src/draft_review.rs) |
| Browser recovery | Holds separate in-progress and unsaved task receipts for the tab. Startup tries the tab's in-progress request first, then its unsaved result, then app-wide discovery. A confirmed save clears the matching receipt. The original generated text can reopen from the workspace. [Recovery and tests](SOURCE_AUDIT_2026-11-21.md#retrying-storage-for-a-generated-draft) |
| Reviewed PDF | Receives the saved job, kind, context digest, reviewed text and optional source draft ID. The PDF and keyed receipt commit together. The status route reopens the exact PDF, verifies a finalized archive or recreates a missing archive while the original context still matches. The export result can retry the archive after a temporary write failure. [Export owner](../../apps/web_app/src/letter_export.rs) · [Saved request evidence](SOURCE_AUDIT_2026-11-21.md#reopening-a-reviewed-pdf-after-an-app-restart) |
| Template edit archive recovery | Documents discovers the latest pending receipt after restart. Recovery checks the saved context before creating an archive and verifies the event, record state and material digests when the attempt directory already exists. The completed receipt retains the result and releases the stored retry inputs. After a successful retry, the browser checks the next pending ID. A late reply preserves a newer tab selection, and keyboard focus returns to the retry action if it remains visible and focus fell back to the page body. [Edit owner](../../apps/web_app/src/docx_edit_task.rs) · [Receipt storage](../../crates/waypoint_store/src/template_edit_receipts.rs) · [Retrying multiple records](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-several-template-job-records) |

The in-process terminal cache retains the latest collected result for ten
minutes or until a new draft is admitted. After the cache expires, recovery
uses the persisted draft when it was saved and the browser has its role and
task ID. The acceptance check covers interrupted admission, initial storage
contention, tab reload, explicit retry, a competing role, and reopening the
saved draft in a restarted workspace.
