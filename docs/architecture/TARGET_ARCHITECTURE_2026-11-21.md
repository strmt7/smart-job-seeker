# Target Smart Jobseeker architecture

Keep the Windows tray and local web workspace. Preserve the Rust modular
monolith, the encrypted workspace and the verified local model path. Divide
the app's control code at its existing workflow and ownership boundaries.
Move consequential authority into a small, auditable executor and carry the
same evidence from discovery through preparation, rehearsal and review.

The November 21 source map shows the starting point. The implementation
sequence tracks migration and qualification. Development and qualification
remain headless, with application delivery disabled. [November 21 source map](CURRENT_ARCHITECTURE_2026-11-21.md) · [Implementation sequence](IMPLEMENTATION_2026-11-21.md)

## Components and permitted information flow

```mermaid
flowchart TB
    Person[Applicant in local web workspace]
    Transport[Authenticated bounded loopback transport]
    Commands[Typed feature commands and queries]
    Person --> Transport --> Commands
    Commands --> Coordinator[Workflow coordinator]
    Commands --> Query[Read projections and progress]
    Coordinator --> Store[(Encrypted workspace and workflow history)]
    Store --> Query
    Coordinator --> Admission[Resource admission and owned worker lifecycle]
    Coordinator --> Review[Local review of exact versions and evidence]
    Admission --> Discovery[Public acquisition and route verification]
    Admission --> Materials[Document preparation and validation]
    Admission --> Replay[Isolated replay and native evidence]
    Admission --> Inference[Local inference profile and model proposals]
    Discovery -->|Public observations| Coordinator
    Materials -->|Checked PDF and source provenance| Coordinator
    Replay -->|Native and visual receipts| Coordinator
    Inference -->|Bound suggestions or abstentions| Coordinator
    Review -->|Explicit one-use authority in a qualified build| Executor[Consequential operation executor]
    Executor -->|Durable attempt receipt| Store
    Executor -.->|Future authorized delivery only| Destination[Selected employer or application mailbox]
```

The control path admits short reads, task creation and cancellation under an
explicit route contract. Feature handlers call typed service functions with
validated input and return state projections. Worker progress and terminal
effects reach the workspace through a single reviewed commit path per
aggregate. Existing restricted connections can continue work while the
transition is qualified. No model output can create a user grant, change
policy or declare a delivery outcome.

## Execution modes

| Mode | Admitted information | Permitted effects | Evidence required |
| --- | --- | --- | --- |
| Public discovery | Source URLs and reviewed non-personal search terms | Policy-gated public reads and saving observations | Source, query digest, response, coverage and freshness |
| Public capture | Selected public vacancy and scoped document resources | Store an observed archive and outline | Request and response representations, current URL, permission and gaps |
| Local preparation | Selected candidate data, reviewed claims and vacancy evidence | Draft and validate locally | Input revisions, claim and job references, PDF and visual checks |
| Isolated rehearsal | Frozen candidate snapshot, checked PDF attachments and native archive | Typed local actions against the saved page | Verified isolation, before/after native and visual evidence, exact terminal state |
| Manual handoff | Verified local packet and explanation | Open or export for the user after their gesture | Export digest, destination evidence and outstanding review reasons |
| Connectivity self-test | Connected account and fixed self-addressed message | An explicitly requested connectivity test | Account binding and separate fixed-message receipt |
| Future approved delivery | One exact packet, route and unused approval | One bounded handoff through a qualified adapter | Revalidated permission, durable reservation and independently verified outcome |

The candidate-bearing rehearsal browser has OS-level network isolation and
speaks through private pipes. A public capture can request only observed,
authorized representations through its broker. Unknown endpoints, missing
representations, authentication, challenges, consent and unmatched context
produce a manual state. Treat GET as a description of HTTP semantics. A real
server or page can still cause effects. Browser interception has blind spots,
including requests handled by service workers. Require independent transport
isolation before treating native browser observations as evidence of
delivery-free rehearsal. [HTTP safe-method semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.1) · [Browser routing and service workers](https://playwright.dev/docs/network) · [Windows AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation)

## Durable workflows

```mermaid
stateDiagram-v2
    [*] --> Queued
    Queued --> Running: claim a bounded worker lease
    Queued --> Cancelled: user stop before work
    Running --> Waiting: supported dependency or observed page change
    Waiting --> Running: revalidate and acquire current lease
    Running --> NeedsReview: unsupported or uncertain local result
    Running --> Verified: evidence meets the run contract
    Running --> Interrupted: recover a lost lease
    Interrupted --> Queued: safe replay with current inputs
    Interrupted --> NeedsReview: stale or ambiguous progress
    Running --> Cancelling: record stop request
    Cancelling --> Cancelled: owned work has exited
    Cancelling --> NeedsReview: teardown unproved
```

Add a typed run record and ordered events through a new migration. Persist
the workspace, feature, job, command idempotency key, input digests, requested
configuration and operation class before admitting work. Each attempt owns a
lease with generation, executable identity, deadline and bounded resources.
Stage evidence files privately, retain digests and publish a manifest before
marking the step verified. A recoverable gap between file and database commit
has an explicit state. Project duplicated commands to the existing run when
their identities match. Treat changed inputs as a new run after invalidating
affected review state.

Record which work can resume. Pure computations can run again with matching
inputs. A safe read resumes under current permission and fetch limits. An
isolated browser restores a verified checkpoint or replays from the attached
archive with fresh native observations. An uncertain external handoff remains
in review until reconciliation. External delivery needs its own durable
reserve-before-effect transaction and one-use grant. Treat the same result as
a single local event even when completion messages repeat. [Durable activity and idempotency model](https://docs.temporal.io/activities)

```mermaid
sequenceDiagram
    participant UI as Applicant
    participant Review as Review service
    participant DB as Durable workspace
    participant Worker as Qualified delivery worker
    participant Service as Approved destination
    UI->>Review: Approve the exact prepared packet and destination
    Review->>DB: Store one-use bound grant
    Worker->>DB: Reserve attempt and consume grant in one transaction
    alt Authority and current evidence match
        DB-->>Worker: Reserved operation and receipt identity
        Worker->>Service: One authorized handoff
        alt Independent confirmation matches
            Worker->>DB: Record confirmed receipt
        else Confirmation missing or ambiguous
            Worker->>DB: Record uncertain and require reconciliation
        end
    else Approval expired consumed or stale
        DB-->>Worker: Refuse before any effect
    end
```

This second flow is the future approved-delivery contract. A review gesture
binds applicant and job, exact destination, operation, packet and documents,
current schema and policy revision, expiry and nonce. Reconciliation remains
separate from issuing any new grant. Qualify it against fictional receivers.

## State, privacy and recovery

- Keep SQLCipher and user-scoped DPAPI for the current workspace. Use one
  transactional owner for related job, fact, attempt and approval changes.
  Make approved database connections and acquisition order explicit. SQLite
  WAL allows simultaneous readers and a writer, with one writer and same-host
  requirements. Check the active build's journal mode and workspace volume
  before relying on it. Backup and restore must handle the selected mode and
  a missing or unreadable key. Use a separate, explicit portable encrypted
  export if backup recovery must cross Windows users or hosts. [SQLite WAL](https://sqlite.org/wal.html) · [Windows DPAPI binding](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)
- Keep user-readable attempt folders with original job evidence, verified
  PDFs, requested and observed answers, native and visual captures, and a
  manifest. Separate a missing file, an altered file and an incomplete
  database update. Grant checks use complete verified artifacts. Retention,
  export and cleanup respect user ownership and immutable sent records.
- Carry provenance through claims, document edits, fit scores and answers.
  Render user instructions as data with a defined scope. A corrected claim
  invalidates affected pending answers and grants. Previously sent records
  remain immutable. Expired or revoked learned procedures become ineligible.
- Keep credentials and candidate material out of public acquisition and
  general logs. Separate the service capability used by the workspace UI
  from startup diagnostics. Use an explicit, bounded launch channel for
  headless qualification where the local URL is needed. Preserve local
  session behavior until its callers have verified coverage during migration.

## Workers and the model

Admit each workload with an effective configuration and an owned lifecycle.
Expose the chosen model, weights digest, runner and parser, advertised maximum
reasoning, native context allocation, cache, measured RAM/VRAM and deadline.
Let the scheduler budget CPU, browser memory and inference together. Latency
remains secondary to correct completion. Compare context sizes and cache
formats at matched task quality and host load before changing defaults. A
rich model gets the same public tools and typed observations as a weaker one.

Blocking document converters, browsers and inference services need owned
processes with verifiable teardown. A Tokio blocking task cannot in general
be aborted after it starts. Admission and cancellation must cover that
underlying work. The app starts a private llama.cpp process under a Windows
Job, verifies the listener owner and waits for listener release at shutdown.
Use measured llama.cpp context allocation, host and GPU memory observations,
and workflow quality when selecting context. [Windows runtime lifecycle](../RUNTIME_SETUP.md#runtime-lifetime) · [Tokio blocking task lifecycle](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html)

## Finding, preparing and completing applications

- Treat job search as public discovery across board APIs, public employer
  sites and open web search. Generate variations from user-approved subjects
  and sanitized constraints. Verify a job's existence, last observation and
  actual application route separately. Store evidence for email application
  routes and ambiguous redirects. Google documents `validThrough` and
  `directApply` as publisher signals. Measure the current route separately.
  [JobPosting structured data](https://developers.google.com/search/docs/appearance/structured-data/job-posting)
- Keep hard constraints as pass, fail or unknown. Build a versioned fit rubric
  with scoped claim and job evidence and a deterministic score calculation.
  Keep same-requisition decisions separate from scoring and bind them to
  employer, canonical posting, requisition and contextual similarity. Test
  duplicate recall and false merges with independently labelled pairs.
- Keep PDF and DOCX templates editable through a validated local pipeline.
  Generate tailored, truthful prose from reviewed facts, preserve the
  candidate's voice and verify both final PDFs for content, layout,
  legibility and extractability. Use ATS checks as measurable document
  quality signals. Gate upload admission on approved PDFs bound to the
  selected position and versioned instructions.
- Use the current DOM, accessibility information and view as complementary
  observations. Validate each typed action and its resulting native and
  visual state. Bound correction and progression by deadlines and proved
  progress. Preserve the original capture, exact model image, attempts,
  withheld questions and final review. Evaluate whole journeys separately
  from field accuracy and manual handoff. BrowserGym and WebArena-Pro provide
  research examples of standardized observations and multi-workflow
  evaluation. Our product still needs direct, independent qualification
  with its own forms and constraints. [BrowserGym study](https://arxiv.org/abs/2412.05467) · [WebArena-Pro study](https://arxiv.org/abs/2611.17955)
- Keep the knowledge store evidence-bound. Each reusable correction records
  source, layout or observed feature scope, version, approval, performance,
  expiry and revocation. Use held-out cases and shadow comparison before it
  affects a decision. Its output never supplies a candidate fact or weakens
  an authority or verification requirement.

## User interface and deployment

The web UI reads typed projections such as current work, verified jobs,
drafts, records, blocked reasons and required review. Each feature has a
small state and rendering boundary. Keep resize rules and interaction styles
centralized. Preserve explicit controls for reviewing materials, selecting
positions, stopping work and opening evidence. Verify feature behavior,
pointer resize, viewport and zoom on the actual UI.

Keep setup local to the installed app and user's chosen workspace. Use a
verified runtime catalog for compatible Windows architectures, dependency
discovery, repair and rollback. Existing tools remain borrowed when it is
safe to reuse them. Qualify fresh installation, launch, update, uninstall and
restore without persistent development processes or third-party global
installations. Keep free/local tool and license evidence attached to the
package. Release remains a separate user decision.
