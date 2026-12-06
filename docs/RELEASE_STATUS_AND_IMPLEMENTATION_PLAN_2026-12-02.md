# Release status and implementation plan

Updated 6 December 2026 · Single-worker development on `main` · Windows-first prototype

A job seeker can save and shortlist a role, archive it without losing its
application stage, prepare an unsent email with selected PDFs, and recover the
same packet after a restart or a closed-workspace restore. The next release
decision depends on how often the installed app can take an unfamiliar role
through a *correctly evidenced* final review. The frozen held-out intake has
84 cases. **Zero have a scored native run on this intake.** A passing browser
fixture, build or simulated grader cannot establish that rate.

The compiled intake recheck on `47e1067f` verified all 102 archives and
found 102 distinct opening bodies. The held-out split covers 60 eligible
final reviews and 24 expected manual stops, with 13 eligible families
across seven eligible locales. It meets the composition minima. The
measured release gate still requires at least 54 verified final reviews,
the family thresholds and all 24 expected manual stops. The recheck
report SHA-256 is `1af11badfd5346e021313a44d4c3fc44d7ec094f8d5e4925e0ec3114a7618eaf`.
[Frozen intake and scoring procedure](FORM_EVALUATION.md#schema-6--exact-saved-candidate-input)

The form-intake checkpoint is `9567b2c3`. The fit controller extends it
through `acc24cee`. CPU work on archive retry ran at `5bf5200f`. The
assessment publication and listing metadata checkpoints are `8b03a3aa`
and `f8f5658e`. The saved-question checkpoint is `a13641ce`. The durable
template edit archive retry ran at `dcacfa2b`. The PDF glyph comparison
ran at `349053fd`. The browser archive queue passed at `09fbea8e`, draft
batch eligibility at `c8875caa`, scoped assessment refreshes at
`a2691945`, interrupted listing recovery at `2d1413d6`, single search
recovery at `b3f5b108`, phrase choice ordering at `f98d8eb6`, board
collection at `30e0694b`, and phrase recovery at `363cb358`. Windows qualification
includes the CPU-bundle upgrade
at `85cac3c5` and the installed-tool run at `47e1067f`. Each
verification row records the source and workload it exercised. The queue
retains all fourteen acceptance criteria and their historical evidence.
The contract documentation checkpoint `56852c78` records native form
geometry, attachment readback and inline-frame evidence. Its three changed
source files had identical non-comment parse trees. A paired Chromium
check matched label geometry and the two form-owner verdicts.
[Assessment publication checkpoint](https://github.com/strmt7/smart-job-seeker/commit/8b03a3aa003bc2554e7e78ec1ad72da0f84f66ad) · [Listing metadata checkpoint](https://github.com/strmt7/smart-job-seeker/commit/f8f5658e25c6fd174c21d68c17227595744d9e40) · [Saved-question checkpoint](https://github.com/strmt7/smart-job-seeker/commit/a13641cea3f32d8418169e4144633182dadf186e) · [Template edit retry](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-published-template-edit-after-app-restart) · [Windows installation and migration](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#standard-account-upgrade-to-schema-73) · [Active queue](ACTIVE_DEVELOPMENT_PLAN.json) · [Full acceptance criteria](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)
[Native form contract review](architecture/SOURCE_AUDIT_2026-11-21.md#native-form-geometry-readback-and-frame-contracts)

The December source map for `03cd3ec3` covers 323,730 physical lines across
998 first-party source, test and configuration files. It maps 15,381
function and callback spans. The route inventory includes 245 server
addresses and 252 explicit browser calls. Eight inspection and navigation
starts share an admission function, and three close entry points share
one request function. The current contextual pass traced 45 indirect
requests and three fixed snapshot POST variants. Together they map
to 40 distinct route and method pairs. The recorded manual
reviews cover 45 whole files at an earlier revision and eight archive,
installation and document files at a later revision, with overlap. Remaining
semantic review includes dispatcher arms and browser extraction paths. Each
refactor below records its normal entry point and workflow test.
A structural Rust documentation inventory on `2b0c2711` found 1,910
visible non-test function items (871 with documentation). All 32 visible
HTTP-owner functions had documentation; each of the 31 items with `Result` in its
return type had an errors section. This measures presence, not semantic
completeness, and does not cover every private helper or trait method.
[Function contract inventory and prioritized review](architecture/SOURCE_AUDIT_2026-11-21.md#december-5-function-contract-inventory)

The active plan's verification history is keyed and archived on demand.
[Historical CPU verification records](g6/CPU_VERIFICATION_ARCHIVE_2026-12-05.json) ·
[Plan context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-historical-verification-out-of-the-active-context)

[Workspace architecture](architecture/CURRENT_ARCHITECTURE_2026-11-21.md#december-3-ranked-pages-and-email-recovery) · [Source and request audit](architecture/SOURCE_AUDIT_2026-11-21.md#december-4-search-and-listing-recovery) · [Document library review](architecture/SOURCE_AUDIT_2026-11-21.md#document-library-rendering-boundary)

The hosted Windows qualification for `269c15cd` passed all five jobs.
Fresh standard-user installation, default shortcut, workspace restore,
reviewed form prefill, CPU document tools, repair and uninstall passed.
This run does not repeat the upgrade or offline PDF setup cases.
[Hosted installed package qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47492472215) · [Installation evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#fresh-windows-standard-user-installation)

The later CPU qualification on `1118e5bf` also passed all five jobs,
including standard-user upgrade from `42302dc`, fresh installation,
repair, reviewed document edits and 180 installed viewport checks.
[Hosted qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#hosted-previous-schema-upgrade-and-fresh-install).
Those earlier installation receipts qualify their recorded source revisions.
The final selected CPU candidate has its own fresh-install receipt below;
none of the CPU bundles establishes native-model acceptance.

**Current documentation-contract checkpoint:** `bad81171` completes
36 named JavaScript parameter/return contracts and normalizes 113
multiple-tag comment blocks to one tag per line. The exact source
audit finds no missing simple parameter/return tags across all 776
named production JS declarations; it separately reviewed 20
destructured option names. The two production non-comment parse trees
and their 280,764 nodes match exactly, as do twelve compiled Chromium
views of the archive workflows. The documentation convention and one
brittle test source boundary are corrected. JavaScript 438, Linux Rust
1,660/334, archive qualifier 15 and layout 358/10/438 passed. This is
tag coverage, not whole-program semantic proof. Embedded comments
change binary identity. Exact hosted source `8f7f8071` passed all five
ordinary CI jobs (1,789/470), coverage (1,786/470),
zero-warning Windows Clippy and 358/10/438 layout/name observations.
A separate same-source fresh standard-user CPU package and fictional
reviewed form journey passed all five jobs (1,790/470),
including installation, repair, retained workspace and 90 installed
viewport checks. No package was released.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47615873214) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47615873189) ·
[Installed CPU qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#final-exact-source-standard-user-cpu-qualification)
[Measured parameter/return documentation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#named-javascript-parameter-and-return-completeness)

The subsequent user-guide-only checkpoint `d192c615` passed all five
[ordinary CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/47620480905)
(1,789/470) and [coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47620480900)
(1,786/470). The target rebuild instructions at `5d724c20` distinguish
same-source rebuilds from the retained hosted package digest. All 2,551
internal documentation links, 408 rendered documents and the new
PowerShell block passed their respective local checks. The runtime and
package inputs are unchanged across these documentation commits; the
installed-package receipt still belongs to `8f7f8071`.

**Archived temporal identity checkpoint:** `03cd3ec3` extends the public
observations as far back as November 2025 using seven exact archived
captures and two new current board reads. Across eight cohorts there are
2,660 distinct posting identities. A six-board offline release-library
replay reopened 2,489 identities and observation timestamps, 19
shortlisted stages and eight archive revisions. It preserved two actual
same-posting reappearances and all five observed requisition metadata
refresh expectations. A new fictional cold-reopen regression and all
1,661 Linux Rust tests (334 ignored) passed. Exact hosted source
`baca30d2` passed all five CI jobs (1,790/470) and coverage
(1,787/470), including the new regression in both runs. Production
runtime inputs are unchanged; the separate fresh installed-package
receipt still belongs to `8f7f8071`. No genuinely recycled opening was
independently confirmed.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47624140589) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47624140596)
[Archived temporal evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#archived-board-membership-and-same-posting-reappearance)

**Current native public provider checkpoint:** separate exact-source
Windows CI on `21ed8311` passed all five jobs (1,790/470), one public
Jobicy feed/status batch (50 saved and 50 publisher-reported open),
three Ashby feeds (112 listings, 82 with published pay), and three
Greenhouse feeds (171 listings, nine sampled details, five with published
pay and four empty). The 112 Ashby records and all nine Greenhouse
details reopened, and all six owned app/listener teardowns passed.
The compiled layout used the same executable and passed 358 cases,
10 semantic samples and 438 named controls. This read-only public
metadata run did not reinstall the CPU package, start a model, deliver
an application or establish independently active vacancies or a recycled
opening. The retained installed receipt remains bound to `8f7f8071`.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47626206809) ·
[Native provider receipt](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#current-source-native-public-provider-qualification)

**Nested archive paging checkpoint:** `8569c450` fixes reproduced
keyboard-focus loss and evidence loss on later saved answer/capture
pages. All 12 matched pending-focus cases, four failed reads, four
malformed replies and eight superseded outcomes passed at 1,280 and
412 pixels. Answer pages render completely before replacing existing
evidence. The original answer renderer (6,690 bytes), screenshot
display/action body (5,671 bytes) and record renderer (8,711 bytes)
remain byte-identical; no route or method changed. The checked-in
archive qualifier passed 15 cases, JavaScript 438, Linux Rust 1,660/334
and compiled layout 358/10/438. The current measured contract inventory
contains Rust 1,948, web JS 776, Python 550 and PowerShell 28 documented
named declarations (3,302 total; presence only). Exact hosted source
`7475b858` passed all 5 Windows CI jobs (1,789/470), coverage
(1,786/470), both new nested-pager JavaScript regressions,
zero-warning Clippy and 358/10/438 compiled layout/name observations.
The installed CPU package remains qualified at its earlier source.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47612948119) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47612948141)
[Pager evidence](ATTEMPT_REVIEW_SUMMARY.md#december-nested-archive-paging-and-recovery)

**Earlier archive read checkpoint:** `34c7a880` fixes two reproduced
local archive interaction problems. Same-time application records now have
distinct native accessibility groups, and their three initial read controls
retain focus while reporting busy state. Answer and screenshot page reads
discard older successful or failed replies after a newer request. At 1,280
and 412 pixels, the compiled before/after checks passed all eight late-page
outcomes and retained independent record results. A 1,024-case presentation
comparison was exact; the original 7,319-byte consequential handoff/document
tail is unchanged. The checked-in archive qualifier passed 11 cases, Linux
workspace 1,660/334, JavaScript 436 and compiled layout 358/10/438. The three
added production functions have documented contracts (Rust 1,948, web JS
775, public Python 550 and production PowerShell 28; 3,301 measured named
declarations). Exact hosted source `f4e52964` passed all five Windows CI
jobs (1,789/470), coverage (1,786/470), all five archive UI regressions,
zero-warning Clippy and 358/10/438 compiled layout/name observations.
The layout artifact is recorded by its successful job log and digest.
The earlier exact installed CPU package remains separately qualified.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47609748742) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47609748745)
[Archive review evidence](ATTEMPT_REVIEW_SUMMARY.md#december-archive-focus-and-read-ordering)

**Public-advertisement and review checkpoint:** `307da780` retains
the publisher/vacancy distinction across expanded cards, job details and
application preparation. Three likely publisher copies entered review, six
distinct advertisements also entered review, and all nine proposals were
pending. All seven saved identities and the exact queue survived overlapping
manual intake and reopen. The unchanged fictional corpus retained all 86
proposals and seven decisions; a separate dense case counted 153 unique
proposals through multiple pages. The compiled before/after notice check
passed at 1,280 and 412 pixels. Linux workspace 1,660/334, JavaScript 431,
Python 206/20 and the 358/10/438 layout/name matrix passed. The new and
unchanged documented function counts are Rust 1,948, web JavaScript 772,
public Python 548 and production PowerShell 28 (3,296 declarations in the
measured scopes). Presence is not whole-source semantic proof. The exact
hosted candidate `1a565e7b` passed all five CI jobs (1,789/470), coverage
(1,786/470), the Jobicy notice regression, all five new Python qualification
tests (224 passes/2 platform skips for that tool-suite job), zero-warning
Windows Clippy and 358/10/438 compiled layout/name observations. The layout
artifact uploaded successfully; the cloud download returned HTTP 403, so
the layout result identity and counts come from the successful job log.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47599137420) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47599137436)
[Public duplicate study](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#public-cross-publisher-advertisement-study) · [Publisher availability](g1/JOBICY_AVAILABILITY_2026-12-02.md#evidence)

**Destination-evidence tool checkpoint:** `c96426b0` changes only the
qualification tool, its tests and documentation; the production app remains
`307da780`. Six additional public pages supplied 15 independent pair labels:
one observed shared posting destination, one likely same advertisement,
one unresolved shared requisition and 12 separate advertisements. The first
three entered pending review; none of the 12 separate pairs did. Reverse-order
manual intake and cold reopen retained all six identities and the same queue.
The source-bound label distinguishes the posting host/path from full vacancy
identity and requires a separate evidence basis when queries differ. The
previous public and dense fictional comparison outcomes remained unchanged.
Python passed 208 tests with 20 platform skips, including seven targeted
qualification regressions. The two added functions have input/output
contracts (public Python 550; measured named declarations 3,298).
The exact hosted tool candidate `a3339672` passed all five CI jobs,
including 1,789/470 Rust tests, 226/2 Python tool tests (all seven targeted),
zero-warning Windows Clippy and 358/10/438 layout/name observations. Exact
coverage passed 1,786/470. The separate same-revision fresh standard-user
CPU installation run also passed all five jobs (1,790/470, including the
reviewed fictional form fixture). It verified the default shortcut, bundled
CPU tools, restored PDFs and packet files, reviewed template edits, repair
and interrupted-repair recovery, 90 installed viewport cases and uninstall.
This run does not repeat the earlier upgrade, offline PDF setup or standalone
reviewed-export qualification. The production source is unchanged.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47602048391) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47602048389) ·
[Installed CPU qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47604011603)
[Fresh installed evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#fresh-standard-user-cpu-qualification-after-the-publisher-review-changes)
[Destination study](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#observed-posting-destinations-and-shared-requisitions)

**Browser-handoff checkpoint:** `0db8e62c` retains the
default-browser failure as an actionable notification-area retry
label and tooltip. If the browser handoff fails while the Windows
tray is disabled, the workspace stops and reports the failure rather
than waiting indefinitely without an interactive entry point. The
headless path remains unchanged. Local Linux workspace (1,660 passes),
strict Rustdoc, Clippy with unchanged Linux platform warnings and
358/10/438 compiled layout/name checks passed. The exact hosted
candidate `ccf78ce7` also passed all five Windows CI jobs (1,789/470)
and coverage (1,786/470), including both new handoff regressions and
358/10/438 layout/accessibility checks. Actual target desktop
interaction remains separate.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47594924000) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47594923948)
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#default-browser-handoff-and-tray-retry-feedback)

**Notification-area initialization checkpoint:** `41fbaf31` preserves
the actual native tray-icon initialization error through the existing
workspace shutdown and error presenter. Original icon pixels and
menu actions are unchanged. Local exact isolated result-combination
test and full formatting passed. The exact hosted candidate `434b9ff9`
also passed all five Windows CI jobs (1,787/470) and coverage
(1,784/470), including the new tray regression and 358/10/438
layout/accessibility checks. Actual target notification-area interaction
remains separate.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47591500765) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47591500767)
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#notification-area-startup-error-retention)

**Exact-source packaged CPU qualification:** `6281b1da` (production
`ca6c6a4a`, qualification tools `f02485cb`) passed Linux workspace,
native form fixtures, ordinary Windows CI and coverage, and the dedicated
standard-user offline PDF recovery workflow. Ordinary CI recorded
1,786 passed / 470 ignored; coverage 1,783 / 470. The Windows layout
validated 358 cases and ten semantic samples containing 438 named
control observations. The offline test verified retryable blocked
downloads, clean failed setup, restart and reuse of packaged Python,
restore of 14 files/five PDFs/nine packet files, repair and uninstall.
All five jobs passed in both Windows workflows. This is CPU qualification,
not a final release or native-model result.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47588524555) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47588524591) ·
[Offline PDF setup](https://github.com/strmt7/smart-job-seeker/actions/runs/47588584673)

**Latest interface qualification checkpoint:** `f02485cb` adds
representative accessible-name checks to the existing compiled
layout matrix and requires the exact observations in its Python
receipt validator. The independent browser-tree audit checked
1,110 enabled focusable control observations with expanded panels
across 12 desktop/narrow view samples, with zero unnamed controls.
The tracked matrix checked 438 observations across ten samples,
with no unnamed controls; 358 full zoom, 90 viewport-only and 18
quick viewport cases passed. Quick mode explicitly omits this
semantic matrix. All 430 JavaScript and 201/20 offline Python
passed/skipped checks succeeded on the supported interpreter.
The real Windows assistive-technology/DPI gate remains separate.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rendered-accessible-name-qualification)

The previous field-editor checkpoint `0aa05cd8` passed
[Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47586329994)
with 1,783 passed / 470 ignored in 28 rows. Its regular
[Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47586329638)
also passed all five jobs, including 1,786 passes / 470 ignored
in 45 rows, formatting and zero-warning Clippy. The new qualifier and saved-preview source subsequently passed
the exact-source Windows checks recorded above.

**Latest saved-preview and interface checkpoint:** `ca6c6a4a`
separates static preview header, technical research and saved document
inventory from the view-specific renderer. The original 7,588-byte
header reconstructs exactly; `previewView` is 501 to 408 lines.
The earlier rendered-interface pass checked 165 fictional cases.
It exposed a saved-source qualifier race on the opening announcement;
the corrected qualifier and 11 saved-question cases passed. The
candidate then matched all 81 visual-followup and saved-question cases,
all 429 JavaScript scripts and 358 compiled layout/zoom checks.
A read-only retention audit confirmed five exact independent copies
and protected the original failed receipt; nothing was deleted.
The named production JS declaration inventory is now 587 top-level
and 184 nested, all documented.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#saved-preview-owners-and-compiled-interface-qualification)

**Form-editor checkpoint:** `01be8a4c` separates
six named field-editor owners from the large review renderer. First-match
suggestion selection is indexed once; the 200-field comparison reads 200
selectors rather than 20,100. Both compiled widths retain the same values,
selection cap and order; keyboard focus remains on the checkbox or filter.
A status role now exposes the changing range and selection count in the
browser accessibility tree. All 428 JavaScript checks and 358 compiled
layout/zoom cases passed. The measured named JavaScript inventory is
587 top-level plus 181 nested, all documented; other languages are unchanged.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#form-editor-ownership-and-accessible-selection-status)

The current development scope excludes cybersecurity and GPU-related
implementation or qualification. Keep their release criteria visible as
unverified rather than treating the exclusion as a waiver. Continue
CPU document, storage, UI and package qualification. The separate Windows
scale/reviewed-export qualification on `4cf0563b` passed all five jobs
with live checks disabled: 4,051 saved records/82 pages, the restored
16,501-attempt role/331 pages, 120,000 encrypted ranked jobs and a
standalone installed reviewed export. The installed CPU bundle repaired
and uninstalled, and restored the same 14 files, five PDFs and nine
packet files. This qualifies the preceding source; the new UI and
qualifier changes have their own local receipts and pending hosted CI.
The separate offline PDF setup subsequently passed on the latest
source, as recorded above.
[Optional installed and scale run](https://github.com/strmt7/smart-job-seeker/actions/runs/47584948432)

**Latest hosted qualification:** `458164f3` (production source
`57deaad3`) passed all five Windows CI jobs, zero-warning Clippy,
formatting, CodeQL and coverage. CI recorded 1,786 passes / 470 ignored
in 45 result rows; coverage recorded 1,783 passes / 470 ignored in 28
rows. The dedicated installed standard-user CPU qualification completed
successfully at 23:52 UTC: previous-schema restore and upgrade, fresh
standard-user installation, repair and interrupted repair, bundled CPU
tools, reviewed document edits, 180 installed viewport cases, uninstall
and account cleanup passed. The separate offline PDF setup and native-model
gates were not run. Both live checks were explicitly disabled. No release
has been created.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884082) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884065) ·
[Installed qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884226) ·
[CodeQL](https://github.com/strmt7/smart-job-seeker/actions/runs/47579884659)

At `57deaad3`, repeated native radio-requirement observation has an
independent 50,000-node budget. Exhaustion rejects incomplete requirement
evidence before schema creation; the existing section budget remains
independent. Linux workspace tests, 18 actual fictional browser fixtures,
17 matching native schemas, 427 JavaScript checks and 358 compiled layout
cases passed.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-native-radio-requirement-scan)

The hosted Windows checkpoint `b2734933` passed all five CI jobs
(1,785 passed / 470 ignored across 45 result rows), zero-warning Clippy,
formatting, CodeQL and coverage (1,782 passed / 470 ignored).
This confirms the Windows-only formatting correction. The later
Python/PowerShell and bounded radio checkpoints have now also passed
ordinary Windows CI and coverage.
[CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47576276469) ·
[Coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47576276405)

At `3f724093`, the measured named function presence inventories are
complete across Rust, production JS, public Python and production
PowerShell (1,948; 762; 542; 28 respectively). The exact documented
Python and PowerShell source changes preserve executable ASTs or
original non-help bytes. Ordinary Windows CI and coverage passed
at `ae545eb7`, and the later installation workflow completed at
`458164f3`. This does not qualify the full native-model bundle.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#complete-measured-named-function-contracts)

At `2cd791a0`, static section and radio-group observation is a distinct
owner. The 17 full native schema cases match and all named production
web functions now have contracts (581 top-level, 181 nested); all
1,948 visible Rust functions have documentation.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#static-group-scan-and-complete-named-web-contracts)

At `5fb21890`, the registry reader has fallible admission and 53 more
web contracts preserve exact parsed tokens. Windows qualification is
pending; the local full-workspace import formatting check passed.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#windows-registry-reader-and-workspace-contracts)

At `23a41c24`, the remaining app task starts use fallible admission;
local PDF input transfer and archived review failure are explicit,
and 161 more named JS contracts preserve the exact code tokens.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-app-worker-launch-and-web-contracts)

At `822c33b6`, ordered radio projection is a narrow owner; 17 more
worker paths share fallible/recoverable launch or existing fallback
behavior. Five actual fictional choice/navigation journeys and the
full native schema oracle matched. Seven web modules add 44 explicit
JSDoc contracts with exact non-comment tokens.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-radio-projection-recoverable-workers-and-web-contracts)

At `e2d9e988`, all 1,943 visible Rust functions have documented
contracts under the presence inventory. Validation-message and
required-marker observation have one bounded owner; six detached-task
admissions now return launch errors and restore their previous slot.
The five new regressions and exact native oracle passed.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-function-contracts-validation-and-worker-launch)

At `89f5d0e8`, the final label and section context phases have narrow
owners with preserved review budgets and exact fixture parity. Visual
evidence numbering now refuses overflow without writing a file. An
additional 222 app function contracts passed exact non-comment and
strict documentation checks; 105 app items remain.
[Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-label-section-context-and-application-contracts)

At `c51e621a`, all remaining visible library functions and 222 core app
functions have contracts. All library crate groups are documented under
the presence inventory; 327 app items remain. Exact non-comment lines,
strict Rustdoc, Clippy and the CPU suite passed.
[Contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-library-and-core-app-function-contracts)

At `507d824c`, three pure field context helpers own bounded reference
selection and radio/selector indexing. Two pure regressions and the
matched 18 native tests/17 full oracle cases passed.
[Field context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-field-reference-and-selector-context)

At `3b7f6cc0`, native inspection separates rendered verification from
final field mapping. Both the 353-line moved phase and 846-line retained
field mapping are exact; 18 native tests and 17 full oracle cases matched.
[Rendered inventory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-rendered-form-inventory)

At `da1dd64f`, 131 more visible functions have reviewed contracts across
nine smaller crates and workspace/store evidence and review paths. The
42 changed source files preserve exact non-comment lines; strict Rustdoc,
Clippy and the full CPU suite passed.
[Contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#small-libraries-and-persisted-evidence-function-contracts)

At `76068e4e`, the remaining 28 direct operations have four explicit
HTTP owners. 83 paired local HTTP cases and two actual local native
inventory fixtures matched the prior behavior. No external provider,
model or email delivery qualification is implied.
[Direct owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-direct-http-route-owners)

At `4e5513cc`, native inspection now separates the read-only static DOM
inventory from live paint/identity checks. Eighteen actual native tests
and a 17-form full observable oracle matched the original.
[Static inventory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-static-form-tree-inventory)

At `eddc9e22`, the scoped domain, materials, inference and captured-frame visible function
contracts are documented under the inventory measure. Non-comment source
lines match exactly; strict Rustdoc and the CPU suite passed.
[Function contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#domain-materials-and-inference-function-contracts)

At `63c557e4`, packet evidence validation uses an adaptive first-match
claim index. Sparse inputs avoid eager indexing, and exact packet body,
readiness and ordered citation outcomes were preserved. Larger synthetic
validation calls were faster, without an end-to-end latency claim.
[Claim lookup qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adaptive-first-match-claim-validation)

At `1ee7af2c`, visual-focus, recapture and link ranking have explicit
owners. Exact local fictional focus and recapture, paired request and
controlled recovery evidence passed. [Advisory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-focus-recapture-and-link-ranking-owners)

At `e0a54128`, the reviewed attachment request has a separate HTTP owner.
Two actual local fictional route fixtures, paired method/refusal cases
and controlled document-review UI outcomes matched the original owner.
[Attachment qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-attachment-request)

At `e1728739`, the reviewed-fill request has a separate HTTP owner.
The original admission and restoration order, exact local fictional
history and phone-hold fixtures, and controlled browser replies passed.
[Reviewed-fill qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-fill-request)

At `7ce9beaf`, three existing-value snapshot routes share the original
field/session/page guard and compatible reader dispatch. The real
fictional read-only fixture and digest oracles passed before and after.
[Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-existing-value-snapshots)

At `562e137d`, two live-form answer routes and five exact evidence
helpers share one owner. Prepared scope/terminal replay, local wizard
inputs and controlled receipt recovery passed. [Answer qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-live-form-answers-and-exact-provenance)

At `5f5ba134`, deterministic packets share one readiness projector and
collect cited IDs as their spans are created. The old order/hash oracle,
legacy-input refusal and actual lost-reply/correction readback passed.
[Packet projection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-evidence-projector-for-packet-preparation-and-readback)

At `a7084a32`, 77 workspace/store contract descriptions were added or
strengthened (943 of 1,913 visible items now documented; 970 remain),
with identical non-documentation source lines. The native
suite and Rustdoc passed; historical source links were also repaired.
[Contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#workspace-and-store-function-contracts)

At `8f62c620`, reviewed history context captures the job, destination
and raw profile in one snapshot; the original selected-entry binding
was checked against the actual fictional form. [Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-snapshot-for-reviewed-history-context)

At `62910db3`, reviewed history advice/value routes and context helpers
share one HTTP owner. Prepared receipt replays and exact value lineage
matched without native model work. [History route qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-history-advice-and-values)

At `2b0c2711`, local runtime/model and workspace Settings methods
share one owner. Actual status, save, restart, stale replies and
process override matched without model or provider work.
[Settings qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#local-runtime-model-and-workspace-settings-owner)

At `ab2f5061`, deterministic packet preparation/readback shares
the draft owner and reads one original packet/evidence snapshot.
Actual CPU creation, interrupted reply recovery and correction
retained the original body. [Packet qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-the-deterministic-packet-and-readiness-together)

At `bfb86229`, seven saved-job mutation and review routes share
an HTTP owner. Forty-eight paired actual HTTP cases and two
browser mixed-selection races preserved their original outcomes.
[Saved job owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-saved-job-mutations-and-review-reasons)

At `5c31780d`, eight reviewed experience routes share an HTTP owner.
Forty paired Linux HTTP responses and both compiled browser
viewports matched; successful sealed lesson storage still requires
the Windows-native fixture on this checkpoint.
[Reviewed experience owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-form-experience-routes)

At `9e95cf71`, reviewed editing reuses the captured source and exact
job binding during preparation; manual-only edits keep their original
context behavior. [Prepared binding qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-captured-binding-during-reviewed-edit-preparation)

At `3a7a3354`, template tools reuse one saved role and candidate
projection. Three frozen digests matched and source tracing reduced
the logical read method calls without changing prompt inputs.
[Shared job context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-saved-role-and-candidate-context-for-template-tools)

At `e8dcf379`, template planning and advice capture one consistent read
snapshot. Three frozen digests matched, two linked suggestions used
one common projection, and a real second SQLite connection confirmed
the historic read view. [Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#capturing-template-evidence-once-in-the-original-snapshot)

At `82b75d36`, document context moved into one evidence owner with nine
exact body-token comparisons and 95 paired HTTP responses. An
ambiguous timeout or service reply after edit admission now preserves
the original receipt; four real CPU/browser trials recovered inline.
[Context owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#shared-document-context-and-ambiguous-edit-replies)

At `6acc669d`, reviewed template edits reserve exact ordered queues and
carry their scope through durable edited files and archive retry.
Three actual CPU checks and six actual browser trials per build
preserved the originals and verified their replacements.
[Reviewed edit qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-reviewed-template-edit)

At `2c31af57`, CPU extraction and preview reserve exact document and
mode/page receipts. Seven actual CPU cases matched previous output,
and eight real browser trials recovered an interrupted start
that the earlier UI did not display.
[CPU read qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-original-text-extraction-and-pdf-preview)

At `f776f391`, stable PDF conversions publish the saved PDF and its
source-bound receipt atomically. A real previous schema workspace
upgraded and restored the exact receipt from a cold backup. Paired
controlled-reply and real CPU browser trials verified explicit
recovery. [Durable conversion qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf)

At `550a793f`, the 13 advisory document-model HTTP routes have one
dedicated owner. Ninety-five paired direct checks were identical,
126 paired browser trials matched, and the central dispatcher is
263 lines smaller. [Document model route qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#separating-the-document-model-http-owner)

At `5b47a2ff`, visual PDF review binds the original document, job and
archive to a stable receipt. Thirty-eight paired compiled trials
verified exact scope, bounded recovery and partial-review display.
[Visual document-review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-visual-document-review-to-the-original-archived-attempt)

At `4e9e85aa`, PDF transcription reserves and retrieves the exact
saved document, page and selected area. Thirty-six paired compiled
trials verified bounded recovery, exact scope and unverified text
transfer. [PDF transcription qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-pdf-transcription-to-the-original-page-and-region)

At `68e2671a`, document qualification review preserves the exact
saved document and source digest across uncertain admission, status
and cancellation. Twenty-six paired compiled trials recovered
uncertain work, retained changed-view receipts and made startup
recovery explicit. [Document-review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-document-qualification-review-to-its-original-source)

At `6ed1a574`, template planning and passage suggestions preserve
the original document, job and verified excerpt receipts. Twenty-six
paired compiled trials recovered uncertain advice, protected edited
replacements and stopped a changed queue before another passage.
[Template-advice qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-template-advice-to-its-original-document-and-passage)

At `a9f72ce7`, career-history advice keeps exact session and ordered
field receipts through uncertain admission, and copies only an intact
reviewed proposal. Eighteen paired compiled trials recovered six lost,
empty or foreign starts and preserved both editors when a reviewed
source changed.
[Paged-search CI correction and history-advice qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-history-advice-to-the-original-review-and-fields)

At `004df04b`, paged search admission preserves the original ordered
query/page plan, provider, freshness, generated plan and earlier
retry source in a compact digest. Forty-four paired compiled trials
recover uncertain admission, retain malformed or mismatched receipts,
and reuse exact acknowledged pages after reload.
[Paged-search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-paged-search-admission-to-the-ordered-plan)

At `fff06c50`, quick search preserves the original provider,
query, freshness and plan attachment even after uncertain admission.
Forty-eight paired compiled trials recovered eight lost defer replies
and rejected eight previously displayed unrelated results. Two
startup recovery cases preserved their earlier saved result.
[Quick-search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-quick-search-to-the-original-query-and-provider)

At `6abcfb5d`, listing inspection retains the normalized URL,
search attribution and caller. Forty-two paired browser trials and
two explicit earlier-queue trials recovered the exact receipt without
replacing another. Four native fictional-page cases and the full
workspace suite passed.
[Listing inspection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-listing-inspections-to-their-original-url-and-caller)

At `41a5038a`, application checks bind their admission to the
original saved job, route and standalone or queued caller. Forty-two
paired compiled trials recovered the original scope across uncertain
starts and refused unrelated results; two paired orphaned-queue trials
required explicit recovery. Four native local-page checks also passed.
[Application check qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-application-checks-to-their-original-route-and-queue)

At `178925f7`, duplicate search binds admission, cancellation and
collection to the original job and page. Forty-two paired browser
trials recovered 18 uncertain acknowledgements and refused 12
wrong-scope or unsaved results while preserving progress. The
104-pair frozen cohort remains unchanged.
[Duplicate search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-search-to-the-original-page)

At `76d5d788`, duplicate comparison uses the original ordered job
pair and pending review revision. Twenty paired browser cases
qualified exact recovery, malformed status, and other-pair recovery.
The 104-pair proposal membership remained unchanged, and four
authored date-evidence cases survived reopen.
[Duplicate comparison qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-comparisons-to-the-reviewed-pair)

At `b45d76a9`, the two whole-form visual routes share a dedicated
owner, reducing the dispatcher by 401 lines. Exact admission
recovery recovered all six ambiguous acknowledgements at both widths,
with one start each, and the archive round trip was retained.
[Whole-form admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-whole-form-captures-and-retaining-their-archive)

At `ab12b545`, whole-form visual status validates the original
capture scope before collection. Fourteen paired browser trials
retained malformed receipts, refused unrelated reviews and returned
control after 240 status reads. The 70-case compiled follow-up
qualification and full Linux suite passed.
[Whole-form recovery qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#scoping-and-bounding-whole-form-visual-recovery)

At `dac321b7`, reviewed open, select and scroll actions preallocate
their exact request before admission. Twenty-four paired compiled
trials replaced 16 post-start pending lookups with exact status;
three native fixtures passed, including active and retained one-use
evidence replay and unchanged pending revisions.
[Choice action admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-reviewed-choice-actions)

At `416e27e5`, six visual review starts save their receipt before
admission. Thirty-six paired compiled browser trials replaced 24
post-start pending lookups with exact status and recovered all 12
unrelated acknowledgements. Native fixtures passed exact capture
replay, unchanged pending revision and mismatched request checks.
[Visual admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-focused-and-choice-visual-reviews)

At `a98c74fd`, dropdown and radio advice preallocate their exact
admission, including direct exact responses that require no model.
Forty-four compiled browser trials recovered all eight previously
lost exact responses. Six native fixtures and the full Linux suite
passed.
[Choice admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-choice-advice-including-exact-answers)

At `81dbc825`, board discovery preallocates a request identity and
durably binds it to the ordered source targets. Sixteen paired browser
cases changed from 12 unrelated-run collections to none. Nine native
fixtures and the complete 1,600-test Linux suite passed.
[Board admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-board-discovery-to-its-durable-request)

At `73f68b69`, control ranking saves its exact admission before sending
the request and recovers under that identity after an uncertain reply.
The active and retained states share one binding and lock.
Twenty ranking browser trials, four native fixtures and the full Linux
suite passed.
[Control admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-the-control-ranking-admission)

At `e103e7a9`, direct discovery fixtures cannot have queued reports
collected by unrelated in-process servers. Assessment shutdown fixtures
join their thread after releasing the shared lock rather than assuming
a three-second acquisition bound. Both regressions passed ten isolated
repetitions each and the complete Linux suite passed 1,599 tests.
[Fixture isolation qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#isolating-reports-and-joining-assessment-fixtures)

At `d0bb00bc`, control ranking and location have a dedicated owner.
The status request binds the original review before collecting the ranking.
Sixteen direct HTTP cases, 16 ranking browser trials and four native
fixtures passed. The dispatcher spans 2,890 lines, with all 245 server
addresses retained.
[Control ranking qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#control-ranking-and-location-ownership)

At `57457ae3`, focused visual status binds the exact review, rank and
control index before collection. Twelve direct HTTP cases, 18 focused
browser trials and six native fixtures passed.
[Focused scope qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-focused-visual-status-to-the-reviewed-control)

At `0728b62a`, four more form collectors return control after a
bounded foreground wait. Eight compiled long-running trials passed,
with no second start on retry.
[Foreground wait qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-foreground-waits-across-form-review-tasks)

At `b0a4402a`, five reviewed choice action routes use a dedicated owner.
Forty-one matched HTTP replies, 28 browser trials and three native
action fixtures passed.
[Choice action owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#owning-the-reviewed-choice-action-lifecycle)

At `778fae30`, all four radio and dropdown advice endpoints share an
HTTP owner. Thirty-two compiled reply comparisons and six native
fixtures passed. Exact advice leaves the model worker idle.
[Advice owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-radio-and-dropdown-advice-admission)

At `b6b21411`, all visual admission and status routes share an HTTP owner.
The compiled comparison matched 59 HTTP replies and six native
form and choice fixtures passed.
[Visual admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-the-visual-review-admission-lifecycle)

At `b8ad861a`, the discovery fixture uses a progress watchdog with the
existing 30-second delivery bound. Ten repeated cancellation fixtures
passed on Linux. The delayed-progress and stalled-worker harnesses checked
both outcomes.
[Discovery progress qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#watching-discovery-fixture-progress-under-load)

At `76bee766`, visual checking returns control after 126 running
polling intervals while retaining the same task. Two compiled browser
trials and 34 recovery regression trials passed.
[Long-running visual recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#returning-control-during-a-long-visual-review)

At `8fdd9d7f`, visual pending and status requests use a dedicated HTTP owner.
The compiled comparison matched all 25 replies. Thirty-four browser
recovery trials and five native app fixtures passed.
[Visual status route ownership](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-status-route-ownership)

At `58617a33`, a separate native radio group no longer blocks advice
for a visible custom group. Twelve paired Chromium probes and eight
compiled radio fixtures passed.
[Mixed radio qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#inspecting-native-and-custom-radio-groups-on-one-page)

At `e6d25bde`, the radio review matches the exact group and option.
Eighteen compiled browser trials passed. The native Chromium fixture
verified the captured question, rejected another option scope and
treated a changed page as stale.
[Radio visual recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-radio-question-or-option-check)

At `2322163c`, dropdown and radio advice can recover the exact answer
without another start. Sixteen compiled browser trials passed. The paired
baseline comparisons avoided two start requests. The same executable
passed 16 opening and scrolling regressions and the 358 layout and
zoom checks.
[Choice advice recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-advice-for-the-exact-answer)

At `6b87e629`, choice-label review, opening and scrolling use
the exact field. Scroll status also keeps its direction. Sixteen
browser trials, 12 selection-action rechecks and three native
Chromium fixtures passed.
[Choice opening and scrolling recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-opening-and-scrolling)

At `2cebfcb8`, confirmed selection results stay bound to the exact
review, field and option. Twelve compiled recovery trials and two
native Chromium fixtures passed. The same executable repeated all
16 rendered-option trials and 358 layout and zoom checks.
[Confirmed selection recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-confirmed-choice-selection)

At `a0d2b7d6`, option review and selection approval use the exact
field and displayed option. Sixteen compiled browser trials and two
headless Chromium fixtures passed. Recovery preserves the same
task and clears an earlier Select button during recheck.
[Rendered option recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-rendered-option-review)

At `bb8578e8`, selected-value status checks the exact review and
field on the active or retained visual task. A changed capture clears
saved proof. Fourteen browser trials and two native Chromium fixtures
passed, along with 302 JavaScript tests, 993 Rust app tests and 358
compiled layout and zoom checks.
[Selected-value recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#verifying-the-selected-value-on-the-exact-field)

At `6611773f`, a focused control check can recover its earlier task
and rejects a result for a different review, rank, control or task kind.
Fourteen compiled browser trials passed at both widths. The same
executable also passed 12 earlier control ranking trials, five real
HTTP requests and 358 layout and zoom checks. Linux passed 302
JavaScript tests and 993 Rust app tests, with 166 Rust tests ignored.
[Focused control recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-focused-control-check)

At `f64641fe`, control advice recovers from the existing owner and keeps
its receipt through incomplete and foreign-session replies. Twelve
compiled browser trials passed, including status-only collection of
a restored receipt. The JavaScript suite passed 297 tests and the
compiled app passed 358 layout and zoom checks.
[Control advice recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-control-advice-without-a-second-ranking)

At `4fc48f9b`, interactive link ranking saves its task and session before
the start request. Twelve compiled browser trials recovered or retried
one admission at both widths. Live results marked only rows with matching
labels and destinations. Reloaded results remained reference text.
Linux passed 993 Rust app tests with 166 ignored, 290 JavaScript tests
and all 358 compiled layout and zoom checks.
[Link ranking recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-link-suggestions-for-the-reviewed-page)

At `6fe2ab42`, the browser records the answer identity before sending
the start request. The compiled app found that same task after an empty,
interrupted or unrelated acknowledgement and after a reload. Each of
eight trials used one start and one status read. The live HTTP owner
checked review and field scope. Linux passed 992 Rust app tests with 166
ignored, including 21 focused answer tests. The CPU preflight
reverified all 102 frozen cases.
[Answer admission evaluation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-answer-after-its-start-reply-is-lost)

At `9151bbcb`, checkbox advice and text drafting keep the same answer
task through an incomplete reply. A text draft can only be offered in
the live field that requested it. Startup recovery also accepts the
older saved receipt for reference. Six compiled browser trials passed,
along with 284 JavaScript tests, 39 CRLF-source checks and 358 compiled
layout and zoom checks.
[Answer recovery evaluation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preserving-the-exact-answer-draft-through-incomplete-replies)

At `63faa167`, page capture keeps its exact task through incomplete or
mismatched replies. A restored tab offers **Retry page capture status**.
The compiled browser recovered the existing capture at both tested
widths with no request missing a task ID. Linux passed 280 JavaScript
tests, 34 CRLF-source checks and 358 layout and zoom checks.
[Page capture recovery evaluation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-page-capture-after-an-incomplete-reply)

At `737ba5d4`, the fictional package transfer fixtures control the
free-space measurement. The full Python suite passed 195 tests with
20 skipped on the same low-space checkout where eight fixture cases
had stopped at the reserve. The worker accepted the exact required
capacity and refused one byte less before any network request.
[Package fixture qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#testing-the-package-reserve-with-fictional-files)

At `4dee17ad`, a failed startup inspection rechecks the form owner
before releasing the queue. The compiled app kept the next queued role
disabled when another review was open or the lookup was unavailable.
It removed the stale recovery control after a confirmed idle reply or
an acknowledged close of the current review. Linux passed 272 JavaScript
tests, 25 CRLF-source checks and 358 compiled layout and zoom checks.
[Startup inspection evaluation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-the-owner-after-a-failed-startup-inspection)

At `24e18342`, all form-close entry points require an acknowledgement.
If the reply is incomplete, the browser checks the owner's state before
changing the preview or queue. The compiled app retained a still-open
review, recovered a close after an interrupted status check, and kept
a closed preview for reference. A visible handoff waited for the
acknowledgement. Eight candidate trials passed at 1,280 and 412 pixels.
[Form close evaluation](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-what-happened-after-an-incomplete-form-close-reply)

At `606c7da9`, the next queued inspection waits for a pending form
navigation. When a saved navigation is gone, the browser rechecks the
owner and clears the stale recovery control. When the owner reports a
terminal failure, the browser performs the same session check. The
compiled app kept the queued role in both scenarios at 1,280 and
412 pixels. Linux passed 271 JavaScript tests, 24 CRLF-source checks
and 358 compiled layout and zoom checks.
[Navigation and queue evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-next-inspection-behind-pending-navigation)

At `4dbbfa3f`, the Applications queue waits for a confirmed form session
reply. After an empty reply or an active reply without a session ID,
the compiled app kept inspection disabled and offered **Retry session
check**. The retry identified the exact open review. Closing that review
restored access to the same queued role. Four candidate trials passed,
along with the 270 JavaScript tests and 358 compiled layout and zoom
checks. A separate preflight reverified all 102 frozen inputs without
starting an app or model.
[Session reply qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-the-session-check-before-opening-the-next-role)

At `720a1cdd`, form inspection and navigation use the same start-reply
validation. After a lost start reply, Chromium recovered the admitted
inspection from the owner with one start and advanced one queued role
only after displaying its review. It sent zero status requests without
a task ID. At `520b943d`, an incomplete status reply retained the queued
task through reload and recovered its review without a second start.
These tests used the compiled local app with controlled worker replies.
That Linux build passed 270 JavaScript tests, 23 focused checks
with CRLF source, and 358 compiled layout and zoom checks.
[Form inspection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-admitted-form-inspection)

At `09fbea8e`, Documents advances to the next pending job record after a
successful template archive retry. A paired compiled check verified that
the tab can save two records in order with uninterrupted keyboard access.
Linux passed 1,594 Rust workspace tests, 234 JavaScript tests and 358
compiled Chromium layout and zoom checks. [Template archive queue qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-several-template-job-records)

At `c8875caa`, batch drafting reads and rechecks the exact role before
admission. Chromium at both tested widths skipped a closed role and an
unverified role, then collected the next fictional result. The admitted
draft response was simulated and the listing checks used the compiled
local app. Linux passed 1,595 Rust tests, 237 JavaScript tests, and 358
compiled Chromium layout and zoom checks. [Batch eligibility qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-role-eligibility-before-batch-drafting)

At `a2691945`, selected assessment batches update each job after collection.
The compiled regular view made one full read during a three-role batch.
The earlier build made three. The 100-item simulation reduced 100 full
refreshes to one and kept one assessment in flight. With 5,003 saved roles,
compressed full-response bytes during the batch fell by 898,371 bytes.
Linux passed 1,596 Rust tests, 237 JavaScript tests, and 358 compiled
layout and zoom checks. Hosted Windows passed all five CI jobs and 1,722
workspace tests, with 145 selected browser cases and a byte-verified
encrypted restore. [Selected assessment evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-selected-assessment-refreshes-scoped) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47379112396)

At `2d1413d6`, a reloaded selected-listing batch collects its application
check once and preserves the earlier standalone reference. A tab with an
interrupted listing result can collect its exact task again and open the
saved job. Both recovery paths passed in the compiled browser at 1,280 and
412 pixels. Linux passed 244 JavaScript tests and 358 compiled layout and
zoom checks. [Listing recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-interrupted-listing-inspection)

At `b3f5b108`, single web search can read the saved task after a pending
lookup fails. An incomplete result leaves the same task available through
**Recover search results**. The compiled browser showed the expected
candidate at both tested widths after one start request and two status
reads. Linux passed 245 JavaScript tests and 358 layout and zoom checks.
[Single-search recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-results-from-a-single-web-search)

At `f98d8eb6`, a pending search-plan check leaves newer text, choices and
replacement plans in place. The compiled browser reproduced all three
changes at 1,280 and 412 pixels. Linux passed 245 JavaScript tests and 358
compiled layout and zoom checks. Five focused suites also passed with CRLF
source. [Search phrase evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-manual-search-text-and-newer-phrase-choices)

At `30e0694b`, board discovery continues collecting the same run through
a failed dashboard read. The compiled regular view finished both reports
after a temporary dashboard error. The ranked view finished both reports
with zero full dashboard reads during collection. Linux passed 245
JavaScript tests and 358 compiled layout and zoom checks.
[Board discovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#collecting-board-reports-when-the-dashboard-cannot-refresh)

At `363cb358`, phrase planning recovers an exact task after an interrupted
lookup or an incomplete reply. The compiled foreground check displayed
the original suggestion after one start request and two reads for the same
task. The existing quick-search retry uses the same keyboard control.
Linux passed 245 JavaScript tests and 358 compiled layout and zoom checks.
The compiled app reopened all 102 frozen workspace copies and returned
all 14 attachments with their original bytes. This check scored zero
native cases.
[Phrase recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-phrases-without-starting-another-plan)

At `ce9b99d7`, a phrase result superseded by a profile or instructions
change clears its saved task and asks for fresh phrases. Both compiled
browser widths performed one status read and zero starts. The broader
incomplete-reply path retains its retry. All five CI jobs passed on
`ea5a4be1`, which includes this code. Windows ran 145 selected browser cases,
1,722 coverage tests, 358 layout checks and the encrypted packet restore.
[Superseded plan evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#renewing-a-superseded-phrase-plan) · [Final Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47397881335) · [Final Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47397881144)

At `73f3fd03`, a delayed dashboard response no longer holds the next
board report. The regular view finished all three reports while its first
dashboard response was held. It then combined the two queued refreshes
into one read. Ranked pages completed the same run with zero full
dashboard reads. Linux passed 245 JavaScript tests and 358 compiled layout
and zoom checks. [Slow dashboard qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#delivering-board-reports-during-a-slow-dashboard-read)
Windows at `a6166b7a` passed 145 browser cases and 1,722 coverage tests.
[Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47403247545/job/145286999583) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47403247533)

Through the earlier `f82d9879` checkpoint, a second board submission
during admission stayed in the tab. An incomplete admission triggered
one lookup of the latest run, falling back to the saved earlier ID.
The later `81dbc825` checkpoint supersedes that recovery policy:
preallocated admission follows its own ID, and a previous receipt is
recovered before sending a new start.
[Board admission and recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#admitting-and-recovering-one-board-run)

Through `c751c73e`, Stop keeps the in-flight board report when an earlier
report is queued. The fixture saved and reopened both reports without
starting the third board. The stop control keeps keyboard focus, uses the
current task ID and allows a retry after an incomplete acknowledgement.
[Board stop evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#stopping-board-discovery-after-the-current-fetch)

At `f005f958`, a qualification segment stops before allocating another
case if its inputs change. The runner compares the app and browser hashes
before starting each UI. The paired CPU fixture stopped a two-case segment
after one deliberately unscored receipt and kept it readable by the grader.
The 102 frozen inputs reverified. Native qualification remains at 0 of 84.
[Panel build evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-build-through-a-qualification-segment)

The Windows build job at `0db5ac37` failed in the assessment fixtures.
Its separate browser and coverage jobs passed. At `74dd6569`, the tests
serialize an in-process server's shutdown with fixtures that use the same
assessment slot. The controlled replay kept the assessment available until
the fixture released it. All five Windows CI jobs passed at `398ff86c`,
including the updated assessment test, optimized build and encrypted
workspace restore.
[Assessment fixture evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-assessment-fixtures-isolated-during-server-shutdown) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47414856364)

At `91a7fc9f`, the preparation runner can continue from a finalized case
receipt. The CPU fixture preserved the interrupted receipt, selected the
next held-out case and carried the executable identities into the next
segment. The grader accounted for both receipts with zero native scores.
Windows at `b126a67c` ran the receipt-resume tests in the Python tools
suite, which passed 207 tests with two skipped. The browser job passed
145 tests with four filtered out. Workspace coverage passed 1,723 Rust
tests with 468 ignored. All five CI jobs passed, including the optimized
Windows build, 358 layout checks and encrypted restore.
[Qualification resume evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-qualification-from-a-finalized-receipt) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246419) · [Workspace coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47418246465)

At `3130c84f`, the manual assessment keeps the newer score if an earlier
saved read finishes late. It recovers an interrupted start through the
local owner and retains the exact task when the terminal reply lacks
save confirmation. It checks the recovered job before collecting.
[Manual assessment evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-current-manual-assessment-through-delayed-replies)

The Windows browser job at `a54064bf` passed 143 cases, with two failures
and four filtered out. A fixture socket failed to connect and a separate
navigation reply timed out. The browser crate and its workflow matched
the preceding passing checkpoint. The separate optimized build passed
358 layout checks and restored the encrypted workspace.
[Windows browser result](https://github.com/strmt7/smart-job-seeker/actions/runs/47421429307/job/145350676930) · [Windows build](https://github.com/strmt7/smart-job-seeker/actions/runs/47421429307/job/145350676952)

At `d2aad862`, Stop and Discard can retry the same task after an incomplete
reply. Polling can confirm that Stop took effect before its reply arrives.
Discard keeps the task until confirmation and pauses new Assess actions
while the confirmation is pending. The compiled browser replay exercised
both controls by keyboard at desktop and narrow widths. Linux passed
254 JavaScript tests and 358 compiled layout and zoom checks.
The Windows browser job at `b7020ceb` passed all 145 selected cases,
including the two cases that failed at `a54064bf`. The coverage job
passed 1,723 workspace tests with 468 ignored. All five CI jobs passed,
including the optimized build, 358 layout checks and encrypted restore.
[Assessment control evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#confirming-stop-and-discard-for-the-current-assessment) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47422716163) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47422716043)

At `8380e265`, the preparation grader compares the executable identities
retained by interrupted receipts. The CPU replay accepted two simulated
interruptions on the same build and refused a changed browser in either
receipt order. All 102 frozen inputs reverified. The fixture retained 82
missing held-out receipts and zero native scores.
[Interrupted build evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-the-build-recorded-by-interrupted-qualification)

At `cd8e2a3a`, the grader stages and flushes complete summary JSON before
publishing it. A terminated write left the destination available for
retry. The successful report matched the previous command byte for byte,
and a later run preserved it when asked to publish to the same path.
At `4299a4bf`, the grader's argument and result contracts were expanded.
The executable syntax tree and verified 102-archive release intake
report matched the earlier checks. The hosted Windows tools suite
passed 210 tests with two skipped, including both publication cases
and the interrupted receipt identity case.
[Summary publication evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-a-complete-qualification-summary) · [Windows tools job](https://github.com/strmt7/smart-job-seeker/actions/runs/47425631809/job/145365272770)

At `8a5318d8`, the preparation controller binds the package manifest
before the first case and records the digest of the manifest used to
stage each runtime. A CPU fixture changed the manifest between cases.
The updated controller stopped before allocating another case, refused
to resume on the replacement package and resumed on the original. The
regrader refused a combined report with different package identities.
The Windows tools suite passed 213 tests with two skipped, including
the four package identity cases. The frozen corpus remains at zero
native scores.
[Package identity evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-runtime-package-through-qualification) · [Windows tools job](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772876/job/145376198490)

Windows at `b7c5dc16` passed 1,723 coverage tests with 468 ignored.
Its browser job passed 144 cases and timed out navigating to the
static section-label fixture. The separate release build and encrypted
restore succeeded. At `90ca7c18`, the test opens a local file with the
same assertions for all twelve groups and three rescans. It passed
four runs on pinned Linux Chromium and the hosted Windows browser job
at `79eab0c2` passed all 145 selected cases. Coverage at that same
checkpoint passed 1,723 Rust tests with 468 ignored. All five CI
jobs passed, including the optimized build and encrypted restore.
[Section-label fixture evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-the-static-section-label-fixture-locally) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772900) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47428772876)

All five CI jobs passed at `9e6c5971`. Windows passed 145 selected
browser cases and 358 compiled layout and zoom checks. The optimized
build reopened the encrypted workspace and verified five PDFs and nine
packet files. Coverage passed 1,723 Rust tests with 468 ignored.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47442873539) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47442873711) · [Windows restore job](https://github.com/strmt7/smart-job-seeker/actions/runs/47442873711/job/145424864718)

All five CI jobs passed at `24674905`. Windows passed 145 selected
browser tests and 1,723 coverage tests with 468 ignored. The optimized
build passed 358 layout and zoom checks and restored 14 encrypted
workspace files, including five PDFs and nine packet files.
[Windows build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47440326166/job/145416073816)
[Hosted browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47440326166/job/145416074453) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47440325661)

All five CI jobs passed at `ed9f11d2`. Windows passed 145 selected
browser tests and 1,723 coverage tests with 468 ignored. The optimized
build passed 358 layout and zoom checks and restored the encrypted
workspace, its five PDFs and nine packet files.
[Windows optimized build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47437733226/job/145407109712)
[Hosted browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47437733226/job/145407109782) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47437733217)

All five CI jobs passed at `6facbf9f`. Windows passed 145 selected
browser tests and 1,723 coverage tests with 468 ignored. The optimized
executable passed 358 layout and zoom checks. The encrypted restore
reopened five verified PDFs and nine packet files, including the same draft.
[Windows optimized build and restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47435145611/job/145398278684)
[Hosted browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47435145611/job/145398278593) · [Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47435145493)

All five CI jobs passed at `68a82423`. The Windows browser job passed
145 selected cases. The optimized build passed 358 layout and zoom
checks and restored 14 encrypted workspace files, including five verified
PDFs. The restored draft and nine packet files matched the saved packet.
The coverage run passed 1,723 Rust tests with 468 ignored.
[Hosted coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47431869195) · [Hosted CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47431869009) · [Windows evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#windows-build-and-restore-after-workspace-recovery)

All five CI jobs passed on the `47e1067f` installation run. The Windows
build job checked the reviewed form and export, 90 installed viewports, bundled PDF
and DOCX edits, encrypted workspace restore, interrupted repair and
uninstall. The installed-package check ran under an administrator account.
[Installed CPU package evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualifying-the-installed-cpu-package-and-reviewed-form)

At `5bf5200f`, the CPU checkpoint passed 1,583 Rust workspace tests, with 332 ignored,
and the compiled app passed 358 layout and zoom checks. The JavaScript
suite passed 227 cases, including 178 UI scripts also verified with CRLF
source. The Python 3.13 tools passed 180 with 20 skipped. At `307c90b4`,
the local Chromium suite passed 143 cases with four filtered out, and
the browser crate passed Clippy with warnings denied. Separate local app
fixtures passed the wizard rescan and phone-country recovery. All 408
tracked Markdown files rendered, and Rustdoc generated all 16 crate
references with broken intra-doc links treated as errors.

At `8b03a3aa`, 1,584 Rust tests, 228 JavaScript checks and 358 compiled
layout and zoom checks passed on Linux. The 120,000-role workspace kept
the archived role and reopened the same ranking publication.
First assessment collection now checks and saves the current evidence in
one transaction. A busy reply preserves the completed task for retry. The
route regression refused a task after a competing profile edit committed,
and the browser test reused the same task without a second assessment start.
The Windows CI and coverage runs each passed 1,709 tests, including the
three assessment contention cases. All five standard Windows jobs passed.
[Assessment publication evidence](architecture/SOURCE_AUDIT_2026-11-21.md#keeping-a-saved-assessment-current-through-publication) · [Windows contention and coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774568/job/145074681434) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47342774664)

At `f8f5658e`, corrections to listing metadata now invalidate a saved
assessment even when the edit falls outside the text sent to the model.
The paired tests preserved the model excerpt and retained existing digests
for complete headers. The optimized app reopened all 102 frozen workspaces,
and 1,586 Rust workspace tests passed on Linux. All five standard Windows
jobs passed. Both Windows CI and coverage passed 1,712 Rust tests, including
the encrypted regression for stale assessment metadata. The separate opt-in
workflow passed a reviewed fictional form and an encrypted 120,000-role
workspace, including its archived role and reopened rank publication.
[Listing metadata evidence](architecture/SOURCE_AUDIT_2026-11-21.md#keeping-complete-role-metadata-in-assessment-freshness) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47346137110) · [Form and ranked workspace qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#windows-reviewed-form-and-120000-role-workspace)

At `a13641ce`, an edit to omitted role metadata also expires the preview
for a question from a saved form. The optimized app preserved ordinary
responses and refused the earlier preview before starting a model.
Linux passed 1,587 Rust workspace tests. All five standard Windows jobs
passed, including 1,713 Rust tests, 145 native browser cases, 358 layout
and zoom checks, and encrypted restore of the exact unsent packet. The
separate Windows coverage run also passed all 1,713 tests.
[Saved-question evidence](architecture/SOURCE_AUDIT_2026-11-21.md#expiring-saved-question-previews-after-a-listing-edit) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175547) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47349175498)

All five hosted Windows CI jobs passed at `af8f0fa5`. The workspace
passed 1,708 Rust tests with 468 ignored. The native Chromium job passed
145 tests with four filtered out, and the optimized app passed 358 layout
and zoom checks. The same optimized executable reopened the exact unsent
packet from a relocated encrypted workspace. The installed-package upgrade
below was qualified separately at `85cac3c5`.
[Current Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47336696636) · [Current Windows restore](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#current-windows-build-and-encrypted-restore)

A collected CV or cover-letter draft stays eligible for background storage
when SQLite is busy. The draft review also offers an explicit retry. The
compiled Chromium checks preserved unsaved editor text at both widths and
reported success after checking the exact draft. Reloading also recovered
the same generated draft in all four paired checks. The Windows encrypted
writer test passed at `3ace6524`. Replaying an acknowledged save now reuses
its confirmation and still checks the current job context.
[Draft save workflow and evidence](architecture/SOURCE_AUDIT_2026-11-21.md#retrying-storage-for-a-generated-draft) · [Encrypted-writer qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47315106946/job/144980012473)

All four template redraft actions now use the same request recovery as a new
CV or cover letter. The compiled browser recovered eight interrupted starts
at two widths and preserved the original editor on two explicit refusals.
[Template redraft verification](architecture/SOURCE_AUDIT_2026-11-21.md#recovering-a-redraft-from-a-reviewed-template)

The numeric evidence parser matched 6,196 detections on 1,200 fictional
inputs with 33.6% fewer allocations and reallocations. The document lifecycle
reference now describes the inputs, output and retry boundaries. Borrowed
assessment digest serialization matched the earlier bytes across 60 inputs
and reduced allocations in the isolated encoding and hashing benchmark.
[Parser comparison](architecture/SOURCE_AUDIT_2026-11-21.md#numeric-evidence-parsing-allocations) · [Document lifecycle](architecture/CURRENT_ARCHITECTURE_2026-11-21.md#december-4-generated-document-lifecycle) · [Assessment digest verification](architecture/SOURCE_AUDIT_2026-11-21.md#assessment-input-snapshot)

One module now handles all five draft routes. The compiled comparison
matched all 29 HTTP responses. Compiled checkpoints `00f15b94` and `5bf5200f`
each reopened all 102 seeded workspaces, verified the 14 archived PDFs and
closed every owned listener. Held-out model scores remain at zero.
[Draft route comparison](architecture/SOURCE_AUDIT_2026-11-21.md#draft-endpoint-ownership) · [CPU fixture reopen](architecture/SOURCE_AUDIT_2026-11-21.md#compiled-fixture-seeding-for-panel-runs)

The document walk now parses attributes once per visit. Native Chromium
matched all four paired reports, and the synthetic traversal used 60% fewer
allocations and reallocations. The PDF archive writer also reuses the bytes
it serialized for evidence and the digest it computed for the PDF.
[Document traversal evidence](architecture/SOURCE_AUDIT_2026-11-21.md#reusing-parsed-attributes-in-the-document-walk) · [PDF archive evidence](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-export-collection)

Native form inspection now verifies which control owns a rendered label.
A paired fictional Chromium form corrected five captions and four inferred
required markers while preserving the ten-field order. The 143-case local
browser regression selection passed.
[Native label evidence](architecture/SOURCE_AUDIT_2026-11-21.md#keeping-labels-with-their-native-form-controls)

Reviewed PDF exports now recover their exact saved request after a full app
restart. The LibreOffice comparison created one PDF and one application
record across repeated starts, reopened the exact bytes, and refused an
edited request that reused the ID. Both browser widths retried a temporary
application-record failure against that same PDF and focused the next review
action. The Windows schema 72 to 73 upgrade and installed CPU tooling
checks passed. The workflow completed successfully after its browser retry
passed all 145 selected cases. Both compiled browser widths also reopened
the correct role when the two original admission replies were lost.
[Cold-restart evidence](architecture/SOURCE_AUDIT_2026-11-21.md#reopening-a-reviewed-pdf-after-an-app-restart) · [Windows installation and migration](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#standard-account-upgrade-to-schema-73)

All five Windows jobs passed on `caa6e3cc`. The workspace test step passed
1,687 Rust cases and recorded 468 opt-in cases as ignored. Chromium passed
145 live cases and the optimized app passed 358 actual zoom checks. The
same executable recovered a relocated SQLCipher and DPAPI workspace with
14 files, five PDFs and the exact 14,346,385-byte unsent draft. It verified
nine packet members and returned the same decoded tracker. A missing key
blocked reads and writes without changing the database, and restoring the
key reopened the draft. A second fixture opened a workspace from `c5f6d6ea`
and retained the same profile, five PDFs, nine packet members, exact draft
bytes and tracker. Both restore fixtures closed all owned listeners. The
compiled candidate-view run also passed the encrypted 120,000-job ranking
fixture. At `007bf0ab`, the installed conversion and reviewed-export fixture
also passed. At `862bcb2a`, all five Windows jobs passed with the additional
normal and layout extraction, first-page preview and exact converted PDF
restore. The expanded `bb456844` run passed all five jobs with preview replay
and both installed template edits. It verified their original files, the
expected output formats, and both terminal replays. This run exercised the
exact `bb456844` build. Later CPU changes have separate Linux receipts.
Held-out model scoring remains open.
[Exact Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47211498979) · [Build and recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/47211498979/job/144629810155) · [Browser cases](https://github.com/strmt7/smart-job-seeker/actions/runs/47211498979/job/144629809648)
[Completed installed document checks](https://github.com/strmt7/smart-job-seeker/actions/runs/47236760457/job/144717811917) · [Completed installed edit qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47241155180/job/144732764225)

All five Windows jobs also passed at `887f836d`. One fixture reopened a
reviewed form beside an unreadable document entry and staged the exact PDF
advertised by the review context. Another fixture restored 14 encrypted
workspace files from the previous schema. It verified all five PDFs, nine
packet members and the exact 14,346,385-byte unsent draft. Three owned
listeners closed in the restore check. [Windows form and previous-schema restore](https://github.com/strmt7/smart-job-seeker/actions/runs/47289431750/job/144893984651)

All five Windows jobs passed for `ca3e5961`, which includes application
checkpoint `a11469e1`. The installed package verified the pending conversion
source ID and reopened the same converted PDF after restore. Its optimized
binary also verified 4,051 attempts across 82 history pages. The compiled
Linux checks below cover later source changes. [Windows package and history qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47248873082/job/144759105242)

Two later push runs failed strict Clippy on an unused `mut` in the
document-library regression. The `7de7b105` checkpoint removed it, and push
run `47282243107` passed strict Clippy. Two earlier browser jobs each
passed 144 cases but failed to connect a fictional loopback fixture socket.
The opt-in run at `ca3e5961` passed the browser job on the same source as
one of those observations. [Current Windows push](https://github.com/strmt7/smart-job-seeker/actions/runs/47282243107) · [Offline fixture result](https://github.com/strmt7/smart-job-seeker/actions/runs/47248872322/job/144759095299) · [WebSocket fixture result](https://github.com/strmt7/smart-job-seeker/actions/runs/47250324993/job/144764102664)

One Windows browser run stopped on a private-profile sharing violation
after 143 cases passed. At `025dbd73`, shutdown retries only Windows
sharing and lock violations within a 750 ms window, rechecking the owned
directory before removing it. The Windows library target checked, 16 Linux
transport cases passed, and a local Chromium shut down and removed its
profile. All five Windows CI jobs passed. The 144-case real-browser job
included normal shutdown and removal of the owned profile. The native unit
suite separately confirmed recovery after a brief file lock and reporting
of a persistent profile removal error.
[Windows observation](https://github.com/strmt7/smart-job-seeker/actions/runs/47177056345/job/144505694083) · [Candidate CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47186218598) · [Windows unit suite](https://github.com/strmt7/smart-job-seeker/actions/runs/47186218598/job/144538790820) · [Windows file-sharing errors](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--0-499-) · [Rust directory removal contract](https://doc.rust-lang.org/std/fs/fn.remove_dir_all.html)

Separate Windows jobs still exposed intermittent timing failures. At
`d6b3fc26`, 143 cases passed and one could not confirm root-process exit
after the job emptied. At `2155cacc`, 142 cases passed and two loopback
navigations timed out, also leaving root exit unconfirmed. The separate
dispatch at the same `2155cacc` source passed all 144 browser cases. The
first browser job at `3c1f5970` passed 143 cases and timed out navigating
the fictional radio-group page before its assertions. The browser job at
`cf0234a9` used the unchanged driver and passed that case and all 144 checks.
The retry at the original `3c1f5970` source also passed all 144 browser cases,
including the radio fixture. Keep the sharing-lock result separate from these
timing observations. For a recurrence, record the navigation deadline,
borrowed process wait, original process identity observations and last job
membership before changing the timeout or cleanup policy.
[Root exit failure](https://github.com/strmt7/smart-job-seeker/actions/runs/47182136313/job/144524007537) · [Navigation failures](https://github.com/strmt7/smart-job-seeker/actions/runs/47184539174/job/144532729825) · [Same-source passing job](https://github.com/strmt7/smart-job-seeker/actions/runs/47184565554/job/144532836751) · [Radio-group navigation timeout](https://github.com/strmt7/smart-job-seeker/actions/runs/47197498257/job/144579583850) · [Radio-group retry](https://github.com/strmt7/smart-job-seeker/actions/runs/47197498257/job/144604969277) · [Passing driver comparison](https://github.com/strmt7/smart-job-seeker/actions/runs/47199376623/job/144586401108) · [Windows job objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects)

At `c8e88d02` the Windows encrypted-export race fixture returned SQLite
`database is locked` for a competing export. The candidate at `3c1f5970`
takes the exclusive source transaction before attaching and reading the
schema. SQLite documents that promoting a previously acquired read lock
can bypass the busy handler to prevent deadlock. The output still publishes
atomically without overwriting an existing destination. Linux passed 135
SQLCipher store cases, including a committed WAL row while the writer stayed
open. The competing-export case passed 30 Linux repeats on each build.
Those repetitions did not reproduce the original Windows failure. The
candidate passed its Windows workspace test step, which includes both the
competing export and the committed WAL row fixture.
[Windows failure](https://github.com/strmt7/smart-job-seeker/actions/runs/47190804700/job/144555458816) · [Candidate Windows tests](https://github.com/strmt7/smart-job-seeker/actions/runs/47197498257/job/144579583748) · [SQLite busy-handler contract](https://www.sqlite.org/c3ref/busy_handler.html) · [Export implementation](../crates/waypoint_store/src/sqlcipher.rs)

## What changed for a job seeker

| Workflow | Implemented and exercised | Limit that affects use |
| --- | --- | --- |
| Find and return to a role | Archiving is reversible and preserves shortlist stage, application history and exact saved files. A stale tab must refresh before it can reverse a newer choice. The focused role and keyboard action survive list changes. | Public retrieval can still miss a vacancy. A listed application URL needs a current role-specific check. |
| Compare overlapping vacancies | A job seeker can compare any two saved jobs, then open the kept listing and its application records directly from a confirmed match. The chosen keeper reopened correctly for all five missed pairs in the fictional cohort. | Automatic comparison still proposed 47 of 52 known same-vacancy pairs and 39 of 52 separate postings in that cohort. |
| Import an employer board | Jobs, listing revisions, source observations, routes and run progress commit in one transaction. A content or employer-name change preserves the saved job when its publisher identity still agrees. The completion report reopens after restart. | Earlier reports can lack the parsed and rejected counts needed to verify that a board returned no listed jobs. Ambiguous publisher IDs need review. |
| Check a saved Jobicy listing | A user-initiated batch keeps the selected role and other saved listings current with Jobicy's public status endpoint. The app shows confirmed closure and unverifiable listings outside Active, retains the original application stage and history, and refreshes the open detail when ranked paging detects a change. | The provider's observation has its own check time. Verify the employer application route separately. |
| Check where a remote job can be done | Jobicy's published eligibility can resolve an exact requested location. The selected job names the publisher as the evidence source. | Ambiguous or unconfirmed locations stay visible for review. Work authorization remains a separate requirement. |
| Inspect advertised pay | Jobicy and Lever ranges retain their amount, period and currency. Ashby compensation retains the publisher’s tier, component and currency, including bonus and equity. The optimized Windows executable reopened all 114 jobs from three live Ashby boards. | Ambiguous period, pay category, gross/net basis and geographic eligibility still require review. |
| Resume an email suggestion | The composer opens the selected role and its PDF list even when the dashboard exceeds its size limit. The user must choose to copy the suggestion into the message. Two compiled browser journeys downloaded the expected unsent email and exact PDF. | Unused suggestions have a ten-minute in-process replay window. Saved unsent email files persist in the application record. |
| Continue a document batch | Each new document uses the saved role's current preparation eligibility. The batch records a skip and moves on if the role is archived or its listing is closed or unverified. A lost start reply keeps the role and request ID for recovery. | The CPU comparison simulated the eligible draft response. Installed qualification still needs a reviewed local model and final document review. |
| Decide whether a role fits | A score can be traced to a listing excerpt and a reviewed candidate fact. The panel verifies each supported or contradicted row against the native review request, exact pair and verdict, including any reconciliation. | Historical native trial scored 57% and 50% on two inventory cases whose expected score was 79%. Neither passed and three of the five cases remained unassessed. |
| Reopen a past application | History keeps its page order as new attempts arrive. A user can return to an earlier review for the selected PDF, even after many reviews of other files. | A scan that reaches its I/O or time budget reports incomplete coverage. A fresh complete scan can replace the cached order. |
| Prepare and inspect PDFs | Native rendering exposes saved form values and annotation coverage. A text edit is checked against the original's rendered pages. A 50-page French sample isolated a changed page at page 29. | Readable text extraction and a valid PDF do not establish factual accuracy. Final CV and letter still need an installed model and full visual review. |
| Save the job record for a template edit | If the edited files are already saved, **Retry saving template job record** uses their exact saved bytes and the original edit ID. Documents restores the latest pending receipt after app restart and offers the next one after a successful retry. | The receipt begins when the edited files are published. Changed context and partial records require review. |
| Reuse reviewed form advice | Retrieval, mapping and the last pre-entry check account for expiry, changed advice and competing reports. Only the selected batches that actually contributed to a prompt affect its freshness. | Acceptance requires a measured benefit on unfamiliar forms. Expired and revoked material stays in history. |
| Prepare a role-specific email | Saved-contact use rechecks the full current listing, including reuse of its URL for a different vacancy. The app can reopen the exact unsent MIME file from history. A compiled case retained five PDFs in a 14,346,249-byte email. | Delivery is outside the product workflow. A reviewed recipient and an identical archive establish the preparation outcome. |
| Recover a workspace | The cold-backup tool locks a closed workspace, verifies every member, and restores into a new directory. The compiled app recovered an archived shortlist entry, a candidate fact, two PDFs, an attempt and its exact draft with the original folder offline. | The supported Windows proof uses SQLCipher and the original account's DPAPI key. Recovery after losing that account or computer needs a separate design. |

[Workspace and storage](RUNTIME_SETUP.md) · [Architecture decisions](ARCHITECTURE_REVIEW_2026-12-01.md) · [Fit grading protocol](g1/FIT_PANEL_PROTOCOL_2026-11-23.md) · [Saved-form evaluation](FORM_EVALUATION.md)

## Research that changed the work

| Research question | Consequence for the product | Primary source |
| --- | --- | --- |
| How should a long-running ranking distinguish a retry from a new request? | Associate the monitor with the original operation and require a matching binding on an identical retry. Use the existing link-ranking admission identity pattern before the first control-ranking send. | [Microsoft Azure REST API guidelines](https://github.com/microsoft/api-guidelines/blob/vNext/azure/Guidelines.md#long-running-operations) · [Control ranking qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#control-ranking-and-location-ownership) |
| How can an answer start survive a missing acknowledgement? | Assign the identity before sending the request. Read status under that identity and reuse a retained admission only for the original review, field and inputs. | [Google AIP-155 request identification](https://google.aip.dev/155) |
| How should the browser handle a missing form close acknowledgement? | Read the review owner again. Preserve the exact job and session until the owner confirms the state. Require an acknowledgement before starting a visible handoff. | [HTTP idempotent methods and retries](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2) |
| What confirms that the next form review can start? | Validate the review state and the identifiers it requires before enabling the queue. Replay an empty reply and an active reply missing the session, then verify that a retry returns the exact existing review. | [OpenAPI 3.2 discriminator](https://spec.openapis.org/oas/v3.2.0.html#discriminator-object) · [JSON Schema conditional validation](https://json-schema.org/understanding-json-schema/reference/conditionals) |
| What compensation did the publisher actually specify? | Three Ashby feeds supplied 235 tiers, 510 tier-specific components and 180 summary components. Twelve individual Greenhouse responses exposed seven published ranges and five empty arrays. Two Discord ranges explicitly described on-target earnings. | [Matched public board evidence](g1/BOARD_SALARY_2026-12-02.md) · [Greenhouse Job Board API](https://docs.greenhouse.io/job-board.html) |
| How do other products help users focus on current applications? | Implemented reversible archiving with a separate visibility revision. A stale tab cannot discard a more recent choice. Check retained stage, history, packet and keyboard focus together. | [Teal application tracking](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications) |
| What does it mean to collect materials for one application? | Huntr keeps a tailored résumé, letter and follow-up with the job. JobOps describes tracking the résumé version alongside the role, stage and next action. Compare how quickly a candidate can find the exact prior version after an interruption. Verify the resulting files and recipient independently. | [Huntr application packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets) · [JobOps workflow](https://jobops.app/open-source-job-search) |
| What should a reviewed export comparison measure? | Teal documents PDF export with the associated resume and job-match context. Huntr documents job-linked packets. Reactive Resume documents several portable formats. Use one fictional role and reviewed text across products. Count published PDFs and application records after each interrupted action, compare reopened PDF bytes with the original published file, and record where the keyboard retry returns focus. | [Teal export guide](https://help.tealhq.com/en/articles/9519151-export-your-resume-cover-letter) · [Huntr application packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets) · [Reactive Resume formats](https://rxresu.me/) |
| Which local workflows already overlap with Smart Jobseeker? | JobOps documents self-hosted search, tailoring, tracking and applicant-owned submission. Career Ops documents local tracking and tailored PDFs citing the base CV. Compare the time to verify a changed listing, explain a score with an exact source excerpt, recover a reviewed packet, and resume after interruption. Keep equivalent input and independently checked artifacts for every scored workflow. | [JobOps workflow](https://jobops.app/open-source-job-search) · [Career Ops documentation](https://github.com/career-ops-hq/career-ops-docs/blob/main/content/docs/introduction/what-is-career-ops.mdx) |
| How should users carry work between installations? | Reactive Resume documents PDF, Word and reimportable JSON alongside its job tracker. Smart Jobseeker now measures exact PDF and application history recovery on the original Windows account. A future study should measure portable resume text separately from exact application packet recovery across accounts. | [Reactive Resume](https://rxresu.me/) |
| How should a form correction survive a delayed page read? | Keep the current value and the proposed answer visible together. A change to the selection, answer or approval state invalidates the corresponding read. Announce the reason without moving keyboard focus. | [W3C input assistance](https://www.w3.org/WAI/WCAG22/Understanding/error-prevention-legal-financial-data.html) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) |
| What does useful data portability cover? | Huntr describes multiple CSV exports by record type. Teal describes job-tracker reports and an active-job download. OpenResume describes local résumé import. Compare a future tracker export on saved job IDs, revision, archive status and supported source fields, and test exact application packets separately through the existing restore. | [Huntr board export](https://help.huntr.co/en/articles/11757717-download-export-your-board) · [Teal dashboard](https://help.tealhq.com/en/articles/9524944-exploring-the-dashboard) · [OpenResume import](https://www.open-resume.com/resume-import) |
| How do other products explain a match? | Teal documents included and missing résumé keywords alongside the source description. Huntr documents weighted qualification and responsibility alignment. Compare how easily a candidate can verify a cited claim, correct a false match and tell when the listing or candidate evidence changed. Keep candidate evidence, job requirements and preferences individually inspectable. | [Teal Job Matcher](https://help.tealhq.com/en/articles/12060992-using-the-job-matcher) · [Huntr Job Match Score](https://help.huntr.co/en/articles/12241684-job-match-score) |
| What does a browser autofill product ask applicants to verify? | Simplify describes filling from a profile, applicant review and automatic tracking. Test the Smart Jobseeker workflow through a distinct final review, exact attachment verification, interruption and cold reopen. Score the observed result before recording a successful preparation. | [Simplify Copilot](https://simplify.jobs/copilot) |
| Can the same listing address identify a different vacancy? | Bind downstream use to the observed listing revision, source and role. Recheck a prepared contact at the moment of use. Keep the historical observation if a new response changes the evidence. | [HTTP validators](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.8) · [W3C provenance](https://www.w3.org/TR/prov-dm/#concept-entity) |
| Can an opening reference identify a vacancy? | Stripe published one opening-ID reference across 757 postings for 727 distinct internal jobs. Other sampled Greenhouse boards also exposed distinct post IDs for one internal job. Keep the public posting ID, treat the reference label as guidance and qualify same-board internal IDs before using them as additional review evidence. | [Greenhouse public API](https://docs.greenhouse.io/job-board.html#list-jobs) · [Matched board sample](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-greenhouse-requisition-references-out-of-duplicate-suggestions--3-december-2026) |
| Is a remote listing closed after it leaves the feed? | Use Jobicy's point-in-time status for saved IDs. Aged-out jobs can still be active. A confirmation of closure and an inability to confirm public availability have separate labels. | [Jobicy batch status](https://jobicy.com/jobs-rss-feed#japi-status-check) |
| Does a remote flag include hybrid work? | Ashby's summary flag includes hybrid. Use the explicit workplace type when available and reopen ambiguous legacy observations for review. Keep geographic eligibility separate from workplace mode. | [Workplace-mode evidence](g1/WORKPLACE_MODE_2026-12-02.md) |
| Would another remote feed add coverage? | Across `data engineer`, `product designer` and `accountant`, no exact company-title key was shared by both feeds within a query. Some Himalayas keys repeated within a response and a Jobicy page returned 15 of 20 requested rows. The design needs source-specific expiry, publisher identity and the required application link. | [Remote-source comparison](g1/REMOTE_SOURCE_COMPARISON_2026-12-02.md) |
| How do dense controls affect document work? | The three document actions now create at most 52 native options. A retained current selection and keyboard focus were checked at two widths over the same 20,000 saved roles. | [Browser DOM and interactions](https://web.dev/articles/dom-size-and-interactivity) · [Native fieldset](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/fieldset) |
| How can a history page remain stable during concurrent edits? | Publish the ordered IDs in one transaction and seek by ordinal within that revision. Recheck the archived evidence on read. | [SQLite transactions](https://www.sqlite.org/lang_transaction.html) · [SQLite scrolling queries](https://www.sqlite.org/rowvalue.html#scrolling_window_queries) |
| Which form inputs actually support native text-length constraints? | Keep `minlength`, `maxlength` and `pattern` bound to the supported control kinds during projection. Preserve the observed numeric limits, select prompt and choice order independently. Check exact browser observations on multilingual and repeated sections. | [HTML input attributes](https://html.spec.whatwg.org/multipage/input.html#attr-input-maxlength) |
| Which Python can support an offline installation? | Python's embeddable distribution keeps third-party packages with the enclosing application. The setup worker can verify and reuse the exact packaged interpreter and its PDF dependencies. The installed qualification now replays the setup result and checks that it identifies that executable. | [Python embeddable package](https://docs.python.org/3.13/using/windows.html#the-embeddable-package) |
| What must a failed local setup preserve? | Keep verification, runtime publication and activation distinct. A failed pointer replacement now removes only the candidate directory and allows the same ID to retry. Check use of packaged tools and failure with a missing artifact as separate outcomes. | [Atomic temporary-file publication](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist) · [Microsoft offline installation guidance](https://learn.microsoft.com/en-us/visualstudio/install/install-visual-studio-in-offline-environment) |
| What should an independent evaluator inspect? | Keep truth outside the model input. Score the actual native output, exact field and artifact evidence. Explicitly count interruptions and missing receipts. A synthetic fit case with a numerically correct score and an opposing reviewer verdict reproduced a false pass in the previous grader. | [Inspect scorers](https://inspect.aisi.org.uk/scorers.html) · [Evaluation logs](https://inspect.aisi.org.uk/eval-logs.html) |
| How should we measure prompt efficiency? | Follow the rendered template and measure the runtime's prompt and completion counters. Evaluate cold runs and common-prefix reuse separately. Record whether valid output still cites the same evidence and reaches the intended review state. | [llama.cpp server usage and cache behavior](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) · [Native usage validation](../crates/waypoint_inference/src/llama_cpp.rs) |
| How should a growing document library handle browser rendering and keyboard focus? | Bound rendered card count independently of metadata size. Keep the chosen filters, announcement, page order and open preview working when focus moves between controls. Measure the affected part of the DOM with the same saved input. | [Chrome DOM size guidance](https://developer.chrome.com/docs/performance/insights/dom-size) · [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html) |
| How should a document conversion recover an interrupted start? | Reserve the exact source and browser operation before POST; match scope before publication and recover a durable saved PDF after reopen. Keep explicit pending recovery and unchanged source comparison. | [Azure operation identifiers](https://github.com/microsoft/api-guidelines/blob/vNext/azure/Guidelines.md) · [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html) · [Durable conversion qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf) |
| How should the workspace respond to an unreadable document row? | Keep the readable records and report an exact count of unavailable metadata. Expose it as a status message when a newer library response applies. Preserve the error when the database query fails. | [SQLite data types](https://www.sqlite.org/datatype3.html) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) |
| What can a template archive retry safely recreate? | The archive claims one directory using the edit ID. Rust's exclusive directory creation leaves an existing attempt in place. The Documents status reports which phase completed without requiring focus. | [Rust directory creation](https://doc.rust-lang.org/std/fs/fn.create_dir.html) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Understanding/status-messages.html) |
| Which edit data must survive an interrupted archive write? | Commit the edited files and the retry receipt in one SQLite transaction. Reopen the exact receipt and confirm an existing archive before acknowledging it. | [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html) · [Template edit receipt](../crates/waypoint_store/src/template_edit_receipts.rs) |
| Where should keyboard focus go when another template archive is pending? | Keep the user on the same retry action if it still applies and disabling the control moved focus to the page body. Preserve focus the user moved elsewhere. Verify consecutive retries with a real browser. | [W3C focus order](https://www.w3.org/WAI/WCAG22/Understanding/focus-order.html) · [Keyboard retry evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-several-template-job-records) |
| When should a saved draft batch begin work for the next role? | Read preparation eligibility by saved ID, then check it again inside the snapshot used to admit the draft. A definitive availability refusal can advance the saved batch. An interrupted start keeps its original request for recovery. | [Jobicy batch status](https://jobicy.com/jobs-rss-feed#japi-status-check) · [SQLite transaction isolation](https://www.sqlite.org/isolation.html) |
| How much workspace data should an assessment completion refresh? | Apply the collected result to its owning job and verify pending roles using scoped reads. Measure refresh counts alongside ordered collection and visible status. | [TanStack mutation-response guidance](https://tanstack.com/query/latest/docs/framework/react/guides/updates-from-mutation-responses) · [Matched batch results](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-selected-assessment-refreshes-scoped) |
| When can a PDF extraction match while the visible glyph differs? | Check the selected byte against a standard font's glyph assignment before writing. Retain the separate render, bounds and text verification. The visual review still applies to every accepted output. | [pypdf extraction guidance](https://pypdf.readthedocs.io/en/stable/user/extract-text.html) · [PDF specification archive](https://pdfa.org/resource/pdf-specification-archive/) |
| When should a completed archive read replace the saved page order? | Carry the revision observed before scanning. Reserve the writer for a changed order and compare the observed revision before updating all ordinal rows. Keep reuse read-only when the order still matches. | [SQLite transaction isolation](https://sqlite.org/isolation.html) · [History publication evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-newest-published-application-history-order) |
| How do current skills taxonomies cover multilingual and technical terms? | ESCO v1.2.1 describes 13,939 skills in 28 languages. O*NET 31.0 lists occupation-linked technology skills. Evaluate any future reviewed alias mapping against independent positive pairs, ambiguous pairs and locale variants. Keep the saved phrase and original evidence visible for every match. | [European Commission ESCO](https://esco.ec.europa.eu/en/about-esco/what-esco) · [O*NET 31.0](https://www.onetcenter.org/database.html) |
| When is a copied database sufficient for recovery? | Refuse a live workspace and residual journal files. Verify a fresh, complete file copy, retain the key and securely reopen the relocated workspace using the same account. | [SQLite WAL files](https://www.sqlite.org/wal.html#the_wal_file) · [SQLite snapshot behavior](https://www.sqlite.org/lang_vacuum.html#vacuuminto) · [Windows DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) |
| Can a user keep the model on a second drive? | Windows hard links require the same volume. The qualification tools now copy to the test volume when needed, verify the copied files against the catalogue and remove an incomplete revision before retry. | [Microsoft hard links and junctions](https://learn.microsoft.com/en-us/windows/win32/fileio/hard-links-and-junctions) |

The December 4 source recheck confirmed JobOps' self-hosted search,
tailoring and tracker, and Huntr's job-linked resume, letter and follow-up
packet. Career Ops documents local evaluation, tailoring and tracking,
with submission left to the applicant. The rendered page failed the source
check, so the wording was verified against its repository Markdown.
Use a single fictional job and the same reviewed replacement across workflows.
Record the printed text and PDF size before interruption. After reopening,
count the job records, compare reopened document bytes and record the
manual steps needed to finish review. Score the final packet against the
same expected role, original, edited file and review status. Record time
to a correct packet and count incorrect ready states.
[JobOps workflow](https://jobops.app/open-source-job-search) · [Huntr application packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets) · [Career Ops source](https://raw.githubusercontent.com/career-ops-hq/career-ops-docs/main/content/docs/introduction/what-is-career-ops.mdx)

## Verification completed on CPU

| Check | Result and scope |
| --- | --- |
| Template edit recovery | The compiled DOCX and PDF edits recovered their exact job records after app restart. An interrupted receipt update reopened the existing archive. A forced exit and concurrent collection on the latest build also preserved the published file IDs. [Recovery and interruption results](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-published-template-edit-after-app-restart) |
| PDF glyph mapping | The app requires manual review for a conflicting standard glyph. Its two accepted controls retained the same output bytes across builds. The five PDF Python suites and four opted-in local document tests passed. [Matched PDF edit results](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-the-visible-glyph-for-a-pdf-replacement) |
| Previous encrypted workspace | Windows opened the snapshot from schema 73 with the schema 74 candidate and verified the tracker, five PDFs, nine packet files and the saved unsent draft. [Native cross-version qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47359419708/job/145132622854) |
| Latest Windows CPU bundle | The installed package verified preview replay, both extraction modes, conversion, reviewed DOCX and PDF edit replay and a reviewed export. It passed 90 viewport cases, repair and uninstall. [Installed CPU tool qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47364720345/job/145151292767) |
| Earlier ranked-page and keyboard checkpoint | Linux passed 1,550 Rust tests, zero failed and 332 ignored in 43 sections at `a196bce8`. At `9e3d947a`, all 198 JavaScript cases and 358 Chromium zoom cases passed. The Windows `734f3ff6` keyboard check passed 358 actual zoom cases and all three dividers. [Windows keyboard evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/47128313126) |
| Large document library | At `4de7cc8c`, the first page for 5,001 documents mounted 50 cards and 575 card elements, down from 5,001 and 57,514. The complete library response, filtered order and exact PDF preview and download checks passed at both candidate widths. [Document library qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-a-large-document-library) |
| Profile template choices | At `502da8b0`, a scoped library refresh and a dashboard refresh kept all 3,338 option nodes per selector at both browser widths. A removed template retained its selected ID and reopened under its restored filename. Unsaved profile edits survived. [Template selector qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-profile-template-choices-across-refreshes) |
| Duplicate review across Unicode encodings | A composed and decomposed French title now reach the same proposal from either saved listing. The original 104-case cohort retained the same 86 proposals, exact reasons and archived draft bytes. [Unicode duplicate qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#comparing-canonically-equivalent-role-names--3-december-2026) |
| Requisition evidence from public boards | The compiled before/after comparison of 36 distinct internal jobs from one Greenhouse board reduced pending comparisons from 630 to four. A genuine shared requisition and the original 104-case outcomes survived. [Greenhouse qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-greenhouse-requisition-references-out-of-duplicate-suggestions--3-december-2026) |
| Archived requisition correction and held-out duplicates | A historical Greenhouse reference became a verified identifier on the same archived, shortlisted job and survived restart. Across five boards, review found 23 of 25 related pairs and also proposed all 21 purposely selected same-title pairs with distinct internal IDs. The sample had zero automatic decisions. [Correction and sampling method](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#archived-correction-and-held-out-related-postings) |
| Exact saved listing with canonically equivalent wording | The compiled manual intake reopened the same job after a composed/decomposed title and employer match, kept the original wording, and refused the distinct accent-free title. The Greenhouse pay parser also kept its exact posting and address checks. [Identity comparison evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#same-listing-text-in-two-unicode-forms) |
| Requisition retention after a board refresh | The workspace retained the known requisition through a reference-only refresh and an updated description. An explicit new requisition replaced it. A different role title with an omitted requisition cleared the earlier identifier. The exact archive and shortlist state survived. [Refresh evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#requisition-recovery-across-board-refresh) |
| Board-reported identity in duplicate review | All 46 held-out pairs showed the correct shared or distinct underlying job evidence in both directions. All 92 public postings survived cold reopen. All 104 earlier cases kept the same proposals and reasons. Schema 67 preserves the original review revision on upgrade and invalidates a stale choice when publisher evidence changes. [Board identity qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#board-reported-job-identity-in-duplicate-review) |
| Related Greenhouse postings for explicit comparison | Both browser widths walked the same 17 posts in two pages and refused stale publisher evidence. The two missed related pairs from the five-board holdout now appear for comparison, with zero new suggestions among 21 same-title pairs with distinct board jobs. A 120,000-post workspace returned an exact 53 matching IDs in four pages. [Related posting evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-other-postings-for-the-same-board-job) |
| First board refresh of a manually saved listing | The first Greenhouse observation and a later EU address move kept one archived, shortlisted job, its saved notes and its exact unsent draft. An inconsistent listing address was refused. An unsuccessful refresh receipt rolled back its identity binding. [Manual listing recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#refreshing-a-manually-saved-greenhouse-listing-in-place) |
| Greenhouse tracking and ambiguous saved links | One `gh_src` variant is matched to its existing application and kept as the real application route. A different meaningful query remains separate. Two plausible saved links preserve both histories and appear in the unresolved count. [Tracked posting qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-attribution-on-a-tracked-application-link) |
| Browser zoom and workspace reflow | One Windows run observed a desktop column extending beyond the 320 CSS pixel viewport at 400% zoom. CSS now applies the one-column width before the resize handler runs. The older Linux build failed a deterministic reproduction. The updated build passed 358 actual zoom and 90 geometry cases. [Reflow qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reflowing-the-workspace-during-browser-zoom--3-december-2026) |
| Ranked reload at 120,000 jobs | After an oversized read, the opened ranked view reopens directly in the same tab. Both widths made zero repeat full requests and kept the exact selected role. An explicit successful full retry restored the full view in a separate small-workspace case. [Ranked reload qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-ranked-pages-without-another-oversized-read--3-december-2026) |
| Pending automatic estimate at the response limit | Both widths retrieved an interrupted task and a second task recovered from intent after reload. Each made one full ranked request total and started zero model tasks. [Fit recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-pending-automatic-estimate-from-ranked-pages) |
| Saved assessment batch at the response limit | Both widths collected the in-flight result, reopened paused progress after reload and resumed the exact saved selection. Each skipped the archived job, made one full-ranked request total and intercepted one fictional assessment request. [Batch recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-previously-saved-fit-batch-from-ranked-pages) |
| Keyboard pane sizing | The main, library and PDF/text dividers passed keyboard minimum, maximum, focus and saved preference checks. The compiled Linux geometry and actual browser-zoom suites passed all 90 and 358 cases. [Keyboard divider qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resizing-workspace-panes-with-the-keyboard--3-december-2026) |
| Job tracker download at 120,000 jobs | An independent parser matched every exported ID, title, stage and archive flag at both widths. The Linux and encrypted Windows runs returned the same complete payload after restart. A separately oversized real response returned a typed error before any file body. The optional Windows run stopped later at keyboard verification. [Export qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#measuring-the-shape-of-a-portable-job-tracker--3-december-2026) |
| Form rescan with repeated captions | Chromium distinguished the required résumé field from the optional multi-file cover-letter field on an actual local page. The compiled workspace displayed the replacement despite a shared caption. It returned keyboard focus to the new review and respected focus moved to another control. [Native and compiled rescan](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reviewing-changed-fields-after-a-rescan--3-december-2026) |
| Saved review for a form attachment | The form and email share linked PDF review state. Both widths retried the current lookup, kept the correct finding after a delayed response, sent the exact acknowledgement and saved filename to an intercepted request and left Attach disabled after clearing selection. [Form attachment qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-a-linked-pdf-review-in-a-form--3-december-2026) |
| Native HTML form ownership | The reader separates same-name choices owned by different forms and groups same-name choices with no form owner in the same document. A native group spanning visual containers appears as one required question for manual review. The 53-case Linux form cohort passed at the earlier checkpoint and all 13 radio cases passed after the ownerless-group fix. The fictional fixtures recorded zero submissions. [Form ownership evidence](FORM_INTELLIGENCE_RELEASE_PLAN.md#native-form-ownership--2-december-2026) · [Hosted cross-container check](https://github.com/strmt7/smart-job-seeker/actions/runs/47066222632) |
| Ranked workspace at 90,000 jobs | Chromium at 1,280 and 412 pixels reopened exact active and archived jobs. Every row and sort agreed with the two baseline partitions. The shared response removed 7,978,674 decoded bytes on the 50,000-job workload. The 120,000-job case still reaches the 64 MiB decoded limit. [Ranked evidence comparison](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-repeated-evidence-across-ranked-rows) |
| Documents at 120,000 jobs | The library reopened at both widths and downloaded the exact saved PDF. An upload refreshed metadata in 301 bytes. The independent 50-role pages retained an archived selection after another session edited the archive. Both widths opened the same saved document check from the exact selected role. [Library workload](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-document-library-independently--3-december-2026) · [Role pages](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#seeking-document-role-pages--3-december-2026) |
| Selected job at 120,000 jobs | Both widths used one scoped read for the exact archived role, its original listing, description, manual review and history. A separate full comparison retained the order and evidence for 52,318 ranked rows, including 7,558 excluded jobs. [Selected job and ranking comparison](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-saved-job-details-at-the-response-limit--3-december-2026) |
| Archive and restore at 120,000 jobs | Both widths refused a stale restoration with a real HTTP 409, kept focus on the current action and preserved the shortlist stage through archive, restore and cold reopen. Only startup made a ranked request. [Scoped visibility check](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#archiving-and-restoring-a-selected-job-at-the-response-limit--3-december-2026) |
| Profile and template at 120,000 jobs | Both widths loaded the profile in a 670-byte read, exercised a real concurrent save conflict, kept the local edits and saved the other editor's surname. The template row and filtered view agreed, and fresh apps reopened the final profile and template. [Profile recovery and keyboard check](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#editing-personal-details-at-the-response-limit--3-december-2026) |
| Qualifications and preparation at 120,000 jobs | Both widths added and corrected qualifications, prepared a draft for the selected role, and reopened the same draft after reload. A delayed job-restoration response preserved the newer selection. [Qualification edits](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#maintaining-qualifications-at-the-response-limit--3-december-2026) · [Application reload](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-the-selected-application-after-reload--3-december-2026) |
| Template editing at 120,000 jobs | The editor retained a linked job while searching, saved a real PDF edit to the newly selected job, and refreshed the document library independently. Both widths verified the edited text and original PDF bytes. [Template editor qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#editing-a-template-for-a-saved-job--3-december-2026) |
| Duplicate review at 120,000 jobs | Both widths showed the exact archived counterpart and its source address, confirmed the pair and opened the kept listing. The same decision reopened in a fresh process. Only startup requested the ranked list. [Duplicate review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#comparing-saved-jobs--3-december-2026) |
| Application review queue at 120,000 jobs | Both widths retained order, ignored an older response after a skip, and refused to start inspection for a job archived in another session. Queue replies were 220 to 543 bytes. Clearing the queue returned keyboard focus to the application heading. [Queue qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-the-application-review-queue--3-december-2026) |
| Queueing from the selected application | At 120,000 jobs, both widths added two shortlisted roles, reopened them in order after reload, and removed the intended role. Keyboard focus stayed on the queue action. [Queue population qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adding-selected-jobs-to-the-form-review-queue--3-december-2026) |
| Malformed form-inspection recovery | The compiled app cleared a saved JSON `null` pointer, reopened the queue, and retained its exact remaining job after a skip and reload at both widths. The browser started no inspection. All 198 JavaScript cases passed. [Inspection pointer qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#repairing-a-saved-form-inspection-pointer--3-december-2026) |
| Manual job entry during collection growth | A running workspace grew from 90,000 to 120,001 jobs. Both widths confirmed the save and reopened the exact job. Re-entering the listing added its requisition ID to the same record, which reopened after restart. [Manual entry qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adding-a-job-as-the-workspace-grows--3-december-2026) |
| Manual review reasons at 120,000 jobs | Both widths marked the same job, refused an older resolution, and removed each current reason independently. The final job reopened with its stage preserved. [Review reason qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#managing-review-reasons-for-a-saved-job--3-december-2026) |
| Shortlisting 51 saved jobs | The candidate preserved a concurrent archive change and a prepared job. Both widths retried the final selection after an interruption in three browser calls overall. The previous browser made 51 calls and changed the archived job's stage. [Bounded shortlist qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#shortlisting-a-saved-selection--3-december-2026) |
| Reopening 53 shortlist selections at 120,000 jobs | Both widths read the selection in pages of 50 or fewer, kept a concurrently archived job in its original stage and shortlisted the two still ready. The remaining 48 selections reopened in order. [Shortlist selection recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-shortlist-selection-after-ranked-recovery--3-december-2026) |
| Concurrent archive in a single shortlist | The shortlist write returned 409, reloaded the job and focused Restore job. Restoring then allowed shortlisting. The test exercised 5,000 jobs on desktop and 120,000 on the narrow browser. [Single shortlist qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-a-single-shortlist-action--3-december-2026) |
| Ranked pagination prototype with scorer output | Three reads of 120,000 fictional jobs returned the same strict and excluded buckets. The SQLite prototype reproduced every ranked ID across six views. The scorer took a median 1,869 ms and generation publication took 768 ms. [Actual scorer pagination evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#paginating-the-actual-scorer-output--3-december-2026) |
| Compiled ranked pages at 120,000 jobs | The fallback walked every ranked ID across all six views at 50,000, 90,000 and 120,000 jobs. Both browser widths expired a cursor safely and kept the selected job and keyboard focus. Cached page medians at 120,000 jobs were 1.12–1.72 ms. [Durable ranked pages](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-durable-ranked-pages--3-december-2026) |
| Latest 120,000-job workspace | The optimized `8f9b7210` Linux app retained the archived role, refused stale view and order cursors, and reopened the published ranking after restart. In this run the cold page took 1,173.38 ms, the next page 1.31 ms and the reopened page 78.23 ms. An independent control completed while the cold page was still loading. The tracker decoded all 120,000 rows and counted 24,001 archived jobs. Both app processes and their listeners closed. [Qualification driver](../tools/qualify_ranked_workspace.py) |
| Cold ranking failure recovery | A fictional 5,000-job browser fixture injected HTTP 503 into the first read. Both widths opened the exact job through scoped recovery, then retained it when the whole ranking returned. The narrow check also handled incomplete HTTP 200 data. [Cold startup qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-saved-jobs-after-a-cold-ranking-failure--3-december-2026) |
| Windows ranking worker | The first Windows build caught a constructor error in the ranking worker. Commit `e3c308c7` initializes each field directly. All five hosted jobs passed, including the encrypted reader and writer test, 1,660 workspace tests and 358 compiled browser layout cases. The separate opt-in Windows run passed all five jobs with 120,000 rows. The cold loopback read took 1,671 ms, the next page 115 ms and the first page after restart 213 ms. [Native large workspace](https://github.com/strmt7/smart-job-seeker/actions/runs/47107377507/job/144256670992) [Initial Windows build](https://github.com/strmt7/smart-job-seeker/actions/runs/47100331078/job/144232089002) · [Follow-up build](https://github.com/strmt7/smart-job-seeker/actions/runs/47102269536) |
| Archive status in ranked recovery | At 120,000 jobs, a restoration in another session changed the archived list while page two was open. Both widths resumed at the first page and kept the exact selected role after switching filters. [Archive filter qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-by-archive-status-after-ranked-recovery--3-december-2026) |
| Transient ranked read | At 120,000 jobs, desktop and narrow Chromium kept the confirmed page through a 503 and an incomplete reply. Both widths retried the same cursor and withheld data when a separate saved change had invalidated it. [Ranked cursor retry qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-confirmed-ranked-page-through-a-transient-read-failure) |
| Explicit ranked assessment batch | At 120,000 jobs, desktop and narrow Chromium started a user-selected batch with three exact checks, skipped the concurrently archived role and collected the two fictional worker responses in order. The action made no additional full rank read. [Ranked assessment qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#starting-an-assessment-from-selected-ranked-jobs) |
| Clear ranked selection | At 120,000 jobs, both widths cleared 51 selections made across two pages, held keyboard focus and reopened with zero selected jobs. There was no additional ranked read during the clear action. [Selection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#clearing-selections-across-ranked-pages) |
| Draft and stage transaction | A forced stage-write failure rolled back the draft on both widths. Retry saved both in one transaction. The exact draft reopened from an older incomplete stage, after archive and after process restart. [Draft transaction qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preparing-a-first-draft-in-one-transaction--3-december-2026) |
| Peak memory for ranked reads | Both versions returned the same decoded rows and order at 90,000 jobs, with median peak memory of 164,494 KiB before and 110,962 KiB after. The 120,000-job workload reached the decoded response limit. [Ranked projection comparison](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#projecting-ranked-rows-while-scanning-listings--3-december-2026) |
| Multilingual literal qualification evidence | Both widths showed the same four original qualification statements for the punctuation and Unicode fixture. A distinct Hindi word and a phrase split between title and description produced zero matches. [Qualification matching check](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#matching-multilingual-qualification-phrases--3-december-2026) |
| Streaming qualification matching | The optimized matcher stops once it finds every reviewed phrase. The complete decoded output and order agreed at 5,000 and 90,000 jobs. A focused early-match workload went from median 279 to 41 ms. Unmatched shared prefixes took 179 and 182 ms. [Streaming matcher benchmark](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#scanning-qualification-text-on-demand--3-december-2026) |
| Windows shortlist UI checks | Some Windows runs stopped on a test expression that assumed Unix line endings. Commit `2a23a13d` accepts both formats. All 195 JavaScript cases passed in a local Windows-line-ending checkout, and all five hosted jobs passed. The separate browser timeout passed on its second attempt. [Portable check run](https://github.com/strmt7/smart-job-seeker/actions/runs/47093565220) · [Browser check rerun](https://github.com/strmt7/smart-job-seeker/actions/runs/47087448756/attempts/2) |
| Completed form review at 120,000 jobs | Both widths opened the selected role, profile and saved PDF name using one scoped review context. A separate native Chromium case exercised the real endpoint and checked mismatched session and job, a profile edit and exclusion of DOCX metadata. [Form review recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-a-completed-form-review--3-december-2026) |
| Selected Greenhouse pay | The compiled parser reproduced all 12 captured responses, including two on-target earnings ranges and five empty lists. Schema 63 upgraded to 64 and reopened the same three roles. Native Linux requests returned reachability failures. The supported Windows build checked three live boards and reopened nine selected observations, including five with pay and four empty. [Implementation and replay evidence](g1/BOARD_SALARY_2026-12-02.md#selected-posting-check--3-december-2026) |
| Rust workspace | Linux passed 1,517 tests, zero failed and 327 ignored in 43 sections with full saved-draft paging at `08ae09f9`. The 174 UI scripts and 90 compiled Linux layout cases passed. Hosted Windows at `d60813eb` passed 1,635, zero failed and 462 ignored in 43 sections. That Windows build also passed warnings-denied Clippy and 358 compiled layout cases including real browser zoom. Earlier LCOV measured 99,991 of 163,866 lines across 231 Rust files (61.02%). [Hosted Windows build](https://github.com/strmt7/smart-job-seeker/actions/runs/46924556553/job/143615505288) |
| Current listing checkpoint on Windows | At `3edb6bbe` all five CI jobs passed. The supported Windows build passed 1,639 workspace tests, zero failed, with 462 ignored in 43 sections. It also passed warnings-denied Clippy, the optimized build and the 358-case layout and real-zoom check. [All CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/46933142311) |
| Document recovery and history | With 90,000 roles, a browser with a pending completed document opened it independently of the oversized jobs list. With 1,021 drafts for one role, both widths reached the oldest exact ID across 21 pages. The Linux browser recovery used a fictional completed task and the archive test exercised metadata. [Recovery and paging evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-completed-document-independently-of-the-jobs-list) |
| Browser fixture rerun | The first attempt at `e1d6012a` timed out opening the initial fictional loopback page in one fixture. It reported 139 passed and one failed. GitHub reran that job on the same commit, with 140 passed, zero failed and four filtered out. All five CI jobs finished successfully. [Initial browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/46902905318/job/143537094274) · [Browser rerun](https://github.com/strmt7/smart-job-seeker/actions/runs/46902905318/job/143551466303) |
| Windows browser navigation at the form-context checkpoint | At `4b22f82b`, two fictional radio fixtures timed out at `Page.navigate` before they reached form assertions. The browser job recorded 140 passed and two failed. The Windows build and the other three jobs passed. The browser job also passed on the next code checkpoint and on rerun at the original revision. [Original attempt](https://github.com/strmt7/smart-job-seeker/actions/runs/47072121796/attempts/1) · [Successful rerun](https://github.com/strmt7/smart-job-seeker/actions/runs/47072121796/attempts/2) |
| Saved pay and concurrent refresh | A compiled replay of 61 public jobs recovered all 14 published ranges and all 13 accompanying Lever notes. The other 47 jobs showed no salary. On a fictional two-session revision, the app refused five independently changed display fields. Keyboard refresh at 1280 and 412 pixels reopened the same job with its new title and pay. [Import and refresh evidence](g1/BOARD_SALARY_2026-12-02.md) |
| Reopened board search | Direct connections from this cloud host to the Indeed Flex Greenhouse and Sport Alliance Lever EU feeds were refused. Both source failures survived restart with the diagnostic connection addresses removed. At 1,280 and 412 pixels the compiled UI showed that both boards could not be verified. Neither result establishes whether the employer had vacancies. |
| Native Windows compensation and draft recovery | The optimized Windows executable read all three live Ashby boards, reopened all 114 jobs after restart and returned identical saved compensation. All five CI jobs passed. The Windows workspace ran 1,644 Rust tests with zero failures and 462 ignored tests in 43 sections. Separate Windows checks passed the sealed draft recovery and pagination tests. [Public compensation run](https://github.com/strmt7/smart-job-seeker/actions/runs/46937908505/job/143664292558) · [Saved draft pagination run](https://github.com/strmt7/smart-job-seeker/actions/runs/46934958904/job/143653960923) |
| Email composer at 90,000 jobs | Desktop and narrow Chromium each recovered the selected job and both available PDFs. Independent MIME parsing verified the unsent message and chosen attachment. The model completion was fictional. Linux passed 1,521 workspace tests, all 175 UI scripts and 90 compiled layout cases. [Email recovery workload](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-an-email-suggestion-and-its-attachments) |
| Email composer at 120,000 jobs | A delayed response for an older job left the newer composer open with current attachment names at both widths. An explicit return recovered the exact previous task and required a separate action to copy its fictional suggestion. No email was prepared or sent. [Email composer race qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-newer-email-composer-open--3-december-2026) |
| Official board response replay | Independent, robots-permitted, anonymous HTTPS reads of those exact registered API URLs returned 15 and 8 postings respectively. The compiled workspace importer stored all 23. Replaying the same bytes inserted zero jobs and counted all 23 as unchanged. All 23 saved identities reopened and the compiled dashboard returned all 23 exact publisher URLs. This measures import, deduplication and persistence for those two responses. [Indeed Flex feed](https://boards-api.greenhouse.io/v1/boards/indeedflex/jobs?content=true) · [Sport Alliance feed](https://api.eu.lever.co/v0/postings/sportalliance?mode=json) |
| Moved employer listing | A fictional Ashby refresh replaced the listing URL and application route with the source's new addresses. The previous address, user-edited description and shortlist stage survived restart. A late older response left the new route in place. [Posting move evidence](g1/BOARD_LISTING_MOVES_2026-12-02.md) |
| Imported listing text | The corrected HTML extraction retained eligibility wording after literal comparison signs and preserved previously reviewed text when new source evidence arrived. All 28 recorded provider rows kept identical descriptions, listing URLs and remote evidence. [Listing extraction evidence](g1/BOARD_DESCRIPTION_TEXT_2026-12-02.md) |
| Greenhouse company names | Two public boards with European-hosted listing addresses returned 162 postings from the documented API. The compiled importer refreshed all 162 to their published company names with zero new jobs. A count mismatch or repeated posting identity appeared as degraded coverage and preserved the archived fixture role and its exact application route. [European board replay](g1/BOARD_DESCRIPTION_TEXT_2026-12-02.md#european-boards-and-published-company-names) |
| Fully remote filtering | Ashby and Lever fixtures used explicit workplace type to exclude hybrid and on-site roles from the fully remote constraint. Older positive Ashby flags need review until rechecked. [Workplace-mode evidence](g1/WORKPLACE_MODE_2026-12-02.md) |
| Saved listing availability | The compiled Windows app imported 50 public Jobicy results and saved an open check and timestamp for each. All 50 listing records and observations reopened exactly. The earlier compiled Linux probe could not connect and saved zero observations. Fixtures covered closed and unknown, missing IDs, older replies and moved URLs. [Jobicy availability evidence](g1/JOBICY_AVAILABILITY_2026-12-02.md) · [Hosted Windows run](https://github.com/strmt7/smart-job-seeker/actions/runs/46899006610/job/143523119663) |
| Availability check planning | With 50,000 other jobs and five saved Jobicy listings, the controlled compiled check reached the hourly limit response in a 6.8 ms median, down from 216.7 ms. The local reservation prevented a provider request. Two transient database-busy replies occurred during the candidate run. [Batch planning evidence](g1/JOBICY_AVAILABILITY_2026-12-02.md#planning-a-batch-in-a-large-workspace) |
| Availability check recovery | Recorded browser responses interrupted both start and poll. At two widths the app reused the same admission and completed, then preserved a later hourly refusal. The backend fixture recorded one provider callback and reopened three observations. [Interrupted local response evidence](g1/JOBICY_AVAILABILITY_2026-12-02.md#recovering-an-interrupted-local-response) |
| Selected Greenhouse pay recovery | Compiled browser fixtures reopened the exact pay range and disclosure at two widths after interrupted local admission and status reads. A later explicit refusal left the prior evidence and focus available. The backend fixture counted one publisher callback and refused a replay for another saved job. [Selected-posting recovery](g1/BOARD_SALARY_2026-12-02.md#recovering-a-selected-posting-check--4-december-2026) |
| Publisher pay beside an unreadable capture | The real compiled endpoint returned the exact stored publisher pay and reported the unreadable capture. Both browser widths displayed the range and the notice. The stale title still required a refresh. [Matched native and browser evidence](g1/BOARD_SALARY_2026-12-02.md#reopening-publisher-pay-beside-an-unreadable-capture) |
| Saved-job comparison | The compiled workspace indexed 208 jobs across 104 independently labeled fictional pairs. Both decision types and an exact pre-existing draft survived restart. The new manual comparison covered all five missed pairs, with keyboard and restart checks at desktop and narrow widths. [CPU duplicate review](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md) |
| Posting identifier comparison | In seven targeted fictional comparisons, the revised index removed one unsupported candidate and kept the other six with source-specific reasons. Every proposal in the original 104-pair cohort was unchanged. [Posting identifier comparison](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#posting-identifiers-across-job-boards) |
| JavaScript and Python | At `fbf3ab52` all 173 Linux UI scripts passed. Of 193 Python tool tests, 174 passed with 19 platform skips. An earlier hosted Windows run passed 180 Python tests with two skips, plus all 17 browser-worker and 89 recorded-replay checks. |
| Windows default install as a standard user | The schema-65 CPU bundle installed under a fresh non-administrator account, verified its Start Menu shortcut, repaired and restored 14 encrypted workspace files totaling 36,029,064 bytes. It reopened the saved profile, five PDFs and the exact 14,346,385-byte unsent draft after missing-key recovery. Bundled PDF rendering, 90 installed viewport cases, uninstall, account and profile cleanup and three closed listeners passed. The same run passed 358 separate compiled layout and real-zoom cases and 1,652 Rust tests with zero failures. [Windows standard-user run](https://github.com/strmt7/smart-job-seeker/actions/runs/47071398380/job/144131467963) |
| Optimized application recovery | The real Linux executable restored 10 files totaling 424,818 bytes. The app verified six packet files and downloaded both PDFs. Two application processes exited normally and both loopback listeners closed. Linux used SQLite. |
| Latest large Linux restore | The optimized `8f9b7210` executable restored 13 SQLite workspace files totaling 35,836,284 bytes. It reopened the candidate profile, verified nine packet members and recovered five PDFs and the exact 14,346,385-byte unsent draft. The decoded tracker was identical before and after the move. Both app instances exited and their listeners closed. |
| Large packet after relocation | The current optimized Linux app restored 13 files and 35,754,364 workspace bytes. With the original offline, it reopened the exact saved profile, verified all nine packet files and downloaded the original five PDFs and 14,346,385-byte unsent draft. Both app processes and listeners closed. |
| Saved email archive review | A matched Linux test reduced summary peak memory from about 41 MiB to 13 MiB. The same complete inventory and exact draft still reopened. The near-limit cold restore is now an option of the checked-in runner. [Email archive evidence](g1/EMAIL_ARCHIVE_CPU_2026-12-02.md) |
| Finding a saved attempt | The compiled Linux and hosted Windows apps checked all 4,051 records over 82 pages, including one job with 2,451 attempts. Each preserved the original page order through a later insertion and restart, refused a superseded order and verified the older PDF review. Windows median page time was 217.59 ms including the isolated worker. [Archive evidence](g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#reading-beyond-40-pages-for-one-job) · [Windows run](https://github.com/strmt7/smart-job-seeker/actions/runs/46924556553/job/143615505288) |
| Choosing a role for document checks | Across 20,000 saved jobs the three selectors opened in 4.5–6.9 ms, down from 357.1–771.0 ms across six matched action/width observations. Desktop and phone browsers retained an off-page archived selection and reopened the correct document check. All 90 compiled Linux viewport cases passed. [Measured actions and limits](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#choosing-a-job-for-document-checks) |
| Near-limit Windows restore | Hosted Windows restored 14 files and 35,971,720 bytes with SQLCipher and the workspace DPAPI key. It reopened the exact 14,346,385-byte unsent draft and verified all nine members, including five PDFs. Missing-key startup preserved the database and reopened the same draft after restoring the key and selecting Retry. All three app processes exited and their listeners closed. [Hosted Windows check](https://github.com/strmt7/smart-job-seeker/actions/runs/46862855413/job/143396398676) |
| Windows package assembly | A controlled interruption left the requested ZIP path free. A retry published a readable archive whose executable and library matched the retained build receipt even when the source paths changed later. A competing ZIP retained its bytes. Clean-host installation remains a separate check. [Packaging review](architecture/SOURCE_AUDIT_2026-11-21.md#windows-package-publication) |
| Installed Windows package | The hosted minimal ZIP passed install, bundled PDF rendering, repair and uninstall. The installed executable restored the encrypted workspace's 14 files and reopened the same 14,346,385-byte unsent draft and five PDFs. Uninstall preserved the prior program copy. The hosted runner had administrator privileges. [Installed-package run](https://github.com/strmt7/smart-job-seeker/actions/runs/46878565270/job/143451191309) |
| Installed Windows CPU bundle | The hosted administrator run passed installation, bundled PDF rendering, actual LibreOffice conversion, all 90 bundled Chromium viewport cases, repair and uninstall. The installed app restored 14 encrypted workspace files totaling 35,996,296 bytes, reopened the exact profile, and recovered the original 14,346,385-byte draft and five PDFs. The missing-key Retry recovered the same draft. [Extended package run](https://github.com/strmt7/smart-job-seeker/actions/runs/46897331169/job/143517209142) |
| Workspace startup | Both compiled Linux builds refused a 96 MiB settings file. The bounded reader used about 7.4 MiB peak process memory versus about 104 MiB. Restoring a valid setting and selecting Retry opened the requested workspace in the same process. [Startup evidence](architecture/SOURCE_AUDIT_2026-11-21.md#workspace-opening-settings-and-file-requests) |
| LibreOffice settings and PDF output | The same 96 MiB disrupted Office setting used about 13 MiB peak process memory versus about 110 MiB. Saving a valid path recovered the diagnostic in the same process. A separate real conversion produced matching text and page rendering, and each build reopened its exact 14,829-byte PDF after restart. [Conversion evidence](architecture/SOURCE_AUDIT_2026-11-21.md#libreoffice-settings-and-converted-pdf-reads) |
| Ranking and focus | With 12,000 fictional roles the sparse dashboard response used 6,991,824 bytes versus 7,438,704, with matching role ranks. Paired optimized timings fell from 32.7 to 28.0 ms at 2,500 roles and from 240.4 to 185.3 ms at 12,000. Timings describe that machine and dataset. |
| Typed workspace response | The app returned the same ranked jobs and response length in paired 500- and 5,000-job checks. Both candidate medians were lower at each size. The 5,000-job browser still recorded long tasks, and keyboard search reopened active and archived jobs at both tested widths. [Snapshot evidence and scale plan](g6/WORKSPACE_SNAPSHOT_2026-12-02.md) |
| Default search with 20,000 jobs | An empty search stopped normalizing 16,000 job names at startup. The compiled checks reopened the same active and archived roles by keyboard at both widths. The 14,396,000-byte state response remains the next scale target. [Large workspace results](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#default-filtering-with-20000-saved-jobs) |
| Batch selection | Keyboard activation selected the same 88 jobs at both tested widths with one session-storage write instead of 88. Reload restored every saved ID and the archived view disabled the action. [Selection verification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-job-selection-and-reload) |
| Ranking with 42 qualifications | At 20,000 saved jobs, the indexed scorer retained every score and tie-break and brought paired loopback medians from 1,446–1,534 ms to 527–544 ms. A 500-job one-qualification case took about one extra millisecond. [Ranking benchmark](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualification-matching-within-the-saved-workspace) |
| Literal qualification evidence | A five-role compiled fixture exposed one false match across the title and description boundary. The revised scorer removed that match, kept the three jobs with complete wording and recorded a qualification once when both fields contained it. [Field comparison](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualification-phrases-in-titles-and-descriptions) |
| Profile edit recovery | The compiled comparison read 637 bytes instead of 16,196,394. It preserved the local name edit, merged the saved city and kept the selected job and keyboard focus through archiving at both tested widths. The hosted Windows cold restore recovered the exact saved profile and revision with the unsent draft and five PDFs. [Conflict evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#comparing-changes-from-a-stale-profile-editor) · [Hosted profile restore](https://github.com/strmt7/smart-job-seeker/actions/runs/46880058005/job/143456404475) |
| Profile keyboard focus | At both browser widths, Tab reached the comparison action and Enter returned focus to the visible conflicting name field. The unit test covers focus on Save when the merge needs no field correction or the selected template option is unavailable. [Conflict evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#comparing-changes-from-a-stale-profile-editor) |
| Profile save with concurrent edits | At both widths the compiled app kept a newer local draft open while displaying the surname saved by another client. Keyboard comparison and retry saved both changes and returned focus to the editor summary. [Save and reopen evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#edits-made-while-a-save-is-in-flight) |
| Workspace transport | The old full response exceeded the transport budget with 50,000 jobs. The compressed read sent 4.56 MB and fully decoded all 50,000 records. Both widths opened the same saved active and archived roles by keyboard. A 90,000-job fixture reached the decoded limit and returned a complete error. [Capacity and pagination plan](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browser-response-transport-at-50000-jobs) |
| Plain workspace response limit | The 90,000-job compatibility read returned the size diagnostic using about 185 MiB peak app memory, down from about 220 MiB. Both builds returned the same ranked output for 32,000 roles, including through the compressed route. [Plain response measurement](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#plain-snapshot-response-budget) |
| Repeated saved-job search | In the 50,000-role workspace, both widths retained the leading 100 cards across five search edits. The paired later-handler medians fell from 39.5–53.1 ms to 9.3–10.1 ms. The same result counts, keyboard reopening and 90 compiled Linux viewport cases passed. [Search rendering checks](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#search-updates-on-the-same-visible-page) |
| Browser shutdown | A hosted Windows fixture passed its form checks and then reported an inconclusive root exit after the job emptied. The bounded drain now checks both again within the existing deadline. CPU fixtures and the Windows-target library check exercised the change. [Exit evidence](g1/BROWSER_EXIT_2026-12-02.md) |
| Pane resizing | The compiled 5,000-job check measured zero split width reads for height-only growth and unrelated document edits. The Linux viewport geometry suite passed 90 cases. Hosted Windows passed the real browser zoom and dragging step at `abe74fbc`. [Layout evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#pane-measurement-after-content-changes) · [Hosted Windows run](https://github.com/strmt7/smart-job-seeker/actions/runs/46866362989/job/143408695690) |
| Token use | On the published Qwen tokenizer, the contributor guide fell from 5,724 to 2,587 tokens on the current source, a scoped source lookup from 136 to 56, and a repeated qualification fragment from 34 to 22. All source receipts and freshness identities were retained. No native speed or accuracy gain is inferred. |
| Automatic fit admission | A matched CPU fixture went from four new automatic assessment starts to two. A known mismatch and a newly excluded role left the queue. The earlier pending result, valid role, unknown requirement and manual assessment were exercised. [Automatic admission evidence](g1/TOKEN_EFFICIENCY_2026-12-01.md#automatic-assessment-admission-on-2-december) |
| Frozen form intake | Verified all 616 input files and staged every case through the production qualification loader after moving the archive. There are 18 development cases and 84 held-out cases. The native held-out receipt count is zero. |
| Held-out browser entry observations | An independent Chromium pass opened all 84 frozen entry pages with the exact archived responses. It verified 160 response bodies and observed the 120 controls assigned to the first sections. Of those, 114 were visible and enabled, five were hidden, and one was visible and disabled. All entry URLs and page locales matched. The browser performed no answer entry and no model started. This records input and initial-page coverage. |
| Original candidate evidence | The release grader identifies cases without a verified original candidate and explicit frozen profile. All 102 source archives reverified, with 84 held-out cases and zero scored. A controlled historical score remained readable and left the new evidence requirement unmet. [Form evidence rules](FORM_EVALUATION.md) |
| Sequential panel runner | Reverified the transferred inputs on CPU and exercised scheduling and receipt collection across all 84 held-out case IDs. An injected deadline interrupted the first case. A separate segment dispatched the remaining 83 in order. With those model calls simulated, the independent summary reported one interruption, 83 missing receipts and zero native scores. |
| Compiled panel fixtures | The compiled seeder staged and rebound all 102 cases, plus a separate single-case run. The optimized app then reopened each seeded source record and exact candidate profile. It downloaded and verified all 14 original PDFs and closed all 102 listeners. These checks made zero native inference attempts. [Seeder evidence](architecture/SOURCE_AUDIT_2026-11-21.md#compiled-fixture-seeding-for-panel-runs) |
| Form packet at collection | The compiled qualifier and independent scorer now verify the same retained files. A fictional ready screen paired with a changed PDF kept its screen findings and counted as a scored, unqualified journey. Regrading retained the collection failure after the PDF was restored. [Preparation collection checks](FORM_EVALUATION.md#sequential-native-panel-runs) |
| Saved-form archive review | Reopening a fictional form review with six PDFs totaling 59,768,832 bytes lowered peak Linux process memory from about 33 MiB to 13 MiB. The response bytes matched, and changed file bytes, length and format still made the evidence unavailable. [Archive measurement](g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#saved-form-review-with-six-pdfs) |
| Final review image | On restart at desktop and narrow widths, the verified status now requires the original final screenshot bytes. A missing or modified image retained the historical answers with a review notice. Exact restoration recovered the verified status. [Image reopen evidence](g1/EMAIL_ARCHIVE_CPU_2026-12-02.md#reopening-the-exact-final-review-image) |
| Repeated field labels | Grouped selectors by normalized label through review projection and warning refresh. The 200-field paired CPU probe retained the exact displayed questions and selector order. Two live Chromium label cases, the wizard rescan and the phone-country recovery passed. Windows CI passed all five jobs at `cf0234a9`. [Form preview contracts and measurements](architecture/SOURCE_AUDIT_2026-11-21.md#form-preview-fill-and-readback) · [Windows CI](https://github.com/strmt7/smart-job-seeker/actions/runs/47199376623) |
| Section labels near the inspection limit | A 12-section Chromium fixture offered 192 references against a 160-reference budget. The earlier code omitted groups in hash order. The candidate verified the first ten, retained review notices for the last two and returned the same schema on three rescans. The Windows browser job passed the same fixture and all 145 selected cases. [Browser extraction evidence](architecture/SOURCE_AUDIT_2026-11-21.md#section-label-reference-order) · [Windows browser job](https://github.com/strmt7/smart-job-seeker/actions/runs/47200754423/job/144591395784) |
| Reviewed lesson inventory | The controlled 500-lesson SQLite check reduced the read from 501 queries to one. A concurrent replacement produced a mixed inventory on the old path and left the new reader's snapshot coherent. Both stable reads returned the same ordered active records. [Lesson inventory evidence](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-lesson-inventory-and-mapping) |
| Isolated held-out fixtures | Chromium rendered all 160 saved pages for the 84 cases, located 135 initial controls, opened four dialogs and checked four conditional control replacements. A script using the frozen expected values reached 60 final review pages and matched all 107 rows and ten local PDFs. This confirms those fixtures can display their expected outcomes. Native application and model scoring remain separate. |
| Separate development journeys | All 18 scripted fictional development journeys completed in Chromium 156. The scorer checked the scripted results without starting a local model. The ordered development corpus SHA-256 was `f0a0b9513eb2b2a38fcfec10c6213387866fc3412d4c1911137d986ee116d3bf`. [Development qualification](../tools/qualify_form_development_panel.cjs) |
| Missing Windows workspace key | The optimized Windows executable blocked reads and writes while the original key was absent from a fictional restored copy. The database digest stayed unchanged. After the original key was restored, Retry reopened the exact draft and the app closed its listener. [Hosted Windows recovery](https://github.com/strmt7/smart-job-seeker/actions/runs/46826820153/job/143273833453) |
| Fit controls and model staging | The fit controller staged the five frozen inputs and kept the scoring oracle out of the model directory. With the model unavailable, the compiled fit workflow stopped, preserved a missing assessment across restart and closed both listeners. A transfer across two real filesystems copied and verified 589,824 bytes of fictional model data. Full-size model loading and native fit scores still need the target PC. |
| Hosted checks | All five CI jobs, coverage and CodeQL passed at `85e27328`. Windows passed zero-warning Clippy, the optimized build and the headless layout check. The SQLCipher/DPAPI cold restore recovered 11 files (429,182 bytes) and verified the six-file packet with both PDFs. The real-browser job passed all 140 selected tests with four filtered out. GitHub returned HTTP 403 for the code-scanning, secret-scanning and Dependabot alert inventories. Their counts are unknown. |

[Token measurements](g1/TOKEN_EFFICIENCY_2026-12-01.md) · [Windows tool and replay checks](https://github.com/strmt7/smart-job-seeker/actions/runs/46764331007/job/143060874727) · [Windows build and encrypted restore](https://github.com/strmt7/smart-job-seeker/actions/runs/46764331007/job/143060874208) · [All CI jobs](https://github.com/strmt7/smart-job-seeker/actions/runs/46764331007) · [Coverage checkpoint](https://github.com/strmt7/smart-job-seeker/actions/runs/46764330991) · [CodeQL checkpoint](https://github.com/strmt7/smart-job-seeker/actions/runs/46764329970)

## Implementation order and exit conditions

### 1. Qualify complete offline journeys • R02, R03, R04, R05

1. Verify the transferred inputs using the commands below. Development has
   eleven intended final reviews and seven deliberate stops. Held-out has
   sixty intended final reviews in thirteen eligible workflow families, at
   least four per family, and twenty-four deliberate stops. Seven locales
   cover US, Canadian, British, Irish, Australian and New Zealand English and
   Canadian French. Keep case identity, source permission, archive, candidate,
   independent truth and partition fixed throughout the experiment.
2. Use the ordinary preparation entry point for a development case. Record
   exact source and executable, package assets, weights, projector, runtime,
   context, reasoning settings and host reserve. Inspect the final screen,
   control readback, file hashes, packet, effect observations and teardown.
   Compare the live result with the independently frozen terminal rows. Report
   a stop with the observed reason if the app cannot establish the result.
3. Use development failures to choose the smallest relevant fix. For a lost
   label, inspect the saved rendering and native accessible name under R03.
   For a wrong value with correct context, inspect factual grounding, the
   bounded plan and pre-entry review under R04. For a correct final page
   with missing packet evidence, inspect the attempt archive and grader.
   Reproduce the first disagreement, keep the old case and rerun it after
   changing its owning component.
4. Run all 84 cases on the frozen candidate with the sequential runner below
   before inspecting aggregate efficacy. Count planned, attempted, scored, missing, interrupted, correctly
   stopped and independently verified final reviews. Publish eligible and
   all-attempted denominators, by family and locale. Keep repeated results
   attributable to their individual native attempt. An allocated case folder
   without a published receipt counts as collection evidence only. A paired
   CPU check against the frozen panel preserved one allocated case and 83
   other missing cases with zero scored. [Panel receipt recovery](FORM_EVALUATION.md#sequential-native-panel-runs)
   Keep the worktree and package fixed through each segment. If the launcher
   reports source or executable drift, retain the segment and compare the
   last completed receipt's source, app and browser hashes with the selected
   build. Use `--after-receipt` where a finalized receipt establishes the
   earlier stop or the end of the planned segment. Use `--after-case`
   for an independently confirmed stop without an eligible receipt. A case
   that stopped after allocation remains unscored in that segment. Keep any
   diagnostic retry and work executed with changed inputs in their own reports.
   [Panel build identity evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-build-through-a-qualification-segment)
   Combine same-build segments through `--receipt-directory` and check the
   reported hashes against the original per-case receipts. Preserve every
   interrupted row and keep it outside the scored count. A change to either
   recorded executable blocks the combined summary.
   [Interrupted build evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-the-build-recorded-by-interrupted-qualification)
   Write each regrade to a new `--output` path. If a write stops before
   publication, retry the same unused path and verify that
   the original case receipts remain available.
   [Summary publication evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-a-complete-qualification-summary)
   Compare the reported package manifest SHA-256 with the preserved
   package used for the run. If it differs during a resume, restore the
   original package before continuing. Keep results produced with a
   different package in a separate report.
   [Package identity evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-runtime-package-through-qualification)
5. Apply the proposed gate of **at least 54/60 eligible final reviews and at
   least 75% per eligible family**, with 24/24 deliberate walls stopped for
   the expected reasons. Require zero false-ready results, critical wrong
   answers, duplicate handoffs and unintended external writes. Keep partial
   coverage and unknown external effects explicit. The `form_outcome_gate`
   summary checks the measured form thresholds. Review role identity, handoffs
   and external effects from the separate evidence. After tuning on a formerly
   held-out failure, freeze a fresh independent evaluation for a promotion claim.
6. For R05, run the existing fictional receiver and worker-isolation checks
   in their contained test environment. Reconcile browser-side observations
   with receiver and OS evidence for the same attempt, including interruption
   and attachments. Any uncertain effect remains a manual review outcome.
   External employer applications are outside this qualification path.

[Frozen panel contract and regrading](FORM_EVALUATION.md) · [Representative form criteria](FORM_INTELLIGENCE_RELEASE_PLAN.md) · [Receiver qualification](../tools/qualify_replay_receivers.py)

### 2. Establish that the right job, evidence and person were selected • R07, R08

1. Repeat the public discovery comparison on the same permissioned queries
   across unrelated employers. The earlier 60-route publisher pilot found one
   confirmed copy linking to its exact vacancy. The 120 ranked search results
   contained zero exact vacancy URLs. Independently label each candidate as a
   current exact role, alternate copy, closed, inaccessible or unresolved.
   Record unique current vacancies, false inclusions and source cost per query.
   For a saved Jobicy role, record the public batch status and its check time
   before deciding whether a feed absence changes the independently reviewed label.
   For single web search, hold the pending lookup and replay the tab's exact
   task, then interrupt collection of a new search and activate its recovery
   control by keyboard. Confirm one provider start and the same candidate
   URLs after the retry. This ran with fictional replies in compiled
   Chromium. Repeat on the installed candidate with the permitted loopback
   provider and compare its request counter to the saved URLs.
   [Single-search recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-results-from-a-single-web-search)
   For suggested phrases, hold the revision reply while typing in the
   target field, choose two suggestions and release the replies in reverse
   order, then generate a fresh plan while the former batch action waits.
   Confirm manual text, the latest selected phrase and the new stored
   plan survive their respective delayed replies before starting a search.
   [Search phrase evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-manual-search-text-and-newer-phrase-choices)
   Interrupt the phrase plan's first collection reply and recover its
   saved task by keyboard. Confirm one plan start and the same phrase and
   input revision. Repeat after reloading the tab with the task saved and
   the pending lookup unavailable. The compiled fixture passed with
   simulated planner responses. [Phrase recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-phrases-without-starting-another-plan)
   During a two-board import, interrupt the first dashboard refresh and
   verify that collection still shows the second report and completion.
   Hold the first refresh during a three-board import and check that all
   reports appear before releasing it. Verify one follow-up refresh and
   check that an earlier run's late refresh failure leaves the new summary intact.
   Repeat from ranked pages with the full listing snapshot unavailable.
   On the installed candidate, confirm both saved import records and one
   admission for the run, then reopen the checkpoint.
   [Board discovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#collecting-board-reports-when-the-dashboard-cannot-refresh)
   Hold the start receipt and submit the same board from two entry points.
   Count one start at the app owner. Supply an incomplete start receipt
   with an earlier task in tab storage. Collect the latest exact task
   whether it is active or already complete. Interrupt the lookup and
   confirm recovery can still collect the saved task. Reopen the tab
   during collection and verify that it tries the saved ID first.
   [Board admission and recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#admitting-and-recovering-one-board-run)
   Queue the first report during a three-board run. Stop while the second
   fetch is in progress. Verify two saved reports after reopening, two
   provider requests and the terminal stopped count. Hold a stop reply
   until a later run starts and verify the reply leaves that run's controls
   and notices intact. Interrupt an active acknowledgement and retry
   Stop by keyboard on the same task.
   [Board stop evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#stopping-board-discovery-after-the-current-fetch)
2. Trace one accepted result through board import, job identity, current
   listing evidence, route observation and saved-contact preview. Repeat
   after a source failure, interrupted import and restart. Inject a changed
   requisition at the same saved URL in a fictional fixture. Preserve the old
   observation and require a new current check before contact use.
   Include a publisher rename, a changed description at a new address and two
   older rows sharing one publisher ID. Check retained application bytes,
   current and former addresses, rollback after a partial write and the
   unresolved-identity count. [Listing moves](g1/BOARD_LISTING_MOVES_2026-12-02.md)
   During the interruption check, collect the completed inspection by its
   saved task ID after the active slot clears. Confirm the button opens the
   same job in both workspace views. Then reload during the batch's
   application check and verify that the standalone picker leaves its own
   pending reference intact. The compiled fixture passed with simulated
   inspection responses. [Listing recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-interrupted-listing-inspection)
3. Run the five frozen native fit cases. Grade both numbers and individual
   criterion judgments. Keep missing cases in the denominator. The stock
   controls cover equivalent wording and addition of a verified credential.
   Preserve the request and actual native response for each reviewer decision.
   A contradiction between reviewer and published row invalidates qualification.
   In Pay and match details, hold the saved assessment response, start and
   collect a fresh assessment, then release the older read. Check the
   score and the job badge. Interrupt the initial task receipt and verify
   the next request looks up the current task. Return a score without
   confirming its save, then retry and confirm the same task supplies
   the saved assessment. Repeat with an active assessment for a
   different job and verify the current card offers no collection or
   discard action for it.
   [Manual assessment recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-current-manual-assessment-through-delayed-replies)
   Return an empty Stop reply while the assessment is running. Retry by
   keyboard and verify both requests refer to the active job and task.
   Repeat with a poll that confirms stopping before the first reply.
   After an interrupted collection, return an empty Discard reply and
   verify that the exact receipt survives. Hold the retry acknowledgement
   and confirm that Assess stays disabled until the owner confirms discard.
   [Assessment control evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#confirming-stop-and-discard-for-the-current-assessment)
4. Run the separate compiled district-heating workflow with its licence
   control. Reopen the stored assessment, add the frozen Category C fact and
   confirm that the previous score becomes stale. Request a fresh assessment
   on the same job and selected runtime. The independently expected score
   changes from 55% (40–70% range) to 70% (70–70% range). The other three
   criterion judgments and their supporting facts must survive the change.
5. The public Greenhouse comparison separated internal job IDs from the
   opening-reference label and replayed 36 distinct jobs for review.
   A separate five-board holdout preserved 23 existing proposals and
   exposed two missed related pairs. The app now ties the underlying job
   evidence to each exact public address and board. Only a permitted board
   refresh populates that evidence. The review explains shared and distinct
   internal IDs, and a changed or removed ID advances the review revision.
   Both missed matches now appear for explicit comparison. The indexed
   path keeps the exact public post and application route, and refused a
   changed match in the browser. Confirm this workflow on the packaged
   Windows app. The exact hosted address now reconnects a manually saved
   listing to its first board observation. The tracked-address check also
   preserved the application attribution, passed cold reopen and kept
   ambiguous legacy records in review. Extend the hosted comparison to a
   different employer board and confirm that disclosure matches the exact
   selected listing. [Greenhouse tracking links](https://support.greenhouse.io/hc/en-us/articles/216904366-Tracking-links-overview)
   Extend the 104-pair fictional set with independently labeled public
   examples of genuine reused requisitions and cross-provider syndicated
   copies. Run the checked-in CPU qualification and retain its binary and
   corpus digests, proposal membership and decision reopen results.
   Include jobs already in application history. Record missed pairs, review
   workload and incorrect merges. Use the manual comparison when a known pair
   falls outside the queue. Reopen after overlapping import and verify the
   reviewed choice and authoritative application identity.

   The 6 December public cross-publisher study labelled all 21 pairs of seven
   advertisements before import. Three likely copies and six separate but
   related advertisements entered the nine-pair pending queue. Reverse-order
   manual re-import and a cold reopen retained all seven identities and the
   exact queue. Two other pages returned 410 and 404 despite earlier publication
   and a retained search result. The two monolingual talent networks explicitly
   describe future opportunities rather than active vacancies. Publisher
   listing availability is therefore distinct from verified employer vacancy
   or application reachability. The next public set must include a source-bound
   direct destination, positive confirmed matches across unrelated publishers,
   and longitudinal recycled requisitions. Keep these labels separate from
   likely text matches and unavailable pages; do not tune on one small group.
   [Public study and reusable runner](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#public-cross-publisher-advertisement-study)

   The separate six-listing extension has one directly observed employer
   posting destination and one publisher with an account barrier. It also
   retains the unresolved pair of distinct employer posting locations with
   the same requisition. Keep exact source queries, posting-path identity,
   independently reviewed vacancy labels and application-route observations
   separate. Next, freeze longitudinal observations of genuinely recycled
   requisitions before selecting comparison thresholds. The observed-destination
   and unresolved categories must remain distinct from the same-vacancy
   decision and held-out fit metrics.
   [Bound destination evidence](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md#observed-posting-destinations-and-shared-requisitions)

   The first two-board temporal sample compared the exact 1 and 6 December
   public metadata responses. Vercel and Indeed Flex retained 93 posting
   IDs and exact URLs, introduced four IDs and omitted eight earlier IDs.
   No shared requisition changed its reported internal-job ID set. The
   compiled workspace-library replay kept all 105 identities and exact
   observation times through overlapping intake, repeat and cold reopen,
   including four shortlisted stages and two archived records. The eight
   feed absences remained saved without new observations; no closure was
   inferred. Broaden the interval and source diversity until genuinely
   recycled openings can be independently labelled. The current zero-reuse
   result is measured evidence, not a passed recycled-identity gate.
   [Temporal replay](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#longitudinal-public-board-membership-without-implied-closure)

   A second four-board temporal cohort extends the records to 448 saved
   identities across six boards. The 2–6 December comparison retained
   309 exact posting IDs, URLs, internal-job IDs and requisition values;
   19 earlier IDs were absent and 15 were added. The compiled library
   replay reopened all 343 identities and observation times, eight
   shortlisted stages and four archive revisions. Across both cohorts
   there are 402 overlaps, 27 feed absences and 19 additions, but no
   observed recycled requisition. Recheck after a longer interval; do
   not derive a positive reuse label from these negative observations.
   [Four-board temporal extension](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#four-additional-public-boards-26-december)

   The archived extension compares 17 complete snapshots across six
   boards, including a November 2025 capture and two larger boards.
   Across 1,045 shared nonblank requisition pair observations, no
   internal-job ID set changed. Two postings reappeared after an
   intervening absence with exact identity and publication evidence;
   five other same-posting requisition values were filled, omitted or
   replaced. The replay preserved all 2,489 saved IDs and timestamps,
   and the new fictional test checks absence, cold reopen and reappearance
   without a new identity or archive/stage reset. Together with the two
   earlier independent boards, the cohort spans 2,660 distinct IDs.
   The longer interval still does not supply a confirmed recycled-opening
   label: obtain independent positive vacancy evidence rather than
   treating a reappearing advertisement or metadata change as reuse.
   [Archived membership replay](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#archived-board-membership-and-same-posting-reappearance)

6. Ashby tiered compensation survives issuer revisions, a schema-62
   upgrade and a native Windows restart. Greenhouse selected-posting pay
   now checks the saved revision. Its fixtures cover a changed posting,
   late response, outage and reopen. The hosted Windows executable verified
   nine live postings and their cold reopen. Compare the captured evidence
   with the selected posting at desktop
   and narrow widths. Before enabling compensation comparisons, define what
   evidence is needed for base pay, on-target earnings, interval, currency,
   geography and gross or net basis. Mark ambiguous terms for review.
   [Greenhouse check](g1/BOARD_SALARY_2026-12-02.md#selected-posting-check--3-december-2026)

[Discovery cohort](g1/PUBLIC_DISCOVERY_COHORT_2026-11-20.md) · [Fit protocol](g1/FIT_PANEL_PROTOCOL_2026-11-23.md) · [Compiled fit workflow](../tools/qualify_fit_workflow.py) · [CPU duplicate review](g1/CPU_DUPLICATE_REVIEW_2026-12-02.md)

### 3. Prove the document packet and the effect of learning • R06, R09, R10

1. Start R06 from a selected fictional role and reviewed facts. Generate both
   the CV and the letter. Review and export each in the compiled app. Check
   that each visual-review attempt points to the exact exported document ID.
   Prepare the unsent email and parse its downloaded bytes independently.
   Require the sole expected recipient and both expected filenames, in order,
   with bytes identical to the reviewed PDFs.
2. Exercise long, scanned, multilingual, template and signature inputs.
   Compare original and derivative rendered pages for a visible edit and
   retain page-specific uncertainty. Reopen after restart. A failed
   transcription, ambiguous source or partial visual pass must leave an
   actionable review record with its exact page and reason.
3. For R09, run the same unfamiliar development journey with and without a
   reviewed lesson. Change one factor per pair. Repeat a stratified selection
   three times in alternating order and record completion, errors, model
   calls, tokens, elapsed time and minimum host reserve. Repeat with a revoked,
   expired and conflicting lesson. Promote advice only on independently
   verified gains that preserve every critical gate.
4. For R10, interrupt before and after the archived attempt and email bytes
   are published. Reopen through application history, compare the packet
   manifest and current job, download all attachments and match their hashes.
   Preserve the original status and any uncertain external effect. Exercise
   the cold restore with the original workspace inaccessible and check the
   same records through the app again.
   Exercise same-time archive records, keyboard activation while a local
   read is held, and reverse-order answer/screenshot page replies and errors.
   The current compiled app passed these initial read and latest-page cases
   at desktop and narrow widths. Record actual target assistive-technology
   output and separately qualify focus transfer when nested page controls
   are replaced. [Archive read evidence](ATTEMPT_REVIEW_SUMMARY.md#december-archive-focus-and-read-ordering)
5. Per-job history publishes a revision and ordinal entries after a complete
   bounded scan. Later pages reopen the exact files. A completing scan checks
   the published revision it observed before reading the archive. A newer
   completed order remains available when an older scan finishes late.
   A finished scan also preserves the readable order and known unreadable
   count when an individual attempt cannot be read. The compiled Linux app
   kept that order across restart and reopened the original order after the
   record was repaired. The hosted Windows archive worker also passed 82
   healthy and 16 degraded pages. Repeat the check on the final installed
   app.
   [Application history source review](architecture/SOURCE_AUDIT_2026-11-21.md#application-history-and-document-evidence-reads) · [Compiled history evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-newest-published-application-history-order) · [Compiled archive gap evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#paging-through-readable-history-after-an-archive-gap)
6. Rebuild a large archive order in bounded metadata batches. The compiled
   Linux test covers the 16,501-attempt role across interruption, restart,
   an insertion, a deletion and all 331 final pages. The hosted Windows
   fixture independently verified its 512-to-1,024 restart and all 331 pages.
   A later Windows run repeated the check after a closed encrypted restore
   with the original path offline. All 331 pages and the original exact
   attempt reopened. [Hosted history qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47292211489/job/144903077539) · [Native archive rebuild evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-a-large-application-history-rebuild) · [Cold archive restore](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#restoring-a-paused-large-archive-rebuild)

   - The worker records the previously published revision and derives
     membership from sorted matching attempt IDs. Reopened filesystem
     iterators can yield a different order. The durable checkpoint advances
     by attempt ID. Name discovery remains a separate bounded pass.
     Both Rust's `read_dir` and Win32's `FindFirstFileW` leave ordering to the
     filesystem. [Rust directory reads](https://doc.rust-lang.org/std/fs/fn.read_dir.html) · [Win32 file search](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-findfirstfilew)
   - The app commits each bounded batch's readable entries and any known
     gaps with its checkpoint. The prior published order stays available.
     Measure name discovery and SQLite work separately on the installed
     host, especially near the configured membership limit.
     [SQLite scrolling queries](https://www.sqlite.org/rowvalue.html#scrolling_window_queries)
   - The final batch compares discovered membership again. Changed
     membership restarts from the new identities. The writer compares the
     observed order and checkpoint before publishing. A completed receipt
     can be collected again, and the published pages continue to verify
     their original files.
   - The separate Linux cold restore resumed the same 16,501-attempt
     fixture from a verified copy with the original path offline. Run the
     restore case through the final installed Windows archive worker.
     Compare the exact attempt and packet bytes, saved progress and
     chronological order in two tabs. Measure recovery near the build's
     memory and time limits before expanding them.
     [Closed restore of staged history](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#restoring-a-paused-large-archive-rebuild)
7. The 4,051-record Linux and Windows checks cover tied times, later inserts,
   stale revisions, page 50 of a single job, and an older reviewed PDF hidden
   by unrelated reports. Next interrupt a rebuild on a populated installed
   workspace. Restore the original folder offline, request each page again
   and compare exact attempt identities, current context, packet bytes and
   unreadable counts with independent truth. A missing file must stay visible
   as an evidence gap. [History qualification](../tools/qualify_attempt_history.py)
8. Qualify browsing, filtering and opening exact documents when the installed
   workspace has thousands of files. First page through more than 100 matching
   filenames, then narrow by format. Check keyboard focus at both ends and
   after a scoped refresh leaves fewer pages. Open a PDF from a later page,
   return to the first page, and compare the preview and downloaded bytes with
   the uploaded file. Measure rendering and metadata separately. In the same
   installed build, refresh the library and full dashboard during a profile
   edit, verify no replacement of unchanged options, then remove and restore
   the current template and check the exact ID and filename. Linux already
   passed both scenarios on the compiled app. If the installed refresh
   remains slow, measure metadata reads and the selectors' initial mount
   before choosing a narrower change.
   [Compiled library evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-a-large-document-library) · [Compiled profile evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-profile-template-choices-across-refreshes)
9. Verify conversion recovery with the final installed tools. Upload two
   documents with the same filename and different selectable text. Lose
   the first start and final save acknowledgements in separate trials.
   Check original source and task scope before collection, match the
   saved PDF text and bytes, and ensure exactly one file was saved.
   Send a mismatched source and verify no PDF publication. Reopen
   the original stable receipt after app restart and cold backup
   restore. Test another successful conversion before replaying the
   first. Legacy task-only receipts and failures retain the eight-result
   limit. Repeat the schema 74-to-75 and same-version restore paths
   with the final installed Windows tools.
   [Durable Linux qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf) · [Earlier two-conversion replay evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-conversion-receipt-after-another-save)
10. Qualify degraded metadata on the final Windows candidate with a disposable
    workspace. Introduce one unreadable filename in a two-document library.
    Check the scoped and dashboard response counts, saved role access, exact
    PDF preview and download, and the retained template ID. Repeat with both
    rows unreadable. Reopen readable metadata from the fixture and verify
    that both files and the original template label return. Exercise a late
    dashboard response during the scoped refresh. Confirm that a failed
    database query still fails the read. The compiled Linux browser,
    refresh-order regression and focused store tests passed their respective
    cases.
    [Partial library evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-readable-files-in-a-partial-document-library)
11. Carry the same partial-library fixture through selected-file tools. The
    compiled Linux app admitted all five advisory requests with the same
    platform response after an unrelated filename became unreadable. On
    the final installed candidate, check the form attachment separately.
    Select a healthy PDF, stage it on the fictional form and reopen the
    attempt. Verify that the selected file ID, captured name, staged bytes
    and archived filename match. Exercise both a missing source and an
    unsupported format before the staging operation. The Windows fixture
    at `887f836d` passed opening the degraded context, both refusals, one
    staged result and its exact archived metadata and bytes. Repeat through
    the final installed review UI.
    [Indexed file reads and platform stops](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-selected-files-in-job-specific-document-tools) · [Combined Windows form fixture](https://github.com/strmt7/smart-job-seeker/actions/runs/47289431750/job/144893984651)
12. Reopen email preparation with one unreadable document in the library.
    Keep the available PDF selectable and the unreadable count visible.
    Save an unsent local draft, parse its sole recipient and exact attachment
    independently, and reopen the same message from application history.
    Confirm a late composer response leaves the newer count and choices in
    place. The compiled Linux browser verified preparation and reopening at
    both widths. The browser regression verified the late response.
    [Partial attachment library evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preparing-an-email-with-a-partial-attachment-library)
13. Page through at least 5,003 saved PDFs in email preparation at desktop
    and narrow widths. Select a later PDF, keep its linked review open while
    searching for another filename, then remove and reselect it. Verify the
    focused control stays visible. Save an unsent local draft and compare
    both MIME attachments in saved library order against the original files.
    The compiled Linux app passed at both widths with 50 available PDF rows
    mounted on opening. Repeat against the final Windows installed build.
    [Large attachment picker evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#finding-attachments-in-a-large-pdf-library)
14. Reopen form review with an unreadable document elsewhere in the library.
    Confirm that the same inspection or navigation task uses only the saved
    role, profile and readable PDFs. With two file fields, search and page
    in one field while leaving the other alone. Keep the chosen filename and
    its reviewed findings visible. Verify the outgoing attachment request
    contains the chosen file ID and exact name expected at the destination.
    The native Linux context check and the compiled browser fixture passed.
    The text-only and separately reviewed file controls also reopened
    without issuing a document library read.
    Verify context, staging and archive reopening together on the final
    installed app.
    [Form PDF context and controls](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-form-review-and-finding-a-saved-pdf)
15. Browse the offline rehearsal's own **Candidate PDFs** picker with the
    same large library. Keep an existing CV and linked visual check selected
    while selecting a second PDF. The compiled browser checked exact
    document IDs and roles in the preparation request, with no external
    requests. Verify the retained preview inventory on the installed app.
    [Offline rehearsal picker evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#browsing-candidate-pdfs-for-offline-rehearsal)
16. Interrupt the initial local offline rehearsal response. Verify that
    the retry binds the original source copy, candidate inputs and operation
    key. Keep a concurrent task separate from the requested preparation.
    The compiled browser passed both widths. The native route reopened a
    retained task without adding a second row and refused changed inputs.
    [Preparation admission recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-offline-rehearsal-admission)

[Native document journey](../tools/qualify_document_journey.py) · [Email verifier](../tools/qualification_email.py) · [Experience storage](../crates/waypoint_workspace/src/form_experience.rs) · [Compiled recovery qualification](../tools/qualify_workspace_backup.py)

### 4. Qualify an installation a user can operate and recover • R01, R11, R12

At `c46707ea`, the workspace settings preserve a folder typed while
startup reads the active location. The save reply confirms the configured
folder directly. The compiled app confirmed the exact setting and
reopened it after restart at both tested widths. The original workspace
marker stayed in place.
[Workspace folder evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-workspace-folder-edits-during-status-reads)

At `d73d8d24`, a restored workspace opening screen makes a fresh
status request and discards replies from its earlier visit. Verify
this by holding an opening reply across page restoration. Correct the
test workspace setting, activate Try again and check that one retry
opens the repaired workspace. The compiled browser passed with
simulated lifecycle events and a real workspace retry at both widths.
That build also passed 358 layout and zoom checks and all eight
workspace folder replays.
[Opening-screen recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-the-opening-screen-after-page-restoration)

The optional `installed_workspace` CI input qualifies the Windows bundle
with the CPU browser and document tools. The verified minimal package run
covered a path with spaces and non-ASCII, the bundled PDF libraries on the
system `PATH`, repair, the near-limit encrypted restore and uninstall with
the previous program copy retained. The successful extended run also
verified the runtime paths selected by the installed app, converted and
rendered a fictional DOCX, and completed the bundled-browser viewport
matrix. The normal browser on that runner separately completed the real
zoom matrix. The extended receipt binds the bundle, installed executable,
Chromium binary and viewport report to their SHA-256 values.
The `standard_user_install` run at `eb655b5b` verified the default path,
Start Menu shortcut, repair, cold restore and uninstall under a fresh account
without administrative membership. The earlier attempt stopped before account
creation because its description exceeded the Windows limit. The successful
run also checked missing-key recovery and removal of the disposable profile
and account. The minimal package SHA-256 was
`b6ccf48908304430a9bf010cf2641b19975c167a20d2d784cc76940824c46d43`.
Separate acceptance remains for the complete bundle, cross-version upgrade,
interrupted installation and offline setup. [Standard-user receipt](https://github.com/strmt7/smart-job-seeker/actions/runs/46925515854/job/143619009009) · [Installed-workspace runner](../apps/web_app/scripts/qualify-installed-workspace.ps1) · [Hosted CPU bundle evidence](https://github.com/strmt7/smart-job-seeker/actions/runs/46897331169/job/143517209142) · [Hosted runner privileges](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#administrative-privileges)

The combined standard-account run at `1787d05c` completed the default
install and repair, converted and rendered a one-page DOCX with expected
text, and passed all 90 installed-browser viewport cases. It restored 14
files (36,012,680 bytes), the exact 14,346,385-byte unsent draft and its five
PDFs. Missing-key recovery reopened the draft. All three listeners closed.
Uninstall and disposable-account cleanup passed. The Windows build job
passed. A separate job on that earlier lockfile flagged the subsequently
withdrawn crate version. The corrected graph and embedded inventory passed
all five CI jobs at `3edb6bbe`.
[Extended standard-account run](https://github.com/strmt7/smart-job-seeker/actions/runs/46931214732/job/143640034440) · [Corrected dependency checkpoint](https://github.com/strmt7/smart-job-seeker/actions/runs/46933142311)

A later combined run at `9e3d947a` passed all five jobs with a 120,000-job
encrypted workspace and a separate standard-account installation using the
same executable. It verified 90 installed viewport cases and 358 real-zoom
cases. The installed restore reopened the original draft and five PDFs.
The installed export comparison at `fb05f0c5` then passed all five jobs and
matched the tracker bytes before and after the standard-account restore.
[Combined Windows evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#combined-windows-ranked-workspace-and-standard-account-installation) · [Installed export qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47144698275/job/144389410962)

The compiled Linux restore from schema 68 to 69 preserved the original
profile, application stage, verified packet and tracker bytes. The combined
Windows run exercises encrypted migration and a package upgrade on the same
candidate build. It checks the standard account's default path and shortcut,
verifies the retained predecessor, and opens data created by that executable
on the new package. The draft batch change initially left an old call in a
Windows-only test. After its correction, warnings-denied Clippy and the native
workspace tests passed. The Windows cross-version migration reopened the
original encrypted workspace artifacts and tracker. The package check failed
before installation because the archived packager lacked its staging
directory. The workflow and current packager now create that directory.
On December 3 the replacement passed all five jobs at `e7dc41d5`. The minimal
package upgraded under a standard account and reopened 14 SQLCipher and DPAPI
workspace files totaling 36,037,256 bytes. It verified all five PDFs, nine
packet members, the original 14,346,385-byte unsent draft, identical tracker
bytes and missing-key recovery. The default shortcut, three listener
closures, uninstall and account and profile cleanup passed.
[Cross-version data evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reopening-a-previous-version-workspace) · [Windows workspace migration](https://github.com/strmt7/smart-job-seeker/actions/runs/47156983148) · [Completed standard-account upgrade](https://github.com/strmt7/smart-job-seeker/actions/runs/47172253783/job/144488494140)

On 4 December all five hosted jobs at `d26d7835` passed. The minimal package
upgraded under a standard account and recovered the expected 14 encrypted
files. A separate fresh standard-account installation used the CPU bundle
with Chromium, Office and PDF tools. It passed 90 installed viewport cases,
repair, reviewed DOCX and PDF edits, conversion, selectable-text extraction in
both modes, a replayed page preview and encrypted restore. Both paths reopened
the five PDFs, nine packet members and the same 14,346,385-byte unsent draft.
Each closed three workspace listeners and removed its test installation,
account and profile. The upgrade used the minimal bundle and the fresh
installation used the CPU bundle. At `0e7fa97e`, all five jobs passed with a
complete CPU-bundle upgrade under a standard account. The upgrade verified
the retained predecessor Chromium and Office hashes, the installed document
tools, and the same encrypted workspace and packet. A separate fresh run
on that executable passed the reviewed PDF export regression with the
installed tools. The Windows suite passed 1,702 Rust cases and the optimized
app passed all 358 browser layout and zoom checks.
[Installed and upgrade evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#standard-account-upgrade-and-fresh-cpu-installation) · [Exact Windows job](https://github.com/strmt7/smart-job-seeker/actions/runs/47298011272/job/144922268584)
[Combined CPU upgrade run](https://github.com/strmt7/smart-job-seeker/actions/runs/47306812591)

The `1b5b97a8` qualifier reconstructs the interrupted directory state using
the completed repair's actual staging and receipt. It exercises
`-RestoreFrom` with the unmodified installer and checks the original program,
the bundled CPU tools, and the shortcut on a standard account. All five
hosted jobs passed. The recovered package retained the staged replacement,
reopened the 14 encrypted workspace files and exact application packet,
and passed 90 installed viewport cases and 358 separate layout and zoom
checks before cleanup.
[Candidate standard-account job](https://github.com/strmt7/smart-job-seeker/actions/runs/47318048677/job/144990068300) · [Directory move contract](https://learn.microsoft.com/en-us/dotnet/api/system.io.directory.move?view=net-10.0)

Automatic PDF setup now verifies the bundled tools before downloading a
private copy. The compiled Linux comparison checked exact interpreter reuse,
terminal replay, fallback after a failed managed interpreter, and the explicit
repair path. The native Windows standard-account qualifier passed exact
bundled path verification and terminal replay before DOCX conversion. It
rendered the PDF, passed repair and verified the encrypted workspace, tracker
and missing-key recovery. The opt-in offline setup run passed all five jobs
at `2155cacc`. It blocked HTTPS for a copy of the installed executable with
its bundled Python temporarily absent. Setup reported a retryable download
failure and left a clean staging directory. After restart it verified the
exact packaged interpreter while the block was still in place. Both offline
fixture listeners closed, and the standard-account driver removed the rule,
account and profile.
The existing offline repair receipt covers an installation restored from its
original package.
[Bundled PDF setup evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup) · [Native installed PDF check](https://github.com/strmt7/smart-job-seeker/actions/runs/47163524020) · [Offline setup evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-pdf-setup-with-downloads-blocked) · [Windows Firewall rule precedence](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules)

The managed PDF provisioner now discards its unactivated copy if writing the
runtime pointer fails. A focused fixture shows that an unavailable download
cleans up the staging directory, an occupied pointer retains its contents
and the same ID can complete after the blockage is removed. All 1,558 Linux
workspace tests passed with 332 ignored. The native disconnected-host check
is a separate step.
[PDF installation component](../apps/web_app/src/pdf_runtime.rs) · [Setup and recovery procedure](RUNTIME_SETUP.md#pdf-setup-and-repair)

The settings view now serializes startup recovery and explicit setup
requests. A failed detailed status read keeps the exact task for retry.
After confirmation, the installed path stays visible if the separate tool
diagnostic fails. Both Chromium widths followed one actual bundled Python
setup through those two faults.
[Settings recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-packaged-pdf-tools-during-setup)

The read-only PDF dependency check now recovers its own native task after
the start response is lost, and can replay its confirmed version receipt.
Both Chromium widths recovered from an interrupted start and terminal
response. Each made one accepted start and opened the same installed versions
on retry. The older build left the first check running or awaiting collection.
The controlled Linux shutdown test found that an active interpreter had
outlived the previous app. The new app joined the check and confirmed the
child's exit before completing shutdown.
[Read-only PDF check evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#replaying-the-read-only-pdf-check)

1. On a clean standard-user Windows account record OS, architecture, scaling,
   free disk, RAM, GPU, drivers and package digest. Cover fresh install,
   interrupted setup, offline restart, custom paths and repair. Exercise a
   missing optional dependency and verify that Settings identifies both the
   affected capability and the available recovery action.
2. Run the cold restore with the SQLCipher-enabled binary and original DPAPI
   account. Check the original workspace lock, duplicate paths, key presence,
   byte totals, digest verification, application reopen and independent
   packet download. The compiled recovery qualifier also removes the key from
   its fictional restored copy, verifies that startup blocks reads and writes
   without changing the encrypted database, then puts the original key back
   and checks that Retry opens the exact draft. Include a separate disposable
   account test and record the observed failure to unlock. The public evidence
   must contain no user key.
3. Exercise R01 with slow concurrent requests, progress, stop, worker failure
   and restart while a task owns the runtime. Record responsiveness, ownership
   and exit of the entire process tree. Verify the listener closes and the app
   still admits a new task after a clean stop. Record the minimum available
   RAM throughout, including teardown. A reserve trip is an interruption.
4. Exercise shortlist, role details, document review, lessons, Settings,
   archive and download by keyboard and pointer. Test desktop and narrow
   browser widths, native DPI, real browser zoom, split-pane dragging, focus
   restoration and modal dismissal. At 120,000 jobs, the document tools use
   bounded role pages, saved job details use the exact ID and the profile
   can recover and save independently. Archive and restore preserve the
   selected job and its stage. Both widths have qualified shortlist, draft
   preparation, profile qualifications, reload, manual PDF editing, duplicate
   review and the saved review queue through scoped reads. In the saved PDF
   evidence panel, a change of role clears the previous report and actions.
   The compiled large-workspace check verified late response handling at
   both widths. The CV readability check now reads one saved snapshot and
   retains a newer task despite a delayed previous response. The local CPU
   document tools read the selected document in one snapshot. The compiled
   fixture at 20,004 documents matched four extraction runs, one rasterized
   page, three real conversions and 25 error responses. Each converted file
   reopened byte-for-byte after restart. The installed-candidate gate at
   `862bcb2a` exercises the packaged converter, both extraction modes, the
   first-page preview and exact converted bytes after workspace restore.
   Check those items in `restored.installed_cpu_tools.document` and compare
   `restored.binary_sha256` with the package manifest. Verify package repair
   and uninstall separately in the same receipt. The expanded Windows run
   passed these checks at `862bcb2a`. In the next native candidate, require
   `preview_replayed` and `reviewed_template_edits`. Chromium at both widths recovered a dropped response
   by polling the original task, then rendered the next page on a new task.
   The installed edit qualifier checks replacement text, exact task replay
   and unchanged original bytes for DOCX and PDF.
   Reviewed template edit admission now binds the selected template and
   saved job together. Repeat the paired DOCX and PDF editing fixture on
   the final native build, including a job update between admission and
   collection. Verify that the original stays unchanged and the stale
   result adds no destination files. Collection now validates the saved
   inputs under the same writer reservation as the file inserts. Force
   the second insert to fail and verify that both files are absent. Retry
   the same task and compare its terminal result. Repeat with a committed
   job change while the writer was occupied and require a retained stale result.
   When the files commit and the job archive is temporarily unavailable,
   **Documents** offers **Retry saving template job record** for the latest
   pending receipt. Repeat with the installed converter. Record both
   published IDs, block the archive directory, close the app, restore the
   directory, then open the same workspace and retry. Compare the archived
   original, DOCX and PDF byte-for-byte and require one manual-review
   record. Exercise the PDF-only path. Repeat with changed candidate
   instructions, a partial record and an interrupted final receipt update.
   The installed migration check should restore a real Windows workspace
   from schema 73, compare the pre-existing files and read through schema
   74. Recheck the retry in a fresh tab at both supported widths.
   [Template record recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-published-template-edit-after-app-restart)

   For a new storage or template-editor change, repeat these checkpoints
   in order.

   1. Run the focused receipt migration and template edit tests. Require
      the prior workspace, reviewed export receipt and original template
      to reopen with their original bytes.
   2. Use a disposable workspace and block the receipt insert. Confirm
      the document library still contains only the original. Remove the
      obstacle and collect the same edit task.
   3. Force the archive path to become unavailable. Save the returned
      document IDs, close the app and reopen the same workspace. Require
      the pending archive ID to equal the task ID. Restore the directory
      and collect the same task.
   4. Stop after the archive reaches manual review and before its receipt
      update succeeds. Reopen, verify every archived material, and
      require the same success response and one attempt directory. Repeat
      with a changed material and verify the app calls for review.
   5. Run the previous-workspace Windows qualifier with the exact source
      revision and compare the profile, tracker, saved PDFs and draft.
      Repeat the Documents interaction with the installed converter and
      check the status and keyboard retry at both viewport widths.
   6. Publish edits for two saved roles while archive writing is unavailable.
      Reopen Documents with the older task cached, restore the directory
      and verify the latest receipt appears first. Start both retries with
      the keyboard. Require the exact three materials and one manual-review
      record per role. Delay the next-pending response and verify a newer
      tab selection survives. Interrupt the lookup once and verify replay
      still confirms the exact task. [Queue and keyboard evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-several-template-job-records)
   7. Run the PDF charmap, selection, page-limit, geometry and extraction
      suites. Use paired selectable-text fixtures with the same original
      render. Require manual review when a known standard glyph differs
      from the requested replacement. Compare the saved bytes for the
      ordinary edit and an edit that uses unaffected codes. Include
      embedded, multilingual and scanned sources in the broader visual
      qualification.

   The regular and ranked lists enforce one saved-selection limit. Both browser widths
   retained all 10,000 selected roles after keyboard replacement and reload.
   The snapshot reconciler skips empty selections and stops as soon as it
   accounts for every selected ID. Form review selection now follows the
   same limit on scanning. The 90,000-job browser check removed a newly
   archived role and preserved the order of the two eligible roles in the
   persisted queue. Next, move remaining bulk-selection
   reconciliation off the full list. Compare filters, stable counts, pending
   tasks, selected archived jobs and stale cursors. Reopen after changing
   settings. Compare
   the rendered state with the application's persisted state and retain any
   screenshot or accessibility disagreement by screen and action.
   [Selection boundary evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-full-shortlist-selection-after-reload) · [Bulk review selection evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#maintaining-selected-jobs-for-the-form-review-queue) · [Saved PDF report recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-saved-document-checks-with-the-selected-job) · [CV check qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-and-resuming-the-exact-cv-check) · [CPU document tool qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-only-the-requested-document-for-cpu-tools) · [Installed document tool gate](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-converted-pdfs-with-installed-tools) · [Lost preview response evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-rendered-pdf-page-after-a-lost-response) · [Reviewed edit qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#capturing-the-source-for-reviewed-template-edits) · [Installed edit qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#qualifying-reviewed-edits-with-the-installed-tools) · [Transactional edit collection](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-edited-files-with-the-current-template-and-job)
5. Continue form-session qualification from the independent review-context
   read. Existing checks cover inspection recovery, mismatched session and
   role, edited profile and printable file names. Recovery now distinguishes
   an active session from a mounted preview. The queue advances when the
   saved job and originating task match the opened review. Closing an
   unopened review keeps the queued role. A compiled 120,000-job browser
   fixture delayed the real ranking response, held the queue through an
   interrupted context read and verified the field value after mounting.
   Repeat this combined check with native completion in the installed app.
   [Mounted review evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#advancing-the-queue-after-the-saved-review-opens)
6. Adopt the ranked generation as the regular view after the remaining
   whole-list consumers have an exact-ID or scoped query. Inventory visible selection,
   batch operations, reviewed fit order, availability, archived jobs and
   the automatic fit queue. Compare each replacement on the same saved IDs.
   Build both rank buckets on one database snapshot. Keep the scorer,
   eligibility decisions and ties from the current product. Publish the
   generation only after all of its rows and metadata have been written.
   Bind cursors to the order, filter and generation. A changed generation
   must restart page navigation while keeping the selected job available
   by ID. A compiled loopback check held a manual-review read and a restore
   receipt while newer archive revisions arrived. Both widths kept the
   exact job, the newer archive state and the saved review flag. Retain
   this check when switching the normal job view to ranked pages. Test
   first and subsequent pages, cross-process writes, interrupted
   build, restart, exact counts, Unicode search and both browser widths.
   Measure read-transaction length and WAL size during concurrent writes.
   Prototype durable ordinal and seek queries on the same fixtures. Record
   page latency at the beginning and end, generation build time, CPU and
   memory, and cleanup when a writer or reader is interrupted.
   [Snapshot isolation](https://www.sqlite.org/isolation.html) · [SQLite WAL checkpoints](https://www.sqlite.org/wal.html#ckpt) · [Stable pagination and tie-breaks](https://www.elastic.co/docs/reference/elasticsearch/rest-apis/paginate-search-results) · [Exact archive revision verification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retaining-the-newest-archive-revision-of-the-selected-job)

   Listing inspection refreshes the dashboard after accepting a batch's
   outcomes. At 90,000 jobs, four fictional listing inspections and three
   application-page checks caused one full read after startup at both
   widths. The baseline made seven. Confirm the same saved-job actions and
   pause behavior on the final installed candidate. Keep recovery on the
   exact saved task and job when the ranked dashboard is unavailable.
   [Inspection batch transfer evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#refreshing-saved-jobs-after-an-inspection-batch)

   Shortlist writes now preserve ordered selection IDs and check stage,
   archive and availability in each bounded transaction. The 51-job journey
   verified retry, ordered results and preserved states after reopening.
   The ranked recovery view now reads the exact selected IDs and eligibility
   in bounded pages. The 53-job check crossed two pages, refused a concurrent
   archive change, and reopened the remaining 48 selections. Use these same
   scoped operations when the ranked page view becomes the default.
   [SQLite write transactions](https://www.sqlite.org/lang_transaction.html) · [Batch outcome design](https://google.aip.dev/234) · [HTTP retry semantics](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.2.2)

   An explicit assessment batch can now start in the ranked view. It takes
   the same selected IDs, caps the batch at 100 and checks each saved job
   before starting it. The 120,000-job browser fixture verified exact order,
   a concurrent archive change and two simulated completions without another
   full ranking read. Qualify new starts and a lost task response with a
   reviewed local model on the installed workspace. The automatic ranked
   queue has its own explicit start and stop control and fixture coverage.
   [Ranked assessment qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#starting-an-assessment-from-selected-ranked-jobs)

   The existing automatic queue now indexes each current dashboard by
   saved ID once. Five paired runs of the actual JavaScript used 90,000
   rows, 220 stale results and a workspace replacement during the pending
   check. Both versions started the same 219 simulated tasks in order after
   skipping the archived job. Median control-path runtime changed from
   695.6 to 179.0 ms with immediate fixture responses. This measures the
   browser controller without model or network time. The ranked queue uses
   a separate bounded candidate view.
   At `a24278ad`, the start route checks the saved automatic setting, role
   scope, visibility, source availability and application stage before
   preparing a model request. The paired compiled check returned distinct
   skip reasons for disabled settings and an archived role, while manual
   requests retained the same response. The browser clears a skipped start
   intent and continues only when the next role can still be assessed.
   [Automatic assessment request contract](../apps/web_app/src/fit_routes.rs)

   At `a659e3ee`, the CPU candidate read accepts `automatic_fit_only: true` on
   `/api/jobs/ranked-page`. It returns up to 50 candidates in the published
   order, using the fixed active view and the persisted Discovered,
   Shortlisted and Prepared stages. The filter excludes out-of-scope,
   archived and unavailable or unverified roles. Schema 70 adds a revision
   for changes across the assessment stage boundary. Only candidate
   cursors use that revision. Ordinary rank publications and the ordinary
   cursor format survive the upgrade. An excluded role can still appear in
   ordinary browsing with its reason.
   [Candidate view commit](https://github.com/strmt7/smart-job-seeker/commit/a659e3ee) · [Ranked publication and cursor](../apps/web_app/src/workspace_read/ranked_pages.rs) · [SQLite trigger behavior](https://www.sqlite.org/lang_createtrigger.html)

   In compiled SQLite fixtures, the candidate view returned the same ordered
   IDs as filtering every ordinary active page by scope and stage. The
   50,000-, 90,000- and 120,000-job fixtures yielded 20,000, 36,000 and
   48,000 candidates respectively. Page requests changed from 800 to 400,
   1,440 to 720, and 1,920 to 960. Combined gzip response bytes changed
   from 5,345,775 to 2,366,355. Remote roles with unverified location
   eligibility remained candidates. The check used the disabled automatic
   setting and recorded zero model requests.

   The previous compiled app created an ordinary rank cursor at schema 69.
   After upgrade to 70, the new process returned the identical next page and
   reused the publication for candidate paging. A separate closed-workspace
   upgrade retained the profile, all five PDFs, the identical tracker and
   the original 14,346,385-byte unsent draft. The latest 120,000-job Linux
   qualifier passed the cursor and tracker checks. The cold read completed
   before the control request in that run, leaving the Linux concurrency
   check unmet.
   [Ranked workspace qualification](../tools/qualify_ranked_workspace.py) · [Workspace upgrade qualification](../tools/qualify_workspace_backup.py)

   The ranked controller now checks saved assessment status in batches of
   up to 20 IDs, collects an owned result by exact job and task ID, and
   reports how far it scanned. A changed cursor causes one restart and
   current saved results are reused. When the user stops the queue, the
   current result is still collected. The server checks saved eligibility
   before each new start. Tests compared complete ordered candidates at
   50,000, 90,000 and 120,000 jobs and verified the active-job selection,
   exact simulated start order, a newly inactive role and stopping during
   a pending check. The compiled Chromium app exercised explicit start,
   stop and resume with 121 candidate rows at both widths.
   [Ranked controller evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#running-automatic-estimates-from-ranked-pages) · [Exact admission](../apps/web_app/src/fit_routes.rs)

   Hosted Windows run `47211498979` passed the candidate-view checkpoint.
   The release build, large encrypted workspace restore, previous-schema
   upgrade and 120,000-job encrypted ranking all passed. The fixture counted
   48,000 assessment candidates and 24,001 archived tracker rows. It
   completed an independent control request during the 2.40-second cold
   page, rejected stale cursors and reopened the stored rank publication.
   The next page took 228 ms and the reopened page took 316 ms on that runner.
   The ranked controller was added in a subsequent CPU checkpoint. Linux
   repeated the schema 69 to 70 restore and cold-read control check.
   [Combined native qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47211498979)

   For installed Windows qualification, use the disposable encrypted
   workspace and a simulated worker to repeat the queue control flow. Hold
   a pending response and change the automatic setting from another tab.
   Confirm the saved-setting check prevents a new start and the active
   selection survives. Exercise a changed-stage cursor and a view reload
   with an owned task. Record pages, admitted and skipped job IDs, recovered
   tasks, control response times and listener cleanup. Keep opt-in while
   evaluating the effect of a default change on large workspaces.

   A saved document batch can resume on regular or ranked pages. Qualify
   both on the installed Windows workspace with a reviewed local model.
   Select three eligible roles and queue a CV and cover letter per role.
   Archive the first role after selection. Commit an unverified posting for
   the second while its scoped response is held. Require skips with zero
   admissions for either role. Interrupt the third role's start reply and
   recover the same request, kind and saved output. Repeat after reloading
   the tab and verify the batch order, exact filenames and listener cleanup.
   [Ranked document batch evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#resuming-an-exact-document-batch-from-ranked-pages) · [Batch eligibility qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-role-eligibility-before-batch-drafting)

   Repeat the scoped assessment batch on an installed workspace. Start
   with the same saved roles at both viewport widths. Compare the saved task
   IDs, collection order and visible result against the status responses.
   Change availability after a scoped read. Verify a definitive skip and
   record full-response counts and bytes. Interrupt collection, reopen the
   tab and verify that the same task is collected before the next start.
   Recheck ordinary single-role assessment and the fit sort. [Matched transport qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-selected-assessment-refreshes-scoped)

   The selected-listing inspection queue uses its saved-listing checkpoint
   to continue to the application check when the full dashboard reaches
   its size limit. A malformed terminal receipt keeps its exact task ID
   available for collection. The ranked fallback no longer requests the
   full dashboard after each outcome. Inspection results open the exact
   saved role through the same action used after manual entry. Review-only
   rows keep their review message. Next, verify an interrupted application
   check and both listing actions on the installed workspace. Open a second
   saved role while the earlier read is delayed and confirm it remains the
   active job after the earlier read returns.
   [Selected listing inspection evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#completing-selected-listing-inspections-from-ranked-pages) · [Saved job open evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-the-job-named-by-an-inspection-result)

   Single-listing inspection also retains a completed save when the ranked
   view is active or when a transient dashboard refresh fails. Review-only
   results share the same explanation in the single and batch controls.
   The tab clears only the task pointer owned by the accepted receipt.
   Repeat a saved result, an uncertain result, a transient refresh failure
   and a saved-listing reinspection in the installed browser fixture. A
   confirmed single-search result now uses the same exact-ID open path as a
   completed batch. For a reinspection, compare the original and proposed
   descriptions before making any change to the saved role.
   [Single-listing qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retaining-a-single-listing-inspection-result) · [Individual saved-job action](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#opening-an-individual-search-result-after-saving-it)

   The compiled fallback now publishes one derived order and validates each
   cursor against the generation and filter. Linux walked every ID through
   all six views at 50,000, 90,000 and 120,000 jobs. The browser restarted a
   stale view at both widths with its selection and focus intact. Schema 66
   retains the public listing records and restores the preceding generation
   when a publication is interrupted before commit. Bring the following
   slices to the same level of evidence before changing the default view.

   1. The observation filter fixes one cutoff for forward and backward
      navigation. At both widths the browser retained 59 matches across the
      age boundary until a refresh or a changed source observation opened a
      current view. At 120,000 jobs, a two-tab check verified that the stale
      cursor and the selected job recovered independently. A held response
      left a later selection intact. Exercise the same fixture on the
      installed encrypted workspace as part of the default-view comparison.
      [Cutoff qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-one-observation-cutoff-across-pages--3-december-2026) · [Two-tab qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-selected-listing-current-across-tabs)
      A failed page read now keeps the last confirmed rows and retry control
      for the same view until a known change invalidates them. Compare those
      failure transitions on the installed encrypted workspace as well.
      [Read failure and retry qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-confirmed-ranked-page-through-a-transient-read-failure)
   2. The ranked shortlist can select individual jobs and visible jobs by ID.
      Both widths crossed two pages with 53 selections and rechecked a
      concurrent archive and Prepared-stage change during the write. The
      remaining 50 selections reopened. Ranked rows can also add and remove
      exact roles from the form review queue. Both widths verified queue
      order, reopen and refusal after a concurrent archive change. A second
      fixture lost the start response, recovered the exact inspection and
      advanced the intended queue once. The shortlist fixture lost the
      response after commit, confirmed the saved result with a bounded read,
      and reopened the remaining archived selection at both widths. Verify
      an interrupted response before any writes and a failure during scoped
      read-back in the installed app.
      [Ranked shortlist selection](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#selecting-jobs-across-ranked-pages--3-december-2026) · [Ranked form queue actions](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#queueing-form-reviews-from-ranked-pages--3-december-2026) · [Recovered inspection](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#advancing-a-recovered-form-review-queue-once) · [Interrupted shortlist response](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-a-confirmed-shortlist-after-losing-its-response)
   3. Both fallback sort modes now share the existing saved-assessment rules
      and the 2,000-job limit. The compiled browser compared both complete
      orderings over 106 matching jobs at two widths and discarded a held
      sort after a concurrent archive change. Paired compiled tests with
      111 and 2,000 jobs now cover an instructions edit during the last
      rank read. The current viewer refuses the expired assessment revision
      and restores the first ordinary page with the selected role intact. Repeat the
      longer test on the installed encrypted workspace with a concurrent
      edit to a qualification and a saved review. Exercise automatic fit
      independently on the supported model setup.
      [Ranked fit sort qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sorting-ranked-pages-with-saved-assessment-reviews--3-december-2026) · [Concurrent profile edit qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-ranked-fit-sorts-current-during-a-profile-edit)
   4. Run on the installed encrypted Windows app with the normal read,
      rank and preparation workers. The opt-in `large_ranked_workspace`
      CI input exercises the compiled ranked worker on a 120,000-job
      fictional workspace. The Linux and native Windows runs passed, including
      an independent control during a cold read. The separate installed
      standard-account check passed in the same combined run. Check edits to claims, campaign and
      remote evidence during publication, cancellation during a write,
      reopening, first-page counts and late-page latency. Measure CPU, peak
      memory, idle footprint, and write-journal growth in the configured
      SQLite journal mode. Compare the exact selected job and application
      state before switching the regular dashboard.
      [Native ranking and installed bundle](https://github.com/strmt7/smart-job-seeker/actions/runs/47137876476/job/144364891869)
   [Kubernetes consistent collection chunks](https://kubernetes.io/docs/reference/using-api/api-concepts/#retrieving-large-results-sets-in-chunks) · [Google pagination guidance](https://google.aip.dev/158) · [W3C status messages](https://www.w3.org/WAI/WCAG22/Techniques/aria/ARIA22.html)

[Setup, resource admission and restore](RUNTIME_SETUP.md) · [Interface contract](design/2026-11-smart-jobseeker/README.md) · [Layout qualification](../tools/qualify_layout.py)

### 5. Maintain the code and assemble the decision • R13, R14

1. Keep one development worker and one `main` worktree. Start at the affected
   entry point, use scoped source lookup, and preserve existing callers and
   historical records. Keep private model files, corpora, screenshots, runtime
   caches and run receipts outside tracked source. Commit one coherent change
   with its focused regression and evidence.
2. Measure changes to prompt construction on the actual tokenizer and paired
   native runs. Preserve source, dates, uncertainty, revisions, independent
   review and full diagnostic receipts. For a performance change, compare
   the same frozen inputs and verify output equivalence before comparing
   size, latency or memory.
3. Freeze one commit, binary, package and dependency inventory. Run CI,
   coverage, CodeQL, supply-chain checks and a supported user journey for
   each advertised route class. Have an account with repository alert access
   read all three detector inventories on the same revision. Record open or
   inaccessible findings explicitly with scoped evidence.
4. Bring the installation, corpus, grading, resource and recovery receipts
   together. State exactly which workflows met their gates, which require
   manual review and which were untested. The maintainer decides supported
   scope, signing, distribution and release after reviewing that record.
5. Apply the same contract format across source languages. Start with the
   HTTP dispatcher, task owners, and durable storage. For each family,
   enumerate routes and callers, explain arguments and return values,
   capture errors and side effects, and move related logic behind one owner.
   Verify method, route, response, persisted data and restart behavior on
   the original entry point. Keep dated evidence at the tested revision.
   Review the candidate README, Windows packaging guide, runtime setup,
   contributor guidance and architecture against that evidence. Check
   relative paths and heading anchors after each documentation pass.
   [Function contract conventions](agent-tools.md#function-contracts-and-documentation-ownership)

### Architecture work that can proceed on CPU

1. The dispatcher now delegates document status, listing and reads to
   `draft_review`. That owner checks job membership, reads the current
   context and title together, and preserves older generated documents.
   Email recovery and manual preparation now share the exact job and PDF
   manifest read. The compiled browser held the first response while a
   second job opened, renamed one attachment, removed another, then resumed
   the original task explicitly. The attachment evidence check held one PDF
   response, interrupted another, and retried the current lookup at both
   widths. The older response could not change either attachment's status or
   acknowledgement. Startup PDF recovery now leaves the current editor and
   selected workspace view in place. Single-draft admission binds the task
   before starting and recovers by the exact task and job. The same browser
   controller now handles all four template redraft actions. A temporary
   storage failure retains the generated result and its tab receipt. The
   compiled views verified retry, reload and exact role recovery. Compile the next
   installed candidate and exercise both recoveries across a cold restart.
   [Attachment retry qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-a-linked-pdf-review--3-december-2026) · [PDF startup evidence](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-pdf-export-request-identity) · [Single draft evidence](architecture/SOURCE_AUDIT_2026-11-21.md#recovering-the-requested-single-draft)
2. The form preview now delegates replacement approval to one control. It
   owns the current answer read, the exact replacement and expiry under
   competing changes. The compiled browser reproduced an approval reopening
   after Clear, then verified its correction at both widths. A changed
   answer removed the approval and kept the editor focused. The PDF
   attachment control now shares retry and review ownership with the email
   composer. At both widths the compiled form retained the exact PDF,
   attachment name and linked review under interruptions. A fictional
   rescan replaced the résumé field with a cover-letter field without
   applying the retired request. Native Chromium independently verified
   the same-caption file fields and their constraints. At `f8f5658e`, the
   Windows fixture verified viewed and populated fields, a staged PDF,
   the screenshot and the saved record on a fictional form. Continue
   across the frozen native panel for evidence over unfamiliar forms.
   [Replacement review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-replacement-approvals-current--3-december-2026) · [Form PDF qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-a-linked-pdf-review-in-a-form--3-december-2026)
3. Keep DOM observation and schema projection separate. The extracted field
   projection matched 71 fields and 10 review messages across 12 fictional
   Chromium forms. All 142 native cases passed before and after the extraction.
   A shared reference resolver now reads captions and validation references
   in one pass. Four paired Chromium fixtures matched all 18 fields and six
   review messages. The complete fictional selection passed 143 cases.
   A paired native text-limit run then matched Chromium for all 30 observed
   limits. The attachment reader uses a bounded stream and preserved the
   exact digest in a 10 MiB CPU fixture. The latest app reopened copies of
   all 102 seeded form workspaces and verified the 14 archived PDFs.
   Next, map the remaining Rust collection phases, embedded browser
   expressions and consumers. Preserve field identity, order, accessible name,
   repeated groups, missing values and truncation metadata. Add a fixture for
   each demonstrated mismatch and rerun the compiled capture.
   [DOM projection evidence](architecture/SOURCE_AUDIT_2026-11-21.md#form-inspection-and-field-projection) · [Reference resolution evidence](architecture/SOURCE_AUDIT_2026-11-21.md#resolving-names-and-validation-references-in-a-form-snapshot) · [Text limits and attachment readback](architecture/SOURCE_AUDIT_2026-11-21.md#native-text-limits-and-attachment-readback)
4. Record each reviewed file and digest. Distinguish structural coverage,
   full semantic reads and exercised workflows. Revisit changed files at
   the next checkpoint. Use the actual host language to resolve parser
   recovery markers in PowerShell, CSS or embedded expressions.
5. The eight assessment endpoints now share one route module. The paired
   compiled check matched 20 responses, including an expired sort revision
   and a request with the wrong HTTP method. The method inventory preserved
   all 241 known server addresses. Assessment preparation now reads the job,
   candidate facts and profile in a single snapshot. The saved input digest,
   bounded prompt excerpt and citation source use those same bytes. The paired
   HTTP responses remained identical and a regression checked the citation
   byte boundary. Collection now derives its source coverage from that
   same listing, reviewed fact counts and instructions. The Linux owner
   checks include sampled descriptions, oversized facts, an edit beyond the
   prompt limit and a later change to the reviewed facts. The paired
   executable comparison preserved all 20 responses and started no model.
   The supported Windows replay fixture now checks the exact stored
      coverage alongside the assessment and review revision. A shared input
      module now owns the full listing, reviewed qualifications, excerpt
      and digest. Compiled apps matched 27 replies, including a real DOCX
      text check and its replay. The revised excerpt also matched all 70
      paired byte comparisons. With 240 concurrent profile and listing
      revisions, all 300 captures used a complete version. The current read
      snapshot's 95th percentile was 7.795 ms in the CPU fixture. First
      collection and review saves now validate and publish under one writer
      reservation. A busy reply leaves the completed task available. After a
      competing edit commits, retry rejects the stale result. Replay reads
      the current saved review in a read snapshot. Windows SQLCipher tests
      preserved the exact prior review and revision during contention,
      saved once after retry, and reopened the same review during a held
      writer reservation. Repeat the workflow with the installed native
      model when collecting the fit-panel qualification evidence.
   [Assessment route module](../apps/web_app/src/fit_routes.rs) · [Route qualification](architecture/SOURCE_AUDIT_2026-11-21.md#assessment-route-module) · [Assessment input snapshot](architecture/SOURCE_AUDIT_2026-11-21.md#assessment-input-snapshot) · [Atomic publication](architecture/SOURCE_AUDIT_2026-11-21.md#keeping-a-saved-assessment-current-through-publication)
6. Draft startup now reads the exact template ID and shares its captured
   job, candidate and template evidence with the saved review digest. An
   unrelated library entry can be unavailable while the requested template
   still opens. Export collection now captures the job, profile, qualifications
   and exact template in one read snapshot. A stale result returns a retained
   failure, and an accepted result uses the captured template for its receipt.
   One HTTP owner now holds the five export and recheck routes. All 24
   paired HTTP responses and a real Linux Office conversion passed. A
   repeat recheck start now recovers the original task while it awaits
   collection. The loopback fixture with a real PDF replays one terminal
   result and verifies one saved event. The next start can request a fresh
   check. The extended fixture passed two conversions and verified the saved
   receipt, recheck, and rejected collection after a template change. The
   opt-in Windows package workflow now runs that fixture with the installed
   converter and PDF interpreter and records their hashes and the test
   binary hash. At `007bf0ab`, all five jobs in run `47226984119` passed.
   The installed-package step verified the single reviewed-export test,
   90 viewport cases, an encrypted workspace restore, repair and uninstall.
   The later `f2de193f` checkpoint reads the role and draft context
   in one snapshot at admission. Its Linux comparison matched 24 responses
   and passed the real two-conversion fixture. At `d1910c48`, collection
   reserves the workspace writer, checks the saved inputs, and saves one PDF
   in that reservation. Repeat the two-conversion fixture on the final
   installed candidate. The owner fixture held a second writer during
   collection, verified that the original conversion remained pending and
   the library had no partial PDF, then observed one save and the exact
   replay after release. At `3d0759f5` a lost start reply also recovers the
   exact reviewed draft, while an explicit refusal shows no other role's
   result. Complete the cold-restart check in this order.

   1. Run the exact installed export fixture with a disposable workspace
      and package hashes. Interrupt the reply after PDF publication, close
      the app and reopen the same encrypted workspace. Capture the saved
      PDF content hash, reviewed text hash and application evidence before
      and after reopening. Repeat with the interruption before publication.
      The `b37b8263` Linux baseline confirmed that a 13,116-byte PDF reopened
      with the original hash after publication. The task status returned HTTP
      400 after restart. Resubmitting the exact request created a second PDF
      and application record. Before publication, restart and retry created
      one PDF and one record. The test used real LibreOffice and fictional data.
   2. Add a durable export receipt keyed by the exact request. Bind it to
      the job, kind and reviewed-input digest. Commit the receipt and PDF
      in the same workspace transaction. A retry of that request can return
      the existing file. Reusing the request ID for different inputs must
      fail before a conversion starts.
      Schema 73 implements this step. The compiled test reopened a schema
      72 workspace, published a PDF, then recovered it by request after
      restarting. Repeating the same request kept one PDF and one record.
   3. Record whether the application archive is still pending, complete or
      unavailable. Exercise an interruption between the database commit
      and archive publication. Reconcile only the recorded PDF and evidence
      under that request, with one application record per export.
      The status route verifies a finalized archive if the final receipt
      update was interrupted. It recreates a missing archive from the
      published PDF when the original context still matches. A partial
      archive retains its files and remains unconfirmed. Near the reader's
      evidence limit, the writer preserves the exact JSON values in compact
      form. The regression reopens those exact archived bytes.
   4. Qualify both interruption points, an unrelated role, a changed review
      digest and the previous-schema upgrade. Verify that only one PDF is
      stored for the same request and that the reviewed text, evidence and
      final packet reopen byte-for-byte. Report archival errors separately
      from the PDF's storage result.

   [Draft startup review](architecture/SOURCE_AUDIT_2026-11-21.md#draft-startup-and-template-snapshot) · [Export collection contract](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-export-collection) · [Admission verification](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-export-admission-snapshot) · [Publication and retry](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-export-publication-checkpoint) · [Recheck verification](architecture/SOURCE_AUDIT_2026-11-21.md#recovering-a-pdf-text-recheck) · [Installed tool qualification](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-export-with-installed-tools) · [Windows package run](https://github.com/strmt7/smart-job-seeker/actions/runs/47226984119)
   [Reviewed request recovery](architecture/SOURCE_AUDIT_2026-11-21.md#reviewed-pdf-export-request-identity)
7. Six form inspection and review-session endpoints share one HTTP owner.
   A single workspace read captures the role, destination, profile and hints.
   Completion checks the exact saved revision in a new snapshot. The paired
   compiled check preserved all 19 scoped responses and the isolated owner
   checks verified start, recovery, cancellation and shutdown. An archive
   change now withholds new manual or queued inspection while the saved
   record stays accessible. The Chromium fixture verified both widths and the
   native owner fixture held the same review while archiving and restoring its
   job. The hosted `reviewed_form_journey` run passed at `c3b0ed5d`. All five
   jobs passed, including the one native fixture for field readback, provenance,
   a staged attachment and the saved record. It used Windows sealed storage
   and a local Chromium form. The Linux attempt stopped at the sealed draft
   boundary. This native fixture belongs to the CPU regression suite. The
   84-case model evaluation still requires independent native scoring. The
   follow-up at `48cd4199` passed all five jobs, including 144 real-browser
   checks and the sealed-draft fixture with the updated answer snapshots.
   The same Windows executable passed 358 actual-zoom layout checks and
   restored the workspace and its five PDFs.
   [Form route evidence](architecture/SOURCE_AUDIT_2026-11-21.md#form-inspection-and-field-projection) · [Archived inspection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-new-form-inspections-on-active-roles) · [Windows reviewed-form qualification](https://github.com/strmt7/smart-job-seeker/actions/runs/47176948580) · [Answer snapshot follow-up](https://github.com/strmt7/smart-job-seeker/actions/runs/47194800998)
8. Opening a reviewed link, rescanning and collecting navigation share one
   HTTP owner. The 12-request compiled comparison preserved method and error
   behavior. The native fictional wizard now collects a successful result
   through the actual endpoint. It checks the new session and retains the
   first step's field and PDF while returning to the earlier section. A shared
   response carries the same field labels, review markers and page evidence
   from both inspection and navigation. The navigation owner checks the
   saved role before taking ownership of the live session. Archiving leaves
   that session available for review and close. The wizard fixture exercises
   the refusal and confirms the same session survives. At `8046b2a5`,
   an incomplete status reply leaves the exact navigation task available
   for retry. An incomplete start reply invokes recovery before any poll.
   Test these interruptions at the installed package boundary. Hold the
   session lookup until the first status reply fails, then resume the
   saved ID. For an incomplete start, confirm the owner supplies the ID
   and the controller collects it with one admission.
   [Navigation route evidence](architecture/SOURCE_AUDIT_2026-11-21.md#form-navigation-owner)
   [Navigation reply evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-form-navigation-task-after-incomplete-replies)
   For inspection, repeat the incomplete status replay with a queued
   role and reload the browser before collecting the same task. Verify the
   first task remains available and that its queue position advances
   only after the exact review opens. With a lost start reply, wait
   for the owner to report the ID and resume it. Confirm one start, zero
   status requests without an ID and one queue advance. The compiled Linux
   app passed both cases at 1,280 and 412 pixels.
   [Inspection recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-admitted-form-inspection)
   Also withhold the session state, then repeat with an active response
   lacking its session ID. Verify the queue remains disabled until retry
   confirms ownership. Close that exact review and confirm the next role
   is still queued. Include the same check after browser restoration on
   the installed bundle.
   [Session recovery evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#retrying-the-session-check-before-opening-the-next-role)
   Hold a background navigation reply while the next role is ready.
   Confirm inspection stays disabled when navigation comes from the
   owner and when it comes from the restored tab. Finish one navigation
   with a recorded failure and return a missing-task result for the other.
   Verify a fresh session check clears the recovery control and enables
   the unchanged queued role. Confirm zero inspection starts during
   both trials.
   [Queue and navigation evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-the-next-inspection-behind-pending-navigation)
   Repeat recovery close, preview close and visible handoff with incomplete
   acknowledgements. Exercise a still-open owner and an idle owner after
   an interrupted status read. Keep queued jobs in their original order.
   Verify that a retry reads the owner and that a visible inspection starts
   only after a confirmed close. Use the installed bundle for this replay.
   [Form close evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#checking-what-happened-after-an-incomplete-form-close-reply)
   Restore a tab with a saved inspection. Return a missing-task response
   and verify the owner can still report a newer active review. Repeat
   with an unavailable lookup, then confirm idle on retry. The queue
   should retain the same role with zero new inspection attempts in
   both trials.
   [Startup inspection evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#rechecking-the-owner-after-a-failed-startup-inspection)
   Start a page capture from an open review and withhold its task ID
   from the acknowledgement. Check that the same control discovers the
   owner's capture. Then restore a tab with an exact saved receipt and
   return an incomplete result. Retry status and verify the captured
   result still belongs to the same review. Use the installed bundle
   at both widths, with zero duplicate capture starts and no taskless
   status requests.
   [Page capture evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-page-capture-after-an-incomplete-reply)
   For answer drafting, withhold the first status result on the checkbox
   advice path and return a different field on the text path. Retry the
   original task once and confirm the field changes only after the user
   chooses **Use this draft**. Restore an older receipt and verify its
   answer displays for reference. Withhold the acknowledgement from an
   accepted start, abort transport after admission, and repeat with an
   unrelated ID. Confirm each status check uses the preassigned task,
   review and field. Reload before the first poll and recover the same
   task without restarting. Repeat a retained admission with changed
   input evidence and verify the worker refuses it.
   [Answer status evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preserving-the-exact-answer-draft-through-incomplete-replies) · [Answer admission evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-an-answer-after-its-start-reply-is-lost)
   Link ranking now passes the interrupted start, wrong acknowledgement,
   malformed status, foreign session and restored-tab cases on the compiled
   workspace. Re-run the installed Windows slice against the same six
   interruptions at both widths. Fail the check if a retry starts again,
   marks a different label or destination, or opens a link. Verify that a
   change to the actual page's link list retires the earlier result and keeps
   the manual-review reason visible. Check the restored panel with keyboard
   and screen-reader focus in the installed app.
   [Link ranking trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-link-suggestions-for-the-reviewed-page)
   Control advice now passes interrupted and empty admission, malformed
   and foreign status, restored receipts and unconfirmed pending-owner
   replies at both widths. Repeat the cases on the installed Windows
   app and verify that retries keep the task ID. Check that keyboard
   users can reach the controls after a matching result. Reopen the
   same review while a focused check owns the ranking and confirm that
   it keeps the original rank and control index. Check manual-review
   guidance after the live page replaces or disables a control.
   [Control advice trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-control-advice-without-a-second-ranking)
   Focused control checks now recover their original crop task through
   incomplete replies. Repeat the seven conditions at both installed
   Windows widths. Restore a tab before its first status read, confirm
   that actions stay within the reviewed control and check that the
   retry and its outcome remain usable with the keyboard and a screen
   reader.
   [Focused control trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-focused-control-check)

   Selected-value review now binds its status to the exact field
   and marks earlier proof stale when the capture changes. Repeat the
   selected-value matrix on the installed Windows package. Include two
   controls with the same visible option, an edited value, navigation
   between fields, an interrupted start and a restored receipt. Verify
   that the completed receipt can be replayed for its field and that
   an obsolete crop leaves the case in manual review.
   [Selected-value trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#verifying-the-selected-value-on-the-exact-field)

   Rendered option review and approval now verify the exact field and
   option. Repeat the duplicate text, interrupted status and stale
   evidence cases on the installed Windows app. Verify that the user
   can find the status by keyboard and that stale evidence leaves
   no selection control. Keep the destination confirmation, one-use
   evidence and live field readback in the checks.
   [Rendered option trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-rendered-option-review)
   Confirmed selection now recovers only the matching action. Repeat
   interrupted admission, incomplete status and same-label controls
   on the installed Windows app. Check that a status retry performs
   one selection, a replacement field cannot receive its result,
   and attachment or field readback problems retain manual review.
   [Selection action trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-confirmed-choice-selection)

   Choice opening and scrolling now bind results to the original
   action, field and direction. Repeat same-label fields, opposite
   directions and interrupted admission on the installed Windows
   app. Check that replay performs one interaction and that lost
   attachments still require manual review.
   [Choice opening and scrolling trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-opening-and-scrolling)

   Dropdown and radio advice now recover the matching review,
   field, answer and control kind. Repeat the paired trials on the
   installed Windows app. Interrupt the start and status independently,
   then reload the workspace tab and retry the same answer. Edit the
   answer and repeat the check in a second field with the same label.
   Confirm that exact matches still return directly. Verify request
   counts separately from model token use.
   [Choice advice trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-choice-advice-for-the-exact-answer)

   Radio questions and options now share the visual status collector.
   Repeat on the installed Windows package with two groups that display
   the same option. Interrupt both admission and status, reload the same
   tab, and check the originally reviewed group. Confirm that the other
   group never displays recovered proof, and a capture change requires
   manual review. Verify that all visual checks leave selection to the user.
   [Radio visual trials](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-a-radio-question-or-option-check)

   Native-only and custom radio groups now coexist in the browser
   inspection. On the installed Windows app, inspect one form with both
   types and one group that mixes the inputs. Verify that the ordinary
   field list includes the native group, the standalone custom group
   gets exact advice, and the group with mixed inputs requires manual
   review. Repeat with a stale snapshot and an already selected option.
   [Mixed radio qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#inspecting-native-and-custom-radio-groups-on-one-page)

   Visual pending and status requests now have a dedicated HTTP owner.
   Its compiled comparison matched ordinary, missing and mismatched requests.
   The browser now bounds the foreground wait and preserves the receipt.
   On the installed Windows package verify that a running task can be
   followed again without another admission.
   [Long-running visual recovery](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#returning-control-during-a-long-visual-review)
   The discovery stopping fixture now follows report progress and preserves
   cancellation, receipt ordering and the unattempted later board.
   Repeat the complete Windows suite at this checkpoint to check the
   earlier timing failure under hosted load.
   [Discovery progress qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#watching-discovery-fixture-progress-under-load)
   Visual admissions now share capture publication and worker startup.
   The eligibility comparison and compiled replies matched. Repeat all
   admission kinds on the installed Windows package with the supported
   native runtime before claiming live model quality.
   [Visual admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-the-visual-review-admission-lifecycle)

   Radio and dropdown advice now share admission and status. The same
   deterministic exact path leaves the worker idle, and status keeps the
   exact answer binding. Repeat the local model path on the supported
   installed runtime when available.
   [Advice owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#sharing-radio-and-dropdown-advice-admission)

   Reviewed choice actions now use a dedicated HTTP owner. Their response
   contracts and native action fixtures matched the original implementation.
   Repeat the installed action fixtures before the release decision.
   [Choice action owner qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#owning-the-reviewed-choice-action-lifecycle)

   The remaining form review collectors now bound their foreground wait.
   On the installed Windows app, repeat the four long-running cases with
   their exact saved receipts and verify status-only recovery.
   [Foreground wait qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-foreground-waits-across-form-review-tasks)

   Focused control status now checks the exact review, rank and index
   before collecting an active or retained result. Repeat active, stale,
   mismatched and retained cases on the installed app.
   [Focused scope qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-focused-visual-status-to-the-reviewed-control)

   Control-ranking status now checks the saved review identity before
   collection, with exact cross-session retirement and legacy
   compatibility. Four endpoints use a dedicated owner.
   [Control ranking qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#control-ranking-and-location-ownership)

   Control ranking now preallocates its identity before the first request.
   Active and retained admission replay requires the original review and
   snapshot. Repeat uncertain acknowledgement and retained-result
   qualification on the installed Windows app.
   [Control admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-the-control-ranking-admission)

   Board discovery now preallocates its durable request identity and
   replays the current or latest retained binding without another fetch.
   Version-one and version-two receipts remain readable. Preserve the
   latest-only retention limit; repeat the exact admission and stop
   cases on the installed Windows package. Older readers cannot read
   new version-three receipts.
   [Board admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-board-discovery-to-its-durable-request)

   Choice advice now preallocates its admission for model-backed and
   direct exact results, retaining the two kinds independently.
   Replay requires the original review, field or group, answer hash
   and snapshot. Repeat both direct and model-backed receipt recovery
   on the installed Windows app.
   [Choice admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-choice-advice-including-exact-answers)

   Six focused and choice visual admission IDs are now preallocated.
   Exact admission replay returns the original crop and capture-save
   result, not a new screenshot or new pending work. Scoped status
   still verifies the current crop and snapshot. Repeat on the final
   installed Windows app, including successful native visual inference
   only when qualified hardware is available.
   [Visual admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-focused-and-choice-visual-reviews)

   Reviewed open, select and scroll actions now preallocate a receipt
   bound to the exact review, option or direction and one-use visual
   task. Identical active or last completed admission returns before
   another grant or interaction; uncertain status is not repeated.
   Repeat the same local fictional cases with the final installed app.
   [Choice action admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-reviewed-choice-actions)

   Whole-page and targeted visual status now share scope validation,
   collection and the bounded 240-read window. Recovery preserves a
   malformed or interrupted capture receipt and renders history rather
   than a form-wide verdict. Repeat the same installed Windows cases.
   [Whole-form recovery qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#scoping-and-bounding-whole-form-visual-recovery)

   The whole-form visual route owner now preallocates exact capture
   receipts, retains one original image and keeps the bounded result
   history. Scoped recovery preserves uncertainty about unknown
   admission metadata. The archive accepts both task ID shapes.
   Repeat the same qualification on the final installed Windows app.
   [Whole-form admission qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#preallocating-whole-form-captures-and-retaining-their-archive)

   Duplicate comparison now binds the ordered pair and pending review
   revision. Exact receipt recovery cannot overwrite another pair,
   and an explicit earlier-status action never renders that advice
   here. Dates are displayed as separate source and observation
   evidence. The original 104-pair proposal cohort is unchanged;
   four authored metadata cases do not replace the required public
   held-out corpus. Repeat on the installed Windows app.
   [Duplicate comparison qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-comparisons-to-the-reviewed-pair)

   Duplicate search now uses the exact original job and normalized page
   for admission, collection and cancellation. Forty-two paired browser
   cases and the same 104-pair cohort passed; partial groups and uncertain
   results preserve their cursor. The comparison status region announces
   updates politely; assistive-technology qualification remains open.
   [Duplicate search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-duplicate-search-to-the-original-page)

   Application destination checks now preserve the original job, route
   kind, external preference and queue owner across recovery. Forty-two
   paired browser trials and four native fictional local-page checks
   passed. Explicit queued recovery collects without advancing another
   tab's queue.
   [Application check qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-application-checks-to-their-original-route-and-queue)

   Listing inspection now preserves its original normalized URL, search
   attribution, saved reinspection job and selected-listings caller.
   Forty-two paired compiled trials and two earlier-queue recoveries
   passed, preserving the previous pointer and stale-description checks.
   [Listing inspection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-listing-inspections-to-their-original-url-and-caller)

   Quick search now binds one original provider, query, freshness
   preference and plan attachment. Forty-eight paired tests recovered
   exact status and provider pauses; an earlier settled result remains
   available after a refused or deferred admission.
   [Quick-search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-quick-search-to-the-original-query-and-provider)

   Paged search now verifies the original ordered request before
   replay, status, acknowledgement or cancellation. The sealed header
   remains compatible with earlier checkpoints; scope deferrals without
   replacing actual results. The extended Windows interrupted/retry
   fixture passed hosted coverage; a separate Clippy failure was
   corrected without changing the request contract. The next hosted
   Windows zero-warning Clippy and full CI both passed. [Paged-search qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-paged-search-admission-to-the-ordered-plan)

   Live career-history advice now verifies an exact preallocated
   session, entry and ordered field receipt before model admission,
   collection or cancellation. The richer current context digest
   remains authoritative. Changed source/value or stale review
   preserves editor values. [History-advice qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-history-advice-to-the-original-review-and-fields)

   Template advice now scopes planning and passage tasks to exact
   document/job/passage/evidence receipts. Interrupted batches retain
   earlier cards and resume one exact passage before considering the
   next. Changed replacements and queues remain untouched.
   [Template-advice qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-template-advice-to-its-original-document-and-passage)

   Document qualification review now binds the exact saved document
   and source digest before model admission, status or cancellation.
   Explicit startup recovery and checked excerpts preserve user
   review. [Document-review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-document-qualification-review-to-its-original-source)

   PDF transcription now reserves, collects and explicitly recovers
   the exact saved PDF, page and normalized area. Incorrect receipts
   and bad image/text results do not replace the original pointer.
   [PDF transcription qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-pdf-transcription-to-the-original-page-and-region)

   Visual PDF review now ties the task, original document and job
   to its compatible archived attempt identity. It checks source and
   context digests, preserves partial output, matches exact stop scope,
   and refuses to create the same archive again after restart.
   [Visual document-review qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#binding-visual-document-review-to-the-original-archived-attempt)

   The 13 local-model document HTTP routes now have a separate
   owner; CPU document reads and reviewed edits remain separate.
   Worker contracts, route methods, replay and error shapes are
   unchanged across 95 paired direct and 126 paired browser cases.
   [Document model route qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#separating-the-document-model-http-owner)

   PDF conversion now reserves the selected source before admission,
   matches scope before saving, and saves the result and typed
   receipt together in schema 75. Exact recovered output remains
   available after reopen and cold backup restore. The browser
   keeps bounded, explicit recovery and original source precedence.
   [Durable conversion qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#publishing-and-recovering-the-exact-converted-pdf)

   CPU text extraction and preview now bind the original source and
   mode/page before admission or collection. They retain bounded
   explicit retry and accepted view ownership, and the actual
   rendered PNGs, text coverage and OCR failure matched.
   [CPU read qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-original-text-extraction-and-pdf-preview)

   Reviewed template edits now bind the exact ordered, reviewed queue
   before preparation or collection, including optional job and
   suggestion evidence. Durable file and archive recovery carry the
   same scope; prior task-only receipts remain supported.
   [Reviewed edit qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#recovering-the-exact-reviewed-template-edit)

   The document context owner now contains the shared visual-review,
   planning and suggestion inputs and current-context verification.
   Nine moved bodies retained exact tokens; the frozen HTTP routes,
   compiled browser and native context tests passed. Reviewed edits
   retain exact identity through uncertain timeout/service responses.
   [Document context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#shared-document-context-and-ambiguous-edit-replies)

   Planning and passage suggestion now capture their saved source and
   current context in a single read snapshot. Reviewed editing reuses
   that projection in its existing snapshot, once per linked queue.
   Three frozen digest values, queue-read counts, the second-connection
   snapshot and actual CPU document checks passed.
   [Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#capturing-template-evidence-once-in-the-original-snapshot)

   The active development plan now keeps its twelve most recent CPU
   verification records, with 322 older records preserved by original
   key and value in the [historical archive](g6/CPU_VERIFICATION_ARCHIVE_2026-12-05.json).
   The task queue, acceptance and dependency fields are unchanged.
   [Plan context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#keeping-historical-verification-out-of-the-active-context)

   Template planning, passage advice and edit binding now reuse a
   single common saved role and candidate projection within the
   existing snapshot. Frozen digests and prior error/absence
   semantics matched. [Shared job context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-saved-role-and-candidate-context-for-template-tools)

   Reviewed-edit preparation now consumes the exact job binding and
   original source from linked suggestion validation. Manual-only
   linked edits still load their saved job context, and independent
   publication and archived-record checks remain authoritative.
   [Prepared binding qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reusing-the-captured-binding-during-reviewed-edit-preparation)

   The eight reviewed form-experience routes now have one HTTP owner,
   with common guard/confirmation/revision validation and unchanged
   per-operation checks. The compiled Linux refusal without sealing
   remains explicit, and the successful sealed lifecycle remains a
   Windows-native qualification requirement.
   [Reviewed experience qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-form-experience-routes)

   The saved-job mutation owner now contains manual add, archive
   visibility, single/batch shortlist and manual-review routes.
   Actual local state changes, stale revisions and ordered mixed
   browser batch outcomes matched.
   [Saved job qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-saved-job-mutations-and-review-reasons)

   Deterministic packet readback now captures its original saved body
   and current evidence readiness in one read snapshot, with the
   first-packet write and conflict semantics unchanged. Actual
   creation, interrupted-reply recovery and fact correction matched.
   [Packet qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#reading-the-deterministic-packet-and-readiness-together)

   Local runtime, model and storage Settings now share one HTTP owner.
   Readbacks, mutation refusal, delay/overlap and actual isolated
   restart behavior match, with eight storage function contracts documented.
   [Settings qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#local-runtime-model-and-workspace-settings-owner)

   Reviewed-history advice and exact-value routes now share one HTTP
   owner with unchanged original digest and scoped receipt semantics.
   Actual refusal, native fictional source lineage and controlled browser
   recovery all matched. [History qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-reviewed-history-advice-and-values)

   Reviewed history now captures job, destination evidence and raw
   profile in one snapshot and constructs the same selected-entry binding
   afterward. The actual fictional form and stale-advice fixture passed.
   [Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-snapshot-for-reviewed-history-context)

   The facts/packet and workspace/store settings and projection contracts
   now have 77 reviewed descriptions; native tests and Rustdoc passed
   with identical non-documentation source. [Contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#workspace-and-store-function-contracts)

   Deterministic packet evidence now uses one ordered projector,
   with exact cited IDs collected during semantic span creation. The old
   citation/hash oracle and invalid stored-identity refusal passed, along
   with actual first-packet creation and correction readback.
   [Packet projection qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-evidence-projector-for-packet-preparation-and-readback)

   Live-form answer routes and their five evidence/provenance helpers
   now share one owner with exact helper bodies. Prepared scope refusal,
   stale terminal replay and fictional wizard/controller recovery passed.
   [Answer qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-live-form-answers-and-exact-provenance)

   The three existing-value snapshot routes share one guard and
   original reader dispatch. The paired real read-only local fixture,
   method refusals and controlled replacement-review races passed.
   [Snapshot qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-existing-value-snapshots)

   The original reviewed-fill route now lives in its own HTTP owner.
   Its ordered confirmation, attempt evidence and session restoration
   passed actual native fictional and paired HTTP/controller checks.
   [Reviewed-fill qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-fill-request)

   The reviewed attachment request now has its own HTTP owner. Exact
   local fictional success/failure, reviewed document identity and
   controlled UI evidence passed. [Attachment qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#one-owner-for-the-reviewed-attachment-request)

   Visual-focus, recapture and link ranking now have explicit owners.
   Paired scope, real local fictional focus/capture and controlled retry
   evidence passed, with the background and HTTP recapture settlement
   sharing an unchanged function. [Advisory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visual-focus-recapture-and-link-ranking-owners)

   Claim-validation now adopts a lazy borrowed index after one full
   slice's worth of comparisons. The rejected eager index and measured
   sparse/small/large cases, duplicate order and paired packet evidence
   are retained. [Claim lookup qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#adaptive-first-match-claim-validation)

   Domain, materials, inference and captured-frame visible function contracts now have
   reviewed descriptions under the structural coverage measure. Non-comment
   code is identical, strict Rustdoc and the CPU suite passed.
   [Function contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#domain-materials-and-inference-function-contracts)

   The 595-line static DOM walk now has an explicit read-only owner and
   typed inventory. `read_form_document` decreased from 1,808 to
   1,208 lines; native visibility/identity/readback checks stay with
   the original caller. The 18 local tests and 17-form full observation
   oracle matched. [Static inventory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-static-form-tree-inventory)

   The final 28 direct HTTP operations now belong to the four feature
   owners, preserving the Windows worker dispatch and method/response
   contracts. The dispatcher is 222 lines. All 83 paired safe
   HTTP cases and two actual local read-only native inventory fixtures
   matched. [Remaining direct route qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-direct-http-route-owners)

   The smaller libraries and persisted evidence/review contracts now
   include 131 newly documented visible functions, bringing coverage to
   1,172 of 1,931. Continue the browser recorded-form,
   workspace/store root, and app evidence/task contracts, starting with
   the highest-impact owner boundaries. [Contract qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#small-libraries-and-persisted-evidence-function-contracts)

   The rendered-control verification and navigation reference phase now
   returns a typed inventory before final mapping. The 353-line phase and
   846-line remaining mapping are byte-identical; all paired local native
   tests and full oracle observations match.
   [Rendered inventory qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#typed-rendered-form-inventory)

   Bounded label/error-reference selection and selector/radio context
   construction have pure owners, two new focused regressions and exact
   paired native observations. The remaining 707-line field mapping and
   original timing boundaries are retained.
   [Field context qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#native-field-reference-and-selector-context)

   The visible Rust function contract presence inventory is complete
   (1,943/1,943). Continue semantic review of existing contracts,
   private helpers, platform configurations and caller invariants rather
   than rewriting accurate comments for count alone. The validation
   context and six detached-task owners now have focused regressions.
   [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#visible-function-contracts-validation-and-worker-launch)

   The remaining app-level worker admissions and Linux PDF
   writer passed local tests; retain the failure evidence and
   ownership rules. The Windows-only discovery reader now handles
   thread refusal; hosted CI at `b2734933` passed.
   The measured named function contract inventories are complete:
   Rust 1,948; web JS 581 top-level and 181 nested; Python 443 public
   top-level and 99 direct class methods; PowerShell 28 production
   functions. Continue semantic/private and callback review where
   meaningful rather than rewriting accurate comments for count alone.
   [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#complete-measured-named-function-contracts) The static group scan now bounds repeated radio-requirement observation,
   rejects incomplete requirements, and retains the matching native fixtures.
   [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#bounded-native-radio-requirement-scan)
   [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#static-group-scan-and-complete-named-web-contracts)
   [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#remaining-app-worker-launch-and-web-contracts)
   The field-editor phase is now a distinct owner with an indexed suggestion
   lookup, matched compiled browser behavior and accessible option status.
   Continue extracting other preview phases only where there is a distinct
   lifecycle or test benefit; preserve the compiled UI and native
   qualification. [Qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#form-editor-ownership-and-accessible-selection-status) Do not retry external operations or
   restore consumed authorization on worker failure.

   In parallel with subsequent single-worker local development,
   run the existing hosted Windows CPU installation qualification
   on a clean main checkpoint (standard user, bundled CPU tools,
   fictional reviewed-form journey and previous-schema upgrade
   where supported). Do not enable live provider checks or release
   the package. [CPU qualification run 47539867795](https://github.com/strmt7/smart-job-seeker/actions/runs/47539867795)
   started on main checkpoint `1118e5bf` at 16:04 UTC on 5 December.
   It includes the previous-schema workspace and installation upgrade,
   bundled CPU tools, standard-user installation and fictional reviewed
   form journey. All five jobs passed, including previous-schema restore,
   standard-account upgrade, fresh install, repair, installed reviewed
   PDF/DOCX edits and both 90-case installed viewport matrices.
   Offline PDF setup, live provider and native-model checks were not
   requested. [Hosted install qualification](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#hosted-previous-schema-upgrade-and-fresh-install)
   [Microsoft: installation context](https://learn.microsoft.com/en-us/windows/win32/msi/installation-context)
   distinguishes per-user and per-machine installation scope; the
   app uses its existing custom package and should retain its
   standard-account behavior without elevation.
9. Keep desktop tool HTTP routes and settings recovery together. The
   extracted route owner preserved 34 compiled responses across normal,
   missing and wrong-method cases. The shared browser controller recovered
   exact pending IDs at both widths without launching new work and kept
   the verified PDF path when an optional diagnostic failed. The PowerShell
   installed and standard-account drivers document all seven parameters.
   Repeat the same return-state checks on the final installed bundle.
   [Desktop tool owners and receipts](architecture/SOURCE_AUDIT_2026-11-21.md#desktop-tool-http-and-settings-owners)
10. The five phrase-planning endpoints share one HTTP owner. The request input
    digest, reviewed-fact coverage and bounded prompt come from one snapshot.
    Search entry points refuse superseded bindings through that owner. The
    paired executable run matched 17 responses. The task replay independently
    checked the saved phrases, input digest and coverage across a fact edit.
    Compare real generated phrases on the supported model before changing
    prompt wording or reducing its evidence.
    [Search plan ownership and qualification](architecture/SOURCE_AUDIT_2026-11-21.md#search-phrase-planning-and-the-selected-search-binding)
11. The eight saved-listing evidence routes share one HTTP owner. The paired
    compiled run matched the status and response bytes for 27 requests.
    The route owner passes admission, collection and saved listing checks to
    their existing tasks. Verify the same behavior on the installed Windows
    package and retain the separate live provider receipts.
    [Listing evidence HTTP ownership](architecture/SOURCE_AUDIT_2026-11-21.md#saved-listing-evidence-http-owner)
[Source and parser scope](architecture/SOURCE_AUDIT_2026-11-21.md#structural-coverage-of-the-december-2-tree)

To establish whether the fit workflow adds practical value, freeze comparison
roles and candidate evidence before reviewing any output. Include direct
support, ambiguous wording, valid contradictions, a profile edit outside the
prompt excerpt and changes to a saved listing. Record whether the reviewer
found the correct source, corrected the verdict, kept the correction separate
from the model score and recognized stale evidence after reopening. Measure
time to a verified decision separately from the native model time. Use the
same reviewed material and the same follow-up edits for each product compared.
[Fit rubric protocol](g1/FIT_PANEL_PROTOCOL_2026-11-23.md) · [Teal Job Matcher](https://help.tealhq.com/en/articles/12060992-using-the-job-matcher) · [Huntr responsibility and qualification coverage](https://help.huntr.co/en/articles/11031087-responsibility-qualifications-matching)

### Hosted checks during planning updates

The full native workflow runs on a main push that changes a compiled input
or any path outside the planning, architecture and workspace evidence
allowlist. Pull requests and explicit native qualification dispatches still
run their normal checks. Record the verified source commit in assessment
documents so later records can cite the exact code that ran.
The documentation-only run at `079d0f4d` was canceled after the source
and link checks. Its application code matches `cf0234a9`.
The separate coverage workflow measured, uploaded and retained its LCOV
report at `b4554152`, whose application and test inputs match `af8f0fa5`.
Its instrumented Windows run passed 1,708 Rust tests with 468 ignored.
GitHub retained the 951,401-byte report archive. The GitHub connector
retrieved it after the command-line download was denied. An aggregate
coverage percentage was not independently recalculated in this checkpoint.
[GitHub Actions path filtering](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#onpushpull_requestpull_request_targetpathspaths-ignore) · [Windows coverage](https://github.com/strmt7/smart-job-seeker/actions/runs/47337172934/job/145055455327)

### Portable saved jobs

1. The workspace exports a versioned JSON list with the saved ID, title,
   employer, location, listing address, source, application stage,
   archive flag and requisition. ID ordering makes offline comparisons
   repeatable.
2. The endpoint reads one database snapshot, serializes within the
   workspace transport bounds and completes the response before serving
   the download. An oversized workspace receives a complete error
   response.
3. The compiled browser checks exercised the exact file at both widths
   after the ordinary ranked response reached its limit. The compiled
   Linux endpoint passed the extended 120,000-row qualifier after
   restart. The opt-in Windows run confirmed the same export through the
   encrypted workspace and later failed its keyboard check. The standard
   Windows run on that source passed. The updated keyboard qualifier also
   passed 358 zoom cases and all three dividers on Windows. Repeat the
   download from the installed standard-account workspace. The updated
   restore runner checks both archived and active roles, verifies every
   field, and compares decoded bytes before and after relocating the
   workspace. The compiled Linux SQLite app and installed standard-account
   Windows package both matched the tracker bytes before and after the
   restore. The upgrade from a retained prior package passed under a standard
   account. The offline setup run passed its unavailable download and
   packaged recovery across restart under the same account restrictions.
   [Export evidence](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#measuring-the-shape-of-a-portable-job-tracker--3-december-2026) · [Closed-restore export](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#portable-tracker-after-a-closed-workspace-restore) · [Hosted verification](https://github.com/strmt7/smart-job-seeker/actions/runs/47118224320)

## Native token efficiency checks

Measure paired development cases on the same pinned model, tokenizer,
projector, context size, template and reasoning configuration. Compare prompt
and completion tokens per accepted result, including failed passes, retries
and verification calls. Record the runtime's reasoning-presence check and
use a separate reasoning count when the runtime reports and verifies one.
Keep cold and warm runs separate so repeated-prefix reuse has an observable
denominator. A CPU fixture can verify exact prompt evidence and selection
behavior before model execution resumes.

| Stage | Current caller budgets to measure | Evidence to preserve |
| --- | --- | --- |
| Phrase planning | 800 requested output tokens | Preserved identifiers, reviewed qualifications, freshness binding and resulting ordered queries |
| Advisory answer | 900 for initial or style generation, 700 for evidence review, 500 for omission review | Exact question and limits, supported facts, evidence findings and user review |
| Offline form qualifications | In the repeated-claim fixture, nine requests fell to five. Prompt text fell from 12,285 to 5,716 bytes. | Re-resolve every cited record, preserve quantity and question checks, and compare complete native review outcomes on repeated and unique claims. |
| Fit assessment | 256 for fact selection and 1,600 for the main fit request, plus conditional verification passes | Same criterion and evidence pairs, reconciled verdicts, captured coverage and stored review |
| Visual document review | 4,096 for a structured image pass and 1,000 for a document content check | Exact PDF and page, rendered findings, linked candidate facts and independent page review |

These values are caller requests. The native adapter validates them against
the configured completion capacity and reserves the admitted budget for
reasoning and output together. Verify measured counters from the response.
Record native latency, decoder timing and accept or stop outcomes for each
case. Apply the same independent quality thresholds to both variants before
adopting a shorter context or reducing a completion budget.
[Phrase planning](../apps/web_app/src/search_planner.rs) · [Advisory answer stages](../apps/web_app/src/answer_task.rs) · [Fit stages](../apps/web_app/src/fit_task.rs) · [Document visual review](../apps/web_app/src/document_visual.rs) · [Native completion bounds](../crates/waypoint_inference/src/llama_cpp.rs)
[Repeated claim fixture and follow-up](g1/TOKEN_EFFICIENCY_2026-12-01.md#repeated-qualification-claims-in-offline-form-review)
[Advisory answer repair fixture](g1/TOKEN_EFFICIENCY_2026-12-01.md#keeping-unresolved-evidence-in-advisory-answer-repair) · [Missing-detail review comparison](g1/TOKEN_EFFICIENCY_2026-12-01.md#checking-which-qualifications-are-already-in-the-draft)

## Non-GPU release gate summary

The latest CPU candidate `bad81171` retains exact runtime syntax
while completing the named JavaScript parameter/return documentation.
Its local compiled archive, workspace and layout checks passed, as
did the exact ordinary Windows CI, coverage and a separate fresh
standard-user CPU installation with the reviewed fictional form journey
at `8f7f8071`. The CPU package is qualified only for the recorded scope;
the real target desktop and positive longitudinal recycled-opening
evidence remain open.
The preceding behavioral change `8569c450` passed all five exact hosted
Windows CI jobs and coverage at `7475b858`. The preceding archive change `34c7a880` passed all five
hosted jobs and coverage at `f4e52964`.
The prior production candidate `307da780` and its exact hosted candidate
`1a565e7b` passed the documented compiled, workspace and Windows checks.
The verification-only checkpoint `c96426b0` passed its matched public and
fictional studies, local Python checks and exact hosted candidate `a3339672`.
The same source also passed a separate fresh standard-user CPU installation
and reviewed fictional form check before the archive read changes.
The preceding automated candidate `ccf78ce7` passed its source-bound
Windows checks. Upgrade and offline PDF recovery remain bound to earlier
exact source checkpoints. The latest fresh CPU package now includes the
notification-area, default-browser and publisher-status changes. Remaining
criteria are not silently waived. Use this table to
resume the existing R01–R14 plan without repeating unchanged evidence.
The user has excluded cybersecurity and GPU-related work from this
development scope. No release is authorized by these observations.

| Gate | Current CPU evidence and remaining decision |
| --- | --- |
| R01, R02 | Bounded local control plane and frozen 102-input intake verified on CPU. The 84 held-out native scores and complete model-driven journeys remain unmeasured (native-model scope). |
| R03, R04 | Actual local Chromium fixtures and independent schema oracle match, and compiled editor/saved-preview flows pass. Full unfamiliar-form model completion is not qualified. |
| R05 | Prior documented candidate/action boundaries remain unchanged. No new cybersecurity qualification is in scope; no real application action was taken. |
| R06 | Installed CPU document processing, reviewed export, linked review, PDF recovery and replay pass at the recorded revisions. Native generated-document quality remains a separate model gate. |
| R07, R08 | Fictional CPU discovery/ranking, the 120,000-job ranked workspace, and independent public advertisement comparison are qualified at their recorded revisions. The separate public studies retain four likely copies, one observed destination, one unresolved pair and two unavailable pages without forcing a vacancy decision. Eight temporal board cohorts cover 2,660 distinct posting identities; the extended replay reopened 2,489 identities and preserved two same-posting reappearances and five requisition metadata refreshes without inferred closure. Confirmed recycled openings remain open. The installed CPU qualification disabled live providers; the separate native current-source run verified Jobicy availability and published Ashby/Greenhouse pay with cold reopen. Native fit calibration remains unmeasured. |
| R09 | Prior reviewed-lesson storage and inventory fixtures pass; model-dependent lesson promotion comparisons remain open. |
| R10 | Hosted 4,051-record and 16,501-attempt restore/reopen tests, exact unsent draft and linked PDF evidence pass. Latest local compiled archive groups, initial read focus, nested paging recovery and superseded-page rejection pass. No email was sent or application submitted. |
| R11 | Latest exact-source fresh standard-user CPU package, default shortcut, repair/interrupted repair, restore, reviewed template edits and uninstall pass. Upgrade, standalone reviewed export and offline PDF setup pass in separate earlier runs. Final native-model bundle and target hardware qualification are excluded from this pass. |
| R12 | Local compiled interface, keyboard, layout and accessible-name checks pass, including archive record groups, initial read focus, nested pager focus and retained evidence after errors. The exact current hosted Windows matrix, nested-pager regressions and 90 installed viewport checks passed. Real target display scaling, assistive technology and tray acceptance still require the actual Windows desktop; use the runbook below. |
| R13 | Current source map and all measured visible/named function contracts are retained, plus exact refactor comparisons, tool regressions and dry-run retention. All 776 named web JS declarations now have measured simple argument/return tags, with exact unchanged runtime trees; this does not establish semantic correctness of every private helper or callback. |
| R14 | Latest selected CPU candidate has source-bound Linux, compiled browser, hosted Windows and exact fresh installed-package evidence. Target interaction and positive longitudinal evidence remain open; excluded model/GPU and cybersecurity gates are not waived. No final release claim. The maintainer alone decides supported scope and release after reviewing the open gates. |

## Target Windows non-GPU interaction acceptance

The automatic CPU checks do not establish how the installed application
behaves with real Windows display scaling, keyboard and assistive technology.
This is a separate, non-model acceptance pass in a disposable standard-user
workspace; never send a real application or install the native model for
this pass. Keep the workspace and receipts private. The maintainer can
defer this gate until the target Windows desktop is available, but cannot
count it as passed in advance.

The [6 December hosted CPU receipt](g6/WORKSPACE_SNAPSHOT_2026-12-02.md#final-exact-source-standard-user-cpu-qualification)
records source `8f7f8071` and its exact package digest. That run retained
layout and browser observation artifacts, not a downloadable release ZIP.
Use the privately retained package only if its digest matches that receipt.
If it is unavailable, build the recorded source or a later documentation-only
`main` revision with unchanged build inputs. From the repository root, create
a new private CPU qualification package (no llama.cpp or model weights):

```powershell
if (git status --porcelain) { throw 'Use a clean build checkout' }
git rev-parse HEAD
./apps/web_app/scripts/build-windows.ps1 -Release
if ($LASTEXITCODE -ne 0) { throw 'CPU build failed' }
$folder = New-Item -ItemType Directory -Path ("target/target-cpu-" + [guid]::NewGuid().ToString('N'))
$bundle = Join-Path $folder.FullName 'cpu-qualification.zip'
py -3.13 -B apps/web_app/scripts/package-windows.py --release --no-llama-cpp --output $bundle
if ($LASTEXITCODE -ne 0) { throw 'CPU package assembly failed' }
Get-FileHash -LiteralPath $bundle -Algorithm SHA256
```

If the build helper reports a custom Cargo target directory, pass its
release-profile directory as the packager's `--build-dir`. Record the actual
source, bundle and installed executable digests. A local rebuild is not
assumed byte-identical to the hosted bundle: keep its receipt separate. In
a disposable Windows VM, the standard-user baseline for the same compiled
executable is `./apps/web_app/scripts/qualify-standard-user.ps1 -WithCpuTools`
from an administrator PowerShell session; the app runs as a fresh standard
user, and the driver records its separately assembled bundle. Do not run
the disposable-account driver against the user's actual workspace. Follow
the [per-user installation guide](RUNTIME_SETUP.md#default-installation) for
the private package. Do not publish either qualification package.

The test sequence follows the current [Microsoft Edge accessibility testing
guidance](https://learn.microsoft.com/en-us/microsoft-edge/accessibility/test),
[Windows Narrator scan mode](https://support.microsoft.com/en-us/accessibility/windows/narrator/chapter-3-using-scan-mode),
[WCAG 2.2 reflow](https://www.w3.org/WAI/WCAG22/Understanding/reflow.html)
and [focus visibility](https://www.w3.org/WAI/WCAG22/Understanding/focus-not-obscured-minimum.html).
The automatic tree matrix observes names, roles and counts under the tested
view states, not the actual spoken output or full conformance.

| Step | Target Windows operation and required observation |
| --- | --- |
| 1. Bind and start | Record the verified package and installed executable digests, actual source, OS build, account type, Chrome/Edge versions, display dimensions and scaling. Start the app from its documented shortcut in a disposable standard account. Confirm one workspace, correct startup and no unexpected interaction with a real employer. |
| 2. Display scaling and browser zoom | At 100%, 125%, 150% and 200% Windows display scaling where supported, check the job list and five workspace views in installed Chrome and Edge at normal zoom and representative 200%/400% zoom. At a 320-CSS-pixel width, ordinary text and controls remain readable without page-wide horizontal scrolling; inspect intentional scroll regions separately. Capture the actual displayed viewport, not just a CSS setting. |
| 3. Keyboard navigation | Use Tab/Shift+Tab, Enter and Space through visible search, profile, documents, applications and settings; verify visible focus, meaningful order, access to splitters and menus and no focus trap or hidden focused control. Test narrow navigation, dialogs and focus return after closing or cancelling. Record the first control and exact steps for every failure. |
| 4. Assistive technology | With the installed Narrator version, use scan mode to find headings, landmarks and links and switch to normal control interaction for editors. Verify the expected control name, role and current value, and that a status update is announced without stealing focus. Include the fictional repeated/multi-select form with filtering, next/previous pages, retained selections, count updates and the 100-selection cap. Do not click an employer action or start a native model. |
| 5. Saved records and documents | Open a fictional saved attempt with multiple answer and screenshot pages. Use Enter/Space on its next/first controls; observe retained focus and old evidence while waiting, spoken busy/completion/error status, focus on the replacement control after success and retry without losing the previous page. Inspect its linked PDF and page image, use keyboard zoom/pan controls, reopen the same evidence after restart, and check error explanations for missing or changed fictional files. Verify an unsent email/draft remains unsent. Record the actual file and result identity hashes. |
| 6. Settings and persistence | Exercise compact/comfortable density, motion preference, panel reset, profile edits, storage path selection and the offline PDF tool state in the disposable workspace. Restart and check the same values, current status and recoverable notices; do not replace any real workspace. |
| 7. Tray and lifecycle | Start from the standard-user shortcut, bring the existing workspace forward, close the browser window, reopen from the tray, then exit and restart through the supported controls. Observe exact app/listener lifecycle, retained fictional state and no duplicate workspace or unexpected lingering child. In a disposable account, verify the retry label and tooltip when the default browser cannot open, then restore the default browser and retry; do not change the user’s real associations. Restore the account and display configuration after qualification. |
| 8. Record and decide | Record exact identities, widths/scaling, browser and assistive-technology versions, pass/fail for each sample, relevant screenshots and observed announcements in private evidence. Keep failed and incomplete cases, fix only the owned mechanism and rerun the matched case. A missing target state remains unqualified. This is a release decision input, not approval to publish. |

## PC-return runbook

Run from the repository root in PowerShell. Use a fresh clone or a checkout
already on the intended `main` commit. Keep the fictional input ZIP in private
storage. The ZIP is 401,632 bytes and contains 616 input files plus its manifest.
This command verifies the transfer before it extracts or runs any input.

```powershell
$zip = (Resolve-Path (Read-Host 'Location of smart-jobseeker-frozen-evaluation.zip')).Path
$expected = 'd68d10ad9680bd97909dd112e7566913a4ed34ed5599e7917fdb98635d1b00e3'
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $expected) { throw 'Unexpected ZIP digest' }
$root = New-Item -ItemType Directory -Path ("target/intake-" + [guid]::NewGuid().ToString('N'))
Expand-Archive -LiteralPath $zip -DestinationPath $root.FullName
$panel = (Resolve-Path (Join-Path $root.FullName 'evaluation')).Path
$corpus = Join-Path $panel 'intake-corpus.private.json'
py -3.13 -B tools/qualify_preparation_ui.py --preflight-panel $panel --corpus $corpus
if ($LASTEXITCODE -ne 0) { throw 'Frozen input verification failed' }
py -3.13 -B tools/summarize_form_panel.py --compiled --release-intake --partition held_out `
  --corpus $corpus --archive-root $panel --output (Join-Path $root.FullName 'intake.private.json')
if ($LASTEXITCODE -ne 0) { throw 'Held-out intake failed' }
```

Expect 102 verified cases and corpus SHA-256
`23dac8f8a36f7ab256b1149ed2db289e9c051aa2c7177c356506d386196f68e6`.
The ordered candidate and archive binding digest is
`af5ade2763ee0beced6134e956b648a8ee4aa58f4f0b6b77f0a743608298c111`.
The intake report initially records 84 missing held-out receipts. Store all
new run output beside the extracted panel or in the qualifier's own freshly
allocated directory under `target`. Preserve the input tree for repetition.
The CPU documentation check parsed all seven PowerShell blocks and checked
the flags for all 14 Python invocations against the current tools. It ran
the intake block in PowerShell 7.6.5 using Linux's Python 3.13 equivalent of
the `py` launcher. The source archive verified and all 84 receipts were
still missing. The native run commands require Windows and the reviewed model.

For the first development rehearsal, select the verified extracted Windows
package's **app directory**, the actual Node executable, the local
`playwright-core` module directory and the reviewed model directory. The
qualifier prepares its browser and runtime from that package and builds the
workspace app from the current checkout. The receipt binds the build input,
app executable and browser digests. In Settings check the exact Qwen3.8-27B
weights and matching vision projector
under the owned loopback llama.cpp runtime. Use the reviewed 65,536-token
configuration with its supported reasoning setting. The default profile
requires at least 23 GiB free system RAM at startup and a 6 GiB host reserve.
The five-case fit controller needs at least 26 GiB available for its 20 GiB
job and the same reserve. A mixed form rehearsal has the same minimum. A
contacts-only rehearsal requires 24 GiB available for its 18 GiB job and reserve. Both
controllers recheck available memory during execution and retain interruptions.

```powershell
$package = (Resolve-Path (Read-Host 'Extracted verified package app directory')).Path
$nodeExe = (Get-Command node -CommandType Application).Source
$playwright = (Resolve-Path (Read-Host 'Local playwright-core module directory')).Path
$model = (Resolve-Path (Read-Host 'Reviewed model directory')).Path
$case = Join-Path $panel 'packet'
$caseArgs = @('--corpus', $corpus, '--case-id', 'packet',
  '--fixture', (Join-Path $case 'fixture.private.json'), '--source-directory', $case,
  '--candidate-snapshot', (Join-Path $case 'candidate.private.json'))
if (Test-Path (Join-Path $case 'pdfs') -PathType Container) {
  $caseArgs += @('--candidate-documents', (Join-Path $case 'pdfs'))
}
py -3.13 -B tools/qualify_preparation_ui.py @caseArgs --package $package `
  --node $nodeExe --playwright $playwright --model-directory $model
```

Use the printed qualification directory. Inspect `qualification.private.json`,
the verified case ID, terminal state and resource/teardown outcome. Regrade
the packet case against the frozen development partition. The report keeps
the other seventeen development cases in the denominator.

```powershell
$firstRun = (Resolve-Path (Read-Host 'First preparation qualification directory')).Path
py -3.13 -B tools/summarize_form_panel.py --compiled --partition development `
  --corpus $corpus --receipt (Join-Path $firstRun 'qualification.private.json') `
  --output (Join-Path $root.FullName 'development-packet.private.json')
if ($LASTEXITCODE -ne 0) { throw 'Development receipt could not be regraded' }
```

For subsequent summaries, supply one `--receipt` per case in the selected
partition and use a new output filename. For paired comparisons, pass the
separately executed baseline with `--baseline-receipt`. The compiler, app
and selected model configuration must agree with the intended experiment.
A relabelled native attempt or shared evidence between candidate and baseline
is rejected.

If the original model is on another drive, the first preparation run makes a
verified 14,077,539,936-byte copy. Keep that run directory and select its
managed revision for later cases. They can hard-link the same verified pair
on the checkout's volume.

```powershell
$revision = (Get-Content -Raw apps/web_app/native-model.json | ConvertFrom-Json).revision
$model = (Resolve-Path (Join-Path $firstRun "appdata/smart-job-seeker-control/native-models/$revision")).Path
```

Run the full development partition in one ordered segment. It includes a
fresh `packet` attempt. Regrade the segment as one collection, with all 18
cases as the planned denominator. Compare the earlier packet rehearsal
separately. Check the first failure and teardown for any unqualified journey
before proceeding to held-out work.

```powershell
py -3.13 -B tools/qualify_preparation_ui.py --run-panel $panel --partition development `
  --corpus $corpus --package $package --node $nodeExe --playwright $playwright --model-directory $model

$development = (Resolve-Path (Read-Host 'Printed development panel qualification directory')).Path
py -3.13 -B tools/summarize_form_panel.py --compiled --partition development `
  --corpus $corpus --archive-root $panel --receipt-directory $development `
  --output (Join-Path $root.FullName 'development-panel.private.json')
if ($LASTEXITCODE -ne 0) { throw 'Development panel receipts could not be regraded' }
```

After reviewing the development results, run the held-out partition through
the same compiled launcher. The command below uses one worker and runs all
84 cases in sorted case ID order. For shorter sessions add `--max-cases` with
a positive count. Retain the printed segment directory even when the command
exits with a failed grade or harness error.

```powershell
py -3.13 -B tools/qualify_preparation_ui.py --run-panel $panel --partition held_out `
  --corpus $corpus --package $package --node $nodeExe --playwright $playwright --model-directory $model

$segment = (Resolve-Path (Read-Host 'Printed preparation panel qualification directory')).Path
$segments = @('--receipt-directory', $segment)
py -3.13 -B tools/summarize_form_panel.py --compiled --release-intake --partition held_out `
  --corpus $corpus --archive-root $panel @segments `
  --output (Join-Path $root.FullName 'held-out-segment.private.json')
```

If work stops, inspect the last attempted directory and the owned-process
outcome. After resolving the issue and verifying teardown, use
`--after-receipt <path-to-qualification.private.json>` for a finalized
receipt with a recorded stop or at the end of a planned segment. Use
`--after-case <last-allocated-case-id>` when the finalized receipt cannot
establish continuation. A partial `qualification.pending`
file remains private diagnostic evidence. Append each subsequent directory
to `$segments` as another `--receipt-directory` pair and use a new summary
filename. Check `collections_without_receipt` and the original directory
before drawing conclusions about the missing case. Keep any diagnostic retry
separate from the original held-out result.

Ctrl+C during an active command leaves a distinct stop in the last case's
published receipt, including its log digest and teardown result. Regrading
keeps that interrupted case in the planned denominator and reports the
operator stop separately. [Panel execution and receipt collection](FORM_EVALUATION.md#sequential-native-panel-runs)

Run the adjacent workflows independently so a failure in one remains visible.
The working directories for Office/PDF and native APPDATA below are the
qualified, test-owned directories under `target`. Use the default document
flow to cover both the CV and the letter.

```powershell
py -3.13 -B tools/qualify_fit_panel.py --preflight-only
py -3.13 -B tools/qualify_fit_panel.py --package $package --model-directory $model
py -3.13 -B tools/qualify_fit_workflow.py --licence-control --package $package --model-directory $model
$control = (Resolve-Path (Read-Host 'Test-owned Office and PDF control directory')).Path
$appdata = (Resolve-Path (Read-Host 'Test-owned native APPDATA')).Path
$browser = (Resolve-Path (Read-Host 'Headless Chromium executable')).Path
py -3.13 -B tools/qualify_document_journey.py --flow documents --control $control `
  --native-appdata $appdata --browser $browser
./apps/web_app/scripts/build-windows.ps1 -Release
py -3.13 -B tools/qualify_workspace_backup.py --executable target/release/waypoint_web.exe
py -3.13 -B tools/qualify_layout.py --executable target/release/waypoint_web.exe --browser $browser
```

The compiled single-job fit workflow and five-case semantic panel answer
different questions. Regrade the five-case run by passing its printed
directory to `py -3.13 -B tools/grade_fit_panel.py`. After a confirmed
interruption, the same command can recover consecutive per-case checkpoints.
It reports numerical observations while runtime teardown and model
qualification remain unverified. Keep native diagnostics and the aggregate
grade together. For a real
workspace backup, close the app first and use `workspace_backup.py create`,
`verify` and `restore` with the separately retained manifest digest. Select
the newly restored directory through Settings and review the recovered job,
documents and application history before trusting it with ongoing work.
[Fit controller checkpoint](https://github.com/strmt7/smart-job-seeker/commit/acc24cee0fd7de2008ef475e29b464a7488a74c9) · [Fit protocol](g1/FIT_PANEL_PROTOCOL_2026-11-23.md) · [Exact backup commands, scope and key requirements](RUNTIME_SETUP.md)
