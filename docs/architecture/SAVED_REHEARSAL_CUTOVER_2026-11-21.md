# Durable saved-form rehearsal cutover

The first R01 migration makes the workspace owner finish a saved-form operation independently of the browser tab. Start with the shared lifecycle for a public page copy, its recorded preview, and an isolated autofill rehearsal. Keep their existing browser and network permissions. The full implementation sequence and product acceptance criteria remain in the [architecture execution plan](IMPLEMENTATION_2026-11-21.md) and [active queue](../ACTIVE_DEVELOPMENT_PLAN.json).

The first implementation checkpoint verified the shared owner and report lifecycle on a compiled Windows preview. Preparation and publication now run on the worker. The second checkpoint measured a 56 MiB staging pair and checked the isolated native lifecycle and report path failures. [Saved-form run recovery](../g1/SAVED_FORM_RUN_RECOVERY_2026-11-22.md) · [Responsiveness evidence](../g1/RESPONSIVE_SOURCE_RUNS_2026-11-22.md)

## Baseline before the cutover

On `c51531e8debf5affb5a21d95b446bab0c1b3f203`, start stages an attempt and launches a bounded worker. The child writes a file and returns a size and hash receipt on stdout. The parent checks the receipt after process-tree teardown. A request to the status route then collects the result, updates the attempt, and places the latest response in an in-memory slot that expires after ten minutes. The owner loop does not collect this work on its own. Cancel sets a signal while the current shutdown path leaves the capture thread outside its explicit drain sequence. [Routes](https://github.com/strmt7/smart-job-seeker/blob/df25a566b8d4512cf206c80e04e50da4ce8fae37/apps/web_app/src/main.rs#L3444) · [Worker and result handling](../../apps/web_app/src/job_capture.rs) · [Owner loop](https://github.com/strmt7/smart-job-seeker/blob/df25a566b8d4512cf206c80e04e50da4ce8fae37/apps/web_app/src/main.rs#L9841)

At that revision, `source-page-summary.json` used create-only writes. History, selected details and replay read it directly. The current ledger binds report bytes and request identity across these read paths for current-format reports. [Attempt summary and details](https://github.com/strmt7/smart-job-seeker/blob/db0dd482c118d63c3d6b7dc46a60d0b606dba540/apps/web_app/src/attempt_record.rs#L1027) · [Replay source and archive checks](https://github.com/strmt7/smart-job-seeker/blob/db0dd482c118d63c3d6b7dc46a60d0b606dba540/apps/web_app/src/recorded_preview.rs#L58)

## Ownership and durable state

```mermaid
sequenceDiagram
    participant Tab as Local workspace tab
    participant Owner as Workspace owner
    participant DB as Encrypted run ledger
    participant Worker as Capture worker
    participant Browser as Contained headless child
    participant Files as Application record
    Tab->>Owner: Start with an operation key
    Owner->>DB: Reserve run and bind selection intent
    Owner->>Worker: Assign run with a copy of the workspace lock handle
    Owner-->>Tab: Return run identity
    Worker->>DB: Attach to the current protected workspace
    Worker->>Files: Write staged evidence
    Worker->>DB: Bind the request digest and hold the cleanup reservation
    Worker->>Browser: Start with an empty request pipe
    Worker->>Worker: Assign the child handle and verify Job membership
    Worker->>Files: Record the contained process identity
    Worker->>Browser: Release the bound request to the contained process
    Browser-->>Worker: Report task-bound progress over the diagnostic pipe
    Browser-->>Worker: Return result receipt
    Worker->>Files: Verify teardown and publish the report
    Worker->>DB: Commit terminal outcome and report identity on its own connection
    Worker-->>Owner: Return commit and teardown status
    Tab->>Owner: Read status after reconnecting
    Owner->>DB: Read the run projection
    Owner->>Files: Verify the selected report when requested
    Owner-->>Tab: Return status and current input validity
```

- **Admission.** Append the next store migration. Reserve one active capture or rehearsal per workspace in a transaction. Bind a generated run ID, job and attempt ID, operation mode, an owner generation, and the caller's selection intent. Use a client operation key scoped to the workspace to recover from a lost start response. Replaying the command with that key returns the original run even after the profile changes. Reusing the key with a different command returns a conflict. The key identifies an operation, while the existing job and application identity rules still govern duplicates.
- **Prepared inputs.** Stage under the reservation and persist the source and applicable policy revision, selected candidate revisions, and prepared input digests before launch. Bind the worker to the exact serialized request it receives. Verify the archived source inventory and entry manifest, candidate snapshot and selected PDF hashes, and requested model selection. Track the observed runtime profile separately once it is available. Save only the bindings and bounded state in the database. Keep the full attempt evidence in the existing folder. Record staging and launch failures as terminal outcomes with any partial artifacts retained.
- **Lifecycle.** Distinguish reservation, active execution, and stop requested. The contained process sends bounded progress notices for its task before it writes the corresponding phase evidence. The supervisor reads the diagnostic pipe and keeps Stop independent of phase-file reads. The terminal receipt remains on stdout. The worker commits independently of any status read and retries SQLite contention on its own connection. The control loop collects the completed worker and releases admission after verified cleanup and commit. Historical status comes from the ledger. Reopening reconciles an unsettled reservation.
- **Cancellation.** The Stop response acknowledges the accepted local signal. The worker stops native work, verifies cleanup and then records the terminal outcome. An open run remains visible with its stopping status while storage is busy. Once publication begins, a new Stop request cannot change the outcome. Any interrupted, uncommitted run is recovered as interrupted. Preserve owned resources and evidence until verified cleanup and preserve borrowed runtime state.
- **Native launch and cleanup.** A capture child starts without a request. The supervisor assigns its native handle to a memory-limited Job, confirms membership and persists the process identity before sending any input. A child whose launcher exits before admission gets EOF and exits before setup. The admitted process uses an attempt-owned scratch folder. Its browser ownership records carry the capture ID. After the process tree drains, the supervisor verifies profile removal before deleting its scratch folder and releasing the model namespace. Browser recovery can still recognize earlier unscoped records. [Loaded-model Stop evidence](../g1/OWNED_QWEN_STOP_2026-11-22.md) · [Capture child](../../apps/web_app/src/capture_child.rs)
- **Commit.** After exit is verified, check the worker receipt against the run and request, and validate the report and required artifact receipts using their native byte lengths and hashes. Publish the parent-verified report atomically and read it back under the existing size budget. Commit its identity and terminal state together. Record failure when a required publication step fails. A retry of the same finalization uses its existing known artifact identity and cannot duplicate terminal events. Build on the existing screenshot, PDF and replay integrity checks at their read boundaries.
- **Recovery.** The exclusive workspace owner records a prior active run as `interrupted` and preserves its partial artifacts. A worker checks the capture and private model creation identities and reconciles the exact run's browser profile and runtime folders. The private model namespace is created with a complete, staged ownership record. Cleanup keeps that record until the runtime payload is gone. A later owner can remove an empty markerless directory with a nonrecursive call. It retains nonempty markerless directories for review. The encrypted ledger holds the reservation until the worker confirms cleanup for the same request digest. A mismatched receipt or incomplete cleanup leaves the workspace available for review and holds new capture work. Prior schema versions retain historical reports and the existing read path. [Interrupted cleanup qualification](../g1/SAVED_FORM_INTERRUPTED_CLEANUP_2026-11-22.md)
- **Freshness.** Recheck source identity and the selected candidate inputs on completion and read. Distinguish input changes from corrupted evidence and from execution failures. Before a recorded preview or rehearse operation consumes a new-format copy, require the matching committed capture receipt and verify the archived inventory. Keep the existing bounded read for older copies. An operation's `complete` status confirms its report was committed. Field checks, manual stops, and end-to-end workflow completion keep their independent evidence.

### Reading saved page evidence on Windows

Live and reportless statuses stay on the workspace thread. Status reports, selected page details and saved questions use one headless process with a bounded private pipe. A committed report requires its ledger receipt. A legacy attempt keeps its bounded read and identity checks. Up to three requests for identical evidence share one check. The workspace owner applies current source and candidate revisions after verification and serves other controls while the worker is busy. [Report reader](../../apps/web_app/src/source_report_read.rs)

```mermaid
sequenceDiagram
    participant Tab as Local workspace tab
    participant Owner as Workspace owner
    participant Ledger as Encrypted run ledger
    participant Reader as Contained evidence worker
    participant Files as Application record
    Tab->>Owner: Request status, page details or saved question
    Owner->>Ledger: Bind selected record and available receipt
    Owner->>Reader: Assign Job and send the bound request
    Reader->>Files: Check identity, bytes, digest and archive inventory
    Note over Owner: Serve other authenticated controls
    alt Verification finishes within deadline
        Reader-->>Owner: Return report and requested draft history
        Owner->>Ledger: Recheck current source and candidate revisions
        Owner-->>Tab: Return the selected view
    else File access times out
        Owner->>Reader: Terminate and verify process exit and Job drainage
        Owner-->>Tab: Report temporarily unavailable evidence
    end
```

A completed answer first goes through the same report check. The owner compares its context digest with current facts, profile and job information and requests publication of the exact draft. The worker rechecks the report, writes the create-only sidecar and verifies the saved contents. The owner rechecks the answer binding before acknowledging completion. A correction during publication leaves any saved bytes attached to their original context as a historical draft. [Saved question workflow](../SAVED_QUESTION_DRAFTS.md) · [Archive and acknowledgement](../../apps/web_app/src/source_answer.rs)

### Run states

```mermaid
stateDiagram-v2
    [*] --> Reserved
    Reserved --> Running: request digest holds cleanup reservation
    Reserved --> Interrupted: owner lost before native handoff
    Running --> Terminal: verified exit and durable report
    Running --> Interrupted: prior owner lost
    Running --> RecoveryHeld: terminal failure with teardown unverified
    Interrupted --> Recovering: reopen with a bound native reservation
    Interrupted --> Terminal: no native reservation to clear
    RecoveryHeld --> Recovering: reopen with the exclusive workspace lock
    Recovering --> RecoveryHeld: ownership or cleanup cannot be verified
    Recovering --> Terminal: scoped cleanup proven and reservation released
    Terminal --> [*]
```

The recovery state describes resource admission. The old run keeps its `interrupted` or `failed` outcome after cleanup. [Run ledger](../../crates/waypoint_store/src/source_runs.rs) · [Windows recovery](../../apps/web_app/src/capture_recovery.rs)

SQLite remains the local authority for operation admission and outcome. The database transaction and filesystem writes have independent failure points. Account for each crash window and exercise the actual database journal and filesystem behavior before making a durability claim. Preserve native process ownership independently of the ledger. The linked research informed this design and its failure cases. [SQLite, activity retries and runtime references](SOURCE_AUDIT_2026-11-21.md#primary-research-and-decisions)

## Implementation order

1. Freeze a current normal-entry-point run with the local tab absent and a Stop/restart baseline. Retain the existing matched and held-out archived cases, worker exit receipts and observed model configuration. Use fictional archives for interaction. Record exact source, fixture, profile and process identities.
2. Add the migration and typed storage operations in `waypoint_store` and expose them through `Workspace`. Start with admission, state compare-and-set, terminal receipt and interrupted-generation recovery. Verify that pre-existing attempts and workspace opening still work under SQLCipher.
3. Integrate reservation and request binding into `job_capture`. Route status and cancellation through the ledger. Retain the worker handle, collect from the workspace owner without a client, and reconcile active work at shutdown and reopening. Keep the existing status route, run identifiers and web review flow compatible.
4. Use the same durable result reader for status, new-format attempt details and replay admission. Update the interface to distinguish stopped, interrupted, damaged evidence and needs review. Keep original job ads, draft files, answers and screenshots accessible when a run stops partway.
5. Run the acceptance matrix below, followed by the canonical Windows workspace checks and build. Preserve the qualified 65,536-token Q8 Qwen configuration and its supported external-runtime path during this cutover. Measure alternate model profiles in a separate matched comparison after the lifecycle is stable.

## Acceptance matrix

| Scenario | Required evidence |
| --- | --- |
| Lost start response or two simultaneous starts | Same operation key recovers the same run. Conflicting payloads or distinct concurrent starts create no second active worker. |
| No tab, reconnect, app reopen | The normal owner commits without status polling. Both the latest run and a selected earlier task ID report their committed status after reopening. |
| Crash at reservation, launch, file publication or database commit | Reload distinguishes interrupted runs, partial files and committed results. A worker file without an authoritative commit never advances the run. |
| Store busy, failed artifact write or invalid receipt | Other local controls remain responsive. Repeated finalization stays idempotent. Reported success requires the durable commit and verified evidence. |
| Stop before launch, during active work and concurrent with completion | Tests prove transition ordering and process-tree exit separately. Shutdown failure remains visible. Use actual native containment for the cleanup evidence. |
| Source, manifest, report, candidate or document changed | Identity or freshness check detects the changed input. Verify both the status response and the attempt reader. Old results cannot be displayed as current evidence. |
| Compatibility and containment | A migrated copy of a pre-existing workspace retains old history and export. The fictional receiver sees zero deliveries and no candidate-bearing network traffic during rehearsal. Record process exit, peak memory, available RAM and new firewall events. |

Move to additional form platforms after the cutover passes the normal-entry-point matrix. Keep independent work on public job discovery, document comparison and the remaining source audit in the active queue. This plan records a scoped review of the shared capture and replay lifecycle. The broader line-by-line audit and release qualification remain open.
