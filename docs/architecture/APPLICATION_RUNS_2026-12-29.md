# One application run from selection to receipt

Design review, 29 December 2026. The first diagram traces the checkout at
`ca79f470`. The second describes proposed work. The
[implementation order](../IMPLEMENTATION_PLAN_2026-12-29.md) keeps the
existing R01–R14 completion dependencies.

## Baseline at `ca79f470`

```mermaid
flowchart TD
  UI["Local workspace and tray"] --> Search["Search plan, provider batches and discovery"]
  Search --> Store[("Encrypted job, identity and review data")]
  UI --> Profile["Profile, facts, instructions and templates"]
  Profile --> Store
  Store --> Jobs["Job list, fit and duplicate comparison"]
  Jobs --> Selected["Checked jobs in this tab"]
  Selected --> Short["Shortlist selection"]
  Short --> Store
  Selected --> Check["Read-only link check"]
  Check --> Link["Last result by saved revision and route"]
  Link --> Store
  Jobs --> Queue["Review queue in sessionStorage"]
  Queue --> Read["Read current status for these IDs"]
  Store --> Read
  Read --> Next["User chooses Inspect next"]
  Next --> Inspect["Live inspection or saved-copy review"]
  Inspect --> Review["Form context and native and visual checks"]
  Review --> Attempts["Attempt evidence and manual review"]
  Jobs --> Drafts["Draft and document operations"]
  Drafts --> Packet["Prepare packet and verify PDFs"]
  Packet --> Mail["Email draft, local approval and rehearsal"]
  Mail --> Attempts
  Attempts --> Store
  Store -.-> Lower["Workspace packet approval and submission primitives"]
  Lower -.-> Tests["Driver and outcome tests"]
```

The diagram omits helper calls. Shortlisting persists a choice.
`/api/jobs/review-queue` reads current eligibility for supplied IDs.
The [client](../../apps/web_app/web/app.js) serializes up to 20 review IDs
in the tab and advances the queue after a review opens. A status query
cannot reconstruct a cross-stage work order. A successful inspection
does not establish that the job has a reviewed packet.

### Implemented after the baseline

The [saved list](../g6/REVIEW_LIST_2026-12-29.md) replaces tab storage
for the ordered review selection. The browser can import an older list
with explicit confirmation. The diagram below covers the current selection
and inspection path. The broader preparation run remains proposed.

```mermaid
sequenceDiagram
  participant Tab as Workspace tab
  participant API as Local workspace
  participant DB as Workspace database
  participant Worker as Inspection worker
  Tab->>API: Save ordered IDs and expected list revision
  API->>DB: Compare revision, retain existing bindings, bind new rows
  DB-->>API: Commit or refuse stale edit
  API-->>Tab: Current list and eligibility or refresh prompt
  Tab->>API: Inspect first job at this revision
  API->>DB: Recheck eligibility, listing, description and destination
  alt Valid selection
    API->>DB: Commit task binding and pending reason together
    API->>Worker: Start inspection
    alt Matching session rendered
      Tab->>API: Acknowledge exact job and task
      API->>DB: Remove only matching first row if listing still matches
    else Stopped, failed or never rendered
      API-->>Tab: Keep the selected job
    end
  else Changed selection
    API-->>Tab: Keep list and request review
  end
```

### Document preparation in the open workspace

The [document batch](../g6/DOCUMENT_PREPARATION_2026-12-29.md) runs
independently of tab polling. Selection for inspection and selection
for drafting remain separate. The drafting path ends at review.

```mermaid
flowchart TD
  Select["Create drafts for checked jobs"] --> Start{"Existing request ID?"}
  Start -->|Yes| Replay["Return same receipt or reject a changed command"]
  Start -->|No| Admit["Require one active batch at most"]
  Admit --> Bind["Bind candidate, listing, destination and confirmed duplicate group"]
  Bind --> DB[("Encrypted batch and document IDs")]
  DB --> Owner["Open workspace advances one document"]
  Owner --> Verify{"Preferred, eligible and unchanged?"}
  Verify -->|No| Hold["Skip with reason"]
  Verify -->|Yes| Claim["Commit child claim before launching"]
  Claim --> Worker["Existing draft worker"]
  Worker --> Vault[("Sealed results by job, task and kind")]
  Vault --> Collect["Check inputs and record saved or historical"]
  Hold --> Next{"More work and still running?"}
  Collect --> Next
  Next -->|Yes| Owner
  Next -->|No| Receipt["Finished, stopped or paused"]
  Reopen["Restart with unfinished work"] --> Reconcile{"Exact saved result?"}
  Vault -.-> Reconcile
  Reconcile -->|Yes| Recover["Recover without another generation"]
  Reconcile -->|No| Missing["Mark lost in-flight work interrupted"]
  Recover --> Pause["Pause remaining documents"]
  Missing --> Pause
  Pause -->|Explicit resume| Owner
  DB -.-> Tab["Any tab reads progress"]
  Tab --> Review["Open exact draft after freshness checks"]
  Vault -.-> Review
```

A stop lets the active document settle and cancels the rest. The
workspace retains the original request identity after completion.
Completion of a draft does not advance a job to submitted or approved.

### Reviewed PDF recovery

Schema 84 indexes the immutable batch and draft IDs, including drafts
created under schema 83. A batch row points to its latest reviewed PDF.
Older exports retain their own documents and receipts. Text review does
not establish visual correctness or permission to apply.

```mermaid
sequenceDiagram
  participant Tab as Batch or draft library
  participant App as Open workspace
  participant DB as Encrypted storage
  participant Worker as Office and PDF tools
  participant Files as Application records
  Tab->>App: Save reviewed text with draft ID and fresh request ID
  App->>DB: Resolve parent, check job, source, candidate and duplicates
  alt Known identical request
    DB-->>App: Return original export identity
  else Current draft
    App->>Worker: Convert reviewed text and compare extracted text
    Worker-->>App: PDF bytes and text result
    Note over App: The open workspace collects even after the tab closes
    App->>DB: Recheck inputs inside the publication transaction
    alt Description, destination, duplicate group or source changed
      App-->>Tab: Refuse publication on status read
    else Still current
      App->>DB: Commit PDF, request receipt and draft pointer together
      App->>Files: Archive original listing, draft, review and PDF
      Files-->>App: Saved or pending repair
      App->>DB: Finalize receipt only after archive success
    end
  end
  Tab->>App: Read exact batch, draft, job, kind, export and PDF
  App->>DB: Check membership, freshness, receipt and content hash
  App-->>Tab: Review tools, earlier version or refresh required
```

An application exit during conversion can still lose the in-memory
worker result. The atomic publication boundary is the recovery point.
After publication a failed archive can be retried from the receipt
without changing the original bytes. PDF review and form evidence still
need to converge on one attempt.

### Selecting a document for a form or email

The document library is shared across jobs. A filename or even a byte
match cannot identify the intended draft. The [origin lookup](../../apps/web_app/src/attachment_source.rs)
resolves the selected document in the encrypted store. The form and
email paths check it again before using that selection.

```mermaid
flowchart TD
  Select[Selected PDF and job] --> Owner{Recorded origin}
  Owner -->|Batch| Active{Latest export for this exact draft and job}
  Active -->|Yes| Current{Job, duplicate group and inputs current}
  Active -->|No| Review[Require review]
  Current -->|No| Review
  Current -->|Yes| Archive[Check content digest and archived review]
  Owner -->|Reviewed export| Archive
  Owner -->|Template edit| Template[Check edit receipt and owner]
  Owner -->|No recorded origin| Manual[Existing upload and evidence checks]
  Template --> Check{All applicable checks passed}
  Archive --> Check
  Manual --> Check
  Check -->|No| Review
  Check -->|Yes| Selected[Selection available for preparation]
```

A new export stores the job, document type, context and PDF digest with
the document. Replacing a batch PDF changes only its current pointer.
Earlier keyed exports retain the job from the old receipt. An older
job-specific template without a verifiable binding needs a fresh review.
An older unkeyed PDF with no recoverable identity cannot be given a job
by guessing from the filename. Selecting a file never creates an approval.

### Adjacent capabilities

The [saved browser controller](../../apps/web_app/src/recorded_preview.rs)
already captures successive views, handles dialogs, records transitions and
checks retained values. Its [optional ordering experiment](../../apps/web_app/src/recorded_entry_order.rs)
asks for a permutation of preanswered fields or an empty order. A new
dependency can invalidate the remainder. [Workspace submission](../../crates/waypoint_workspace/src/submit.rs)
requires approval. The [email action dispatcher](../../apps/web_app/src/email_action.rs)
offers approval and rehearsal. The [Gmail status](../../apps/web_app/src/gmail_routes.rs)
reports sending unavailable. Neither a status label nor a lower-level test
is evidence of a complete delivery channel.

## Proposed ownership

```mermaid
flowchart TD
  User["Select jobs and choose Prepare"] --> Intent["Validate saved revision, facts, constraints and duplicates"]
  Intent --> Journal[("One durable run per application intent")]
  Journal --> Worker["Claim one eligible run with a revision check"]
  Worker --> Inputs["Read current ad, route, candidate facts and documents"]
  Inputs --> Classify{"What does this opening require?"}
  Classify -->|missing or conflicting| Inbox["Needs your input with exact reason"]
  Classify -->|browser| View["Read whole page, frames, controls and previous results"]
  Classify -->|email| Draft["Verified recipient and unsent message"]
  View --> Muse["Muse proposes next goal, action, target and expected change"]
  Muse --> Validate{"Current identity, evidence and permission?"}
  Validate -->|unclear| Inbox
  Validate -->|read| Inspect["Look closer, resolve owner or inspect another section"]
  Validate -->|supported entry| Act["One typed operation on an isolated copy"]
  Inspect --> Observe["Reobserve and check expected result and earlier answers"]
  Act --> Observe
  Observe -->|verified progress or new evidence| View
  Observe -->|conflict or repeated failure| Inbox
  Observe -->|complete| Packet["Cross-check facts, final PDFs, answers and captures"]
  Draft --> Packet
  Packet --> Ready["Ready for review"]
  Ready --> Grant["Separate explicit approval of exact packet and destination"]
  Grant --> Test["Owned test receiver only during development"]
  Test --> Result["Receipt, rejection or uncertain outcome"]
  Result --> Journal
  Inbox --> Journal
  Ready --> Journal
```

The worker owns continuity. The browser tab can close and reopen. Only
verified transitions persist. The private model receives the material for
the current decision. Anonymous public research stays in a separate
context. No general computer control, scripts, remote model call or system
desktop access is needed.

### Where to persist the run

The [work records](../../crates/waypoint_store/src/work.rs) preserve
claims, packets and grants. They do not represent a pending selection.
The [source runs](../../crates/waypoint_store/src/source_runs.rs) own
individual copy, preview or rehearsal operations. Their
[migration](../../crates/waypoint_store/src/lib.rs) limits active ownership
and binds cleanup to the native task. Do not repurpose that slot as a
list of selected jobs. A durable parent should reference those existing
child task IDs and receipts. Check for an existing operation key before
starting a child. A crash between admission and response must recover it.

Use [queue eligibility](../../apps/web_app/src/workspace_read.rs) inside
the same snapshot as the stored job and listing activity. Reuse
[listing revision and destination checks](../../apps/web_app/src/saved_listing_binding.rs)
at admission and before each dependent action. The existing
[inspection route](../../apps/web_app/src/form_inspection_routes.rs)
records a pending review before starting a task. Preserve its handling
of a failed launch and its active session protection. Opening the form
should mark the child inspected, never the parent complete.

There is a specific gap between the two reads. The current queue returns
ID, title, employer and status. Inspection later reads the listing again
by ID. A listing can change in between. Bind the first durable command to
the exact reviewed revision and route, refuse a replacement and show
the changed evidence. Use the existing workspace `has_duplicate_hold` and
`packet_with_readiness` checks at their respective boundaries. Read-only
inspection of a duplicate can still help a person decide what to keep.

### First integration tests

| Trigger | Required observable outcome |
|---|---|
| Select A, its confirmed alias, B and one unavailable job | Persist one active run for A, a reference from its alias, an independent run for B and a reason for the unavailable job. |
| Replay the same command after losing its response | Return the original IDs in the original order. Reject the same key with changed inputs. |
| Edit the destination between the list read and preparation | Show what changed. No browser action or approved artifact may use the replacement. |
| Close the tab while A needs an answer | A stays paused. B can finish locally. Reopening shows both states without starting either again. |
| Stop while a saved source child owns the browser | Recover its operation key and cleanup state. Release the slot only after verified exit. |
| Correct a fact after PDF review | Retire the affected pending answers, files and approval together. Preserve unrelated work and historical evidence. |
| Restart after an ambiguous test handoff | Reconcile with the owned receiver. Keep the uncertain state until there is evidence. Never repeat the write. |

### Persisted contract

* **Identity.** Store run ID, request ID, workspace, canonical opening,
  candidate revision, source digest, channel, destination, policy version
  and current state. Keep an immutable attempt ID per attempt. Make
  repeated enqueue idempotent and reject a second active intent for
  another alias of the same job. Reuse existing job and attempt records.
* **Recovery.** Persist owner generation, current revision, last verified
  step, stop reason, timestamps and artifact digests in the encrypted
  store. Claim via compare-and-swap. Append a transition and update the
  projection together. Never hold a database transaction while waiting
  for browser, network or model work. Reclaim a lost worker only with a
  fresh observation. Discard actions from older generations.
* **Evidence.** Bind each operation to one document generation, frame,
  form, section and field occurrence. Include question, visible values,
  current options, available evidence IDs and permitted operations. Keep
  screenshots and PDFs in the existing attempt archive. Persist references
  and hashes instead of copying model files, full DOMs or duplicate images.
* **Invalidation.** A changed fact, job, template, question, owner or
  destination invalidates affected pending steps and approval. Recompute
  dependencies before continuing. Preserve submitted records. Any
  unconfirmed external effect remains uncertain until reconciled.

### What the model controls

Provide a whole-page overview when complete, identify partial captures,
and allow additional detail for small text, clipped areas or nested scroll
regions. Give Muse the current accessibility and native view, unresolved
questions, relevant verified facts and the previous action's result. It can
ask to inspect, reveal, choose, type, attach, navigate within the rehearsal,
validate, request a fact or stop. It chooses the next operation and predicts
an observable change. A plan for several steps is provisional.

Before each operation re-resolve the target and its parent. After it,
compare actual values, visible labels, selected options, attachments and
earlier dependent values with expected evidence. A redraw retires old
references. If a valid choice clears another answer, refresh both controls,
re-evaluate dependencies and re-enter only when the fact and observed
meaning still match. If the same state, intended change and result recur
without progress, stop with the reason. Keep the existing shared deadline
and resource checks. User-only facts, verification challenges and
consequential actions stay outside the planner's authority.

### Why combine the two views?

[Playwright snapshots](https://playwright.dev/mcp/snapshots) describe
current references and bounds. [Vision mode](https://playwright.dev/mcp/vision-mode)
can help with controls missing from a structured view. [Stagehand](https://docs.stagehand.dev/v4/basics/observe)
separates discovering actions from executing them. [WebSight](https://arxiv.org/abs/2508.16987)
is a useful vision-first alternative. The [GUI agents survey](https://arxiv.org/abs/2609.02309)
motivates comparing overview plus detail against full-page only. Neither
paper benchmarks this installation. Compare identical input, model, order
and permitted actions before promoting a change.

Reports of [changing element indices](https://github.com/browser-use/browser-use/issues/301)
and [multiple locator matches](https://github.com/microsoft/playwright/issues/30069)
motivate replacement and ambiguity controls. [WebCanvas](https://arxiv.org/abs/2406.12373)
and [ERPBench](https://arxiv.org/abs/2609.17885) motivate grading the
resulting state at intermediate milestones. [BrowserGym's evaluation
discussion](https://github.com/ServiceNow/BrowserGym/issues/304) illustrates
why the exact grader version matters. Keep independent truth outside prompts.

### Counterexamples to keep in the next-action evaluation

* A driver can finish a call without changing a field. In the
  [browser-use report](https://github.com/browser-use/browser-use/issues/5438),
  some missing targets appeared as successful actions. Force the target to
  disappear between observation and execution. Expect a fresh observation
  and no credit for the previous action.
* A page can show the right label in the wrong frame. The
  [Stagehand discussion](https://github.com/browserbase/stagehand/issues/870)
  concerns nested frames in version 2.4.1. Repeat a label in parent and
  child, remount the child and check both fields. The parent must remain
  untouched. These reports motivate tests, not claims about current versions.
* [Odysseys](https://arxiv.org/abs/2604.24964) grades separate parts of
  long tasks. Keep the end-to-end pass binary for a reviewed packet, but
  also record the first wrong action, failed recovery and earliest lost
  value. This distinguishes a reasoning problem from an execution problem
  even when both result in the same manual stop.
