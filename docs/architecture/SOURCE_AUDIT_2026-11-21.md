# Repository source and assumptions audit

## Source inventory and review scope

Line-specific historical source references below use immutable reviewed
Git commits. Current ownership and subsequent checkpoints use the
current file paths and source-bound qualification records.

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

### December 4 reviewed-template archive retry

The source walk followed conversion result collection, the workspace writer
transaction, job attempt creation, the terminal response and browser reload.
The previous terminal cache replayed archive failure after the volume
became writable. The current edit owner uses the original task ID for the
archive, keeps the exact input and output digests and checks the current job
context before retry. The Documents view keeps the archive retry independent
of an active edit. An existing partial record stays in place. The paired
compiled check reproduced the old failure and verified one new record with
the exact saved bytes. The retry lasts for the latest collected edit in the
running app. [Edit owner](../../apps/web_app/src/docx_edit_task.rs) ·
[Qualification and scope](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-the-job-record-for-a-published-template-edit)

### December 4 durable template edit receipts

The next walk followed receipt admission and migration through the store,
workspace, edit worker, filesystem record and browser recovery. The file
inserts and receipt share the writer transaction. The new schema keeps the
previous reviewed export table and its receipts. The replay verifies the
original job context before creating a missing job archive. If an archive
already finished, replay compares its finalized event binding and the
exact file digests before marking the receipt complete. A changed material
or incomplete archive requires review. This walk examined the changed
contracts and their tests. [Storage boundary](../../crates/waypoint_store/src/template_edit_receipts.rs) ·
[Restart verification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-published-template-edit-after-app-restart)

### December 4 PDF glyph mapping review

The PDF review followed the selected text-show operator through byte
encoding, fallback handling, rendering and document publication. A source
font can yield the same extracted letters and a different visible glyph.
The stream editor now compares explicit standard-font assignments before
saving the replacement. The compiled check confirmed that a conflicting
edit requires manual review and that both accepted controls preserve exact
output bytes. [Source and comparison](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-the-visible-glyph-for-a-pdf-replacement)

The structural map at `349053fd` covers 288,923 physical lines in 934
first-party source, test and configuration files, including 13,343
function and callback ranges. The same six CSS and PowerShell paths
produced the same 13 parser diagnostics as the previous checkpoint.
The inventory retained 245 server addresses and now records 303 explicit
browser calls. The one additional call uses the registered template-edit
status POST. The dynamic form snapshot still resolves to the registered
selection, text and choice POSTs. Manual semantic review continues on
the release-critical workflows in the ledger.

| Private inventory | SHA-256 |
| --- | --- |
| Structural map | `9fb263f634e9a8a3e5573b29a21119cb66b607044b9c2febb8f3a4758e09bbfa` |
| HTTP method ledger | `af34f5f75058e81959ecccb7189b64ced16c1d4c9103f9e39476cf80f0341515` |

The change map from `a13641ce` identifies 1,111 added or changed target
lines across 16 mapped first-party files and 62 intersecting function
or callback ranges. The document admission, receipt, archive and glyph
paths have focused semantic review and workflow tests. The change map
keeps the affected ranges available for the remaining maintenance review.
Its SHA-256 is `e702ffbe291c347d185c9fe632863c1efa5c8862400343041844be9b77e17732`.

The Markdown renderer processed 408 tracked documents. The project link
check parsed 405 documents and verified all 2,054 local targets and
heading fragments.

### December 4 template archive queue review

This focused review followed archive status from the receipt-backed
Documents endpoint to the saved browser pointer, status announcement and
button focus. The existing terminal response still identifies the completed
edit. The browser asks for the latest pending ID in a separate read, guards
the tab value across the request and retains a retry action when that read
fails. The compiled comparison reopened two saved jobs, verified both
archives and exercised the keyboard at both tested widths. [Workflow and evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-several-template-job-records)

The structural map at `09fbea8e` covers 934 first-party files, 289,055
physical lines and 13,344 function and callback ranges. The 13 parser
diagnostics remain in the same six first-party paths. The 245 server
addresses map against 304 explicit browser calls. The added call matches
the existing pending-template POST. The previously traced 28 indirect
sites and the computed form snapshot endpoint retain their routes.

| Private inventory | SHA-256 |
| --- | --- |
| Structural map | `913f6a8e4a52a912e8cba7c11739af88715e65ad91e7531514e0f08bd8ddce20` |
| HTTP method ledger | `b36a6c83f12294f4b080975027b9c5ae11a99d2b7280ef6f48bbd18fdd55d975` |

### December 4 batch draft admission review

This pass followed the saved batch ID and kind into the review-queue read,
admission snapshot, pending request and terminal collection. The scoped
read validates every requested identity and carries one eligibility result
per role in request order. The admission snapshot reads the same eligibility
before it captures facts, profile, template or description. The browser
advances on a definitive refusal and preserves its exact request after a
lost reply. The existing single-role request retains its earlier admission
rules. [Admission owner](../../apps/web_app/src/draft_start.rs) · [Collection owner](../../apps/web_app/src/draft_review.rs) · [Paired workflow evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-role-eligibility-before-batch-drafting)

The structural map at `c8875caa` covers 934 first-party files, 289,237
physical lines and 13,361 function and callback ranges. The earlier 13
diagnostics remain in six parser inputs. The 245 server addresses and 304
explicit browser calls retain their earlier route inventory. The 28 indirect
sites and computed form snapshot endpoint retain their traced paths.

| Private inventory | SHA-256 |
| --- | --- |
| Structural map | `050b6d97fc4bd52b02423c0a95b32872a962d3555bfb96da6de62ac32dfb85f7` |
| HTTP method ledger | `7d55fb6df0838fa83e456cc803da803ceef9d8c6bc7a282bf1b4275f6ad0328d` |

### December 4 search and listing recovery

This targeted read followed quick search through the form, local route and
the worker's active and completed slots. A saved task is replayed with
`/api/web-search/status`. `/api/web-search/pending` discovers an unread
task after the start response was interrupted. The tab now keeps the
saved task when that discovery request fails and uses it for the inline
retry after incomplete collection. The owner marks its cached receipt as
read when status collection succeeds. The existing provider pause reply
still terminates collection and shows the retry time.
[Search route owner](../../apps/web_app/src/web_search_routes.rs) · [Search task owner](../../apps/web_app/src/web_search.rs) · [Compiled search recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-results-from-a-single-web-search)

The listing and application-check review followed the selected queue's
saved phase and task through both startup collectors. The queue keeps its
application-check task and verifies current evidence against the saved
job. The individual listing panel can collect a completed receipt when
its active slot is empty. The browser fixtures interrupted replies at
the workspace routes. The scoped checks cover tab reload with the same
app process and mounted workspace.
[Listing route owner](../../apps/web_app/src/listing_inspection_routes.rs) · [Application-check owner](../../apps/web_app/src/application_check.rs) · [Compiled listing recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-interrupted-listing-inspection)

The phrase picker verifies its bound digest through the planner owner.
Each target input keeps its newest outstanding choice. Manual input
retires that choice before removing the existing digest binding. The
batch append checks that its control still belongs to the mounted plan
before it writes to the editor or clears the old plan.
[Planner route owner](../../apps/web_app/src/search_plan_routes.rs) · [Compiled phrase ordering](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-manual-search-text-and-newer-phrase-choices)

The board collector reads `/api/discover/status` for one run and shows the
stored board reports in order. The owner appends reports as each board and
checkpoint commit. A full workspace read serves the regular dashboard.
The collector issues its next status read while the dashboard read is
pending. Later reports share one follow-up read during the same run, and
ranked mode skips the full request. The terminal report controls removal
of the exact task from tab state. Start and pending lookup share one tab
guard. The start reserves a request identity in tab storage before
sending. An uncertain acknowledgement follows that identity, not a
newer owner. Normal reload and a new-start click both recover an
earlier saved receipt first. A no-receipt recovery checks the owner.
[Board task owner](../../apps/web_app/src/discovery_task.rs) · [Slow dashboard qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#delivering-board-reports-during-a-slow-dashboard-read) · [Admission recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#admitting-and-recovering-one-board-run)

Once the worker sees Stop, it starts no further boards. A completed fetch
keeps its place behind any queued report and uses the existing delivery deadline.
The browser binds Stop to the task it is collecting and restores the control
when the active task's acknowledgement is incomplete. A reply received after
that task's controls close leaves any later run's status alone.
[Stop qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#stopping-board-discovery-after-the-current-fetch)

The phrase planner also has a pending lookup and an exact task read.
Their collectors keep the task reference through incomplete replies and
give both the planner and quick search the same retry action and focus
rules. The browser fixtures rechecked both callers on the same compiled
app. [Planner owner](../../apps/web_app/src/search_planner.rs) · [Compiled phrase recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-phrases-without-starting-another-plan)

The route review also found the planner's terminal `stale` reply. The
Rust producer fixture verifies it after a candidate fact changes. The
browser now retires that superseded task and preserves retry for incomplete
status responses. [Search task contracts](CURRENT_ARCHITECTURE_2026-11-21.md#search-and-listing-task-contracts)

The structural map at `3f724093` covers 992 first-party files, 321,396
physical lines and 15,188 function and callback ranges. The parser
reports 13 diagnostics in six first-party paths. The ledger counts
245 server addresses, 204 explicit browser route and method pairs and
252 explicit calls. Two radio starts now use the existing visual review
collector. The contextual review resolved 45 indirect requests, classified
one non-request literal and checked three fixed snapshot POST variants.
Both listing queue branches now use explicit admission and collection
helpers. Template advice now shares two bounded start/status route
selectors across planning and passage suggestions. CPU extraction and
preview share four start/status route literals. Together the traced
requests reach 40 distinct route and method pairs.

| Private inventory | SHA-256 |
| --- | --- |
| Structural map | `df6fa04a2bd0fa00f5c88bc4088e6a5f893847d9b9ea8c6df7e7dc11d9363fb5` |
| HTTP method ledger | `35ac2e7d56dd48ba46cb3b3710802223183a11eaa4d794e8837f348f07452bd0` |
| Contextual request trace | `f6c4b251c29fe27fb4b75b8b99e9bd4b72dd0bef637e373797412aeb2f9af621` |

Choice labels, selected values, displayed options and radio reviews
use the same browser collector. The radio scope distinguishes the
question and option, and the server checks the scope before consuming an
active or retained task. Completion compares the live radio inventory
and crop with the captured evidence. Choice opening, scrolling and
selection share the action collector. Its scope includes the exact field
and matches the option or scroll direction when applicable. Dropdown and
radio advice have a separate shared collector. Its task binding includes
the answer digest, so the full answer is required only when starting advice.
Older task-only status requests keep their existing contract.
[Choice opening and scrolling](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-opening-and-scrolling) · [Choice advice](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-advice-for-the-exact-answer) · [Radio visual reviews](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-radio-question-or-option-check)

The custom radio inventory distinguishes a recognized native-only group
from an unavailable observation. The native group stays in ordinary form
inspection. The result for a group with a mixture of visible native inputs
and custom options stays incomplete for that group. Recorded form
projection and captured-frame mapping use complete custom observations.
[Mixed radio qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#inspecting-native-and-custom-radio-groups-on-one-page)

The pending and status endpoints for control vision now have a dedicated
HTTP owner. Scope validation, live capture qualification, result recording
and pending review cleanup move together. Normalized Rust comparison and
paired compiled HTTP requests check the same error and status behavior.
[Visual status route ownership](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-status-route-ownership)

The shared visual collector returns to the caller after 126 running
polls and retains its scoped receipt. This gives the operator the same
status recovery action across choices and radio groups.
[Long-running visual recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#returning-control-during-a-long-visual-review)

All six visual start routes now belong to the same HTTP owner as the
pending and status routes. The three admission paths retain their own
eligibility and image checks. The capture publication sequence decides
the event type and records pending work before starting the worker.
[Visual admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-the-visual-review-admission-lifecycle)

Dropdown and radio advice share the HTTP request validation, deterministic
option matching and model admission path. Their inventory observations
retain the control-specific requirements. The scoped status and prompt
worker keep their existing behavior.
[Advice owner qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-radio-and-dropdown-advice-admission)

The visual, advice and reviewed choice action routes now have dedicated
owners. The span of the main Rust dispatcher decreased from 4,210 lines
at `2322163c` to 3,099 at `b0a4402a`. Its branch count decreased from
537 to 410 as the logic moved to the route owners. The 245 server
addresses remain accounted for.
[Choice action owner qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#owning-the-reviewed-choice-action-lifecycle)

Control advice, focused checks, reviewed actions and link ranking now
have bounded foreground polling. Their existing receipts govern status
retry and are retained when the wait limit is reached.
[Foreground wait qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-foreground-waits-across-form-review-tasks)

Focused control visual status now checks the saved review session,
ranking task and control index against active and retained results before
processing the status. A non-focused visual task cannot satisfy that
scope. A positive or negative terminal result retains its binding.
[Focused scope qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-focused-visual-status-to-the-reviewed-control)

The control-ranking start, pending, status and scroll-only location
routes use a dedicated owner. The active and retained ranking own the
review identity, and scoped status checks it before result qualification.
The comparison preserved the start and location bodies and the
status body outside the intentional scope change.
[Source owner](../../apps/web_app/src/control_rank_routes.rs) · [Control ranking qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#control-ranking-and-location-ownership)

Two shared in-process fixture owners were corrected without changing
production task behavior. Direct discovery collection keeps its own
workspace while a concurrent server skips a fixture-owned slot.
Assessment fixture teardown joins the actual shutdown thread after the
test releases its owner lock. The regression harnesses preserve the
failure observations, focused repeats and full workspace retry.
[Fixture isolation qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#isolating-reports-and-joining-assessment-fixtures)

Control-ranking admission and its retained result now share one state
lock and an immutable session/snapshot binding. The browser stores a
preallocated ID before the first send and does not need to rediscover
the pending owner after uncertain admission. New prefixed status IDs
require the saved review; the legacy status contract remains.
[Control admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-the-control-ranking-admission)

Choice advice admission stores the review, control, answer hash and
snapshot binding under one state lock. Direct exact results have a
separate retained slot from model-backed results. Both use the
preallocated request ID for uncertain admission and live qualification.
[Choice admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-choice-advice-including-exact-answers)

Focused and choice visual admissions bind one request to an immutable
capture receipt. The active or latest retained admission returns its
original crop instead of acquiring new evidence. Scoped status still
requires live requalification against the capture hash and snapshot.
The receipt does not authorize a subsequent interaction.
[Visual admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-focused-and-choice-visual-reviews)

The reviewed action owner keeps active and last completed action
state under one lock. Exact admission is bound to the original
operation and one-use visual task. Replay returns only a receipt;
status checks the review and action scope before collecting.
[Choice action admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-reviewed-choice-actions)

Whole-form visual polling checks the original review, segment,
half and target before consuming the active or retained result.
The same browser helper covers foreground collection, final segment
rechecks and stored receipt recovery; it removes two duplicate
status call sites and retains malformed receipts.
[Whole-form recovery qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#scoping-and-bounding-whole-form-visual-recovery)

The dedicated whole-form visual route owner separates admission from
collection and keeps the original freshness body. Exact receipts
retain one start image separately from the observation history;
the archive writer, archive lookup and screenshot viewer share the
legacy and stable task identity contracts.
[Whole-form admission qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-whole-form-captures-and-retaining-their-archive)

Duplicate comparison state holds one active and one retained result
under one lock. The ordered pair and pending review revision bind
the admission and status; the complete listing digest is rebuilt
before displaying current advice. The pair summary supplies source,
publication and observation dates without classifying identity.
[Duplicate comparison qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-comparisons-to-the-reviewed-pair)

Duplicate search owns the active and retained state together. The
HTTP owner normalizes the job and page, checks admission replay before
candidate sampling, then verifies the original input digest before
publication. The web collector shares that scope across status,
cancellation and cursor progress, preserving incomplete pages.
[Duplicate search qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-search-to-the-original-page)

Application checks share one active and retained state owner and an
exact original job and route scope. The standalone and selected-listings
queue use one admission/status collector with separate saved receipts.
An earlier unclaimed queued result requires explicit recovery. The
saved-listing revision check remains the authority for current contact
and application-route evidence.
[Application check qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-application-checks-to-their-original-route-and-queue)

Listing inspection retains one active and one last result with its
normalized requested URL and original attribution and caller. The
HTTP owner matches scoped status and discard before publishing; the
saved-reinspection target is checked before starting and before saving.
The search card and the queue now share literal admission and status
routes without sharing their receipt storage.
[Listing inspection qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-listing-inspections-to-their-original-url-and-caller)

Quick search has one active, last actual result and last deferred
admission under one owner. Original normalized provider/query,
freshness and plan attachment bind status before consuming results.
The browser preserves an earlier settled reference when admission
never fetches; the provider pause and worker deadlines stay unchanged.
[Quick-search qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-quick-search-to-the-original-query-and-provider)

Paged search independently binds the ordered plan on browser, route
and worker boundaries. The sealed header scope is checked before
full saved history is read; acknowledgement and cancellation check the
same small digest. Old run headers still deserialize. Foreground
recovery keeps exact delivered page counts and deferrals do not replace
the last actual result. [Paged-search qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-paged-search-admission-to-the-ordered-plan)

Career-history advice uses a scoped active and retained slot with
an exact original ordered entry/field receipt separate from the full
current context digest. The view checks fresh proposal identity and
editor baseline before copying, and refuses detached or replaced
reviews. [History-advice qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-history-advice-to-the-original-review-and-fields)

Template planning and passage drafting share one compact admission
digest and scoped browser collector. The extracted replacement
controller checks its view and editor. The sequential batch owns its
current passage and reviewed queue, recovering advice without
restarting earlier tasks. Completion age bounds retained passage
results. [Template-advice qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-template-advice-to-its-original-document-and-passage)

The document qualification-review owner keeps exact active and
retained document identity and the original source hash. Status and
cancellation check scope before mutation; startup recovery and current
preview ownership remain separate. Excerpts still need explicit
user review. [Document-review qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-document-qualification-review-to-its-original-source)

The PDF transcription owner matches the admitted document, page and
region before consuming results. The browser retains exact recovery,
checks inner source evidence and keeps text transfer explicit.
[PDF transcription qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-pdf-transcription-to-the-original-page-and-region)

The visual document-review owner preserves exact document, job,
source/context digests and compatible archive identity in a stable
receipt. Active and retained status/cancel share one state owner.
The browser binds stop and recovery to the original job.
[Visual document-review qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-visual-document-review-to-the-original-archived-attempt)

The four advisory document worker families now share a dedicated
HTTP route owner without sharing worker state. It owns the 13 route
branches and four route-only scope/admission decoders. The CPU
document-read and reviewed-edit owners remain separate. The central
dispatcher has 2,425 lines and 330 branches.
[Document model route qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#separating-the-document-model-http-owner)

The conversion owner now publishes the exact source-bound PDF with
a durable receipt in one workspace transaction. Stable replay checks
scope before source lookup or publication; the saved result is verified
after reopen. Legacy and failed receipts remain bounded in memory.
[Durable conversion qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf)

CPU document extraction and preview use separate typed task scopes
and the same bounded browser read collector. Scope is checked before
collection; current view ownership and OCR/coverage limitations
remain distinct from model advice.
[CPU read qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-original-text-extraction-and-pdf-preview)

Reviewed edit admission now binds a canonical ordered queue and
checks the same scope before publication or archived retry; browser
storage retains only the compact identity. The original rendering
and current source validation remain authoritative.
[Reviewed edit qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-reviewed-template-edit)

The document context owner now contains the shared visual-review and
template evidence projections previously in the dispatcher module.
The nine moved bodies match exact tokens, and their call sites use
the named owner directly. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#shared-document-context-and-ambiguous-edit-replies)

Template evidence reads now share the original explicit workspace
snapshot, with one lazy common suggestion projection per reviewed
queue. Frozen digest and concurrent writer tests preserve the
original semantics. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#capturing-template-evidence-once-in-the-original-snapshot)

The saved job binding and common template projection now have one
owner. The legacy fit projection uses the captured full listing,
and the exact description option and instruction bounds remain
part of the original digest contracts. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-saved-role-and-candidate-context-for-template-tools)

Linked reviewed edits transfer the captured source/job binding to
preparation; the worker lock no longer encloses source hashing.
Manual-only context and independent publication rechecks remain
unchanged. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-captured-binding-during-reviewed-edit-preparation)

The reviewed form-experience HTTP owner retains the active-review
guard and operation-specific confirmation/revision checks, and
keeps Linux's missing-sealing refusal explicit. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-form-experience-routes)

The saved-job mutation owner retains explicit archive/review
revisions and ordered per-job shortlist outcomes, including
protected active review reasons. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-saved-job-mutations-and-review-reasons)

Deterministic packet admission/readback now shares the draft owner.
Readiness uses the original captured packet in one snapshot; the
first-draft write remains atomic and refuses replacement.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-the-deterministic-packet-and-readiness-together)

Local runtime/model status, task lifecycle and workspace folder
Settings share one HTTP owner. Storage pointer functions now document
readback, side effects and failure conditions. The method ledger retains
both GET and POST on native preferences, and the process override
remains read-only in Settings.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#local-runtime-model-and-workspace-settings-owner)

Reviewed history value and advice routes own the original scope, receipt,
context and settlement logic. No model action is admitted by the paired
CPU fixture; the native local fixture still checks exact field lineage.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-history-advice-and-values)

The history context now captures job/destination/profile in one read
snapshot, then decodes and builds the original evidence binding.
Admission and publication remain separate checks. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-snapshot-for-reviewed-history-context)

The deterministic packet constructor collects its exact citations while
creating the semantic spans; both preparation and readback share one
evidence projector. An unreadable legacy claim identity returns an error
before a write, and the original valid body/hash is retained.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-evidence-projector-for-packet-preparation-and-readback)

Live form answer scope, current input and exact provenance use one
owner shared with fill and navigation. The five moved helper bodies
matched exactly; scope refusal and stale terminal replay were verified.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-live-form-answers-and-exact-provenance)

The three existing-value snapshots share one original session/field/page
check and retain their compatible native reader and exact digest.
The actual local read-only form fixture passed without production sealing
or a field write. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-existing-value-snapshots)

Reviewed fill has a dedicated request owner without a new admission or
execution path. Two real local fictional fixture checks passed per build,
including archive provenance and the phone-country hold.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-fill-request)

Reviewed attachment has a dedicated request owner without a new action
path. Paired actual local fictional route tests preserve successful
readback and failed-attachment observation. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-attachment-request)

Visual focus, recapture and link ranking now have dedicated owners.
The existing background and HTTP recapture paths use the same unchanged
settlement function. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-focus-recapture-and-link-ranking-owners)

Packet citation validation keeps its original traversal order and first
match; it now amortizes repeated lookups without allocating an index for
sparse inputs. [Qualification and microbenchmark](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adaptive-first-match-claim-validation)

The native static tree scan now returns a typed inventory before live
form checks; the 17-form complete schema/walls oracle and 18 read-only
native fixtures matched. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-static-form-tree-inventory)

The remaining 28 direct matching routes have four focused owners. The
central dispatcher now spans 222 lines; all 245 server addresses
and 204 explicit browser method pairs remain present. 83 actual loopback
cases and two native local inventory pages matched.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-direct-http-route-owners)

The native rendered verification phase now returns a typed inventory
before final field mapping. The moved and retained phases match their
original bodies, and the 18 native tests and 17-form full oracle match.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-rendered-form-inventory)

Three pure field context helpers preserve bounded reference priority
and radio owner distinctions before final native mapping. Two new pure
regressions and the exact 17-form native oracle passed.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-field-reference-and-selector-context)

The bounded field-label and section-context owners retain the native
observation order, shared budgets and remaining mapping. Three new
regressions include visual evidence sequence exhaustion.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-label-section-context-and-application-contracts)

The validation message and required marker phase has a narrow owner with
separate original deadlines and cache; exact native mapping parity and
new focused checks passed. Six detached task admissions also use
fallible reservation and startup handling.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-function-contracts-validation-and-worker-launch)

The ordered native radio projection and 17 worker-start paths now
have focused owner boundaries. The exact native oracle and five
actual fictional worker journeys passed.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-radio-projection-recoverable-workers-and-web-contracts)

### Native form geometry, readback and frame contracts

4 December 2026 · `56852c78`

The scoped read covered the complete field projection, label geometry,
file readback owner and embedded readback expression. The frame review
traced the native census, recorded inline binding and completeness
certificate. That certificate requires stable frame identities and the
exact map of owners and documents inspected. The browser readback checks
the native form owner even when the file input sits outside that form in
the DOM. It rechecks the selection after reading and hashing the files.
[HTML form owner](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#association-of-controls-and-forms)

The comment changes specify the field and owner inputs, the geometry and
receipt outputs, and the states that require review. The parse comparison
matched all three edited files after excluding comments. Chromium called
both earlier and updated browser functions against the same fictional
file input. Both returned the same label geometry. An empty selection
with the matching owner was verified and one addressed to the other form
returned unavailable. The browser closed. The paired receipt SHA-256 was
`b3afd73742ac7c24f98d8e3881b357687a520c64c8c7c2b2d4776e4e3ce1889f`.
[Contract checkpoint](https://github.com/strmt7/smart-job-seeker/commit/56852c78f022f3766de26ca1d15dca918169ff84) · [Function contract conventions](../agent-tools.md#function-contracts-and-documentation-ownership)

| Source reviewed | Scope | SHA-256 |
| --- | --- | --- |
| [Field projection](../../crates/waypoint_browser/src/document_field.rs) | Whole file | `d32c6d7a395916fe5f0a236de86d66d223af3bba6655697873087f3e903f5ae8` |
| [Label geometry](../../crates/waypoint_browser/src/field_label_context.js) | Whole file | `f43b91fb445a370c255ca5bfed4326b43b58930e1e004d1a67ff8f179e46a494` |
| [File readback owner](../../crates/waypoint_browser/src/file_readback.rs) | Whole file | `699e69d9e0b4f63a810e5218cad33229a6320fa71903f0ef0566887b9d888cb3` |
| [Browser file readback](../../crates/waypoint_browser/src/file_selection_readback.js) | Whole file | `9844e23c7bb12b6baa08d6b3507854b37583b8b03ab68f115b4f3159498130c1` |
| [Frame identity](../../crates/waypoint_browser/src/frame_identity.rs) | Census, inline binding and completeness certificate | `1474e4d64c2fc57bfa6bf0511922f6b3fe1ca2550f0a5214df3fdf663f5a6512` |

### December 4 selected assessment batch review

This pass followed selected IDs from the tab through shortlist context,
assessment admission, pending task recovery and collection. The scoped
context retains the saved role order. Batch admission verifies current
availability and captures model inputs in one snapshot. The browser
updates the owning badge after a saved result and refreshes the regular
workspace when the batch finishes. Ranked pagination retains its bounded
reads. [Admission owner](../../apps/web_app/src/fit_routes.rs) · [Matched workflow](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-selected-assessment-refreshes-scoped)

The structural map at `a2691945` covers 934 first-party files, 289,310
physical lines and 13,365 function and callback ranges. The 13 diagnostics
remain in six first-party paths. The old selected-row call was removed
from this batch. The 245 server addresses and 303 explicit browser calls
retain the earlier computed endpoint and 28 traced indirect call sites.

| Private inventory | SHA-256 |
| --- | --- |
| Structural map | `4de5070b75e7aad938de8349d3a71fcfc998ba97f694c6b2fa6181cfc5086b70` |
| HTTP method ledger | `0a2e1052775fbe6f6c0fa721a008d55797a44d109bfda9dbfdaf5ddcafb6ae6c` |

After the documentation update, all 408 tracked Markdown files rendered.
The link checker read 405 documents and verified 2,071 local targets and
heading fragments, with zero invalid references.

A change map from `62f40baf` to `a2691945` records 312 added or modified
lines across five production owners for the template archive, draft batch
and selected assessment. The same record locates named function spans and
adjacent documentation. At `fa1ac8db`, the recovery helpers and request
error responses gained consistent argument, return and side-effect
descriptions. The JavaScript and Rust parse trees matched their earlier
versions after comments were excluded. All 237 JavaScript cases
passed the documentation checkpoint. [Function contract conventions](../agent-tools.md#function-contracts-and-documentation-ownership)

| Private inventory | SHA-256 |
| --- | --- |
| Scoped change map | `02d363166eec23ee6a351a2b00035642d1b09ef8782866e758b5b29b876fc7db` |
| Comment-only parse comparison | `5b4e638dac6cc9cfb859443b9e6e4b11d68f4c9c2036253974c42d4e22006b3e` |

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

The follow-up at `e4bf7ff7` additionally reviewed all 213 lines of
`rocm_qualification.rs` and all 74 lines of the revised native qualification
profile. The private source ledger SHA-256 is
`3a1f3d6ebb10173c48333e8df1e6e5db2b7f7be1b028d2539b691eb2447a219d`.
The ROCm verifier admits one reviewed recipe and file inventory and checks
its target identity. The profile verifier now requires verified draft
acceptance for each selected model stage. A changed fork needs its own
reviewed recipe, runtime inventory, lifecycle and complete-workflow
evidence before admission. [ROCm admission](../../apps/web_app/src/llama_cpp_runtime/rocm_qualification.rs) ·
[Qualification profile](../../tools/native_qualification_profile.py) ·
[Windows fork measurements](../g1/LLAMA_CPP_ADAPTIVE_KV_2026-11-26.md)

### November 26 release reconciliation

The next inventory covers the working tree at
`4be320c486f07730ac42d8bc30cd9e7c825744a1` plus the document deadline and
qualification changes, before this documentation update. It includes tracked
and new non-ignored files. It counts physical lines in UTF-8 text and hashes
binary assets separately.

| Inventory group | Files | Lines |
| --- | ---: | ---: |
| Application source | 281 | 206,034 |
| Tooling and tests | 474 | 35,412 |
| Configuration and additional text | 54 | 5,778 |
| Documentation and source artifacts | 518 | 67,140 |
| Vendored text | 31 | 316,577 |
| Binary assets | 79 | — |
| Total | 1,437 | 630,941 |

This pass read 14 files in full (3,603 lines) and 1,910 selected lines in 12
more files. Those scopes cover the native adapter, its local HTTP framing and
in-memory advice reuse, submission preflight and recovery, SQLCipher and
DPAPI workspace migration, selected durable source-run and worker lifetime
paths, and the new qualification profile helper.
The older ledger supplied five byte-identical entries, three with complete
line ranges. The larger audit remains open. Schemas included by Rust, runtime
setup and worker code, fixture inputs and most call sites have their own
pending review ranges.

| Read evidence | SHA-256 |
| --- | --- |
| Whole-tree inventory | `57a7c32fdb941a4111e321b478c8c8092ed7fceffc1daf885cbcfd978311fc38` |
| File and range ledger | `b5b7c6a8c4bac2c465cb82997768d6691b114332160fabcdfae9d63267a4c76d` |

The private receipts are under `target/release-line-audit-sysulilz/`. The
current semantic review used separate source-bound scopes for runtime and
documents, forms, inference and consequential state. The eight-file
state/authority scope had source digest prefix `f76d0c78cb31e319`. Its
results were checked against the actual application and persistence paths.
The seven-file search, fit and identity scope used digest prefix
`39edbbba2451d477` and separate exact source checks.

| Checked assumption | Finding and disposition |
| --- | --- |
| Saved-copy completion still depends on a browser tab polling. | The worker now reserves a durable source run before launch, publishes its result and is collected by the owner loop. The request digest and terminal state guard publication. Start from this implementation and qualify the remaining operation modes and crash gaps. [Worker admission](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/job_capture.rs#L429) · [State transitions](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/source_runs.rs#L154) · [Background collection](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/main.rs#L9294) |
| The submission library spends a grant and records its effect intent atomically. | The library reads and spends the grant, appends journal entries and updates job state in separate writes. The spend caller ignores a false conditional update, and preflight obtains both packet digests from the grant. The supported web surface has no submit endpoint. Keep it disabled and replace the library boundary with one verified transaction before admitting an executor. [Spend](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_workspace/src/work.rs#L469) · [Conditional update](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/work.rs#L502) · [Attempt path](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_workspace/src/submit.rs#L125) · [Route assertion](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/main.rs#L13118) |
| A failed fill proves the employer received nothing. | The library labels a fill error as uncertain but also tells the applicant nothing was sent. A native interaction can trigger page scripts. Make any statement about external effects depend on an independently observed boundary or receipt. [Failure path](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_workspace/src/submit.rs#L201) |
| Every native model task can use the older single-request timeout. | The first document content check stopped at the ten-minute request ceiling. At the measured decode rate, 8,192 generated tokens can take longer. Production PDF review and its qualification now use an absolute document deadline and task cancellation guard. The rerun produced the DOCX and verified PDF, then a late diagnostic hit the plan status TTL. The corrected check exercises stale evidence at use time. [Native review](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/document_visual.rs#L280) · [Shared deadline](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/llama_cpp_runtime.rs#L1021) · [Runtime and artifact results](../g1/LLAMA_CPP_DOCUMENT_DEADLINE_2026-11-26.md) |
| Runtime latency is dominated by the request wrapper. | The prior same-build benchmark reproduced slow native decode without the application. The wrapper still stages a Python worker for model verification and scans partial chunked replies repeatedly. Measure cold preparation, prefill and decode separately. Change those wrappers only where measured or correctness-relevant. [Native measurements](../g1/QWEN_DECODE_THROUGHPUT_2026-11-26.md#same-build-public-reference-recheck) · [Session staging](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/llama_cpp_runtime.rs#L1185) · [HTTP framing](../../crates/waypoint_inference/src/runtime_http.rs) |
| An inference-layer default describes production resource admission. | The workspace uses the public-fetch budget. The counted scheduler and its 14 GiB GPU field are exercised by tests. The owned native admission, process limits and Windows observations determine actual model capacity. Keep the fetch limits when simplifying the unused inference policy. [Library budgets](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_inference/src/lib.rs#L191) · [Actual admission](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/llama_cpp_runtime.rs#L1157) |
| Encryption migration qualifies backup and storage portability. | The Windows migration holds an exclusive workspace lock, stages SQLCipher export, checks integrity, then publishes via a hard link. The original plaintext remains available and the exported DB uses the sealed key. Test actual backup/restore, staged-file recovery, key loss, and custom workspace paths on supported filesystems. [Migration](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_workspace/src/encrypted.rs#L92) · [Export](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/sqlcipher.rs#L102) |
| A deterministic match score is already repeatable across model judgements. | The `criteria-v2` score, range and sensitivity are deterministic for one accepted rubric. Extraction and judgement can change the rubric, and overlapping evidence can generate a warning without affecting weights. Grade extraction, evidence judgement and arithmetic separately, including repeated scoring and paraphrases. [Fit calculation](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/apps/web_app/src/fit_task.rs#L4131) |
| The first duplicate-neighbor page covers the complete population. | Employer-token neighbors and requisition indexes perform bounded retrieval. The returned truncation status matters to any decision that depends on complete retrieval. The store already has independent pair hold and revision checks. Preserve these and test candidate recall and canonical reservation on deliberately similar roles. [Neighbor retrieval](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/duplicates.rs#L903) · [Hold and review](https://github.com/strmt7/smart-job-seeker/blob/4606c1ebfe4f7f4bce54182488ed91ce96e89880/crates/waypoint_store/src/duplicates.rs#L1213) |

The [current implementation order](IMPLEMENTATION_2026-11-21.md#impact-ranked-execution)
keeps the full line audit as an active deliverable and ties the first changes
to these findings.

All 15 current and target Mermaid diagrams parsed. The added durable
saved-form sequence rendered headlessly with zero external requests and
passed a visual review. Its render receipt SHA-256 is
`6565810af62598b0fd910a74d93f4ae71fa17a6ce69c1f36170637eca36b63b0`.

### Application and domain boundary line review

The pass at `4606c1eb` covered the application package manifest and all eight
Rust source files. It accounted for 2,358 physical lines, including 528
carried forward from byte-identical prior reviews of the journal, preflight
and recovery modules. It also covered the 678 lines of the domain package,
the 817 lines of the store's email and prefill modules and 1,484 selected
lines in related workspace, app and store sources. The private range ledger
SHA-256 is `b2578561a1819366f19eb7f8ca1ce89cbad6b4f06989ea0164acac3ebbb9d528`.
The related-authority search scope has digest prefix `7fe8d7ac2ed7f518`.
The remaining source stays in the full-repository queue.

- The typed form schema binds current requiredness, editing mode, sections
  and option names. The independent-entry observation keeps page barriers
  when changing selector scope. A live driver must still verify its native
  document, current control and authority immediately before action.
  [Schema](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_applications/src/form_mapping.rs#L71) ·
  [Driver contract](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_applications/src/driver.rs#L79)
- The library's receipt checks recognize an identifier or an apparent
  acknowledgement. Destination, original application and delivery attempt
  identity remain requirements for the future production adapter.
  [Receipt parser](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_applications/src/receipt.rs#L28)
- The email store already reserves a reviewed message and consumes its
  approval in one immediate transaction. It checks both forms of history
  across resolved duplicate aliases, including indirect aliases. This is the
  existing basis for consistent browser and mail exclusion. Prefill is its
  own one-use record. It leaves submission state alone and does not establish
  the absence of a server-side effect.
  [Email reservation](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_store/src/email_handoff.rs#L237) ·
  [Prefill record](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_store/src/prefill_grants.rs#L17)
- Fact correction already uses the immediate SQLite write transaction and
  leaves submitting and uncertain packets immutable. Reuse that transaction
  for grant consumption, the intent and job state. Treat a failed first
  candidate-bearing browser action as an uncertain outcome.
  [Fact correction](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_workspace/src/work.rs#L158) ·
  [Transaction helper](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_store/src/work.rs#L229)

The retained review ledger records full or traced line ranges and current
file digests for the initial 12 files. It is available at
`target/architecture-review-bc960902/source-ranges.private.json` in the audit
workspace. Its SHA-256 is
`46fdcaabea37cf718a6653e51b060c63679e2a1347a6009bb6f768174eb70b08`.

### Lifecycle library line review

The `4606c1eb` audit covers the lifecycle manifest and all ten source files,
1,004 physical lines. The package is a workspace member. The web app's
normal dependency graph has no path to it. The private range ledger SHA-256
is `0342852f8f22b81e67c36c5406dadb92b7ccea32a02425504f5d7230e106ed22`.
[Dependency graph](CURRENT_ARCHITECTURE_2026-11-21.md#crate-boundaries)

- Inbox consent checks the folder and date order. The input and function have
  no current clock or requested account/purpose binding. The exact timeline
  match searches a requisition ID across employers. Bind account, purpose,
  effective expiry and employer or source namespace before proposing an inbox
  update for a specific attempt.
  [Inbox](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/inbox.rs#L9) ·
  [Timeline](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/timeline.rs#L30)
- Calendar checks an equal start string and ignores interval lengths. It
  checks the timezone's shape and receives authorization as a Boolean. A
  future calendar route needs parsed instants and interval overlap, verified
  attendees and one-use authority for the exact event.
  [Calendar](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/calendar.rs#L33)
- Offer comparison ranks raw minor units even after flagging a nonannual or
  net base. It also ranks across currencies and substitutes zero for an
  unknown floor. Preserve comparability explicitly, and leave incomparable
  or missing bases unranked unless a reviewed normalization provides evidence.
  [Offers](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/offers.rs#L30)
- Review sharing returns selected IDs and redaction labels. Enforce expiry
  and verify the actual redacted bytes before connecting this proposal to any
  export. Build projected analytics from attempt history, with a defined
  cohort for each rate. The learning helper's source field is still a
  placeholder. Interview and contact helpers produce text proposals.
  [Sharing](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/sharing.rs#L25) ·
  [Analytics](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/analytics.rs#L6) ·
  [Learning](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_lifecycle/src/learning.rs#L15)

### Original scoring and storage line review

The `smart_job_core` manifest and all seven source files account for 715
physical lines at `4606c1eb`. The digest for the private range ledger is
`a2e4db77e63aaa25b986e0e76e1be3441fbde075804913958787f71653f991bb`.
The crate has no path from the shipped app's normal dependencies.

- The library scores exact lowercase skill strings, gives unknown salary
  partial credit, and treats a remote-only preference as a score weight. Its
  tests establish relative ordering for fixtures. The active discovery and
  fit paths must continue to use the workspace constraint states and reviewed
  evidence rubric. Keep this library's tests out of product fit coverage.
  [Original score](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/smart_job_core/src/scoring.rs#L15) ·
  [Workspace search](CURRENT_ARCHITECTURE_2026-11-21.md#finding-and-ranking-jobs)
- Its independent SQLite open path supplies no encryption key. Replacement
  deletes all job rows and inserts the new set in one transaction; its
  reader turns out-of-range salary values into missing values. If an original
  database needs import support, identify it read-only, report invalid
  fields and preserve it through verification of the encrypted destination.
  [Original SQLite store](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/smart_job_core/src/sqlite_repository.rs#L9)

### Search constraints and ranking line review

The search manifest and both source files account for 1,092 physical lines
at `4606c1eb`. The review also traced 196 lines in workspace ranking and
the structured-location tests. The range ledger SHA-256 is
`8746ed75ba1b0ceead8af76558933937ef06d1bea1feb5d54aea4b3325ab6ae3`.

- The constraint helper compares salary only with a verified currency, basis,
  interval and category. The current contract uses a minimum salary. A range
  spanning the minimum without a sufficient floor stays unknown. Remote
  status alone supplies no evidence of geographic eligibility.
  [Constraints](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_search/src/lib.rs#L68)
- Workspace ranking supplies no unverified language, salary or sponsorship
  facts. It retains unknown outcomes on ranked rows and keeps known failures
  in the excluded list. The lexical score measures profile skill mentions in
  the title and description. Coverage of stated requirements and eligibility
  come from separate evidence. A later fit comparison must hold all three
  measures to their own ground truth.
  [Workspace ranking](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_workspace/src/lib.rs#L1477)
- The fallback identity takes a namespace and a requisition or canonical URL.
  Compare namespaces, URL aliases and changed listing observations in the
  duplicate panel. A source status of `Empty` represents a successful check.
  The aggregate predicate also returns true on a zero-source vector, and its
  current callers are tests. Keep attempted source counts in any future
  readiness use of that predicate.
  [Identity](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_search/src/lib.rs#L262) ·
  [Coverage](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_search/src/coverage.rs#L48)

### Submission reservation follow-up

The browser reference library now verifies the recomputed packet digest
before opening the page. Its reservation re-reads the exact job, packet and
grant, checks current claim support and known duplicate history, and requires
one pending explicit grant row to change. The grant spend, journal entries
and job state commit together. A refusal inside the transaction rolls back
the earlier spend. A failed field action leaves an uncertain effect. Known
linked browser and email attempts block another reservation through the same
graph check. Existing holds and uncertain events stay visible.

The focused run passed 29 tests across submission, approval and correction,
email reservation and grant persistence. After removal of a redundant
import, all 15 submission regressions and Windows workspace Clippy passed.
The final source-bound receipt SHA-256 is
`baccedbade0c26b0340bdb5367e1272071ab9ec37de6668db6591a15da801381`.
The prototype journal still keys on the job identity. Canonical reservation
for newly discovered aliases, binding to exact accepted PDF bytes and
destination, and startup reconciliation after interruption remain open.
[Reservation](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_workspace/src/submit.rs#L203) ·
[Cross-channel check](https://github.com/strmt7/smart-job-seeker/blob/e4bf7ff7a30be2a020f2f8bed84310b693a476f6/crates/waypoint_store/src/email_handoff.rs#L15)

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
detector finding. [Policy source](../../crates/waypoint_policy/src/lib.rs) · [Protocol parser](../../apps/web_app/src/http_server.rs) · [Owner loop](https://github.com/strmt7/smart-job-seeker/blob/df25a566b8d4512cf206c80e04e50da4ce8fae37/apps/web_app/src/main.rs#L9841) · [Gmail transport](../../apps/web_app/src/gmail_net.rs) · [Native loopback inference](../../crates/waypoint_inference/src/llama_cpp.rs)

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

## First migration boundary at the November 21 checkpoint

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
[Start and status routes](https://github.com/strmt7/smart-job-seeker/blob/c51531e8debf5affb5a21d95b446bab0c1b3f203/apps/web_app/src/main.rs#L3444) · [Worker launch and collection](../../apps/web_app/src/job_capture.rs)

The follow-up review traced the original attempt snapshot, create-only summary publication, history and details readers, replay admission, workspace lock and migration boundary. These paths share the requirements in the [saved-form cutover](SAVED_REHEARSAL_CUTOVER_2026-11-21.md). That plan is pending implementation and qualification.

The November 26 review above supersedes the process-local publication detail.
The active plan uses the durable saved-form path and separates its remaining
qualification from migration of other feature workers.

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

### November 26 research recheck

The isolated public provider retained 20 native results at version
`0.9.5+flitzzip.portable2`. Nineteen passed URL, response and expected-content
checks. Greenhouse redirected to its documentation host. The first Microsoft
DPAPI capture returned HTTP 200 with a failed content marker. A fresh capture
passed with the documented singular wording. Both are retained. The private
receipts in `target/release-research-_k69ksly/` preserve the full result,
status, extraction and hashes. The combined index SHA-256 is
`474823252eff499dcaa38439348c3520be02318c597e7578486f38ba0cf24467`.
Technical and product references inform
design and tests. Actual Smart Jobseeker outcomes come from its own runs.

| Area | Comparison and decision | Primary sources |
| --- | --- | --- |
| Native inference | Bind one llama.cpp session to the exact runner, GGUF pair, effective context, chat renderer and completion usage. Attribute prefix reuse, prefill, decode and host pressure independently. The AMD compatibility matrix includes the RX 9070 XT. Qualify the packaged binaries and the installed driver together. | [Pinned llama.cpp documentation](https://github.com/ggml-org/llama.cpp/blob/e300919cc704ddde3a8a8346a8714f57eeeee71b/tools/server/README.md) · [AMD Windows compatibility](https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/compatibility/compatibilityrad/windows/windows_compatibility.html) |
| Control identity | Resolve ARIA popup ownership, including a listbox outside a field's DOM subtree. Apply the existing native action executor only after current identity, visibility, stability and hit checks. Reobserve after opening or changing a control. | [W3C combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) · [Playwright actionability](https://playwright.dev/docs/actionability) |
| Workflow evaluation | Reuse the observation/action/outcome separation and independent end-state scoring. Extend the existing isolated Rust rehearsal through portable cases and a separate held-out partition. | [BrowserGym](https://github.com/ServiceNow/BrowserGym) · [WebArena](https://webarena.dev/) |
| Job discovery | JobSpy illustrates broad multi-board collection. Use board feeds as one public input. Combine anonymous general queries, employer domains, structured metadata and independently checked application routes. Closed-listing handling remains a separate observed state. | [JobSpy](https://github.com/speedyapply/JobSpy/blob/main/README.md) · [Google JobPosting documentation](https://developers.google.com/search/docs/appearance/structured-data/job-posting) |
| Employer feeds | Lever exposes a hosted application URL and Greenhouse separates public listings/questions from authenticated application writes. An advertised link still needs a current observed route, role binding and eligible policy. Reuse the documented read-only feeds and their identifiers. | [Lever public postings](https://github.com/Lever/postings-api) · [Greenhouse Job Board API](https://developers.greenhouse.io/job-board.html) |
| Workspace and review | Simplify documents autofill of supported fields followed by user review. Huntr groups role-specific materials per application. Teal supports bookmarking through its browser companion. Use these as workflow coverage checks for our local workspace. Differentiate through independently checked final state, exact file custody and recoverable runs across unrelated saved layouts. | [Simplify autofill](https://help.simplify.jobs/en/help/articles/2415391-use-copilot-to-autofill-applications) · [Huntr packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets) · [Teal Job Search Companion](https://help.tealhq.com/en/articles/9457685-downloading-the-teal-job-search-companion-chrome-extension) |
| Document fidelity | DOCX editing needs part, paragraph and run awareness. Tagged PDF is an output property independent of the observed reading order and factual fidelity. Use conforming structure, native page rendering and a separately graded extraction and layout check. | [Microsoft Open XML guidance](https://learn.microsoft.com/en-us/office/open-xml/word/how-to-replace-text-in-a-word-document-with-sax) · [LibreOffice PDF/UA export](https://help.libreoffice.org/latest/en-US/text/shared/01/ref_pdf_export_universal_accessibility.html) |
| Runtime and storage | Keep Windows Job ownership through teardown. Native DPAPI key custody is primarily tied to the Windows profile and machine. A workspace backup requires a consistent database and an artifact inventory with restore evidence under the supported key model. | [Windows Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) · [DPAPI CryptProtectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) · [SQLite backup API](https://www.sqlite.org/backup.html) |
| Mail | Keep Gmail authentication and the explicitly addressed connectivity test separate from application email preparation and review. Prove delivery-state behavior on a fictional receiver before any shipping decision. | [Gmail IMAP and SMTP](https://developers.google.com/workspace/gmail/imap/imap-smtp) |

Use the dated [competitive review](../RELEASE_READINESS_REVIEW_2026-11-20.md)
for the wider comparison, including unavailable and unsupported sources.
This pass adapts interface and architecture patterns using the existing
application and evaluation tools.

## December 2 source and workspace response review

The tracked inventory at `6ac4d368` contains 1,532 files, including 79 binary
assets, and 651,283 physical lines of UTF-8 text. The inventory includes
316,577 vendored lines. Its private receipt SHA-256 is
`925533c2a9f19ef14261bc06e082247d01686042c86de20278b43a444281a62a`.
This pass reviewed the complete files below. Eleven match the inventory
bytes, and the workspace response file belongs to the typed projection
candidate. Earlier audit scopes overlap this pass. Use file hashes and
reviewed ranges when carrying coverage forward.

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/jobicy_status_task.rs` | 226 | `9dbb1e7a847f` |
| `apps/web_app/src/manual_job.rs` | 403 | `83e4ea14fc2a` |
| `apps/web_app/src/workspace_read.rs` | 561 | `abe736bbb78a` |
| `crates/waypoint_connectors/src/jobicy_location.rs` | 121 | `97fd9eab8f14` |
| `crates/waypoint_connectors/src/jobicy_status.rs` | 126 | `19ccbed9ab8d` |
| `crates/waypoint_domain/src/posting_identity.rs` | 118 | `2136d15e038f` |
| `crates/waypoint_search/src/coverage.rs` | 141 | `afb532520b16` |
| `crates/waypoint_search/src/lib.rs` | 988 | `71147ca8b6f8` |
| `crates/waypoint_store/src/jobicy_observations.rs` | 108 | `5710b78ed399` |
| `crates/waypoint_workspace/src/jobicy_status.rs` | 225 | `9aeb75c67b4c` |
| `crates/waypoint_workspace/src/listing_identity.rs` | 136 | `2e82cea82321` |
| `tools/qualify_headless.py` | 105 | `9ffeb214f980` |

The 12 files total 3,258 lines. The line ledger SHA-256 is
`ab4238c42dc525215b9f1927eed751b52a8ae2ac90f004c7df34c1519546789e`.
Selected caller checks covered board commit and its receipt, the installed
app's state endpoint, and the browser paths that consume ranked results.

| Question | Observed behavior and disposition |
| --- | --- |
| Which identity survives revised provider text and addresses? | Jobicy's publisher ID now resolves independently of its employer display name. Legacy rows retain the local job ID and files. Separate histories survive unresolved matches. Ashby and Greenhouse use one address decision for equal and revised text. [Listing revisions](../g1/BOARD_LISTING_MOVES_2026-12-02.md) |
| What establishes geographic eligibility? | An exact Jobicy feed observation can support a requested location. Manual rows, unattested remote flags, ambiguous labels and unrelated publisher IDs need review. The visible badge names the source. [Location cases](../g1/JOBICY_REMOTE_LOCATION_2026-12-02.md) |
| What does app restart establish? | The compiled app preserved an archived shortlist, reviewed duties and an exact draft across the rename. Injecting a failure after the second insert tested rollback. Repeating the operation saved both items. [Listing revision check](../g1/BOARD_LISTING_MOVES_2026-12-02.md) |
| How much work follows a large workspace refresh? | The typed projection preserves the snapshot fields and reduces local HTTP response work. It still transfers a full set of rows. The browser trace needs to separate JSON parsing, initial rendering and filter actions. [Matched workload](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md) |
| How should an availability check handle an address revisited after a move? | The check binds the returned result to the current address. The stored timestamp comparison allows a different address to replace the previous row. Rehearse a move, a return to the first address and an older reply to confirm the point-in-time behavior before widening the supported coverage. [Observation write](../../crates/waypoint_store/src/jobicy_observations.rs) |

The contemporary Tecnologer Job Tracker documents timestamped stage changes,
a browser clipper, and a local SQLite workspace. Huntr documents packets
attached to a saved job. Treat those capabilities as comparison baselines.
Evaluate Smart Jobseeker's combination of publisher revisions, cited
eligibility, independent duplicate decisions and exact unsent packet recovery
against the same vacancy and recovery scenarios.
[Tecnologer Job Tracker](https://github.com/Tecnologer/jobtracker) · [Huntr application packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets)

SQLite's query planner and row-value guidance support an indexed transition
from a full workspace response to page reads after ranking order is stable.
Chrome's long-task guidance and W3C's status-message examples give separate
browser responsiveness and announcement checks. Capture actual large-workspace
revisions before changing those UI contracts.
[SQLite query planner](https://www.sqlite.org/queryplanner.html) · [SQLite row values](https://www.sqlite.org/rowvalue.html) · [Chrome long tasks](https://web.dev/articles/optimize-long-tasks) · [WCAG status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

### Unsent draft and cold restore line review

Reviewed the email preparation and archive owners, the two backup tools and
the revised loopback qualification runner. The complete files contain 1,519
physical lines, including a newer revision of the previously reviewed loopback
runner. The attempt metadata and status-update call sites were reviewed in
their relevant ranges.

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/email_prepare.rs` | 671 | `f8cb6dfdcf5e` |
| `apps/web_app/src/email_prepare/archive.rs` | 285 | `6a539cc7570a` |
| `tools/workspace_backup.py` | 228 | `e29c370dfe51` |
| `tools/qualify_workspace_backup.py` | 230 | `b644609ef6eb` |
| `tools/qualify_headless.py` | 105 | `21ae2c012e61` |

The archive must carry both the verified inventory and the attempt's
completion reference. Reopening the workspace checked the interruption
between those writes. Whole-workspace backup requires a closed source and
validates inputs and the restored directory before use. The normal large
packet control now checks those contracts together. [Reopen and large-packet evidence](../g1/EMAIL_ARCHIVE_CPU_2026-12-02.md)

### Frozen candidate proof in the release grader

An earlier audit reviewed the compiled panel reader in full at 724 lines
with SHA-256 `c56666ece83a23d1ccce95fd0a1c1c5309bfb9d07a384d3b286c87cb85634b21`.
Its historical formats bind a seeded candidate and can still be scored for
workflow comparison. The current format also retains the original frozen
candidate and explicitly names its candidate profile. The release gate now
requires that proof on every scored case. A controlled 84-case check kept
all workflow counts unchanged while one historical row made the gate fail.
The actual 102 archived inputs reverified, with zero scored held-out cases.
[Panel source](../../tools/summarize_form_panel.py) · [Acceptance and regrading](../FORM_EVALUATION.md) · [Inspect scorers](https://inspect.aisi.org.uk/scorers.html)

The sequential launcher captures the working-tree build and qualification
tool inputs independently of the frozen case inputs. After the first
build, it records the app and browser hashes. Later cases verify the
same pair before the UI and recheck the inputs after the UI. A matching
CPU fixture confirmed the grader can retain earlier attempt evidence when
source drift stops a segment before the next allocation.
[Launcher](../../tools/qualify_preparation_ui.py) · [Source drift fixture](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-build-through-a-qualification-segment)

Receipt-based continuation uses the same manifest and ordered case
selection as the grader. It checks the prior case's frozen identity,
allocation order and teardown before preflight. The next case compares
its executables with the previous receipt before the UI starts. The
receipt from an interrupted UI now carries the hashes bound at build time.
[Receipt resume fixture](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-qualification-from-a-finalized-receipt)

### Pane layout after workspace refresh

Reviewed all 308 lines of the pane layout module. Its SHA-256 is
`6604b946d1dab87ccdf0d26d32c1f5f94205bdd13def0a6b3237ae285cecceea`.
Each refresh now completes its geometry reads before updating any split.
The module observes width changes and the actual paired-review condition.
Matched compiled checks measured zero layout reads for two unrelated
content changes. The full viewport-only matrix passed 90 cases.
[Layout module](../../apps/web_app/web/layout.js) · [Measurement and qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#pane-measurement-after-content-changes)

The layout controller and its tests were reviewed in full at 112 and 58
lines (`cda1340d0996` and `c77548bc530d`). Empty, invalid and incomplete
rendered reports now fail explicitly. The printed count binds to the same
native bytes that passed validation. [Layout qualification summary](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#layout-qualification-summary)

### Preparation collection and retained packet review

Read all 1,814 lines of the three owners below, then traced the native status
and candidate-read paths in `job_capture.rs` and `rehearsal_candidate.rs`.

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `tools/qualify_preparation_ui.py` | 810 | `c6cf6b426a1a` |
| `apps/web_app/scripts/qualify-preparation-ui.cjs` | 596 | `3b9306023ad3` |
| `apps/web_app/src/rehearsal_archive.rs` | 408 | `b464eb72f350` |

The runner previously accepted the screen grade before independently checking
the retained packet. Its grader performed that second check later. Both paths
now use the same bounded file verification, and the runner records collection
failure separately from the captured screen grade. A same-length fictional
PDF substitution retained one scored screen and zero qualified final reviews.
Restoring the original PDF supported a new check and left the original failed
collection recorded. All 102 frozen inputs reverified on CPU. [Preparation collection contract](../FORM_EVALUATION.md#sequential-native-panel-runs) · [Inspect evaluation sets](https://inspect.aisi.org.uk/eval-sets.html) · [Playwright assertions](https://playwright.dev/docs/test-assertions) · [Python file hashing](https://docs.python.org/3/library/hashlib.html#file-hashing)

The panel grader now reads the app and browser pair before returning an
unscored outcome. Joining segments validates executable identity across
all bound receipts. The model and runtime comparisons still use the
independently regraded native observations. The command keeps a
binary-bound interruption visible without incrementing the scored count.
[Interrupted build evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-the-build-recorded-by-interrupted-qualification)

The audit of all 672 lines of `tools/summarize_form_panel.py` at
`cd8e2a3a` traced archive intake, frozen partition binding, independent
grading and publication. The command now publishes the flushed summary
as one complete file and preserves any existing destination. The source
SHA-256 is `ab28eefefd9095642fc4f27c0c8a4ad3b1bff146ae50000480d7da1d4d319d98`.
The follow-up contract pass at `4299a4bf` names the expected inputs,
outputs and errors across the scorer's major stages. Ignoring
docstrings, the Python syntax trees matched.
[Summary publication evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-a-complete-qualification-summary)

The panel launcher binds the selected manifest before allocation and
checks the same digest across cases. Runtime staging checks the bytes
it reads before decoding them and verifies the listed files against
that manifest. Each completed staging step gives the case receipt its
package identity. The regrader includes it alongside the source,
executable and effective runtime evidence.
[Package identity evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-runtime-package-through-qualification)

The section-label budget check at `90ca7c18` tests the normal
browser inspection entry point. It writes static HTML to a temporary
file and opens its encoded file URL. This removes the test's loopback
listener while retaining the twelve-field census, first ten resolved
groups and repeatability checks.
[Section-label fixture evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-the-static-section-label-fixture-locally)

A hosted Windows regression exposed an alternate spelling of its temporary
root in the new collection check. The runner now resolves the selected root
once before verifying its files. The portable regression also passes an
equivalent path with a dot-dot component and checks the actual PDF mismatch.
[Hosted failure evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46867352324/job/143412114822)

### Compiled fixture seeding for panel runs

The Python scheduler creates a fresh `target/preparation-panel-*/case-*-run`
directory for each selected case. The Rust seeder only admitted an immediate
`target/preparation-ui-*` child, which would stop a panel before a model ran.
The seeder now admits both generated shapes with the frozen case-ID grammar.
Its test rejects a panel parent, unrelated containers, malformed case IDs
and extra nesting. Both checks use the same canonical repository target.

The CPU rehearsal ran the actual compiled seed test from the scheduler for
all 18 development and 84 held-out cases using SQLite. The case rebinder
verified every seeded snapshot against its original archive and profile.
One independent single-case seed also passed. The optimized loopback app
reopened a source record for each candidate input mode, and all three
processes and listeners closed. The seeder binary SHA-256 was
`e95dba437df47bec45d72607ba1586c2bdfca0b7518e8d2b4c105ffc7ccae0c9`.
The check made zero native inference attempts. [Seeder and recovery fixtures](../../apps/web_app/src/job_capture.rs) · [Panel commands and scope](../FORM_EVALUATION.md#sequential-native-panel-runs)

The regular Rust suite now seeds a nested frozen contacts case through the
same fixture implementation and reopens its committed report. It exercises
the archived input, candidate selection and exact source-inventory identity.
The standalone script and the routine test use the encrypted workspace path
under the Windows SQLCipher build.

A later optimized Linux check reopened all 102 seeded workspaces with the
ordinary loopback routes. In each, it verified the exact saved job address,
source inventory and attempt, and contact and career profile. The check
also matched the staged candidate digest to the seeder's receipt. It
downloaded all 14 original fixture PDFs (6,104 bytes total) and compared
their individual lengths and SHA-256 values. The run
took 35.66 seconds, closed all 102 listeners and collected zero native
model scores. The optimized executable SHA-256 was
`524ffeea95823f9ab04ed02ef3b6cc29938590c8685e8093298948bacebf9928`.
It used SQLite on Linux. [Evaluation scope](../FORM_EVALUATION.md#sequential-native-panel-runs)

At `a02f5298`, a second run used a separate disposable copy of each seeded
workspace and the current optimized app. All 18 development and 84 held-out
copies returned the expected job, candidate, source inventory and attempt.
All 14 PDFs matched their original bytes and each of the 102 listeners
closed. The run lasted 36.84 seconds and collected zero native model scores.
The executable SHA-256 was
`f628a1f954331d98e670cbecc0259f34364bd790170f5cdb5dc52615efffd449`.

At `00f15b94`, a fresh set of disposable copies repeated the 102 workspace
reopens and 14 byte-for-byte PDF checks. All 102 listeners closed in 36.84
seconds. The executable SHA-256 was
`fbb0f827db9ed96bbfe8272e10749060ac0075a921ecd23bdd462e2479ed4d76`.
No native model scores were collected.

### Saved form archive read and publication

Reviewed each line of the archive-worker and candidate snapshot owners,
the revised inventory logic, and the calling status and history projections.

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/archive_read.rs` | 490 | `eae32ea5b013` |
| `apps/web_app/src/rehearsal_candidate.rs` | 1,049 | `ed922ce9ae81` |
| `apps/web_app/src/rehearsal_archive.rs` | 401 | `f0abfea14bf1` |

The app's archive check used to allocate each retained PDF as a byte vector.
The saved history only needs those files' length, initial PDF header and
digest to bind them to the snapshot. Streaming preserves those checks.
The worker's bounded request/response and attempt status remain separate
from artifact verification. Matched compiled requests with six archived
PDFs returned identical result bytes and used about 20 MiB less peak memory.
[Matched archive measurements](../g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#saved-form-review-with-six-pdfs)

### Windows package publication

Read all 651 lines of `package-windows.py` at `c53a438cec48` and all
385 lines of `test-package-windows.py` at `35e20e2f5c25`. Abruptly ending
the fictional packager previously left a 233-byte file at its final path
without the ZIP directory. A separate controlled rebuild after the executable
was copied produced a readable ZIP whose program bytes disagreed with its
manifest. The packager now verifies those bytes as it copies them, retains the
original build receipt and publishes the closed ZIP by a same-volume move on
Windows. A competing destination keeps its own bytes. The interrupted Linux
case left the destination free, and a fresh run produced a valid archive at
the same path. The Linux probe packaged fictional dependency members.
[Packaging source](../../apps/web_app/scripts/package-windows.py) · [Python ZIP close](https://docs.python.org/3/library/zipfile.html#zipfile.ZipFile.close) · [Windows move](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefilew)

### Reopened final review evidence

Traced the selected report reader, history projection, screenshot fetch and
visible status. The result and inventory were bound to the committed attempt.
Only the separate image download checked that its current bytes still matched.
The selected report now streams the final image fingerprint and projects its
availability without changing the saved report. The attempt list defers old
inline final-review reports to that same reader. [Reopen evidence](../g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#reopening-the-exact-final-review-image)

### Reviewed lesson inventory and mapping

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `crates/waypoint_store/src/form_experiences.rs` | 309 | `8c9b7b852083` |
| `crates/waypoint_workspace/src/form_experience.rs` | 826 | `5a3e148ff578` |
| `apps/web_app/src/experience_inference.rs` | 720 | `0cac373cd3b8` |
| `crates/waypoint_lifecycle/src/learning.rs` | 42 | `5577518c1ac6` |

Lesson selection previously read the ID list, then loaded each ID in a
separate SQLite statement. Replacing a revoked item between those reads
produced a 499-row mixture of two 500-row inventories in a controlled WAL
fixture. The new read uses one statement in stable ID order. A change during
that read preserved the full snapshot and appeared on the next query.
On 500 fictional active rows and two revoked rows, the verified query count
fell from 501 to one. The ordered active records and revisions matched in the
paired stable reads. SQLite-only medians across 25 iterations were 1.52 and
0.25 ms. The workspace still validates every decoded record before ranking
and binds changes to the previously reviewed revisions. Model guidance and
rendering use the existing selection path. [Store reader](../../crates/waypoint_store/src/form_experiences.rs) · [SQLite isolation](https://www.sqlite.org/isolation.html)

### Windows installer transaction review

Read all 768 lines of `install-package.ps1` at `18cc6c8b9c30`. The installer
checks the copied app and dependency inventory, publishes a sibling stage,
and retains a previous program directory and recovery record during repair
or upgrade. Repair can begin with damaged program files. Upgrade checks
against its original package before moving the previous directory. The
clean-host plan must qualify those two recovery cases with their original
bytes, independently of preserving the workspace. [Installer source](../../apps/web_app/scripts/install-package.ps1) · [Earlier installation rehearsal](../g1/WINDOWS_INSTALL_REPAIR_RECOVERY_2026-11-23.md)

### Workspace opening, settings and file requests

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/storage_settings.rs` | 151 | `38072d819a46` |
| `apps/web_app/src/workspace_start.rs` | 217 | `e594aa111669` |
| `apps/web_app/src/workspace_read.rs` | 561 | `abe736bbb78a` |
| `apps/web_app/src/workspace_upload.rs` | 114 | `3f49e52d32b7` |
| `apps/web_app/web/workspace-opening.js` | 67 | `6e1914b30eb4` |
| `apps/web_app/web/workspace-opening.html` | 19 | `91219f41fbaf` |

The saved workspace selection enforced its 8 KiB limit after reading the
whole file into memory. The opener now reads at most 8,193 bytes. The settings
writer flushes the temporary file to storage before publishing the replacement.
Both builds rejected the same 96 MiB disrupted settings fixture and blocked
writes while startup failed. After replacing the fixture with a valid path,
Retry opened that workspace in the same process and accepted a fictional role.
Peak Linux resident memory went from 103.6–103.7 MiB to about 7.4 MiB across
two fresh processes per build. All four listeners closed. The separate
Windows encrypted restore uses a missing-key fixture. [Bounded read](https://doc.rust-lang.org/std/io/trait.Read.html#method.take) · [Settings writer](../../apps/web_app/src/storage_settings.rs) · [Encrypted restore](../g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#repeat-the-cold-restore-with-a-near-limit-packet)

The workspace folder controller now owns the startup read, in-progress
save and current input. Its status read can report the active folder
while a later save controls the configured folder shown to the user.
The save route confirms the persisted path and restart requirement.
Input revisions keep a newer edit visible throughout both operations.
[Workspace folder evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-workspace-folder-edits-during-status-reads)

The opening page uses a persisted `pageshow` event to restart its
status read after restoration. Each request has a version, so a late
result from a departed page can neither schedule further polling nor
open the main workspace. Status reads use GET. Try again sends the
separate POST that reopens the workspace.
[Opening-screen recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-the-opening-screen-after-page-restoration)

### Qualification lookup and rank order

The December 2 search review revisited the manifest, all 1,051 lines of
`waypoint_search/src/lib.rs` (`cacd221d0747`) and all 141 lines of `coverage.rs`
(`afb532520b16`). It traced ranking through the borrowed SQLite description
visitor and the typed dashboard projection. An empty source set already fails
the aggregate coverage predicate in the reviewed version.

Before the change, each qualification independently scanned the listing's
tokens. The prepared lookup now indexes qualification starts, checks the
remaining token span only for a matching start, and emits results in original
profile order. The lowercase and punctuation rules still apply across the
same combined title and description. A direct differential check compared
4,000 deterministic cases with the original implementation. The compiled
comparison returned identical ranks, constraints and saved-role rows after
excluding clock-driven observation ages. One deliberately small case took
about one extra millisecond. [Benchmark and method](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualification-matching-within-the-saved-workspace) · [Rust lookup contract](https://doc.rust-lang.org/std/collections/struct.HashMap.html)

### Profile revision reads and recovery

The profile comparison now shares the dashboard's decoding and revision
calculation. The separate read asks SQLite for the candidate profile once.
It returns the exact same profile values and digest without invoking ranking.
The full route module has 587 lines at `3cc19249b0e8`. The updated compiled
cold-restore qualifier has 245 lines at `29438a420cbc`. It binds the saved
profile values and revision to the same restored workspace as the selected
job, candidate fact and original five PDFs.

The 20,000-job browser fixture compared one stale save per build at each
width. The response changed from 16,196,394 bytes to 637. The recorded merge,
subsequent save, selected identity, archive revision and keyboard focus were
the same. [Browser evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#comparing-changes-from-a-stale-profile-editor)

### Greenhouse board counts, names and identity

Traced the board envelope and posting parser at `60337a23f68b`, the refresh
transaction and all 136 lines of `listing_identity.rs` at `2e82cea82321`.
The refreshed connector decodes the board directly into the fields it uses.
It checks the advertised total, where present, before emitting any posting.
Names from the publisher remain distinct from the board identity, and the
transaction retains the last display name when the field is missing. The
archived fixture retained its stage and content digest on an unchanged
response with that field missing. The two public response replays retained
162 exact addresses and added zero duplicate records. [Board replay](../g1/BOARD_DESCRIPTION_TEXT_2026-12-02.md#european-boards-and-published-company-names)

### Installed Windows program qualification

The optional hosted workflow installed the canonical release build from a
minimal ZIP into a disposable path with spaces and non-ASCII text. With
only Windows system directories on `PATH`, the bundled Python, PDFium,
pypdf and Pillow parsed and rendered both fictional pages. Repair retained
the previous executable with its original digest. The installed program
reopened 14 encrypted workspace files and verified all nine packet members,
including the exact 14,346,385-byte unsent draft and its five PDFs. The
missing-key test blocked reads and writes until Retry recovered the exact
draft. All three native listeners closed. Uninstall removed the current
program and kept the verified previous copy. The recorded token had
administrator privileges. [Installed run](https://github.com/strmt7/smart-job-seeker/actions/runs/46878565270/job/143451191309)

### Workspace response size and browser decoding

Reviewed the state response through projection, the HTTP writer and the
Windows workspace read worker. The transport allows a 32 MiB frame. The old
50,000-job Linux fixture exceeded that limit and returned a complete error.
The new browser request carries the same JSON in a smaller gzip frame. The
writer bounds decoded JSON to 64 MiB and retains space for the HTTP frame.
It completes encoding before writing the header, so a failed budget check
leaves no partial success response. The ordinary plain route stays available
with its existing budget. Indexed, revision-bound pages remain the design
for larger workspaces. [Capacity evidence and page plan](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browser-response-transport-at-50000-jobs)

### Current source inventory and review progress

At `e1d6012ad7a11dc08efc57c5c7a12a8f20273c71`, the tracked source inventory
contains 1,538 files and 654,496 UTF-8 lines. Its private ledger records every
path, size, content digest and physical line count. The ledger SHA-256 is
`c7b6350f1f8d04f0fb21fa0af7a1342e3df4fd3bdeadcee7dbd181f449a9d9bc`.

| Scope | Files | Physical lines |
| --- | ---: | ---: |
| First-party code, tests and configuration | 871 | 262,139 |
| Other text and project records | 557 | 75,780 |
| Vendored text | 31 | 316,577 |
| Binary assets | 79 | — |

Structural checks parsed 98 Python files, 202 standalone JavaScript files,
27 JSON files, 16 TOML files, three YAML files and all 14 tracked PowerShell
scripts. Two JavaScript files are async expressions passed to DevTools
through `Runtime.callFunctionOn`. Both parsed in that function-expression
scope. Rust formatting and workspace tests covered the compiled crate graph.

The recorded whole-file reviews that match this source revision cover 45
first-party files and 14,436 lines. The ledger also records selective reviews
of other files at their exact source revisions. Continue with the remaining
route handlers in `apps/web_app/src/main.rs`, workspace state and recovery in
`apps/web_app/web/app.js`, and the saved form and application history owners.
Bind each review to its source digest, note entry points and failure behavior,
and retest observed defects through the compiled app. Full line coverage
remains open.

### Release work through the searchable document picker

At `fbf3ab5293af9e1ede66edd3ccca7dcee91ecced`, the Git tree held 1,544
files. The private byte inventory covers 877 first-party files with 263,329
lines, 557 project records with 76,056 lines, 31 vendored texts with 316,577
lines and 79 binaries. The ledger SHA-256 is
`99865c7b060bd6edcb12c53b773f05aa91f4eaa3707fe09840379fe44fca9906`.
Parsing succeeded for 99 Python files, 205 JavaScript files, 27 JSON files,
16 TOML files, three YAML files and all 15 PowerShell scripts. Two browser
expressions were parsed in their actual function-expression scope. The Rust
workspace passed 1,511 tests, and all 173 UI scripts passed.

| Reviewed file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/attempt_history.rs` | 546 | `fce74ded298c` |
| `apps/web_app/src/attempt_record/history.rs` | 353 | `4834e043df2d` |
| `apps/web_app/src/attempt_record/document_reviews.rs` | 176 | `b82e859f1ae1` |
| `crates/waypoint_store/src/archive_history.rs` | 149 | `7d8c3b016d66` |
| `tools/qualify_attempt_history.py` | 170 | `a3400f370b2d` |
| `apps/web_app/scripts/qualify-installed-workspace.ps1` | 148 | `0190906ba42b` |
| `apps/web_app/scripts/qualify-standard-user.ps1` | 114 | `4378d8035533` |
| `apps/web_app/tests/document-job-picker-ui.test.js` | 65 | `1f89f511a66c` |

These eight files cover 1,721 lines at this revision. Some replace reviewed
owners from the previous checkpoint. The UI review followed the three
changed document actions and the shared selector within `app.js`. Continue
the manual pass at the independent selected-job reads, ranked result pages
and the archive scanner's interrupted rebuild, then work through the remaining
handlers, workspace owners and deployment scripts. Record each reviewed file
at its exact content digest. [Archive evidence](../g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#keeping-a-page-order-while-browsing) · [Picker evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#choosing-a-job-for-document-checks)

### Structural coverage of the December 2 tree

The map at `3edb6bbe673bf6c7b5ef9260dfd5f2e99c4f380e` classifies
all 1,548 Git entries. It covers 880 first-party source, test and
configuration files, 558 other project text files, 31 vendored text files
and 79 binary assets. The private map binds each mapped file to the SHA-256
of its Git blob contents. Its canonical JSON SHA-256 is
`5daad81ebaf9faf4240285495bea3fbcba43497183fbe0b11a03e9ef103f11d3`.

| Disjoint first-party physical line class | Lines |
| --- | ---: |
| Nonblank line within a function or callback span | 223,603 |
| Other nonblank file-scope code or configuration | 28,631 |
| Other nonblank line within a comment span | 2,683 |
| Blank | 9,054 |
| **Total** | **263,971** |

The pass read the exact blobs with `git cat-file --batch`, parsed every
byte, and assigned each physical line once. It includes 273 Rust, 206
JavaScript/CommonJS, 99 Python, 239 HTML, two CSS, 15 PowerShell, 27 JSON,
16 TOML and three YAML files. Tree-sitter 0.27.0 supplied the syntax
trees. The ledger records the byte and line extents of 12,022 first-party
functions and callbacks. An inner function owns its own branches.
[Tree-sitter parsing and syntax nodes](https://tree-sitter.github.io/tree-sitter/using-parsers/2-basic-parsing.html)

| Largest first-party function bodies by bytes | Bytes | Physical lines | Direct syntactic branch sites |
| --- | ---: | ---: | ---: |
| HTTP dispatch in `apps/web_app/src/main.rs`, `serve_request` | 313,179 | 6,293 | 799 |
| Saved-form workspace in `apps/web_app/web/app.js`, `showFormPreview` | 99,322 | 339 | 61 |
| Browser form extraction in `crates/waypoint_browser/src/lib.rs`, `read_form_document` | 91,701 | 1,937 | 265 |

Function spans include comments and embedded host-language strings. A
syntactic branch count describes the parsed host source. Embedded DevTools
JavaScript and HTML scripts also need checking in their invocation context.
The host parsers resolved the twelve recovery nodes across five first-party
files. PowerShell 7.6.5 parsed all 15 scripts. Chromium 156 accepted all
seven container queries and their 16 nested rules, including the six named
queries the CSS grammar flagged. The pass also mapped 315,806 lines in
19 vendor sources and configuration files. Twelve other vendor text files
contribute 771 lines. Four untranslated C sources and headers account for
4,978 vendor grammar recovery nodes around preprocessor and macro syntax.

The earlier whole-file reviews above retain their original revision and
scope. Semantic review of the remaining files is open. The next three
extractions and their workflow checks are specified in the
[release implementation plan](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md#architecture-work-that-can-proceed-on-cpu).

### Draft review and recovery source update

The same structural pass at `08ae09f95804ef2e883f1c56cc71bac911feab18` covers
264,437 lines in 881 first-party files and 12,050 function nodes,
within 1,549 tracked entries. The ledger SHA-256 is
`358afe840780162ede39ddf12759489e61dc17f75442af944a947baed714f208`. The following whole-file reads traced task
and job identity, sealed readback, pagination and UI request ordering.

| Reviewed first-party source | Lines | Content SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/draft_review.rs` | 272 | `7799430a93c9` |
| `crates/waypoint_store/src/generated_drafts.rs` | 234 | `bdd0a761c909` |
| `apps/web_app/tests/draft-recovery-ui.test.js` | 76 | `8e8ed9f3730d` |
| `apps/web_app/tests/saved-draft-view-ui.test.js` | 87 | `d72575a8451c` |

The single-job metadata query uses the existing descending creation-time
and ID index. The endpoint checks a page anchor against that same job.
The browser's response ordering also covers a page request overtaken by a
document selection. Source inspection of the surrounding dispatcher and
workspace UI remains partial. [Compiled archive experiment](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-an-older-cv-or-letter)

### Compensation and composer source update

At `d18178e98c3f1adcea64a885dd8a4c806a56a254` the same Git-object pass
mapped 265,582 lines in 886 first-party files and 12,118 functions or
callbacks. The tree contained 1,554 tracked files. The ledger SHA-256 was
`3b3c02db60f0d488a2d685c4bf4b0edc5ed84e62c833b7d4da44f555c5f03aec`.
The route dispatcher spans 6,227 lines with 794 direct branch sites under
this grammar. The form preview still spans 99,322 source bytes and the
browser’s form extractor spans 91,701. These counts locate review work.

The compensation pass followed published decimal fields, tier membership,
empty observations, revision ordering and reopening on Windows. The email
pass followed a tab pointer through the selected-job read, worker and
replay ownership, user acceptance, attachment selection and downloaded
MIME bytes. The browser and native worker used separate tests. Both paths
have named cases in the release plan. Whole-file semantic coverage remains
open for the surrounding dispatcher, form preview and browser extractor.
[Pay evidence](../g1/BOARD_SALARY_2026-12-02.md) · [Composer and attachment checks](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-an-email-suggestion-and-its-attachments)

### December 3 source and route coverage

The Git-object pass at `0f8332d72d3176505c786ed44ab0a2b419f59243`
mapped 268,224 lines in 897 first-party files and 12,285 function or
callback spans. It indexed 1,565 tracked files in total. The ledger
SHA-256 was `51e3998de599bf42f1c8a7b6f81fdb6dd83828bdf1bd074fbfadb27528b5a21d`.
The 6,241-line request dispatcher contains 797 direct branch sites.
The browser form extractor spans 93,067 source bytes. The browser
form preview remains the next largest review target after the dispatcher.

A separate syntax pass examined all 147 Rust application source files
and 10 browser JavaScript files. It matched all 228 literal client API
addresses to production code and traced one computed form-experience
address to five fixed operations. The address ledger SHA-256 was
`a63911c0c887e9ce3a0a391550803c5da9cacab758f69603e9aed8f0a64d0455`.
The method pass matched 208 method and address pairs across 294 explicit
call sites. It recorded 34 indirect or conditional sites for follow-up.
The method ledger SHA-256 was
`7766534141d326f45bd95908a61ef74b691cf17c943fd9279f56b3edb316ef0a`.
Request and response types, worker dispatch and context guards still need
workflow-specific semantic verification. Line and branch counts describe
structural coverage. The complete semantic review remains open.

The selected-pay review followed the displayed revision from the panel
through its local route, public connector, worker and persisted check.
Independent cases exercised conflicting responses, out-of-order results,
late listing changes and reopen. The radio review followed native ownership
through named containers, explicit form attributes, shared selectors and
the recorded checked values. [Pay verification](../g1/BOARD_SALARY_2026-12-02.md#selected-posting-check--3-december-2026) · [Native form review](../FORM_INTELLIGENCE_RELEASE_PLAN.md#native-form-ownership--2-december-2026)

For the document path, followed the original ranking failure through
library reconstruction, exact template choice and checked download. The
role picker review followed its SQLite page revision, request query, saved
selection and final evidence response. The compiled browser repeated the
flow in a 120,000-job workspace at two widths and verified the selected
document digest. [Document recovery and role paging](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-document-library-independently--3-december-2026)

The selected-job path now uses the same evaluator and response projector
as the ranked view. Checked the single-row SQL join, canonical remote
evidence, excluded-order ties, saved application destination and archive
metadata. The compiled comparison matched 52,318 full-ranking rows and
the archived role opened from a 120,000-job database. The profile path
keeps the editor revision separate from the latest summary and binds
template labels to the authority used by the document filter. The compiled
workflow exercised a real concurrent editor and cold reopen at both widths.
[Selected job evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-saved-job-details-at-the-response-limit--3-december-2026) · [Profile revision evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#editing-personal-details-at-the-response-limit--3-december-2026)

### Ranked pages and email source review

The `2b7e3501` Git-object pass classified 271,080 physical lines across 901
first-party code, test and configuration files. It mapped 12,439 function
and callback spans across the supported source grammars and classified the
90-line SQLite migration separately. The complete inventory held 1,569
tracked files. The line ledger SHA-256 was
`fc45ad84a72355059e133b7362febb1bdca5ff701cac2e2501d59a7e9bdef658`.

The address pass examined 148 Rust application files and 10 browser
JavaScript files and matched all 232 literal client addresses. The method
pass matched 215 method and address pairs across 301 explicit call sites.
It recorded 32 indirect sites and one computed route with five fixed
operations. The method ledger SHA-256 was
`f5680af9cd260f9763b0e813a5995b4385094d8d9b712086fd3afc4d287f6e61`.

| Complete source file reviewed in this slice | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/workspace_read/ranked_pages.rs` | 485 | `2376af8ef1d2` |
| `crates/waypoint_store/src/ranked_pages.rs` | 281 | `528920daa8c0` |
| `crates/waypoint_store/src/ranked_pages.sql` | 90 | `4fe167fcc9f2` |
| `apps/web_app/src/email_answer.rs` | 209 | `b82cfeeec403` |

The ranked review followed claim and campaign input, job revisions, the
publish transaction and the browser cursor. A concurrent archive change
expired the view, and a description change rebuilt the order. The email
review followed task ownership, current attachment names and late responses
between jobs. The dispatcher, form preview and browser extraction still
have semantic review work open. [Ranked page evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-durable-ranked-pages--3-december-2026) · [Email evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-newer-email-composer-open--3-december-2026)

### Saved assessment and form control source review

The Git-object pass at `c7977d52` classified all 272,393 physical lines
across 902 first-party source, test and configuration files. It mapped
12,516 function and callback spans within 1,570 tracked files. The line
ledger SHA-256 was
`45bb8c75c830b1972db010fd244e874355ab704ea09c43b80db43a04e8e67b31`.

The address pass matched all 229 literal browser API addresses. The
method pass found 301 explicit call sites and 29 indirect sites. Of the
explicit calls, 300 matched literal server addresses and one builds a
form snapshot route. Its three values select the existing POST handlers
for a native select, a choice group or text. The other computed address
remains the five-operation lessons control. The address and method ledger
SHA-256 values were
`f04991335ba3af67db08e6930990e906400b0086ee31a1988d360333ca780ee5` and
`746c2ebe8a0020641466770fcb67ce98b83f9ab24d39540debd111ace6d3e6e5`.

The semantic pass traced the saved-assessment inputs, exact legacy digest,
compatible summary envelope and the transaction that advances the saved
revision. It followed replacement approvals and PDF review from field
selection through async reply, acknowledgement, keyboard focus and
final request. The still-open semantic work includes the other dispatcher
branches, remaining form-preview controls and embedded browser extraction.
[Saved assessment evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-saved-assessment-context--3-december-2026) · [Form correction evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-replacement-approvals-current--3-december-2026)

At `afba2689`, the offline qualification planner derives one text pool from
the staged claims before drafting a field batch. The review resolves each
cited text back to the full snapshot, then sends the question checker the
cited content and its unique provenance kinds. The checked plan still
returns every matched claim and revalidates the field and source snapshot
before entry. The reviewed source owner has 719 physical lines at this
revision with digest prefix `bdc7a9e26049`.
[Repeated qualification fixture](../g1/TOKEN_EFFICIENCY_2026-12-01.md#repeated-qualification-claims-in-offline-form-review)

### Portable tracker and form review source pass

The `81019f10` Git-object pass classified all 272,806 physical lines in
903 first-party source, test and configuration files. The 1,571 tracked
entries included 12,535 function and callback spans. The structural
ledger SHA-256 was
`fdbcb7b49d9eb63d543d96670e749071ee583cedc09a15ef8340c478865994e1`.

The method pass found 302 explicit HTTP calls. Of those, 301 literal
calls matched a handler and one used the computed form snapshot
address. The 29 other indirect sites still need contextual checking.
The method ledger SHA-256 was
`60b8b134c008b5b1b92a38db005d3f7032ff2e06c0da01c26daa48504a6401f9`.

The semantic pass traced the export's compact field list through a
SQLite snapshot, compressed and decoded bounds, the native worker and
browser download. It followed the form rescan from exact native field
identity through its comparison and keyboard focus. Other dispatcher
branches and embedded browser expressions remain open.
[Portable export evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#measuring-the-shape-of-a-portable-job-tracker--3-december-2026) · [Form rescan evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reviewing-changed-fields-after-a-rescan--3-december-2026)

### Greenhouse identity and related-posting source pass

The `c5f6d6ea` Git-object pass classified 273,740 physical lines in 904
first-party files, including 12,568 function and callback spans. The
structural ledger SHA-256 was
`78e4a4442e495deb79e302ca5b732bc75c2d269070405585440c9b25f0bbd8c3`.
The method pass found 303 explicit calls. All 302 literal calls matched
server handlers. The remaining explicit call selects one of three form
snapshot handlers. The 29 other indirect sites still need contextual
review. The method ledger SHA-256 was
`1f9bb029c05e8c0891b258ec8aa6b40aec687989ac638dabdb33444cfcf7d547`.

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `crates/waypoint_workspace/src/listing_identity.rs` | 172 | `b350fa49f822` |
| `crates/waypoint_domain/src/posting_identity.rs` | 162 | `6db11619996a` |
| `crates/waypoint_store/src/greenhouse_posting_ids.sql` | 27 | `279cc7e32ef3` |

The semantic pass traced the board identity through import, the scoped
indexed query and the exact-pair command. It verified that the stable
public post, the stored application and the underlying job all have
separate lifetimes. It traced the browser's page and focus behavior and
the refresh that removed a recommendation. Unrelated dispatcher
branches and embedded browser expressions remain open.
[Related posting evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-other-postings-for-the-same-board-job)

### Ranked fit recovery source pass

The `9e3d947a` Git-object pass classified 274,248 physical lines in 904
first-party files, including 12,588 function and callback spans. The
structural ledger SHA-256 was
`6c24ac44d2aa740eceb44af6bc218c36dfff61c6e99657837041c1c7dd9fa612`.
The method pass found 304 explicit calls. All 303 literal calls matched
server handlers. The remaining explicit call selects a form snapshot
handler. The 29 other indirect sites still need contextual review. The
method ledger SHA-256 was
`321ef4854663b9dee8e6c1a81a5f0ee84bf72709b0fc900ea2c21c86323799c2`.

The semantic pass traced the automatic and batch task references from
tab storage through the fit status controller and the selected job read.
It checked the two paths that previously issued overlapping ranked
requests on launch. It also checked the exact-ID eligibility decision
after reload, and the control restored when the full ranked workspace
becomes available. Unrelated dispatcher and embedding expressions remain
open. [Compiled fit batch evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-previously-saved-fit-batch-from-ranked-pages)

### Application history and document evidence reads

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/attempt_history.rs` | 466 | `0011a23d92ca` |
| `apps/web_app/src/attempt_review.rs` | 268 | `6f2872205e94` |
| `apps/web_app/src/document_job_check.rs` | 296 | `29203a588544` |

The Linux route reads through the active workspace. The Windows worker opens
the archive and its database projection outside the main request loop. The
parent compares saved listing or document context again before replying.
Saved answer history reads the current profile only when an answer refers
to a career entry. Activity displays the latest bounded event summaries and
leaves both resolution and submission status unassessed. A selected document
review is tied to the exact PDF digest and reports whether its context is
current. [Read dispatcher](../../apps/web_app/src/attempt_history.rs) · [Windows dispatch](../../apps/web_app/src/archive_read.rs) · [Document evidence](../../apps/web_app/src/document_job_check.rs)

The earlier history and document evidence searches had a 2,000-entry window
in the shared archive directory. Job filtering and sorting ran inside that
window. When a compiled Linux fixture held 2,400 records for three fictional jobs,
the newest attempt for the selected job sat at directory position 2,001 and
was absent from its first page. The response reported a limited scan with
zero unreadable records. Moving only the other jobs' 1,600 directories out of
the scan restored the expected first result. The exact-ID review returned
identical activity in both runs. All three app listeners closed. The build
SHA-256 was `d4bc4238f8342a91a166974f21fc70035223e179c672307bacdfecd31627cc2b`.
[Current enumeration](../../apps/web_app/src/attempt_record/history.rs) · [Direct read](../../apps/web_app/src/attempt_review.rs) · [Implementation steps](../RELEASE_STATUS_AND_IMPLEMENTATION_PLAN_2026-12-02.md#3-prove-the-document-packet-and-the-effect-of-learning--r06-r09-r10)

At `82911335`, the scan reads the last published order revision before
enumerating the archive. The completion response carries that revision and
the new complete order. The store reserves its writer when changing the
order, verifies the observed revision, and replaces the published revision
and ordinal rows together. A different order published in the meantime
produces the existing refresh message. Identical results can complete
against the same order. If the cache cannot accept a write, the response can
still use independently verified files.

| Reviewed owner at `82911335` | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/attempt_history.rs` | 592 | `cd2b2af53563` |
| `apps/web_app/src/attempt_record/history.rs` | 381 | `3689d5f338c6` |
| `crates/waypoint_store/src/archive_history.rs` | 223 | `f28f2f2350e1` |

[Archive scan and bounded response](../../apps/web_app/src/attempt_record/history.rs) · [Order publication](../../crates/waypoint_store/src/archive_history.rs) · [Completion](../../apps/web_app/src/attempt_history.rs)

At `a7374cc1`, a finished archive scan can publish an order with known
gaps. The store returns its total, unreadable count and requested attempt
identities from one snapshot. The route checks the files for the returned
page. A cursor for an order that a completed repair has replaced requests
refresh. A scan ending at its time, byte or entry limit remains unpinned.
Migration 71 gives previously published orders the historical zero-gap
count and preserves the exact healthy revision encoding.

| Reviewed owner at `a7374cc1` | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/attempt_history.rs` | 605 | `74fe1319d508` |
| `apps/web_app/src/attempt_record/history.rs` | 383 | `2704a9992a36` |
| `crates/waypoint_store/src/archive_history.rs` | 301 | `ea1fb7748ca0` |

[Store and version upgrade regression](../../crates/waypoint_store/src/archive_history.rs) · [Compiled archive gap](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#paging-through-readable-history-after-an-archive-gap)

At `441eff5f`, name discovery and candidate metadata reading have separate
owners in the scanner. The rebuild path derives a stable membership digest
and seeks from the prior candidate ID. The workspace owner compares both
the saved order and the rebuild checkpoint before updating staged rows.
The last scan rechecks membership. Publishing replaces the order and
commits the final receipt before clearing the staged rows. Direct attempt
reads retain their original file verification.
[Rebuild storage and competing batch test](../../crates/waypoint_store/src/archive_rebuild.rs) · [Compiled rebuild qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-large-application-history-rebuild)

### Persisted visibility and qualification entry points

| Complete source file | Physical lines | SHA-256 prefix |
| --- | ---: | --- |
| `apps/web_app/src/discovery_task.rs` | 946 | `f72f71d4766d` |
| `apps/web_app/src/request_error.rs` | 149 | `c21cca8b2c0f` |
| `crates/waypoint_store/src/board_discovery.rs` | 179 | `4f948ccfcea8` |
| `crates/waypoint_store/src/job_visibility.rs` | 263 | `c0450cfcfe06` |
| `crates/waypoint_store/src/jobicy_observations.rs` | 124 | `2630498f0c69` |
| `crates/waypoint_workspace/src/jobicy_status.rs` | 284 | `8c96cf66cf43` |
| `crates/waypoint_workspace/src/public_discovery.rs` | 196 | `ac74784b77eb` |
| `tools/workspace_backup.py` | 228 | `e29c370dfe51` |
| `tools/qualify_workspace_backup.py` | 292 | `3558c170a050` |
| `tools/qualification_email.py` | 21 | `76c2eb65af25` |
| `tools/tests/test_qualification_email.py` | 28 | `8c4bd274d5c5` |
| `tools/qualify_layout.py` | 136 | `5bb086a4fccc` |
| `apps/web_app/scripts/qualify-installed-workspace.ps1` | 119 | `97b240210fdc` |
| `tools/qualify_jobicy_live.py` | 90 | `ffd7c017d720` |

Archive revisions are checked and advanced in a single transaction. A no-op
keeps its revision, and competing archive writes can commit a transition
only once. The Jobicy planner now gets just the IDs and addresses it needs
from an ordered query, using persisted observations for the same exact
address. The regression retains the selected job and the 100-posting limit,
then prioritizes the previously unchecked posting on the next batch.
[Batch evidence](../g1/JOBICY_AVAILABILITY_2026-12-02.md#planning-a-batch-in-a-large-workspace)

The focused main application review at `82ad5b8e1134` covered lines
2,461–2,640, 3,171–3,206 and 3,947–3,980. It checked the local workspace
read dispatch, board admission and the saved availability routes. The
typed error owner preserves database contention and stale-profile conflicts
through the local response. The hosted native Jobicy run imported and
reopened 50 exact saved records with one observation for each. [Native Jobicy evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46899006610/job/143523119663)

Discovery reserves the provider slot and first report before its worker can
request a board. Each accepted board import and its progress record commit
together. Interrupted version-two and version-three receipts describe
the committed prefix. Version-one receipts still convey uncertainty
about unrecorded imports. Version three also retains the request digest
for exact admission replay, without storing the raw search phrase in
the checkpoint. The worker preserves the observed fetch time when
collection is delayed and keeps provider failures visible in the report.
[Exact board admission](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-board-discovery-to-its-durable-request)
[Discovery worker](../../apps/web_app/src/discovery_task.rs) · [Checkpoint store](../../crates/waypoint_store/src/board_discovery.rs)

Cold backup holds the app's workspace lock while copying. The copy and a
fresh source read must match before the manifest is published. Restore
stages a separate workspace and compares its inventory before publishing
the directory. The latest Linux replay reopened the exact archived job,
profile, application history, unsent email and five PDFs. Both listeners
closed. [Backup owner](../../tools/workspace_backup.py) · [Recovery commands](../RUNTIME_SETUP.md#back-up-and-restore-a-closed-workspace)

The current ranking source contains 1,066 lines at `2b744e8e7d45`. This
review carried forward the prior full read and examined the changed score
path and assertions. A full qualification phrase must occur within one
listing field. The title and description share the set of already matched
qualifications, so a repeated phrase contributes once. The matched
larger-scale run kept exact ranks and projected evidence.
[Scoring evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualification-phrases-in-titles-and-descriptions)

### Workspace projection and response limits

The full current `workspace_read.rs` review covers 706 lines at
`a5cc5bf2d0be`. The profile and state paths share the saved profile and
exact revision. The state path takes one database snapshot before making
its ranked response. The app binds separate description, archive and
document reads to the selected record.

Both state serializers now enforce limits during serialization. The plain
read still uses the transport writer for the complete HTTP frame. A matched
90,000-job check measured about 35 MiB less peak app memory on the failed
plain read and received the complete size diagnostic. The 32,000-job reads
matched across both encodings and builds. [Response measurements](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#plain-snapshot-response-budget) · [Workspace read owner](../../apps/web_app/src/workspace_read.rs)

### Browser qualification scope

The layout controller now requires the native report to say whether it ran
browser zoom or viewport geometry and whether it served compiled or source
assets. When the run specifies an executable, it also compares the native
report's binary digest to that file before grading. The compiled and
source-assets viewport reports passed their own scope and could not qualify
real browser zoom. [Layout controller](../../tools/qualify_layout.py)

The installed-package run strips the app's `PATH` to the Windows system
directories. The development browser controller receives the full path to
Node. On the hosted runner, `Get-Command` returned both the configured Node
and a system Node installation. Passing both triggered an argument error
before Chromium started. The runner now selects the first matching
application and forwards each executable path as one argument. A controlled
PowerShell probe reproduced the two results, then verified the exact
selected Node, browser and app paths with spaces and non-ASCII characters.
[Installed-package runner](../../apps/web_app/scripts/qualify-installed-workspace.ps1) · [Hosted launcher failure](https://github.com/strmt7/smart-job-seeker/actions/runs/46891145585/job/143495292916) · [PowerShell command resolution](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/get-command?view=powershell-7.6)

Hosted run `46897331169` completed the corrected launcher and all 90
bundled-browser viewport cases. It verified that the installed app selected
the bundled browser, Python and LibreOffice. The document check found the
expected text on one rendered PDF page. The repair retained the exact
program, and uninstall preserved the previous copy. The installed app
restored 14 encrypted files, reopened the exact profile and verified the
unsent draft and five PDFs. All three workspace listeners closed. The
administrator token and the bundle, app and browser digests are recorded in
the receipt. [Hosted package evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46897331169/job/143517209142)

### LibreOffice settings and converted PDF reads

Reviewed all 666 lines of `document_convert.rs` at `e8289e1417a3` and all
163 lines of `storage_settings.rs` at `27ef408fb9d5`. Workspace and LibreOffice
settings now share the reader that stops at 8,193 bytes. The Office writer
syncs the temporary file before publishing the replacement. Converted PDFs
are checked and read through one handle with a bound based on the observed
size. A changed length produces an error before any document is returned.

In two fresh Linux processes per build, checking the same disrupted 96 MiB
Office setting used 109.39–109.61 MiB before and 13.20–13.23 MiB after. Both
builds showed the same diagnostic. Saving a valid path recovered the Settings
read in the same process, and the fixture path was never executed.

A separate compiled conversion used real LibreOffice and the same fictional
DOCX source. Both builds reported matching document text and produced the
same independently extracted text and rendered page. Each reopened its exact
14,829-byte saved PDF after restart. All eight app listeners in the paired
settings and conversion checks closed. [LibreOffice command-line reference](https://help.libreoffice.org/latest/en-US/text/shared/guide/start_parameters.html) · [Bounded reads](https://doc.rust-lang.org/std/io/trait.Read.html#method.take)

### Research capture completion

Reviewed all 361 lines of `crawl4ai_research.py` at `b3f69c676538` and 145
lines of its test file at `4cab618a09b6`. A capture now writes its diagnosis
after the browser owner's shutdown attempt. A controlled shutdown error previously
left a successful receipt on disk and raised a second-file error. The new
receipt keeps the returned source data and records the shutdown failure. An
existing evidence path stops before opening the browser.

Running with a Python environment that lacked Crawl4AI previously failed
again while forming the diagnosis. It now exits with a readable failure,
an unspecified provider version and no native result. Oversized evidence
still yields a compact failure receipt. A separate capture from the pinned
environment successfully retained the official Python documentation, HTTP
status and content digest. [Python package metadata](https://docs.python.org/3/library/importlib.metadata.html#importlib.metadata.PackageNotFoundError) · [Capture code](../../tools/crawl4ai_research.py)

### Assessment ownership and documentation pass

At `5ff2537c`, the structural inventory covers all 274,517 physical lines
in 904 first-party source, test and configuration files, including 12,601
function and callback spans. The structure receipt SHA-256 was
`39413b2e727486fd496a2080c4c51c3f763f84741212f49db3e0964a4117c4ac`.
The method inventory matched 303 literal calls. It separately records the
one computed form snapshot route and 29 wrapper or conditional call sites.
The method receipt SHA-256 was
`c00b683046c4aeed6b8d84c258a411e83c53a1cc465`.

The manual review followed assessment ownership across the app dispatcher,
owner state, browser recovery, stopped-batch controls, and terminal replay.
It also followed browser startup from the binary selection through the
loopback handshake and process cleanup. All 142 Linux Chromium fixture cases
passed, including the complete first-party local cohort. New startup tests
keep all failed browser candidates visible and stop waiting after a child
exits. Earlier hosted navigation and startup timeouts retain their own
observed failure stages.

The first documentation pass followed the candidate README, Windows guide,
cloud checks, runtime setup and release plan. It established a common contract
format for Rust, JavaScript, Python and PowerShell and checked tracked Markdown
links with a GitHub-flavored lexer and heading slug generator. The pass read
405 Markdown files, repaired four stale in-scope headings and preserved the
workspace layout permalink. One stale heading remains in a historical
detector report. The semantic review ledger remains narrower than the
structural inventory. It will expand with each route family and workflow
review.
[Assessment ownership qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-recovered-assessment-with-its-saved-job) · [Contributor contract](../agent-tools.md#function-contracts-and-documentation-ownership)

The manual assessment details track whether an older saved read still
owns the displayed result. Beginning a run invalidates that read. The
tab validates both IDs in a pending receipt before asking the assessment
owner for status. If admission was uncertain, it looks up the current
owner task. Incomplete terminal replies leave the exact receipt
available for retry until a confirmed save, stop or failure arrives.
[Manual assessment replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-current-manual-assessment-through-delayed-replies)

Stop tracks the request and its acknowledgement separately. A response
from the cancel route or a polling phase can acknowledge the stop for
the current task. An incomplete reply allows retry while the task is
still running. Discard holds the same card's admission control until
the owner confirms discarding its exact task. It then clears the
receipt and lets automatic assessment reconsider available work.
[Assessment control replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#confirming-stop-and-discard-for-the-current-assessment)

### Assessment route module

At `fb05f0c5`, the app's POST dispatcher hands eight assessment operations to
`fit_routes.rs`. The module names inputs, outputs, errors and write points.
The server still binds tasks to the saved job, keeps legacy optional fields,
checks freshness before saving, and returns a conflict for a stale sort order.

A paired compiled Linux run returned identical responses for 20 requests
across the eight routes and one wrong-method request. This covered empty and
invalid inputs, an absent task, pending state, saved job reads, and stale
sort order. Both listeners closed. The separate isolated owner-loop checks
passed for assessment and form preflight, cancellation and shutdown. Linux
passed all 1,552 workspace tests, including 96 focused tests that matched `fit`.
The method inventory retained 241 server addresses, 218 browser method/path
pairs, 303 matched literal calls, one computed form snapshot call and 29 indirect
call sites. The paired response digest was
`f200fcff13ae12d8fa65e98eb245d80421efdb9b797d4101a1d5d77df4797d47`.
[Assessment HTTP source](../../apps/web_app/src/fit_routes.rs)

At `00a40c85`, the revised source map covered 274,749 lines in 905 first-party
files with 12,617 function and callback spans. Its SHA-256 was
`d87201a1890e50c561a42ba2d19bcf51d7d713ea0c9ed62cab9f96dcd5bf0781`.
The route inventory still contained the same addresses and call counts. Its
SHA-256 was `c4a69c8d538c5ec54993ae3faec50c15a6b5549787648b148aafbfb41472e77b`.
The manual follow-through reviewed the form worker's task registration and
recovery response, the browser pointer and the exact queue advancement.
[Form queue evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#advancing-a-recovered-form-review-queue-once)

### Assessment input snapshot

At `e0e79961`, assessment preparation reads the exact job, its description,
reviewed candidate facts, the active-facts digest and candidate instructions
inside one SQLite read snapshot. It samples the listing and calculates the
assessment digest after those reads. The start route reuses the captured job
and description for citation verification. It keeps the original character
limits on the prompt and the independent 1 MiB byte limit on citation text.

The 20-request compiled comparison matched the preceding HTTP responses.
The focused regression verified accented title and location text, exact
newlines, and the 1 MiB citation boundary independently of the prompt excerpt.
The isolated owner-loop checks passed and Linux passed 1,553 tests in 43
workspace sections. This work measured input and API equivalence on CPU.
[SQLite read transactions](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions) · [Assessment HTTP source](../../apps/web_app/src/fit_routes.rs)

At `06e62f41`, the assessment digest serializes borrowed inputs in the
same key order as the earlier JSON object. The stored SHA-256, selected
qualifications, prompt excerpt and source coverage retain their existing
values. An independent comparison matched exact JSON bytes across 60 inputs
with absent identifiers, multilingual text and the full 500-fact inventory.
Across eleven alternating trials of 80 encodings and hashes for one
678,652-byte input, median time fell from 99.109 to 82.300 ms. Allocations
and reallocations fell from 48,080 to 1,040 per trial. The measurement
covers CPU serialization and hashing. Both compiled apps matched all 20
HTTP replies across eight assessment routes and closed their listeners.
The focused fit selection passed 100 tests. No model started.
[Digest source](../../apps/web_app/src/fit_input.rs) · [Serde JSON map ordering](https://docs.rs/serde_json/latest/serde_json/map/struct.Map.html#method.sort_keys)

At `75422739`, one assessment input module owns the saved listing,
candidate qualifications, source coverage, digest and excerpt. Assessment,
CV checks, email drafting, source questions and search planning use the
same input functions. The module reads the full source for identity and
citation checks while assembling the existing four passages from slices.

The paired sample matched all 70 byte comparisons across the cutoff, ASCII,
multilingual text, combining marks and emoji. In eleven alternating trials
of 120 excerpts from three synthetic 262,144-character listings, median
time fell from 13.172 to 6.520 ms and allocations and reallocations fell
from 3,840 to 120 per trial. A direct `char_indices` variant also matched
all 70 excerpts and took longer than the baseline, so the checked-in
version advances a `Chars` iterator and borrows the remaining text.

The compiled apps matched 20 assessment route replies and seven responses
covering a real DOCX text check and its replay, search-plan freshness,
assessment lookup and non-Windows model admission outcomes. All four
listeners closed. The 100 focused fit tests, 1,583 workspace tests and 358
compiled layout and zoom checks passed.
[Input module](../../apps/web_app/src/fit_input.rs) · [Assessment routes](../../apps/web_app/src/fit_routes.rs) · [Rust character iterator](https://doc.rust-lang.org/std/str/struct.Chars.html#method.as_str)

A CPU stress fixture used the same saved input owner with 500 reviewed
facts and a separate SQLite writer. Each of 240 writes changed the profile
and listing together. All 300 captures with the production snapshot matched
one of the two complete input versions. The comparison with the snapshot
removed mixed versions in 20 of 300 captures. The current snapshot took
3.896 ms at the median and 7.795 ms at the 95th percentile. Including source
projection and hashing took 6.606 and 12.714 ms. These measurements used a
disposable Linux SQLite workspace in WAL mode.
[Input capture](../../apps/web_app/src/fit_input.rs) · [SQLite snapshot isolation](https://sqlite.org/isolation.html)

At `e9e70900`, the structural inventory covers 274,930 first-party lines in
905 files, with 12,635 function and callback spans. Its SHA-256 was
`e470b796c187ff9ee532e2e294b9209c1dca5e907215de16f84b5527a0903d61`.
The method inventory retained 241 server addresses, 218 browser method/path
pairs, and 303 matched literal calls. Its SHA-256 was
`eacfe1e67fe8399caa792bb2a37f7f18d78076520af869b9e04982d85ebc7b15`.
The manual shortlist review followed the attempted IDs from submitted batch
through the stored stage and same-tab selection after reload. The status read
could only clear an exact saved ID with a confirmed shortlist state.
[Interrupted shortlist evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-confirmed-shortlist-after-losing-its-response)

### Keeping a saved assessment current through publication

At `8b03a3aa`, first collection takes the writer reservation before reading
current inputs. Previously, it released its input snapshot before
reading the previous review and saving the result. A separate workspace
writer could commit a different role or profile during that interval.
Collection checks the input digest, retains any previous review in history
and publishes the sealed result with the fit revision in one transaction.
Review edits also check their input and review revision under that
reservation. A completed result can still reopen its latest user review
while another writer holds the database because replay uses a read snapshot.

A paired SQLite 3.53.1 WAL fixture ran 100 trials per schedule. With the
snapshot released before the write, it saved the stale version in all 100
trials. With the reservation, a holding writer deferred all 100 collection
attempts. Retrying after the profile edit refused the stale input and left
the previous assessment and revision intact. When collection reserved the
writer first, all 100 competing updates returned busy and each assessment saved
once against the version it had checked. This fixture isolates SQLite's
transaction ordering with fictional rows.

The compiled Rust route regression confirmed that a competing profile
edit returns HTTP 503 and retains the finished task. After the edit
commits, the same request refuses the stale result and leaves the fit
revision unchanged. The JavaScript controller test confirmed that the
saved job and task remain available for retry with one assessment start.
[SQLite writer transactions](https://www.sqlite.org/lang_transaction.html) · [Assessment HTTP source](../../apps/web_app/src/fit_routes.rs) · [Assessment store](../../crates/waypoint_store/src/fit_assessments.rs) · [Browser retry regression](../../apps/web_app/tests/fit-stop-ui.test.js)

The optimized Linux comparison against `5bf5200f` matched 20 ordinary
HTTP statuses and response bodies across eight assessment routes. While a
competing writer held the workspace, the candidate review returned HTTP
503 with `workspace_busy`. After release, both builds returned the same
HTTP 400 response for a role without a saved assessment. Neither build
saved a result or started a model. Both listeners closed.

The compiled candidate passed 1,584 Rust workspace tests and 228
JavaScript checks. The system Chromium refused the layout driver's test
extension and exited cleanly. The dedicated Chrome for Testing 156 run
passed all 358 actual layout and zoom cases. The optimized candidate also
reopened the 120,000-role fixture, kept its 48,000 automatic-assessment
candidates and refused stale cursors. The tracker preserved the archived
role and its exact decoded size of 53,786,938 bytes. Both ranking fixture
listeners closed.

The instrumented Windows run passed 1,709 workspace tests. The three
contention regressions covered a profile edit while the result was pending,
a repeated status read during contention and an encrypted review edit.
The Windows review fixture preserved the exact prior row and fit revision
while busy, then saved the review once after the writer released the lock.
All five standard Windows CI jobs passed on the same source, including
the optimized layout and encrypted workspace restore checks.
[Windows contention and coverage run](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774568/job/145074681434) · [Standard Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774664)

### Keeping complete role metadata in assessment freshness

Jobicy provides separate title, employer and location strings. Its importer
retains those strings, including values longer than a manually saved field.
An assessment hashes the complete description, but the model sees at most
8,000 characters from a listing. The earlier digest could miss a correction
in a long role header when the corrected text fell outside all four passages.
The compiled baseline test reproduced the same digest for two different
titles with identical model excerpts.

At `f8f5658e`, when sampling omits part of the role header, the digest includes the
exact title, employer, location and structured remote flag under v78. The
assessment uses the same prompt excerpt and citation source. A complete header keeps
the exact v77 bytes, including long UTF-8 headers that fit the first passage
or a wholly retained listing. Previously saved assessments with a partially
omitted header become stale and can be assessed again.
[Jobicy field contract](https://jobicy.com/jobs-rss-feed) · [Serde optional field serialization](https://serde.rs/field-attrs.html#skip_serializing_if) · [Input and regression source](../../apps/web_app/src/fit_input.rs)

Four paired cases changed the title, employer, location or remote status
outside the excerpt. Each kept the exact prompt excerpt and changed the
freshness digest. The two complete-header cases matched the earlier digest
byte for byte. The optimized Linux apps matched 20 normal HTTP replies and
both reported `workspace_busy` for the contended review. Both listeners
closed. Linux passed 1,586 workspace tests with 332 ignored, plus all
358 rendered layout and zoom checks. Rustdoc generated the app, workspace
and store references with broken intra-doc links treated as errors.

Windows coverage passed 1,712 Rust tests. The SQLCipher regression reopened
a current sealed assessment, changed an omitted title character and received
a stale result for the same role. The exact saved assessment bytes and fit
revision stayed intact.
All five standard Windows jobs passed. The native browser ran 145 cases
with four filtered out, and the optimized build passed 358 layout and zoom
checks and the encrypted workspace restore.
[Windows metadata and coverage job](https://github.com/strmt7/smart-job-seeker/actions/runs/47346137131/job/145086188956) · [Standard Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47346137110)

The compiled app reopened all 102 frozen workspaces and verified the
14 original PDFs totaling 6,104 bytes. The longest combined title, employer
and location in these workspaces was 42 characters. All 102 fit reads
reported missing assessments and all listeners closed. Held-out native
model scoring remains open.

A separate LibreOffice check passed the reviewed edit and provenance test
on the same source. The optimized candidate also recovered the exact
13,116-byte PDF from a temporarily unavailable archive. It created one
record, then reopened the PDF and record in a fresh process. The earlier
binary retained the PDF and had zero records. All six listeners closed.
[Reviewed-export implementation and tool fixture](../../apps/web_app/src/letter_export.rs)

### Expiring saved question previews after a listing edit

The saved-question route reads a frozen question and the current role in a
workspace snapshot. It already bound the full description, but a long role
header could change outside the advisory excerpt without changing the saved
preview digest. The baseline regression reproduced that difference with the
same question, model excerpt and reviewed facts.

At `a13641ce`, advisory input uses the same omitted-header check as assessments.
It binds exact role fields when sampling omits part of the header. Complete
headers retain the existing advisory digest. The regression changes one
character beyond the first passage, reopens the question, and verifies
that the start route refuses the earlier preview before leasing a model.
[Advisory route and regression](../../apps/web_app/src/source_answer.rs) · [Shared listing projection](../../apps/web_app/src/fit_input.rs)

Two optimized apps opened the same fictional legacy question. The ordinary
response matched byte for byte. After an edit beyond the first passage, the
candidate changed the preview digest and refused the stale start. Both
listeners closed and no model started. The compiled assessment comparison
also matched all 20 ordinary replies. Linux passed 1,587 workspace tests
with 332 ignored, and app Rustdoc passed the broken-link check.

The saved-question control, served by the optimized app, announced the
required review at both 1,280 and 412 pixels. Each view received HTTP 200
for the preview and HTTP 400 for the stale start. The draft button returned
to its available state, with no draft output or model start. The app closed
its listener after the browser check.

All five Windows CI jobs passed on `a13641ce`. The standard and instrumented
workspace runs each passed 1,713 Rust tests, including the saved-question
refusal and the encrypted assessment regression. The native browser passed
145 cases and the optimized build passed the layout and encrypted workspace
restore checks.
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175547) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175498)

The manual review followed assessment route admission, task refresh,
workspace capture, review revision and transaction commit, plus the browser's
same-task retry. The saved-question pass traced both HTTP owners through
the archived report, captured inputs and model admission. The reviewed
template path already binds the full saved job and description through its
separate document context. These scope checks cover the changed workflows.
[Windows source report owner](../../apps/web_app/src/source_report_read.rs) · [Template edit context](../../apps/web_app/src/docx_edit_task.rs)

### Draft batch source review

At `6011e63f`, the structural inventory covers 275,343 first-party lines in
905 files, with 12,637 function and callback spans. Its SHA-256 was
`e46600d639ebbd0520c241f5bb5b40031a4cdc8a1e3d46546b880d1563c82737`.
The method inventory retained 241 server addresses, 218 browser method/path
pairs, and 303 matched literal calls. Its SHA-256 was
`b11def30af480d147c2d784ee6b8ee2f2555c0843adf1ae5165df88197e314e7`.
The manual review followed draft status and saved fallback, the active
worker and replay state, and the ranked browser's recorded batch position.
It verified that the exact job and document kind agree before collection.
The backend rechecks archive status at the batch start boundary.
[Ranked document batch evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-an-exact-document-batch-from-ranked-pages)

### Draft startup and template snapshot

At `c474f3ef`, the draft-start route moved evidence preparation out of the
main dispatcher. The template lookup now reads the exact saved ID and reads
its name and bytes in one snapshot. With 40,001 documents, 20 matched CPU
requests per build reached the same request-ID check. Median preflight was
27.022 ms before and 0.490 ms after. An unreadable unrelated document broke
that lookup in the earlier build. The new build still reached the request-ID
check against the selected template. No model was started.

At `4cd25592`, draft preparation reads job, profile, facts and template in
one captured workspace state. It uses that same state for both the original
draft digest and the worker input. The reviewer recomputes the digest with
current saved data to keep historical drafts identifiable. The source fixture
matched the existing digest, exact priority claim and template bytes, then
changed the saved profile and checked that the digest became stale. The
40,001-document replay returned the same outcomes. Linux passed 1,556
workspace tests and the scoped Clippy check.
[Draft preparation](../../apps/web_app/src/draft_start.rs) · [Saved review binding](../../apps/web_app/src/draft_review.rs) · [SQLite snapshot rules](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions)

At `e094a320`, the structural inventory covers 275,711 lines in 906
first-party files, with 12,645 function and callback spans. Its SHA-256 was
`24d0527572691db24fe8d756b76adeca8b48a9b582a041f80795dfaf722c7f99`.
The method inventory retained 241 server addresses, 218 browser method/path
pairs, and 303 matched literal calls. Its SHA-256 was
`21803c8f07885b64303bf6c9b308f505e3fd5937fb1f2bc437b7b29e10ca6c7e`.
The Windows workflow and both modified installer drivers passed a syntax pass.
The compiled Windows qualification is tracked separately.
[Cross-version workspace evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-previous-version-workspace)

### Reviewed export collection

At `c81fc01d`, `POST /api/letter/export-status` takes the exact export task ID. On
successful conversion, the collector reads the current job, description,
qualifications, profile and selected template in one workspace snapshot.
The receipt uses the exact template bytes from the digest check, and name
lookup targets the selected document ID. A context change returns a terminal
failure before the PDF is saved. If template metadata cannot be read for the
receipt, the response reports the evidence-writing error alongside the saved
PDF. A repeated status read returns the retained terminal result.

The loopback fixture switches the selected DOCX after an export is pending.
It checks that both status reads return the same stale result and that the
library contains only the two original templates. The record fixture changes
the profile after capturing the export inputs and verifies the receipt retains
the captured template bytes. On 3 December 2026, six focused Linux tests,
1,563 workspace tests and the scoped Clippy check passed. An opt-in test
called the real export endpoint and converted a fictional edited draft with
the Cloud LibreOfficeDev runtime. It verified the original draft evidence
and reviewed text in the saved receipt. The installed Windows conversion is
a separate qualification.
[Draft context reader](../../apps/web_app/src/draft_review.rs) · [Export collection and receipt](../../apps/web_app/src/letter_export.rs)

At `801c9ef4`, the archive writer serializes the draft evidence once and
computes the PDF digest once. The archive stores the same evidence bytes
and reuses the same PDF digest in its receipt and event. The existing
record fixture checked the exact formatted evidence and PDF identity.
An isolated CPU comparison reused a 10 MiB sample and 125,604 bytes of
serialized evidence. Across nine alternating trials of 15 operations,
the median fell from 251.352 to 133.179 ms. The workspace passed 1,580
Rust cases and the compiled app passed 358 layout and zoom checks.

### Reopening a reviewed PDF after an app restart

The compiled `b37b8263` baseline used real LibreOffice and a fictional
reviewed CV. After publication and restart, the library returned the same
13,116-byte PDF. The task status returned HTTP 400. Repeating the identical
request published a second PDF and application record. Restart before
publication, followed by a retry, produced one PDF and one record.

At `85cac3c5`, schema 73 stores a keyed export receipt in the same SQLite
writer transaction as the PDF. The receipt binds the request's input hash,
job and output document. It preserves the exact status response and reports
the archive result separately. The exact request reopens the original PDF
after restart. Changing the reviewed input under that ID is refused.
The compiled Linux comparison upgraded a schema 72 workspace, retained the
same 13,116-byte PDF and one application record, and closed all four
workspace listeners. The migration test preserved an existing PDF. The
workspace passed 1,582 Rust tests and the scoped store and workspace Clippy
check denied warnings. Native Windows later passed the schema 72 upgrade
and the installed, encrypted reviewed-export check.
[Windows schema upgrade evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#standard-account-upgrade-to-schema-73)

At `bbdd96f4`, keyed exports also use their generated document ID to find the
matching application archive. If the archive finished before the final
database update, recovery verifies the saved PDF, job, review context,
reviewed text and evidence at that exact archive. The test confirmed the
archival outcome after restoring a finalized record. A partial archive
retained its unconfirmed status and the PDF stayed available.
[Export routes](../../apps/web_app/src/letter_export_routes.rs) · [Receipt migration](../../crates/waypoint_store/src/reviewed_export_receipts.sql) · [Atomic commit](https://www.sqlite.org/atomiccommit.html) · [Windows installation and migration run](https://github.com/strmt7/smart-job-seeker/actions/runs/47325549962)

At `2ab8773c`, the browser saves the request ID and role before sending the
first export request. The tab keeps that receipt across transport failures
and removes it after confirmation or explicit refusal. If a browser action
starts during app-wide discovery, that discovery yields to the new request.
Both pairs of compiled views lost two replies on the same request. At 1,280
and 412 pixels, the candidate recovered its own export after reload and
preserved the editor. The baseline displayed another role's PDF at both
widths. Each candidate made one exact status read and zero new export
starts after reload. Both builds closed six workspace listeners.
[Reviewed PDF controller](../../apps/web_app/web/app.js) · [Recovery regressions](../../apps/web_app/tests/letter-export-recovery-ui.test.js)

At `28824a1a`, the browser includes the saved job when it reads PDF status.
The route checks it before collecting a live conversion, replaying a cached
outcome or reopening a stored receipt. Existing callers can supply only the
task ID. The compiled LibreOffice checks refused the wrong role before
publication and after restart, then reopened the matching PDF and record.
The two compiled Chromium widths repeated the interrupted-reply recovery.
[Status route](../../apps/web_app/src/letter_export_routes.rs) · [Task and receipt scope](../../apps/web_app/src/letter_export.rs)

At `bc5e2b09`, a sealed pending receipt retains the original reviewed text,
draft evidence and template name until the application archive is confirmed.
If the exact archive folder is absent after restart, recovery checks the
current source context and the saved PDF digest before recreating that
archive. An existing partial folder remains available for review. A changed
source context leaves the archived outcome unconfirmed and the PDF available.
The compiled LibreOffice check reopened the exact 13,116-byte PDF from a
disposable schema 72→73 workspace, recreated one missing archive under the
same document ID and cleared the pending receipt. Repeating the request kept
one PDF and one archive. All five listeners closed. The Rust suite passed
1,582 cases, and compiled Chromium passed all 358 layout and zoom checks.
[Archive recovery](../../apps/web_app/src/letter_export.rs) · [Attempt folder creation](https://doc.rust-lang.org/std/fs/fn.create_dir.html)

At `5837b388`, the writer and reader use the same 128 KiB evidence limit.
The writer preserves readable indentation when it fits. If indentation
exceeds the limit, the same JSON values are archived in compact form. The
record links the exact bytes that were written. A synthetic case measured
52,040 compact bytes and 143,063 formatted bytes. The baseline reported an
incomplete read after it wrote the formatted file. The candidate reopened
the exact compact evidence and refused a case whose compact bytes also
exceeded the limit before creating an attempt folder. The workspace passed
1,583 Rust cases, the real LibreOffice export test and 358 browser layout
and zoom checks.
[Writer](../../apps/web_app/src/letter_export.rs) · [Reader](../../apps/web_app/src/attempt_record.rs) · [JSON whitespace and parser limits](https://www.rfc-editor.org/rfc/rfc8259.html#section-2)

At `5bf5200f`, a temporary archive write failure leaves the published PDF
and its sealed pending receipt available to the status reader. The export
result can retry saving the application record for the exact task, job and
document. A partial archive keeps its existing files. A completed retry
clears the pending inputs and returns the archived result.

A paired LibreOffice fixture made the application records directory
temporarily unavailable. The baseline preserved the exact 13,116-byte PDF
and completed zero archives after the directory became available. The
candidate kept its exact published PDF and created one archive in the running
app. The archive and PDF reopened after restart. Six workspace listeners
closed. In paired Chromium checks at 1,280 and 412 pixels, a keyboard retry
made one scoped status request and restored focus to Recheck PDF text after
confirmation. Both widths kept the original document ID and bytes, and
neither issued another export start. All eight workspace listeners closed.
Another run dropped the successful archive reply at both widths. The next
keyboard retry recovered the confirmation for the same document. Each view
retained one archived PDF and made zero new export starts. Four listeners closed.
The compiled app then reopened copies of all 102 frozen panel workspaces.
It verified the exact 14 archived PDFs, totaling 6,104 bytes, and closed
all 102 app listeners. The panel still has zero native model scores.
[Archive retry owner](../../apps/web_app/src/letter_export.rs) · [Browser action](../../apps/web_app/web/app.js) · [Recovery regressions](../../apps/web_app/tests/letter-export-recovery-ui.test.js)

Windows CI on `5bf5200f` passed the 145-case browser job. Its web review
step failed because the new test expected LF between two source markers
and the Windows checkout supplied CRLF. At `af8f0fa5`, the test normalizes
the input lines and checks its extracted boundary. All 178 UI scripts
passed with CRLF supplied to their app source reads, and the complete 227
JavaScript checks passed on Linux. On the Windows checkout the corrected
web review passed, and the workflow passed all five jobs.
[Initial Windows web review](https://github.com/strmt7/smart-job-seeker/actions/runs/47334699685/job/145046999161) · [Passing Windows web review](https://github.com/strmt7/smart-job-seeker/actions/runs/47336696636/job/145053783308) · [Corrected test](../../apps/web_app/tests/letter-export-recovery-ui.test.js) · [Git line-ending conversion](https://git-scm.com/docs/gitattributes#_end_of_line_conversion)

The structural map at `af8f0fa5` covers 287,468 physical lines and 13,280
function or callback spans across 932 first-party files. The HTTP inventory
records 245 server addresses and 302 explicit browser calls. The contextual
pass traced all 28 flagged call sites through their actual request helpers.
Listing inspection and application checking each use a fixed start and
status pair. Workspace opening reads status with GET and requests a retry
with POST. Form replacement expands its computed snapshot call to selection,
text and choice POST handlers. The 33 expanded requests mapped to 30
distinct route and method pairs. This pass records dispatcher ownership
and request method for those sites.
[Structure and method fingerprints](../ACTIVE_DEVELOPMENT_PLAN.json)

### Reviewed export HTTP owner

At `325decc4`, one POST owner handles export admission, pending recovery,
and collection, plus both saved PDF text recheck endpoints. The route
documentation names the expected binding and result for each entry point.
The paired optimized Linux applications matched 24 exact HTTP status and
response body pairs for review, role state, input shape, stale digests, task
lookup, missing evidence and wrong methods. Both listeners shut down and
the comparison started zero conversions. Its SHA-256 was
`a5352deb96555bdd2097af3d4d72d478bfd889eadea52a7c37ae45337448fa01`.
The separate real Office test collected a reviewed export with draft
provenance. The Linux workspace passed 1,563 cases with 332 ignored, and
the scoped Clippy check passed.

The source map covers 280,346 physical lines and 12,923 function or
callback nodes across 922 first-party files. The route inventory retains
244 server addresses and 304 explicit browser calls. One of those calls
uses the separately traced computed form-snapshot path. Map fingerprints
are recorded with the source revision in the queue.
[HTTP owner](../../apps/web_app/src/letter_export_routes.rs) · [Evidence queue](../ACTIVE_DEVELOPMENT_PLAN.json)

### Recovering a PDF text recheck

At `2e295fa6`, retrying a recheck start for the same role, document,
export attempt, PDF bytes and reviewed text returns the same uncollected
task ID. This covers a lost response before or after extraction. After
collection, the next explicit request can run a fresh check. Terminal status
replays the same result. A later change to the saved text fails that check
and leaves the existing record unchanged. The pending task is process-local,
and the saved recheck event persists in the application record.

The loopback fixture repeated admission before polling for a result.
It recovered the exact task, replayed the result with one receipt,
started a new check, changed the saved text and replayed the failed result.
A second run exercised those assertions on a real fictional PDF through the
local Python extractor and verified that its deliberately different text
was detected. The Linux workspace passed 1,563 cases with 332 ignored. The
scoped Clippy check passed.
[Recheck task owner](../../apps/web_app/src/letter_export.rs) · [Matched loopback route](../../apps/web_app/src/letter_export_routes.rs) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) · [Asynchronous request and status pattern](https://learn.microsoft.com/en-us/azure/architecture/patterns/asynchronous-request-reply)

### Reviewed export with installed tools

At `48a10a32` the native fixture runs the actual loopback export start and
status routes with a fictional draft. It verifies the saved original
draft evidence, reviewed edit and selected template bytes. The saved PDF
passes a selectable-text recheck, which resumes before collection and saves
one event after repeated status reads. In a second real conversion, a
template selection change produces the same terminal failure on both status
reads and adds no PDF or application attempt.

The full Linux fixture passed with local LibreOffice and an explicit Python
PDF extractor. The focused suite passed six cases with two opt-ins ignored.
The workspace passed 1,563 cases with 332 ignored. The GitHub Actions
installed-bundle step now selects the compiled Rust test binary from Cargo
artifact metadata. After installation it runs that test with the bundled
Office and PDF paths, checks the one-case denominator and retains three
binary hashes. The normal package workflow also checks the installed release
executable separately. The PowerShell fixture block parsed and ran on Linux
with local runtime wrappers, and restored the environment after the test.
All five GitHub Actions jobs passed at `007bf0ab`. The installed-package
receipt verified the reviewed export test once against the bundled Office
and PDF interpreter. It records the test binary and both runtime hashes.
The separately installed release executable passed 90 viewport checks,
rendered a one-page DOCX with the expected text and reopened five PDFs.
The restore runs used the same release executable and closed three owned
listeners. Package repair and uninstall passed. The active queue records
the package and executable hashes alongside the fixture hashes.
[Installed bundle step](../../.github/workflows/ci.yml) · [Installed CPU fixture](../../apps/web_app/scripts/qualify-installed-workspace.ps1) · [Real export fixture](../../apps/web_app/src/letter_export.rs) · [Hosted Windows receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47226984119/job/144683776867)

### Reviewed export admission snapshot

At `f2de193f`, export start reads the current role, qualifications, profile
and selected template in one SQLite snapshot. The role used in the stage
check also feeds the review digest, removing a second lookup. Provenance
lookup and conversion start follow the completed read. The optimized
Linux comparison matched the same 24 HTTP responses as the route extraction
with SHA-256 `a5352deb96555bdd2097af3d4d72d478bfd889eadea52a7c37ae45337448fa01`.
Both application listeners closed. The real Office and PDF fixture passed
again, the Rust workspace passed 1,563 cases, and scoped Clippy passed.
[Admission route](../../apps/web_app/src/letter_export_routes.rs) · [Draft context reader](../../apps/web_app/src/draft_review.rs) · [SQLite read transactions](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions)

### Mounted review source checkpoint

At `7b80604a`, the structural pass mapped 280,640 physical lines in 922
first-party files and identified 12,936 function or callback nodes. The
route inventory has 244 server addresses, 219 distinct browser method and
path pairs, and 304 explicit browser calls. The computed form snapshot
path still uses the independently resolved variants. The source and method
fingerprints are recorded in the active queue.

The targeted review traced startup status, stored task recovery, the scoped
review context, the preview mount, queue advancement and explicit close.
The browser now validates the task context and checks for a newer render
request immediately before mounting. The compiled browser fixture opens
an exact recovered review while the full workspace response is held.
[Review context owner](../../apps/web_app/src/form_review_context.rs) · [Mounted review evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#advancing-the-queue-after-the-saved-review-opens) · [Active queue](../ACTIVE_DEVELOPMENT_PLAN.json)

### December 4 document selection checkpoint

At `108f679b`, the structural pass mapped 280,828 physical lines across 922
first-party files and identified 12,950 function and callback nodes. The
method inventory records 244 server addresses and 304 explicit browser
calls. One computed form snapshot path has previously verified variants.
Both fingerprints are in the active queue.

The targeted review followed the saved role picker, PDF evidence request,
result actions and archived findings. A changed role now retires the earlier
report and its action callbacks. The PDF digest and exact attempt still
bind a separately opened saved finding.
[Browser implementation](../../apps/web_app/web/app.js) · [Compiled selection evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-saved-document-checks-with-the-selected-job)

### CV readability route checkpoint

At `fc3beed7`, the structural pass mapped 281,006 physical lines across 923
first-party source, test and configuration files. It identified 12,961
function and callback nodes. Moving three CV check routes into their owner
retained 244 server addresses and 304 explicit browser calls. The active
queue carries the fingerprints of both maps.

The targeted review traced exact document metadata, saved role text,
bounded qualification selection, worker admission, replay and browser
recovery. The comparison exercised two DOCX reports and twelve error
responses. The browser verified a newer task pointer after replaying and
later receiving an older check, at both viewport widths.
[CV check owner](../../apps/web_app/src/ats_check_routes.rs) · [Compiled recovery evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-and-resuming-the-exact-cv-check)

### CPU document tools route checkpoint

At `3aa6f62e`, one HTTP owner handles the eight conversion, preview and
extraction endpoints. It resolves metadata by document ID, checks the
filename where applicable, and captures the saved bytes before leaving the
read transaction. The compiled comparison matched the successful results,
validation order, busy responses and collection behavior across both builds.

The structural map includes 924 first-party files, 281,042 physical lines
and 12,968 function and callback nodes. The inventory includes 244 server
addresses, 219 browser method and path pairs and 304 explicit browser calls.
The earlier resolution of the computed form routes still applies. The
active queue records the hashes of both ledgers.
[Document tool HTTP owner](../../apps/web_app/src/document_read_routes.rs) · [Paired native evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-only-the-requested-document-for-cpu-tools)

At `8de8b572`, the preview worker retains the latest terminal state and
serves it by task ID until a new preview starts. The browser uses the same
bounded status-read loop as text extraction. The source map includes
281,249 physical lines and 12,971 function and callback nodes across the
same 924 files. The 244 server addresses, 219 browser method and path pairs
and 304 explicit calls remain mapped at the new source.
[Preview worker](../../apps/web_app/src/pdf_preview_task.rs) · [Lost-response qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-rendered-pdf-page-after-a-lost-response)

### Review selection checkpoint

At `34c78922`, a bounded selection drives queue eligibility and queue
construction from the complete dashboard response. Confirmed selections
keep their order. The recorded queue uses dashboard row order and its
separate scoped validation. The Chromium comparison exercised archive
changes, shortlist and prepared stages, and queue persistence.

The source map now includes 281,308 physical lines and 12,971 function or
callback nodes across 924 first-party files. It retains 244 server
addresses, 219 browser method and path pairs, and 304 explicit calls.
[Refresh and selection check](../../apps/web_app/tests/state-refresh-order-ui.test.js) · [Compiled queue comparison](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#maintaining-selected-jobs-for-the-form-review-queue)

### Inspection batch dashboard checkpoint

At `007e4574`, the inspection loop commits its client checkpoints in the
same order. The application's saved-job read follows the batch run, when
there is new saved evidence or a new application-check result to show.
Failure of the final dashboard read leaves completed job actions available.
The compiled comparison exercises the real dashboard and saves behind
fictional listing and application-check responses.

The source map contains 281,359 physical lines and 12,975 function or
callback nodes across 924 first-party files. The method map retains 244
server addresses, 219 browser method and path pairs and 304 explicit calls.
[Queue tests](../../apps/web_app/tests/web-candidate-queue-ui.test.js) · [Paired compiled evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#refreshing-saved-jobs-after-an-inspection-batch)

### Ranked job refresh checkpoint

At `1252d0d0`, manual actions and ranked page changes refresh the selected
job through the same browser function. The read binds the exact job,
current selection and render. The archive response also checks its saved
revision before applying it to the current row. The existing route still
projects job details, archive state and review evidence in one SQLite
snapshot.

The structural pass maps 281,401 physical lines and 12,981 function and
callback nodes across 924 files. The method ledger retains 244 server
addresses, 219 browser method and path pairs and 304 explicit calls.
[Scoped job read](../../apps/web_app/src/workspace_read.rs) · [Browser tests](../../apps/web_app/tests/ranked-page-retry-ui.test.js) · [Compiled archive races](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retaining-the-newest-archive-revision-of-the-selected-job)

### Reviewed template edit admission checkpoint

At `c63c3c3e`, three reviewed edit routes share an HTTP owner. Admission
selects the document by ID, captures the job binding and validates every
queued change inside one read snapshot. The worker receives those prepared
inputs after the read closes. Format, busy and stale-context outcomes were
checked against the previous compiled app.

The source map includes 281,483 physical lines and 12,986 function or
callback nodes across 925 first-party files. The route inventory includes
244 server addresses, 219 browser method and path pairs and 304 explicit
browser calls.
[Reviewed edit routes](../../apps/web_app/src/document_edit_routes.rs) · [Existing worker](../../apps/web_app/src/docx_edit_task.rs) · [Compiled fixture](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#capturing-the-source-for-reviewed-template-edits)

At `ddda4a34`, collection obtains one writer reservation for the source
digest, optional job binding and edited files. A failed second insert
rolled back the first file, and a retry collected the original task.
The ledger verifies 244 server addresses, 219 client method and path
pairs and 304 explicit calls. The structural pass maps 281,644 physical
lines and 12,992 function and callback nodes across 925 first-party files.
[Document writer](../../crates/waypoint_store/src/lib.rs) · [Compiled collection](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-edited-files-with-the-current-template-and-job)

### Document library rendering boundary

At `4de7cc8c`, `renderDocuments` reads the current library, applies the
existing filename and format filters, and builds at most 50 action cards.
The page controls share that filtered order and the selected-template
markers share the current saved bindings. A library refresh keeps the page
when it still exists. The existing download, preview, text and conversion
actions still receive the selected document object. The preview and review
panes have separate rendering owners. The focused regression covers first
and last pages, filter reset, refresh clamping and focus recovery. The
compiled check also verifies an exact PDF preview and download after paging.
The metadata endpoint and native template selectors remain separate
possible sources of work when a library grows.
[Library rendering](../../apps/web_app/web/app.js) · [Page controls](../../apps/web_app/web/index.html) · [Compiled evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-a-large-document-library)

At `a11469e1`, the card constructs named controls and binds their callbacks
to the displayed document ID. Download and conversion use dedicated
handlers. The conversion worker retains the source document ID beside the
pending task and its target filename. The conversion controller reads this
ID when checking whether an interrupted start was accepted. The same task
ID is used for status collection and terminal replay. All 219 unique
explicit method-path pairs remain present. The change adds one explicit
call to the existing pending endpoint. The compiled check covered actual
conversion and download, separate files with the same filename, and a
second click while the first admission was outstanding.
[Document route owner](../../apps/web_app/src/document_read_routes.rs) · [Worker receipt](../../apps/web_app/src/convert_task.rs) · [Compiled conversion evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-conversion-for-the-selected-source-document)

At `f39e9939`, one mutex owns the active conversion and a bounded sequence
of eight terminal receipts. The active bytes remain available if a workspace
write fails. Finishing replaces the active task with a receipt. The compiled
comparison confirmed that both results survived a second conversion and
that each of the two saved PDFs contained its own expected text.
[Terminal receipt qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-conversion-receipt-after-another-save)

At `bf5c4fee`, the store separates errors decoding an individual metadata
row from a failure to finish the database query. The library and both
dashboard forms share the tolerant view. Strict callers can still require
every row. The browser keeps the unreadable count alongside the newest
document response, so a delayed dashboard result cannot replace either.
The status region persists through refreshes and the empty-state label
appears only when the library has no readable or unreadable entries.
[Store projection](../../crates/waypoint_store/src/documents.rs) · [Dashboard and scoped read](../../apps/web_app/src/workspace_read.rs) · [Compiled failure and recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-readable-files-in-a-partial-document-library)

At `4f11fa1a`, the email composer reads PDF names and the unreadable count
through the same tolerant storage projection. The browser passes one
verified context through draft recovery, contact prefill and ordinary
preparation. Late responses retain the current choices and count. The
compiled fixture verified the saved recipient, attachment bytes and exact
archived draft from the normal preparation entry point.
[Composer context](../../apps/web_app/src/email_answer.rs) · [Compiled email evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preparing-an-email-with-a-partial-attachment-library)

At `f6ffa692`, the attachment picker separates available page rows from
selected row ownership. An attachment's existing control record moves to
the selection, so a delayed review response can update the same controls.
The picker restores focus after moving a checkbox or returning it to the
available page. Only the composer uses the selected records to enforce
review acknowledgements and read attachment IDs in library order. The
paired compiled fixture verified both UI widths and the saved MIME body.
[Picker and composer source](../../apps/web_app/web/app.js) · [Compiled paging and selection](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-attachments-in-a-large-pdf-library)

At `a981ca30`, active form review reads the same tolerant library projection
inside its session snapshot. The browser verifies the originating task before
using the count or mounting the document picker. The renderer projects the
same PDF metadata to each field, retaining its exact selected ID while replacing
only the available options. Scoped review requests stay bound to the selected
file. The paired native route and compiled browser checks cover context and
attachment selection separately.
[Form context owner](../../apps/web_app/src/form_review_context.rs) · [Compiled form picker](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-form-review-and-finding-a-saved-pdf)

At `7de7b105`, the selected-document reader checks one ID and validates
the saved filename before loading bytes for format-restricted operations.
The form attachment handler uses the returned name for its managed copy
and archived receipt. The template planning handler uses the same returned
name and bytes for its saved digest. The compiled Linux check exercised
the five advisory admission routes before the platform stop. The selected
template test also checked the exact bytes and digest with an unrelated
unreadable row. [Shared source reader](../../apps/web_app/src/document_read_routes.rs) · [Dispatch and attachment receipt](../../apps/web_app/src/main.rs) · [Large library evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-selected-files-in-job-specific-document-tools)

At `502da8b0`, both template selectors share the library-ordered PDF and
DOCX projection. They keep the current selection, including an unavailable
ID, as the same option identities and filenames survive a refresh. Changed
lists are prepared in a fragment and installed together. The compiled
comparison verified both the scoped library read and the dashboard read,
then removed and restored an active template while a profile edit stayed
open. [Template refresh regression](../../apps/web_app/tests/state-refresh-order-ui.test.js) · [Compiled selector evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-profile-template-choices-across-refreshes)

### Reviewed export publication checkpoint

At `d1910c48`, export collection reads the saved draft context and adds the
converted PDF under one writer reservation. The template captured by that
read supplies the application record. Writer contention leaves the converted
result available on the same task, and a confirmed context mismatch is a
terminal refusal. The paired app comparison matched 24 route responses.

The source map covers 281,680 physical lines and 12,994 function and
callback nodes across 925 first-party files. The inventory retains 244
server addresses, 219 browser method and path pairs and 304 explicit calls.
[Saved preview inputs](../../apps/web_app/src/draft_review.rs) · [Export collection evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#saving-a-reviewed-export-with-its-current-context)

### Form inspection and field projection

At `7d3da01c`, the DevTools inspector delegates schema projection once it
has resolved each field's identity, section, label and choices. The projection
owns native constraints and editing modes, and appends the same review notices
for oversized values. A paired Chromium comparison used 11 existing fictional
pages plus a multilingual form with both kinds of editing host. It matched all
71 fields and 10 review messages. One fixture had different browser-generated
group IDs between launches. The comparison normalized those IDs per page,
preserving group membership, section order and every selector. The normalized
receipt SHA-256 was
`9cd71c006ff7ea56b273e25c4cfe4272968cb6c934605f72f5bc2ef9167dff5c`.
All 142 native Chromium cases passed in each build. The comparison excluded
the four opt-in cases outside the standard fixture selection.
[Field projection](../../crates/waypoint_browser/src/document_field.rs) · [Native input attributes](https://html.spec.whatwg.org/multipage/input.html#attr-input-maxlength)

At `c0476b38`, six HTTP routes moved behind one form lifecycle owner. The
compiled comparison matched 19 responses for ordinary and queued admission,
missing source route, archived queue entry, cancellation with a missing task,
session recovery, review context, close and a wrong HTTP method. Both owned
listeners closed and no model started. The isolated owner fixtures exercised
manual and queued preflight, exact pending recovery, cancellation and shutdown.
Linux passed 1,556 workspace tests. The paired HTTP receipt SHA-256 was
`74bc17636bdb2bdc67a2cc2c3348d8bf47e4c7bb379dce9af21568dd19a30029`.
[Form lifecycle HTTP owner](../../apps/web_app/src/form_inspection_routes.rs) · [Isolated owner tests](../../apps/web_app/src/fit_control_tests.rs)

The structural map for `c0476b38` covers 275,880 physical lines in 908
first-party files and 12,655 function and callback spans. It attributes
5,668 lines to the remaining dispatcher and 1,847 to `read_form_document`.
The scope includes comments and embedded host-language expressions. The
structural SHA-256 was
`b9cae27dbbea16f445720dbe96cbb2a2f29ac066bec72ca7e94e292c03cde438`.
The method pass retained 241 server addresses and 218 browser method/path
pairs. It matched 303 literal calls, with one computed form-snapshot call
and 29 indirect sites. Its SHA-256 was
`8a61fb56a4a8cc30a314fd138ee910d4ccc922b24df256b72c63110898e8e4f2`.

The structural map for bundled PDF reuse at `49c81698` covers 276,008
lines and 12,661 spans across the same 908 first-party files. Its SHA-256 was
`aa936f978919e7c02ae01bcef08483ebc898f42a31e3ad38355b72df77747260`.
The method pass retained the same route and call counts. Its SHA-256 was
`cc405dc4a9579570647492373e642ed425e7f836fc084cdb303fe697ec1c8cc4`.
[Packaged PDF setup evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup)

At `744891fc`, form inspection captures the saved role, typed destination,
profile and reviewed hints in one SQLite read. Completion rechecks the saved
destination in a separate current snapshot. The matched HTTP comparison
retained all 19 responses and both owner-control tests passed. A fictional
publisher posting kept its application URL while a description edit invalidated
the captured revision. The Linux suite passed 1,557 workspace tests.
[Inspection owner](../../apps/web_app/src/form_inspection_routes.rs) · [SQLite snapshot rules](https://www.sqlite.org/lang_transaction.html#read_transactions_versus_write_transactions)

At `09584e8b`, manual inspection uses the same archived and unavailable
listing checks as queued inspection. An open review of a role that is later
archived retains its job reference with the prepared profile and PDF selection
withheld. Restoring the role returns the previous context. The native phone
fixture exercised that transition on the same live browser session.
[Archived inspection qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-new-form-inspections-on-active-roles)

At `a1a482e8`, active form status identifies its exact inspection and the most
recent completed navigation. The browser advances its queue only for the
matching task and role. A newer session also survives an older reply. Both
browser widths reproduced the mismatch and then consumed the matching task
once. The native phone fixture checked the two operation IDs in the active
HTTP response. Linux passed 1,557 workspace tests and all 203 JavaScript
cases.
[Task recovery qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-recovered-review-with-its-inspection-and-navigation)

The structural map at `a1a482e8` covers 276,481 physical lines and 12,673
function and callback spans across 908 first-party files. Its SHA-256 was
`e5cfcb3536de3284594b08bfc4931fd30ad263b7df5b1d4c7cfc80e19a9c8fbd`.
The method pass matched 303 literal browser calls and recorded one computed
form-snapshot call and 29 indirect sites. Its SHA-256 was
`9b3f6f3cc4f03901f7de6c033a5b5cd3befbb29939cf424b1e4aa2d839ca7a28`.

### Form navigation owner

At `13dbdfb6`, opening a reviewed destination and rescanning the current
page share admission, workspace inputs and pending-record management. A
separate status function takes the completed browser from the worker and
returns the next review. Two compiled builds returned identical responses
to 12 loopback calls covering missing task, incorrect method, absent review,
and malformed destination. Both listeners closed. The receipt SHA-256 was
`b54fe0a2394f43012be91ccde3832d9d74d800bba9fbd03d77d50e70ed280e54`.
The native fictional wizard also collected the working navigation task
using the HTTP handler and checked the exact task ID on the next session.
[HTTP owner](../../apps/web_app/src/form_navigation_routes.rs) · [Wizard fixture](../../apps/web_app/src/form_links.rs)

Inspection and navigation share the browser admission and status checks.
The start controller records an acknowledged task ID with its job and
the queued-inspection flag when present. If the acknowledgement lacks an
ID, session recovery can supply the work already owned by the server.
Progress replies keep the browser on the same task. An explicit failure
retires its receipt. Incomplete replies preserve it for retry. A complete
reply supplies the session, origin, fields, suggestions and manual review
entries. The review context then binds the same job, session and task
before display. A queued inspection advances only after that exact review
opens.
[Browser controller](../../apps/web_app/web/app.js) · [Navigation reply evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-form-navigation-task-after-incomplete-replies) · [Inspection reply evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-admitted-form-inspection)

Session recovery applies a response only after the owner supplies a
Boolean active flag and the identifiers for its branch. An active form
review needs its session and job. An active recapture needs the session
holding its place. An incomplete reply keeps the current review binding
and leaves the queue gated with a retry control. An inactive response
that carries pending work must identify its task and job. The inspection
receipt also carries its queue origin. Pending navigation reserves the
same review slot as inspection. If a resumed navigation fails, the
client rechecks the owner before enabling the next queued role.
Startup inspection collection uses the same owner recheck after a
missing or failed task. Until that recheck finishes, the queue stays
busy. A failed owner read offers a retry and keeps the queue disabled.
[Startup inspection replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-the-owner-after-a-failed-startup-inspection)

Preview close, recovered close and visible handoff share the exact
session close request and check its acknowledgement. An interrupted
acknowledgement triggers a fresh session read. A fully idle owner
response can settle the matching inspection and navigation receipts
without advancing the queue. If the original preview no longer has a
live session, the browser preserves its displayed answers for reference.
[Form close replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-what-happened-after-an-incomplete-form-close-reply)

The page capture control and startup recovery share admission and
collection. A capture receipt binds its task to a review session.
A terminal reply must return that session and either the six capture
and check flags or a recorded outcome requiring manual review.
An incomplete reply preserves the receipt, with a status-only retry
available after browser restoration.
[Capture worker](../../apps/web_app/src/form_capture_task.rs) · [Page capture replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-page-capture-after-an-incomplete-reply)

Answer receipts now bind the task to the session and field that requested
it. A complete response needs the matching binding, answer text and
sources before the live review offers it. Confirmed failure retires the
receipt. Incomplete status keeps it for another read, and the startup
collector can display older receipts for reference. The backend still
checks current input evidence before making a result available.
[Answer worker](../../apps/web_app/src/answer_task.rs) · [Answer reply replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preserving-the-exact-answer-draft-through-incomplete-replies)

Live answer admission accepts an optional browser request identity.
The browser stores the derived task and field binding before sending
the start. The owner compares the live or last recently collected
task's purpose, review, field and input digest before reusing its
admission. Status for those browser-assigned identities requires the
exact review and field. Older receipts keep their task-only polling
contract for reference recovery.
[Answer admission replay](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-answer-after-its-start-reply-is-lost)
[Session owner](../../apps/web_app/src/form_inspection_routes.rs) · [Session reply qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-the-session-check-before-opening-the-next-role)

The live ranking control and startup recovery share one receipt collector.
Answer and link-ranking starts share the browser nonce format and derive
IDs in distinct task namespaces. The ranking registry retains the session
and digest of the observed page, form schema and eligible links. It checks
that binding before reusing an admission. A completed result is checked
against a fresh snapshot before live display. Incomplete and unrelated
status replies leave the receipt available for retry. Live suggestions
mark a displayed row only when its destination and label both match.
Startup recovery displays the earlier snapshot as reference text.
[Link ranking worker](../../apps/web_app/src/link_rank.rs) · [Link ranking recovery](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-link-suggestions-for-the-reviewed-page)

Control advice first checks the pending ranking or the ranking that started
an existing focused review. Uncertain admission rechecks that owner once.
The collector keeps its task and session through malformed status and
requires a matching session, an inventory response and valid indices
before rendering actions. Locating and inspecting a control keep using
the exact ranking and index. Recovered advice from another review can be
retired without rendering its controls in the current review.
[Control advice recovery trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-control-advice-without-a-second-ranking)

The focused control collector retains its task, review, rank and index
through incomplete replies. The pending endpoint serves both ranked
controls and form choices. The control workflow checks the producer's
choice flag before adopting its task, then checks the result's binding
and crop fields before rendering. Related form-choice consumers retain
their own task and action bindings.
[Focused control trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-focused-control-check)

Selected-value collection scopes the status read to the review and
selector. The producer checks both and the task kind before status can
update the application record. It retains that binding through worker
completion and teardown. Response projection keeps the selector
internal. If the current crop changes, the owner clears the retained
proof. The browser requires a current observation for the expected
value before it shows confirmation.
[Selected-value trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#verifying-the-selected-value-on-the-exact-field)

Rendered option review shares the scoped browser collector with
selected-value review. Its proof also identifies the exact displayed
option. The backend carries the option identity with the retained
task and verifies it before status collection or scoped selection
approval. The workflow retains the reviewed destination, one-use
evidence and live readback checks.
[Option review trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-rendered-option-review)

The selected option action preserves the earlier user's review,
field and option in its worker and retained result. A scoped status
read matches all three before it takes the completed session from
the worker. The browser keeps its exact receipt while status is
incomplete. A restored tab collects that action before displaying
the next selected-value check.
[Confirmed selection trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-confirmed-choice-selection)

The shared choice-review collector also checks the exact field for
a label review. The action registry retains the operation plus the
field and review. For scrolling it also retains the direction.
The status owner checks this binding before collecting the browser
session returned by the worker.
[Choice opening and scrolling trials](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-opening-and-scrolling)

The structural map includes 276,561 physical lines, 12,677 spans and 909
first-party files. Its SHA-256 was
`6ab094965a591ac2762168ba5538523125666fad2bf0632d33bf6bbf3f95aa31`.
The method pass retained 241 server addresses and 218 browser method/path
pairs. Its SHA-256 was
`cfb3e15701e8cd9edb00f31ee64754d2360433782a91436c24f84620fb674d8b`.

### PDF runtime setup and qualification

The current setup flow chooses a verified managed or bundled interpreter
first. With no valid local copy, or with an explicit repair, the provisioner
verifies a newly staged runtime before creating the active-runtime pointer.
The pointer is a separate publication step. Its failure previously left an
incomplete candidate directory with no active pointer to identify it. The
provisioner now removes its own candidate on that failure and reports a
cleanup failure with the path. The regression checks an unavailable artifact,
an occupied pointer and retry of the same identity. The working packaged
interpreter was independently checked with the native standard-account driver.
Both PowerShell drivers now document every parameter and their JSON receipts.
[Runtime provisioner](../../apps/web_app/src/pdf_runtime.rs) · [Task owner](../../apps/web_app/src/pdf_setup.rs) · [Native PDF setup receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/47163524020/job/144457233532)

The structural map at `e7dc41d5` includes 276,938 physical lines and
12,711 function and callback spans across 910 first-party files. Its SHA-256
was `eaeb47812c84e8fe66fbe4f57bf3b3d6c6a2d7f27db8011f0cbc605a4acdc906`.
PowerShell parsed the two changed scripts and matched their help entries
against all seven arguments. The source ledger still distinguishes
complete file review from syntax and transport checks.

### Desktop tool HTTP and settings owners

The workspace dispatcher now forwards nine desktop setup and preference
operations to the tool setup owner. The same module builds the read-only
tool status payload. Paired compiled app instances matched 34 responses
across task start, pending collection, replay, unknown tasks, wrong methods,
an unavailable persisted LibreOffice path and clearing the override. Both
listeners closed. The normalized response SHA-256 was
`f4f2ec5641d4969dae45f21c028156b84bc41d206a533d7c6c98780bc0111e98`.
The method pass at `504f7e10` retained 241 server addresses and 218 browser
method/path pairs. The known computed form snapshot was the only unmatched
literal expression.
[Desktop tool HTTP owner](../../apps/web_app/src/tool_setup_routes.rs)

The browser now connects both setup forms to the same recovery controller.
Each keeps its own task identity, request inputs and result renderer. The
controller serializes startup recovery and explicit requests, holds a saved
pointer through incomplete replies and releases its control after a definitive
result. At 1,280 and 412 pixels, a held pending response kept the tool setup
button disabled. Both views then collected the exact previously started
task with no additional start. The PDF comparison repeated its interrupted
status and tool diagnostic checks. All six listeners closed, and all 207
JavaScript tests passed. The optimized candidate SHA-256 was
`61b7a23b925ac14edb350c8f82f626425e25897854afc8dbe26a594e9d9a8772`.
[Settings controller](../../apps/web_app/web/runtime-setup.js) · [PDF retry qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup)

### Fit completion coverage from the captured inputs

The fit preparation and collection owners share the candidate, listing and
profile snapshot. Collection now captures reviewed-fact coverage in that
same read. The listing reports its own sampled excerpt and total size,
eliminating a second listing and instruction lookup after the digest check.
Reading or replaying an already saved result requests only the inputs needed
to check freshness. The added assertion confirms that a change beyond the
prompt's instruction limit changes the digest independently of a later
reviewed fact and that the new coverage reflects the new snapshot.

The paired executable comparison preserved 20 responses across eight fit
routes. Both listeners closed and no local model started. Its outcome SHA-256
was `f200fcff13ae12d8fa65e98eb245d80421efdb9b797d4101a1d5d77df4797d47`.
The 96 focused Linux cases passed with two platform-gated cases ignored.
The native sealed replay test extends its assertion to the stored coverage.
[Fit HTTP owner](../../apps/web_app/src/fit_routes.rs) · [Native replay fixture](../../apps/web_app/src/fit_task.rs)

The structural map at `c3b0ed5d` covers 277,286 physical lines across 911
first-party files, including 12,739 function and callback spans. Its SHA-256
was `e22d5fabb4008e8569558efea5bdc777d6ee4ac7268029e3b02dfa69e3c5b90c`.
The method pass recorded 241 server addresses, 218 browser method/path pairs,
303 literal calls and 29 indirect calls. The computed form snapshot call
remains recorded separately. The method receipt SHA-256 was
`e14df005bbe1f2be6d158524ac8306f221fd8ee41f920625004e1e07d1e0f192`.

### Search phrase planning and the selected search binding

The five phrase-planning endpoints share one HTTP owner. The owner captures
the reviewed facts, saved profile, and full active-fact digest in one read.
When collecting a result, it also captures coverage in that transaction.
The stable digest includes omitted facts and the full instructions, while
the worker receives the same bounded prompt and protected identifiers.
Direct search and board search reject a supplied stale plan binding through
that same owner.

The paired executable comparison preserved all 17 responses, including
invalid JSON, an unavailable task, a wrong method, and malformed or stale
bindings on all three search entry points. Both listeners closed. The
receipt SHA-256 was
`878c2b99fb1268a746c90ccd787ec59cfa3654e8d00e68b32d264d6b0e2118e6`.
The model-free Rust replay checked the terminal phrase, current digest,
reviewed-fact coverage and a superseded result. No model or external search
started.
[Search plan routes and input contract](../../apps/web_app/src/search_plan_routes.rs) · [Planner replay fixture](../../apps/web_app/src/search_planner.rs)

The structural map at `fca142ac` covers 277,607 physical lines across 913
first-party files and 12,757 function or callback spans. Its SHA-256 was
`19c50e9ad36787742e1bdb6b8883745b2c2dc3c1fe96cd1e0615a6ca355e6d7b`.
The method pass recorded 242 server addresses, 219 browser method/path pairs,
304 literal call sites and 29 indirect calls. The new read-only PDF pending
route accounts for the extra matched address. Its SHA-256 was
`f6c3cdb9e155cdc5ca7ce882f091074eaba3138358b8258fdde813b13d6333d1`.

The follow-up at `13806925` maps 277,632 physical lines and 12,761
function and callback spans across the same 913 files. Its SHA-256 is
`7b4869ee11351188fb18c6c2cb2d98aaae1d1d3660bdf8907a4e82da6cce7832`.
The method counts stayed stable. Native syntax checks parsed 15 PowerShell
scripts, 103 tracked Python files, three YAML files and 207 standalone
JavaScript files. The two remaining JavaScript inputs parsed as the DevTools
function declarations used by their Rust callers. These checks cover syntax.
[Ranked selection qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#clearing-selections-across-ranked-pages)

At `d7148c83`, the structural inventory maps 277,669 physical lines and
12,762 function or callback spans across 913 first-party files. Its SHA-256
is `5b09592413d5bc749381f066ea9aaf828669a4808fe659426073d2b9cd33588f`.
The method receipt SHA-256 is
`fca5481bfc29ef13f36940495678fb0cddda72234499ae372ca774e2067e9e23`.
Follow-up review of the ranked data contracts checked the score-order and
membership revisions, key verification during publication, the ordinal seek
and the first-page count. The storage and workspace APIs now state those
inputs, return values and error conditions.
[Ranked storage contracts](../../crates/waypoint_store/src/ranked_pages.rs) · [Workspace ranking contracts](../../crates/waypoint_workspace/src/ranking.rs)

### Employer-board discovery and web-search recovery

Five employer-board routes share one owner at `0da32f5b`. It validates a
supplied phrase-plan binding and checks that the requested board matches the
current saved role. Older clients can still identify Lever's European board
by its earlier source label. Collection saves incremental results and
cancellation acknowledges only the addressed task. The two compiled apps
matched all 18 scoped responses with no external fetch. Twelve focused Rust
tests passed. The paired receipt SHA-256 was
`a2c091fc3e8d741d08592991b1deeabc56c4e2c6497c595d528a85415bc71005`.

Eight web-search routes share one owner at `0ff77d62`. The scope check,
provider, page plan and previous task identity enter through one request
path. A retry reads earlier successful pages from the saved checkpoint.
The local selection remains revision-bound. A compiled comparison matched
37 responses, including a single search, a batch restricted to its second
page, repeated status collection and exact terminal replay. Each build
issued two requests to a fixture provider on loopback. Both listeners closed.
The paired receipt SHA-256 was
`b040a931be8bf0bdc52bf83c1dcca0ddf95ec627dd7645696044436aea96502c`.
[Employer-board HTTP owner](../../apps/web_app/src/discovery_routes.rs) · [Web-search HTTP owner](../../apps/web_app/src/web_search_routes.rs) · [Selection contracts](../../apps/web_app/src/candidate_selection.rs)

At `a0515b41`, the visible search page uses one exact-URL index of provider
reports. The index keeps the original report order, date limits and overall
coverage. A paired fixture gave each version the same 50 pages with 5,000
results and 5,000 repeated reports. All 320 compared visible projections
matched. Per page, exact report URL reads fell from 200,000 to 5,000. Median
JavaScript control-path time across seven interleaved trials fell from 19.765
ms to 1.600 ms with fixture rendering. The measurement covers result assembly
and excludes live providers and browser layout. All 208 JavaScript tests passed.
[Web search evidence fixture](../../apps/web_app/tests/web-candidate-page-selection-ui.test.js) · [ECMAScript map access contract](https://tc39.es/ecma262/multipage/keyed-collections.html#sec-map-objects)

At `b2bfd38c`, checkpoint recovery moves the decoded page history into the
receipt. A retry moves the same successful page values out of that receipt
in prior-then-current order. The route still validates the saved task, result
shape and retry storage budget. The Linux workspace suite passed 1,560 cases.
The sealed search checkpoints also have native Windows replay tests.
[Checkpoint and retry contracts](../../apps/web_app/src/web_search_batch.rs)

At `2155cacc`, the structural inventory maps 277,995 physical lines and
12,776 function or callback spans across 916 first-party files. Its SHA-256
is `f59928211c5e8f0c5035033ed40dbfff59aeba56b9155d076d23e60b93976116`.
The method pass records 242 server addresses, 219 browser method/path pairs,
304 literal calls and 29 indirect calls. One computed form-snapshot call is
tracked separately. The method receipt SHA-256 is
`e3f30f9f1d10881e72a053c9b71f7eace1d79eeea2a94425a204aafa17557d2c`.

### Expanded December 3 route ledger

At `b2bfd38c`, the structural inventory maps all 278,350 physical lines and
12,796 function or callback spans in 916 first-party files. The receipt
SHA-256 is `4c0279457e49f540d11406725e2e56998cf413d437db32a7713928b8d45fcdc7`.
The method inventory covers 244 server addresses after adding both startup
routes whose method handlers use named constants. It retains 219 browser
method and path pairs and 304 explicit browser call sites. The receipt
SHA-256 is `f5689377ca74d659b275d373aaf71482d4bf2af47db376dbbe3619a91adb22fc`.

Review followed all 29 indirect browser calls through their final request
function and matched the declared server methods. The computed replacement
preview request resolves to the three POST handlers for selection, text and
choice snapshots. The reopening screen uses GET for status and POST for
retry. The indirect receipt SHA-256 is
`ed70d583c1a072f00c4a5bd8be39c53df10bf573390cbeeae30bb92d7f14b27d`.
The route ledger verifies request ownership and methods. The separate
semantic source review remains open.
[Workspace startup owner](../../apps/web_app/src/workspace_start.rs) · [Browser startup](../../apps/web_app/web/workspace-opening.js) · [Form snapshot requests](../../apps/web_app/web/app.js)

The follow-up at `48cd4199` covered 278,681 physical lines and 12,797
function or callback spans across the same 916 first-party files. The
structural SHA-256 was
`471b0429f7b405b2bd80bcd3131d9638f5892ef01f61c2596a785a387b18357c`.
The 244 server addresses, 304 explicit calls, 29 indirect calls and three
computed targets all reconciled. The method and indirect receipt SHA-256
values were `deefe9e4e50f7c31e2ad91d2496e6d691d9d6039d80cc595e2e619c1f5c5930c`
and `88ad87bfb482a95e5102a97492c931ed609d16baa6718e3bb23a48c07576dc2f`.

At `3c1f5970`, the same 916 files contain 278,747 physical lines and 12,798
function or callback spans. The structural receipt SHA-256 is
`ac12250f426e92237255df99126d26f07c26899e29a53fcec0e2599d3c9da15d`.
All 244 server addresses, 304 explicit call sites, 29 indirect sites and
three computed targets reconcile to the same methods. The method receipt
is `070d2711a529d1d855c742610b10d224cd7df295730369a0d5b97613a54a5918`
and the indirect review receipt is
`cb0513510c2039a9b47829a0cba368744d3845ffa733e6fce810f2c142798aee`.

The follow-up at `cf0234a9` maps 278,914 lines and 12,801 function or callback
spans across the same 916 files. The structural receipt is
`2d5f3a6f373401885e7702174ddf14edec50ebcfa6508664901d0feb78fdc4e6`.
The route totals and verified methods remain the same. The method receipt is
`45393be603c8ee2fcec08cc8063ea9015e52d61d8c7297a93e4e7e9a964147f4`
and the indirect review receipt is
`026c63f1a038bef5b364ba2e04b317e2e68ebe046243f5d2655ec043ea018213`.

At `8f9b7210`, the inventory maps 278,964 physical lines and 12,802 function
or callback spans across 916 files. The structural receipt is
`bc12d146d04d107c1f36d1cf4f1f85fbab35f8df8550d4a078cadcf5931f696c`.
The 244 server addresses, 304 explicit browser calls, 29 indirect calls
and three computed targets still agree. The method and indirect receipt SHA-256 values
are `651f96cf89031cfeda357eef0089ab342688aa506f1dfd00392b64aeae76203f`
and `d8123ca167940412521c9dd60879980951ec57b8f0395476f9554951d0aa90fc`.

### Dispatcher admission and reply contracts

The December 3 manual pass traced the entry and exit of `serve_request`, the
workspace loop, deferred archive and email preparation admission, and live
answer collection at `48cd4199`.

| Boundary | Inputs and outputs | State the caller must account for |
| --- | --- | --- |
| Workspace loop | Takes the opened workspace, bound transport and shared stop flag. Receives a request and connection ID, then sends a complete response on that connection or queues it with an owner. | On Windows the report, archived-file, ranked-page and email workers get first admission. Deferred settings probes share a separate path. A disconnected waiter cannot receive a later result. Shutdown signals the file workers before waiting for them. |
| Synchronous dispatcher | Takes a framed request and mutable access to the workspace, active session and response writer. Writes a handled reply or returns `RequestError` for the caller to render. | The local document upload consumes raw bytes before JSON decoding. Asset and ready-state GETs are handled before the POST gateway. The workspace loop uses a fresh buffer after a handler error. |
| Route-family reply | Takes a decoded POST body, route path, writer and the state that family owns. The optional result distinguishes fallthrough from an accepted or rejected route. | A handled error returns to the workspace responder. Changing a family requires checking that the next owner still receives an unrelated path and that its original response body and status survive. |
| Deferred archive and email work | Takes a connection ID and framed request. A true admission result consumes the route, either by replying immediately or by recording work for a live connection. | A local input error has a complete reply. Busy or unconfirmed worker exit is separately reported. File replies and email preparation need coverage through the Windows loop as well as direct handler fixtures. |
| Live answer collection | Takes a task ID and checks the current browser page, selected field and captured evidence digest before returning a usable result. | A changed form or candidate fact invalidates the draft. A completed text draft can occupy one of 20 provenance slots. Checkbox advice does not occupy a slot. |

Preserve these boundaries when extracting the adjacent live answer,
replacement snapshot and fill handlers. First record the request and response
shape and the exact retry state. Exercise a valid request, a changed page or
candidate fact, and a repeat after the task completes. Run the Windows worker
fixture if the path crosses deferred archive, attachment or sealed storage.
[Dispatcher and loop](../../apps/web_app/src/main.rs) · [Error responses](../../apps/web_app/src/request_error.rs) · [Deferred archive admission](../../apps/web_app/src/archive_read.rs) · [Deferred email admission](../../apps/web_app/src/email_prepare_worker.rs) · [Form route contract](../../apps/web_app/src/form_navigation_routes.rs)

### December 4 ranked and listing inspection update

At `e1d75d58`, the structural ledger maps 280,034 physical lines and 12,898
function or callback spans across 918 first-party code, test and configuration
files. The parser reported 12 diagnostics in five files, four PowerShell
files and one CSS file. Manual semantic review remains open in the rest of
the dispatcher, browser extraction and release paths.

The method ledger found 244 server addresses and 304 explicit browser calls.
The 28 indirect entries resolved to 30 concrete method checks. The assessment
reader sends the fixed candidate view to `/api/jobs/ranked-page`. The listing
queue selects one of two exact route families and calls its start or status
operation. The computed review controls resolve to three form-snapshot paths
and five experience-edit paths. All eight map to registered POST handlers.

| Receipt | SHA-256 |
| --- | --- |
| Structural ledger | `36b47dbb5fc965a373b29e7fa47f252dab6af1c6a53cee4a2cf8794698650c1a` |
| Method ledger | `efd45bd462c061d995f659591b135607ca22c34a3ea409122d8a129b064f05e2` |
| Reviewed indirect calls | `20377d4178adc4e03e0c2c749c7782e09cca155878c5671cedf3943cb5387073` |

The review also followed the accepted listing receipt through the saved-ID
open action. A ranked read can display that exact role after the dashboard
reaches its limit. A review-only outcome carries its own explanation and
does not enter the saved-role action path.
[Browser controller](../../apps/web_app/web/app.js) · [Ranked candidate endpoint](../../apps/web_app/src/workspace_read/ranked_pages.rs) · [Compiled receipt evidence](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retaining-a-single-listing-inspection-result)

### Listing inspection HTTP owner

At `0ae86048`, the main dispatcher delegates five listing-inspection paths
to one owner. The workspace stores the saved job, evidence capture and manual
review notes. The task owner retains terminal results for another status read.

| Request | Inputs | Result and state |
| --- | --- | --- |
| Start | Listing URL, optional search attribution and whether a form session is active | Returns an inspection ID after browser admission. A busy browser or rejected input leaves the workspace untouched. |
| Pending and status | Pending takes an empty request. Status takes the exact task ID. | Reports the current task, a running result or a terminal receipt. A review-only outcome leaves a manual review message. An accepted save can retain source material and repeat the terminal receipt. |
| Discard | Exact finished task ID | Records the discard. An active or unknown task returns an error. |
| Apply description | Exact inspection ID, reviewed acknowledgement and selected source text | Revalidates the saved listing and previous description before writing. A stale receipt or an application that has entered submission leaves the earlier description available. |

The two optimized executables matched all 21 HTTP responses, including
status, content type and response bytes. The cases used an empty fictional
workspace, rejected inputs, wrong-method requests and adjacent route owners.
Both app listeners closed. The 57 focused candidate tests exercised retained
receipts, save retry, review-only results and reviewed replacement.
The Linux workspace passed 1,562 Rust tests, and all 358 compiled layout
and zoom cases passed.
The response ledger SHA-256 was
`a50b9729534450602523f99810e09081a00985a97d79d1027eec449852ffe039`.

The replayed source map covers 280,084 first-party lines, 919 files and
12,904 function or callback spans. The method inventory still covers 244
registered server addresses and 304 explicit browser calls. Its SHA-256 is
`f2493127442cde900df268ce7cf2f9dd0b85f6375900fc1a59078c40751a560e`.
The structural ledger SHA-256 is
`9bdcdac9f2396143d19e264c2c2022ba4e2c3271b795c393b19673eb42598d8f`.
[HTTP owner](../../apps/web_app/src/listing_inspection_routes.rs) · [Task and replay tests](../../apps/web_app/src/candidate_task.rs)

### Application destination check HTTP owner

At `dafb6669`, one owner handles the four application-check requests. Start
takes the saved job ID and the requested route type. One workspace snapshot
captures the listing, description and destination before the browser task
starts. Pending returns the exact task and job IDs. Status verifies the
checked destination against the current listing before returning evidence.
A changed listing produces a stale receipt with the appropriate review
status. The contact freshness request takes the job ID, checked URL, route
type and listing revision and returns whether that binding is current.

The two optimized executables matched all 21 HTTP responses across pending
reads, malformed or unknown tasks, stale contact references, a saved role
with a missing source application link and adjacent routes. The 22 focused
tests include replay after a saved listing or its destination changes. Both
app listeners closed. The HTTP comparison started no browser checks. The
response ledger SHA-256 is
`b36d27571851b99b6113eab8f252c8c04b08843388469a3d75e75d3ae447c0f9`.

The structural ledger now covers 280,139 first-party physical lines, 920
files and 12,909 function or callback spans. The method inventory covers
244 registered server addresses and 304 explicit browser calls. The ledger
SHA-256 values are
`19a96b8bef5eeda53b8c382a235fffe4ad6b4a9b4f9fb78c514c02e48b7f8b32` and
`9a2d1a1458d39c716817864aabe673fcf97fd975610248df317e9ef6cc502fba`.
[Application check owner](../../apps/web_app/src/application_check_routes.rs) · [Task and replay](../../apps/web_app/src/application_check.rs) · [Saved listing binding](../../apps/web_app/src/saved_listing_binding.rs)

### Candidate profile and qualification write owner

At `ef16ff3a`, one owner handles profile and qualification edits. The
workspace reader owns scoped profile and qualification reads.

| Request | Inputs | Result and state |
| --- | --- | --- |
| Add qualification | Attested text | Returns the claim ID and invalidates candidate-dependent page captures. |
| Correct qualification | Claim ID, original text and corrected text | Checks the original value and supersedes the active claim. Returns the new claim and the affected preparation records, then invalidates related capture and session state. |
| Save profile | Profile fields and the expected revision | Validates the campaign, automatic assessment setting and exact template IDs. Checks the revision before saving. A legacy editor can omit career history to retain it. An explicit empty value clears it. |

The optimized executables matched all 24 HTTP responses, including response
types, status codes and bytes. The fixture exercised stale profile edits,
legacy history preservation, an explicit clear and replacement of an attested
qualification by exact ID. Both listeners closed. The response receipt
SHA-256 is `a5aa187796b080fc832b73b3687640def172f0739c8e1e49c9fc54c6d4569f2d`.

At this revision the structural ledger maps 280,195 first-party physical
lines, 921 code, configuration and test files, and 12,913 function or
callback spans. The method inventory covers 244 registered server addresses
and 304 explicit browser calls. The structural and method ledger SHA-256
values are `c1080c6a2bcb232178c25849742a458da6e80f38a7405148fc93a9cfb81cecaa`
and `0611d293828e9cf911f59fbdfd78f181e3c3ae9697c1abf4ef2792ebc576cee7`.

The optimized executable reopened a schema 69 SQLite backup at schema 70.
The workspace retained 13 files totaling 35,836,284 bytes, the profile,
five PDFs, nine verified application-packet members and the original
14,346,385-byte unsent draft. The tracker export had identical decoded
bytes before and after restore. Both app listeners closed.

The same executable passed ranked qualification with 120,000 jobs and
48,000 automatic assessment candidates. It reopened the published order,
refused expired cursors and exported the complete tracker with 24,001
archived roles. An independent control completed during the cold ranked read
in that run. The Linux workspace passed 1,562 Rust tests, all 218 JavaScript
tests, 175 Python tests and 358 compiled layout and zoom cases.
[Write owner](../../apps/web_app/src/candidate_profile_routes.rs) · [Scoped reads](../../apps/web_app/src/workspace_read.rs) · [Upgrade qualifier](../../tools/qualify_workspace_backup.py)

### Form preview, fill and readback

The manual pass read the production form preview from its inputs through
warning refresh. Live inspection, exact-label fallback and recorded rehearsal
consume the original schema. The UI gets a copy with disambiguated labels and
review flags. Proposed mappings and current field values are checked separately.
The archived source question retains the site's wording and the review label
used to distinguish repetitions.

Before applying reviewed values, the fill path checks the current role,
destination, page structure, replacement snapshots and field constraints. It
records the consumed approval before applying any field. Existing matching
values count only after readback. A partial error retains the attempted fields
and their known verification state. A final read rechecks all accepted values
and the page structure. For later navigation or focus, the verification pass
accepts the distinct, completed selector list and checks its selected member
first. It reports observed failures separately from unchecked fields. The
128-field and eight-second budgets are checked between browser reads.

At `05901ee1`, the UI projection, fill coverage and warning refresh reuse the
normalized label groups in each operation. The schema and archived question
wording keep their original spelling. An indexed group retains selector order
and the first matching ordinal for a repeated selector. The optimized paired
probe checked both output lists for empty, single-field, 20-, 100- and 200-field
forms. It included case and whitespace variants and deliberately repeated
selectors. Seven interleaved trials each ran 14 projections. At 200 fields,
the mixed-label medians were 343.280 and 2.870 ms. With all labels repeating,
the medians were 226.828 and 2.679 ms. This measures label projection in
isolation. Thirty-two focused tests and four real Chromium fixtures passed,
including duplicate labels, case variants, wizard rescan and phone-country
recovery. The live tests prepared forms locally and performed no submission.
[Form preview and fill](../../apps/web_app/src/form_preview.rs) · [Application navigation](../../apps/web_app/src/form_links.rs) · [Review response](../../apps/web_app/src/form_review_context.rs)

### Section label reference order

The browser reads the root document and keeps a separate, bounded pass for
embedded documents. A rendered control needs a stable selector before
projection. The review followed direct accessible names, the checked control
list and the group label references used to project section paths. Error
message references have a separate budget and a different output.

The group label budget previously depended on map iteration order. With
192 label references, the baseline fixture omitted two groups in the middle
of the form. At `8f9b7210`, the 160-reference budget still prioritizes direct
field labels. Remaining group references follow the visible control order.
Each `aria-labelledby` string preserves the sequence of its own references.
The same loopback Chromium fixture verified the first ten groups, retained a
review wall for the last two, and held the same schema hash through three
rescans. It performed no submission. The Windows browser job passed all
145 cases, including the exact section fixture, the radio fixture and
normal removal of the owned profile. A later extraction refactor should
preserve frame identity and label provenance as well as the ordered fields
and explicit limits returned by this boundary.
[Document inspection](../../crates/waypoint_browser/src/lib.rs) · [Native Chromium fixture](../../crates/waypoint_browser/tests/cdp_live.rs) · [W3C accessible name computation](https://www.w3.org/TR/accname-1.2/#computation-steps) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47200754423/job/144591395784)

### Shared candidate and document evidence

At `48b7174a`, selection and direct inspection use the same candidate URL
and provider context projection. The compiled Chromium comparison checked
the exact intercepted inspection body, selection persistence and focus
at 1,280 and 412 pixels. The control still treats provider metadata as
advisory. [Projection and controls](../../apps/web_app/web/app.js) · [Inspection regression](../../apps/web_app/tests/web-candidate-inspection-status-ui.test.js)

At `3a543a05`, visual-review startup reads the role, listing description,
profile, reviewed qualifications and their full digest together. The prompt
and saved binding use that same capture. The fixture matches the existing
versioned binding, including omitted listing text, and confirms that a
fact correction makes a saved review stale. Fifty-one focused tests passed.

At `48cd4199`, live answers and saved-question drafts capture the role,
destination and candidate evidence in their respective workspace snapshots.
Saved-question requests still reopen archived records. Starting an answer
draft rechecks archive membership before entering the model runtime. Seven
saved-question tests passed. The app test's local Chromium wizard
verified that a reviewed fact correction changed the exact live answer
binding while preserving the selected question. [Live answer and visual context](../../apps/web_app/src/main.rs) · [Saved-question context](../../apps/web_app/src/source_answer.rs) · [Wizard regression](../../apps/web_app/src/form_links.rs)

### Public check admission and advisory repair · 4 December 2026

The public check review traced browser request construction, HTTP refusal
decoding, revision validation, retained task admission, polling, and the
workspace write. Jobicy replays the original job and address within the
current batch. Greenhouse also rechecks the title, employer and content
digest of one posting. Both record provider evidence in the workspace so
the originating tab can close. The Chromium comparison exercised both
controllers and the Rust fixtures independently counted provider callbacks.
[Jobicy recovery](../g1/JOBICY_AVAILABILITY_2026-12-02.md#recovering-an-interrupted-local-response) · [Greenhouse recovery](../g1/BOARD_SALARY_2026-12-02.md#recovering-a-selected-posting-check--4-december-2026)

The advisory answer review followed fact selection, exact citation lookup,
the initial answer, style revision and its two independent evidence checks.
It traced the numeric guard and the fallback for a length-limited answer.
The repair request retains the unresolved excerpts and checked numeric
flag. The output follows the same validation path as the original revision.
The matched fixture failed at the earlier repair limit and passed with the
smaller request. Latest automatic coverage spans 927 first-party files and
13,154 function or callback nodes. This targeted reading covers the changed
owners and their callers. Additional manual review of the dispatcher and
browser extraction remains open. [Answer task](../../apps/web_app/src/answer_task.rs) · [Matched repair fixture](../g1/TOKEN_EFFICIENCY_2026-12-01.md#keeping-unresolved-evidence-in-advisory-answer-repair)

### Saved listing evidence HTTP owner

At `8295c586`, a dedicated owner handles the eight saved listing evidence,
contact advice, Jobicy availability and Greenhouse pay routes. The main
dispatcher still handles request admission, decodes the JSON body and
formats errors. The delegated owner binds the route inputs and writes the
successful response. Existing tasks own provider lookup, replay and storage.

The paired compiled comparison matched all 27 HTTP statuses and response
bodies. The cases covered the current and stale listing revision, empty
and invalid inputs, missing tasks, wrong methods and an unrelated route.
Three local listeners closed. The full Linux Rust suite passed 1,576 tests.
The route ledger still records 245 server addresses and 305 explicit
browser calls. The dispatcher spans 4,112 lines in the tracked grammar.
The response ledger SHA-256 was
`717d4f25321878c78daf144e9765158d74180c7f3187308790d6a233b5bcba3b`.
[HTTP owner](../../apps/web_app/src/listing_evidence_routes.rs) · [Saved evidence](../../apps/web_app/src/saved_listing_evidence.rs)

### Reviewed PDF export request identity

At `3d0759f5`, the draft editor retries a lost start response with the same
request ID and reviewed text. The admission owner binds the ID to the saved
role, template kind, exact reviewed text, context digest and optional draft
ID. It recovers the active task or latest collected result for that exact
request within the live app process. Collection still rechecks the context
with the workspace writer and preserves the conversion for a retry if the
database is occupied. Explicit refusals stay in the originating draft
editor. The application history provides saved evidence after a restart.

At 1,280 and 412 pixels, the earlier compiled UI displayed the result for
the other role after its own start was refused. The revised app issued one
request on an explicit refusal and made zero status reads for another role.
It sent two identical starts after a lost response and polled the bound
result once. Zero external browser requests were observed, and eight app
listeners closed across both builds, including fixture setup. The separate
24-response loopback comparison matched legacy statuses and bodies. Two
more listeners closed. The real LibreOffice and PDF fixture replayed the
same export admission before and after collection, retained the exact
reviewed text and original template, and refused publication after a
template change. The workspace passed 1,577 Rust tests and 227 JavaScript
cases. The optimized Linux app passed 358 layout and zoom checks, including
three keyboard dividers.

The structural map includes 285,349 physical lines and 13,215 functions
and callbacks across 928 first-party files. The route ledger remains 245
server addresses and 305 explicit browser calls. Browser recovery,
admission, writer retry and proof of original template bytes were traced
through these owners. Next, inject a response loss across an app restart and
use the saved document record to qualify recovery after the in-process
receipt expires.
[Reviewed export routes](../../apps/web_app/src/letter_export_routes.rs) · [Export owner and fixture](../../apps/web_app/src/letter_export.rs) · [Browser controller fixture](../../apps/web_app/tests/letter-export-recovery-ui.test.js) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

At `39809152`, startup PDF recovery writes to its own status area under
Applications. It prefers the browser session's exact receipt, and a
completed result clears only that receipt. The result renderer leaves the
workspace navigation and any open draft alone.

The paired compiled browser held a prior PDF result until the current
CV editor appeared. The earlier build removed that editor at both widths
and moved the narrow view from Documents back to Applications. The revised
app kept the same editable text at 1,280 and 412 pixels and preserved the
selected Documents view on the narrow screen. Each view polled the prior
task once and started no export. Six app listeners closed across both
builds, including setup. No external browser requests were observed.
The compiled app passed 358 layout and zoom checks. This covers browser
navigation and editor behavior. Screen-reader announcement needs its own
installed-app fixture.
[Startup and receipt tests](../../apps/web_app/tests/letter-export-recovery-ui.test.js) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html)

### Recovering the requested single draft

At `279a8593`, a single CV or cover-letter start allocates its local request
ID before admission and sends the selected qualification IDs with it. An
interrupted reply leads to a status read for that same task and job. An
explicit refusal clears its pending receipt. During startup, a receipt
already held by the tab takes precedence. An active-task discovery arriving
after a newer request begins leaves that request's receipt in place.

The paired compiled Chromium run exercised a known receipt, a busy refusal
and a lost admission reply at both 1,280 and 412 pixels. The previous app
showed the other role's draft in all six views. The revised app reopened
the intended draft in both recovery scenarios and made zero draft status
reads after an explicit refusal. The lost reply caused one start and one
status read per width. The fixture did not start a model or make an external
browser request. All 14 fixture listeners closed, including setup. The
individual and batch controllers now share the existing request ID format,
and the batch tests still pass. The compiled app passed 358 layout and zoom
checks and all 227 JavaScript cases.

The source review traced the entire draft admission owner, the captured
workspace context, the request ID parser, persisted draft lookup, and the
single and batch browser callers. A later test should delay the admitted
response across a full process restart and reopen the same saved draft by
its job and receipt.
[Draft admission owner](../../apps/web_app/src/draft_start.rs) · [Single draft controller tests](../../apps/web_app/tests/draft-recovery-ui.test.js) · [Batch tests](../../apps/web_app/tests/batch-draft-ui.test.js)

### Retrying storage for a generated draft

At `3ace6524`, a completed draft remains eligible for background storage
after the browser collects it. SQLite contention can prevent the first
write. The retained result keeps its original task ID, job, type and
generated content. A confirmed save clears its retry eligibility. The
recent-result cache still holds one terminal draft, expires after ten
minutes, and is cleared by a new admission.

The focused CPU regression reproduced the missing retry after collection.
The revised owner offered the same result for retry, then withdrew it after
the save acknowledgment. It also dropped the expired result. The full Linux
workspace passed 1,580 Rust cases. The native Windows fixture reserves a
competing encrypted writer, collects the draft with `saved: false`, releases
the writer, and checks one save and exact recovery after reopening the
workspace. The fixture passed on exact `3ace6524` in the five-job Windows
push run.
[Task state](../../apps/web_app/src/draft_task.rs) · [Status and persistence](../../apps/web_app/src/draft_review.rs) · [SQLite writer contention](https://www.sqlite.org/rescode.html#busy)
[Encrypted-writer qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47315106946/job/144980012473)

At `5f8d89bf`, the current or historical draft review offers a keyboard-
operable retry when the status explicitly reports `saved: false`. The
control checks the same task and job, checks the kind when supplied, and
waits for `saved: true` before reporting success. It updates the review
notice in place so the edited text stays intact. A transient failure leaves
the control available for another attempt. The original task still follows
the owner's existing retention window.

Paired Chromium checks at 1,280 and 412 pixels used the compiled app and a
fictional completion. Both candidate views preserved the changed editor
text and moved keyboard focus to the success notice. Each made two reads
of the same task status and zero generation starts. Both builds closed all
six workspace listeners across their seed and browser sessions. The full
candidate JavaScript suite passed 227 cases, including a retry response
from another job, and the Linux workspace passed 1,580 Rust cases.
[Draft review controller](../../apps/web_app/web/app.js) · [Draft recovery tests](../../apps/web_app/tests/draft-recovery-ui.test.js)

At `c00ccd41`, the browser retains the unsaved draft's task and job IDs in
the tab after collecting the result. This receipt is separate from the
receipt for an in-progress request. The in-progress request takes priority.
Otherwise, startup tries the retained unsaved task before asking the app
for global pending work. A confirmed save or missing-task reply removes
only the matching receipt. The retained text still comes from the app's
generated result. Edits made in the browser still live in its current
editor until a reviewed document is exported.

At 1,280 and 412 pixels, the baseline opened an unrelated role after reload
in all four paired scenarios. The candidate restored the original role in
each. A background save and an explicit retry each cleared the correct
receipt. The explicit retry preserved the editor changes made after reload.
The compiled app made no generation starts or external browser requests.
Both builds closed all ten workspace listeners. The candidate passed all
227 JavaScript cases and 358 layout and zoom checks.
[Draft recovery checks](../../apps/web_app/tests/draft-recovery-ui.test.js) · [Tab session storage](https://developer.mozilla.org/en-US/docs/Web/API/Window/sessionStorage)

At `debd95f0`, the task owner's typed status carries the save confirmation
with the exact result. Collecting an already saved task preserves that
confirmation. Replaying a confirmed task avoids serializing the same draft
and reading and unsealing it again just to repeat the save. The review still
checks the current job context. A cold read continues to validate the stored
scope, and an unconfirmed task still attempts a save. The focused set passed
47 cases with one opt-in case ignored, and the Linux workspace passed all
1,580 cases.
[Task collection](../../apps/web_app/src/draft_task.rs) · [Status and persistence](../../apps/web_app/src/draft_review.rs) · [Sealed draft storage](../../crates/waypoint_store/src/generated_drafts.rs)

At `00f15b94`, independent draft-context reads used by email, form attachments
and saved-document checks obtain the saved job, description, qualifications,
profile and template in one SQLite snapshot. Callers that already own a
transaction continue to pass their captured job to the same context reader.
The digest inputs, serialization and candidate revision are unchanged. The
Linux workspace passed 1,580 Rust cases and the compiled app passed 358
layout and zoom checks.
[Context read](../../apps/web_app/src/draft_review.rs) · [Document evidence caller](../../apps/web_app/src/document_job_check.rs) · [SQLite isolation](https://www.sqlite.org/isolation.html)

### Draft endpoint ownership

At `b37b8263`, the five draft POST routes moved from the main dispatcher to
one HTTP boundary. Admission remains in `draft_start`, task state remains in
`draft_task`, and persisted reads and context checks remain in `draft_review`.
The new owner selects the route, passes the decoded inputs and writes the
result. The main dispatcher still checks the HTTP method and parses the JSON.

A paired comparison of the compiled apps matched the HTTP status and exact
response bytes on 29 requests. It included all five routes, wrong methods,
malformed JSON, missing tasks, unavailable drafts, invalid scope and empty
saved history. Both listeners closed and the fixture started zero models.
The source inventory still lists 245 server addresses and 302 explicit
browser calls. All 1,580 Linux workspace tests and 358 compiled layout checks
passed.
[Draft HTTP owner](../../apps/web_app/src/draft_routes.rs) · [Architecture](CURRENT_ARCHITECTURE_2026-11-21.md#december-4-generated-document-lifecycle)

### Recovering a redraft from a reviewed template

At `4c36ca41`, redrafts using a style passage, reviewed transcription, a
different scan page, or a retained reviewed page call the same admission
owner as a new CV or cover letter. The owner generates and retains the task
ID before sending the request. The browser uses that ID and job for status
after a transport failure. An explicit refusal returns control to the same
editor. The shared path forwards the source draft, reviewed qualification
priorities and action-specific template fields. Reviewed transcription
continues to preserve the exact text through the 12,000-byte limit.

Paired compiled Chromium runs used 1,280- and 412-pixel viewports. The
candidate recovered all eight deliberately interrupted redrafts. The baseline
recovered zero. Each candidate redraft sent one start and read one exact
status after that start. Two explicit refusals retained the editor and made
no subsequent status read. Both builds closed all 22 workspace listeners.
The checks used fictional template and task results, with no external browser
requests or model starts. All 227 JavaScript and 358 compiled layout checks
passed. The route inventory shows four fewer copies of the draft start call.
[Draft start owner](../../apps/web_app/src/draft_start.rs) · [Browser controller](../../apps/web_app/web/app.js) · [Fetch response handling](https://developer.mozilla.org/en-US/docs/Web/API/Fetch_API/Using_Fetch#checking_response_status)

### Numeric evidence parsing allocations

At `8209f335`, the literal evidence checker emits the first normalized word
and an optional hyphenated duration unit directly into the shared word list.
Each input word previously allocated its own intermediate vector. Existing
unit identities, order, repeated values and English compound numbers retain
the same outputs. The controlled comparison matched all 6,196 detections
across 1,200 varied fictional excerpts.

Nine alternating CPU trials ran 36,000 parses per implementation in each
trial. Allocations and reallocations fell from 1,949,640 to 1,293,960 per
trial. The median with allocation counting enabled fell from 103.183 to
87.760 ms. The workspace passed 1,580 Rust cases and the compiled browser
passed 358 layout and zoom checks.
[Numeric evidence parser](../../apps/web_app/src/draft_task.rs) · [Structured review context](CURRENT_ARCHITECTURE_2026-11-21.md#december-4-generated-document-lifecycle)

### Reusing parsed attributes in the document walk

At `8417db0a`, the ordinary document walk uses one parsed attribute map for
visibility, editability and inherited control context. Leaves skip the
descendant-only checks. The callback sees the same node order, hidden flags
and control ancestry.

A synthetic tree had 25,251 nodes. Both optimized programs visited the
same 24,951 nodes after the fixture's pruning rules and agreed on every
flag. In nine alternating trials of five walks, allocations and
reallocations fell from 3,750,965 to 1,498,325 per trial. The median with
allocation counting enabled fell from 153.736 to 67.740 ms. Four paired
native Chromium reports matched all 35 fields and four review messages.
Chromium admitted the same four controls in the disabled-fieldset fixture,
including the permitted first-legend descendants. The full local browser
selection passed 143 cases, with four cases filtered out. Warnings-denied
Clippy passed for the browser crate.
[Document walk](../../crates/waypoint_browser/src/lib.rs) · [HTML fieldset behavior](https://html.spec.whatwg.org/multipage/form-elements.html#attr-fieldset-disabled)

### Keeping labels with their native form controls

At `307c90b4`, the native label check confirms the browser's associated
control before using rendered caption text or an inferred required marker.
The structural pass treats an explicit `for` as an explicit association.
A nearby marker can still be advisory when one field matches an unbound
caption. A caption owned by another control stays with that control.

A fictional Chromium comparison used an external target, two controls
inside one label, a button, an empty `for`, and hidden inputs. Independent
reads of `label.control` and each control's `labels` list identified five
incorrect captions and four false required markers in the earlier report.
The candidate corrected all five captions and all four markers and kept
the five correct captions and the same ten-field order. The independent
browser made no external requests and closed. All 143 local browser cases
passed, with four cases filtered out. Browser Clippy denied warnings.
[Native browser implementation](../../crates/waypoint_browser/src/lib.rs) · [Regression fixture](../../crates/waypoint_browser/tests/fixtures/form_associated_markers.html) · [HTML label association](https://html.spec.whatwg.org/multipage/forms.html#the-label-element)

### Resolving names and validation references in a form snapshot

At `eb42edbc`, document inspection collects the required IDs after identifying relevant
controls. Accessible names use bounded DOM text. Validation messages keep
the native node IDs for the separate rendered text check. A shared resolver
walks the current document once when either set has references. A duplicate
ID makes the requested reference ambiguous in each result, while an absent
ID has no entry. The existing field-name and section budgets still apply in
visible control order. Links and possible next-step controls reuse the name
projection with their original sets of requested IDs.

An optimized CPU comparison exercised the same 25,000 synthetic elements
with seven attributes each. Across nine alternating trials, the median for
five calls went from 170.236 to 23.645 ms. Both paths resolved the same 160
names and 32 error IDs. With empty reference sets the new helper returned
without visiting the document. These measurements cover the parser and
projection, with no browser launch or inference in the timing.

A paired compiled driver opened four fictional Chromium forms and returned
identical JSON for all 18 fields and six review messages. These include an
ID used for both a label and validation, duplicate error IDs, a hidden
message and a caption assembled from two elements. The broader fictional
Chromium suite passed 143 cases, and the workspace passed 1,578 Rust tests.
The optimized app passed 358 layout and zoom checks including all three
keyboard dividers. The structural map covers 285,432 physical lines and
13,218 functions and callbacks across 928 first-party files.

Continue the semantic review at native control discovery, rendered geometry,
and the final mapping to the form schema. Keep accessible names and rendered
validation messages independently checkable as nested frames and stateful
controls change. The W3C computation and error reference specifications
describe the expected inputs. Native browser observations remain the test
oracle for the project's supported projection.
[Reference resolver](../../crates/waypoint_browser/src/lib.rs) · [Accessible name computation](https://www.w3.org/TR/accname-1.2/#computation-steps) · [ARIA error message reference](https://www.w3.org/TR/wai-aria-1.2/#aria-errormessage)

### Native text limits and attachment readback

The form projection at `0f6b9e3d` uses the browser's effective text limits.
It accepts a decimal prefix after ASCII whitespace, includes the reflected
zero case and treats values outside the native property's range as absent.
The normal entry point still limits length projection to the supported
native text controls and uses UTF-16 units. A new inspection rebinds the
limits to the current form schema.

The paired compiled driver examined 15 fictional fields. An independent
Chromium read of `minLength` and `maxLength` supplied the expected values.
The earlier projection disagreed for 18 of 30 attributes. The revised projection
agreed for all 30, and the other field properties matched. The ordinary
native Chromium limit test also passed. The full Linux workspace passed
1,579 Rust tests.
[Text field projection](../../crates/waypoint_browser/src/document_field.rs) · [HTML integer parsing](https://html.spec.whatwg.org/multipage/common-microsyntaxes.html#rules-for-parsing-non-negative-integers)

At `a02f5298`, attachment verification reads the selected file through the existing
bounded digest stream. The metadata size, actual bytes read, file name
and any pinned digest still have to agree with the intended attachment.
Browser readback independently verifies the selected native file list.

Seven alternating Linux runs of the isolated Rust reader used the same
10 MiB synthetic file. Each returned the same name, length and SHA-256.
Median peak resident memory fell from 11,428 to 1,120 KiB. This measures the
reader process only. The focused case refused a same-length changed file
and an attachment over the size limit. Five native Chromium regressions
passed, including retention of a selected document and a group of PDFs.
The separate Linux workspace passed 1,580 Rust tests, and the compiled
app passed all 358 layout and zoom checks with clean exit.
[Local attachment reader](../../crates/waypoint_browser/src/file_readback.rs) · [Browser readback fixture](../../crates/waypoint_browser/tests/cdp_live.rs)

## December 5 function contract inventory

The syntax-tree inventory at `2b0c2711` counted visible Rust function items
(`pub` and restricted `pub(...)`) in 309 files under the web app and
crates. It excludes test paths and simple `cfg(test)` modules. It counts
attached documentation comments/attributes, not their meaning. The presence of `Result<...>` in a return type is a structural heuristic
(including a nested `Option<Result<...>>`); aliases and trait declarations
without bodies are not covered by that count.
The inventory includes alternate platform implementations. It is not proof
that every parameter, return, invariant or error is correctly documented.

| Scope | Function items | With documentation | Remaining |
| --- | ---: | ---: | ---: |
| All visible | 1,910 | 871 | 1,039 |
| `pub` | 1,214 | 594 | 620 |
| Restricted visibility | 696 | 277 | 419 |
| `Result` in return type | 1,365 | 670 | 695 |
| HTTP route owners (subset) | 32 | 32 | 0 |

230 items with `Result` in the return type have an attached `# Errors` heading; all 31 of
the HTTP-owner items with `Result` in the return type do. The private
inventory SHA-256 is `1cc07b61d0e39e4a52ea27e2089a5831c1515795901fd598e1c8cace4b7becfb`.
Do not use a percentage target as a reason to generate boilerplate or
assert behavior without reading the function and its callers.

Prioritize subsequent contract reviews by boundary and observable risk:

1. Workspace state and persistence: 155 visible undocumented items, 89 in
   the workspace root module and 13 in the facts/packet owner. Document
   empty vs missing results, revisions, units, atomicity, side effects,
   and the distinction between current evidence and historical artifacts.
2. Store transaction and projection owners: 102 visible undocumented
   items. Start with the callers of job/work and reviewed-history reads;
   retain exact data and error semantics.
3. Web app workflow/task owners: 549 visible undocumented items excluding
   dedicated HTTP owners. Prioritize attempt records (42), visual review
   (26), form task (22), model preferences (16) and document boundaries.
   Keep the explicit fictional fixture or normal entry point for each.
4. Browser driver contracts: 133 visible undocumented items. Document
   inputs, ownership and observation/result guarantees, not new action
   capabilities. Continue only with local fictional fixtures in CPU work.
5. Smaller and earlier libraries: annotate the current domain and
   materials APIs first; the earlier scoring library and lifecycle
   proposals are not connected to the web app's declared dependencies.
   Document their actual behavior and do not create a second ranking
   authority or expose unconnected execution paths.

Use the language-specific [function contract conventions](../agent-tools.md#function-contracts-and-documentation-ownership).
The structural map and these counts supplement, rather than replace, the
file-level semantic review and tested workflow evidence.

### Stable historical source links

5 December 2026. Sixty line-specific source links in eight dated documents
were reviewed against their introducing Git commits and converted to
immutable source permalinks. The original source for the historical owner
loop was verified at the earlier revision that still contained that
function. One prior line exceeded the current file length; other line
references had moved as ownership changed. All 60 target commits are
ancestors of the pushed main branch and the referenced lines exist at
those revisions. The private source/link inventory SHA-256 is
`43c5e15308cec56ad69247163d7f2e73f5599ea74f345067c41d5668a7eaef4f`. Current file-path links remain
unchanged. This is a source-reference check, not additional runtime coverage.

### Workspace and store contract progress

At `a7084a32`, 69 previously undocumented visible functions gained reviewed
contracts and eight existing contracts were strengthened. That
structural inventory counted 943 of 1,913 visible items documented, up
from 874; 970 remained. All four changed source files preserve exact
non-documentation lines. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#workspace-and-store-function-contracts)

### Domain, materials and inference contract progress

At `eddc9e22`, all visible items in these three scoped crates and captured-frame module have
documentation under the structural inventory measure. 1,035
of 1,925 visible items overall are documented; 890
remain. The eleven files have exact non-comment source equivalence.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#domain-materials-and-inference-function-contracts)

### Smaller library and persisted evidence contract progress

At `da1dd64f`, nine smaller libraries have documented visible functions
under the structural measure. The additional workspace/store review
contracts distinguish persisted observations and receipts from live
verification. 1,172 of 1,931 visible items overall
are documented; 759 remain. All 42 changed
files preserve exact non-comment source. [Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#small-libraries-and-persisted-evidence-function-contracts)

### Remaining library and core app contract progress

At `c51e621a`, all library crate groups have documented visible functions
under the structural inventory measure. 1,608 of
1,935 visible items overall are documented; 327 app items remain.
All 47 source files preserve exact non-comment lines.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-library-and-core-app-function-contracts)

### App task and evidence contracts

At `89f5d0e8`, 222 further visible app functions have contracts with
exact non-comment source preserved in 39 files. The inventory now
documents 1,833 of 1,938 items; 105 app items remain.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-label-section-context-and-application-contracts)

### Visible function contract inventory completion

At `e2d9e988`, all 1,943 visible Rust function items have documentation
under the structural inventory; no missing item remains. This is
presence only, not full semantic review or private/trait coverage.
The last 55 comment-only files retained exact non-comment lines.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-function-contracts-validation-and-worker-launch)

### Named JavaScript function contracts

At `822c33b6`, the production web inventory counts 581 named top-level
declarations (309 documented) and 181 nested declarations (75
documented). Seven modules gained 44 contracts with identical
non-comment parse tokens. This excludes arrow callbacks and measures
presence, not semantic completeness. All 1,945 visible Rust
functions remain documented under the separate measure.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-radio-projection-recoverable-workers-and-web-contracts)

At `23a41c24`, the inventory counts 438/581 named top-level
JavaScript declarations and 107/181 nested documented; 1,946
visible Rust declarations remain documented. The remaining app
worker admission owners share fallible/recoverable startup.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-app-worker-launch-and-web-contracts)

At `5fb21890`, 491/581 top-level and 107/181 nested named
web declarations are documented. The Windows registry reader
uses a fallible launch; hosted Windows qualification remains pending.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#windows-registry-reader-and-workspace-contracts)

At `2cd791a0`, all 581 top-level and 181 nested named web
declarations have contracts, and all 1,948 visible Rust functions
are documented. The static group scan now has 457 lines
(59 branches); the full native schema oracle matches.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#static-group-scan-and-complete-named-web-contracts)

### Complete measured named function contract inventory

At `3f724093`, the four disclosed declaration inventories are complete:
Rust 1,948, production web JavaScript 762, public Python 542 and
production PowerShell 28. Python executable ASTs and PowerShell
non-help source bytes match; private helpers, arrow callbacks and
semantic correctness are outside these presence counts.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#complete-measured-named-function-contracts)

### Bounded native radio requirement observation

At `57deaad3`, the former repeated unbounded radio requirement
walk uses the same ordered node visitor as static group metadata,
but with an independent 50,000-node aggregate budget. A sticky
incomplete-requirement flag prevents the rendered inventory owner
from returning a partial form schema. Existing section metadata
limits and nearest-group precedence remain unchanged. The measured
source map is 992 files / 321,439 lines / 15,189 function and callback
spans; the visible Rust and named JS/Python counts remain complete.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-native-radio-requirement-scan)

### Form field editor construction and selection status

At `0954758a` six named owners extract typed input creation,
bounded multi-choice paging, suggested and manual answer editors,
draft controls and the field-editor projection. The projection
retains first-match suggestion semantics while indexing the
suggestions once. At `01be8a4c` the range/count message becomes a
status region without moving focus or creating a second live summary.
The parent's measured body is 79,492 to 69,799 bytes and its direct
branch count is 58 to 15; the extracted code is now separately
documented. The current named production JS count is 587 top-level
and 181 nested, all documented.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#form-editor-ownership-and-accessible-selection-status)

### Saved preview static header and qualification lifecycle

At `ca6c6a4a`, three documented static rendering owners separate
research evidence, document inventory and the preview header from
the selected view. The original 7,588 header bytes reconstruct
exactly; the remaining renderer decreases from 501 to 408 lines
and 67 to 18 direct branches under the structural measure.
The saved-source qualifier now waits for the full workspace-ready
announcement instead of the earlier opening listener. The new
regression checks split and complete LF/CRLF announcements.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#saved-preview-owners-and-compiled-interface-qualification)

### Notification-area initialization outcome

At `41fbaf31`, icon construction is a named fallible owner. The
event loop retains its construction error while requesting the
same shared stop and waiting for the worker; a clean loop exit
cannot hide that failure. The original pixel construction and
menu behavior remain unchanged. The new result-combination test
does not create an actual Windows notification-area icon.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#notification-area-startup-error-retention)

### Default browser handoff and retry state

At `0db8e62c`, initial and notification-area browser handoffs
share a fallible owner and a fixed user-facing failure. A failed
initial open keeps the enabled tray available with an actionable
retry; a subsequent admitted handoff restores the normal action
label. If the Windows tray is disabled, the failed launch requests
the existing stop and returns an error after worker join. No headless
startup or successful launch behavior is changed.
[Qualification](../g6/WORKSPACE_SNAPSHOT_2026-12-02.md#default-browser-handoff-and-tray-retry-feedback)
