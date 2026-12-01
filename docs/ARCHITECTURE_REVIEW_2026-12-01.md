# Architecture review and release priorities

1 December 2026. The release target is a private Windows workspace that helps a
job seeker find a role, assess its requirements against their own evidence,
prepare correct documents, and recover the state of an application review.
A trustworthy result must say which vacancy, document, page state and user
decision it belongs to. The [active development plan](ACTIVE_DEVELOPMENT_PLAN.json)
contains the full acceptance criteria.

## Design decisions

| Area | Observed gap | Decision and implementation path |
| --- | --- | --- |
| Discovery and role identity | A 60-route publisher pilot found one confirmed copy linking to its exact vacancy. The 120 search results contained zero exact vacancy URLs. The same saved URL can also change requisition while a check result is open. Direct board imports survive restart while the process-local coverage disappears. | Make the saved role, each source observation and each application-route check separately identifiable. Keep the requested URL, final URL and observed role revision with the check. Reuse those identities in `saved_listing_binding.rs`, `saved_listing_evidence.rs` and the contact preflight. Reuse durable board checkpoint patterns from web search. Compare provider coverage by unique verified vacancies and useful manual outcomes. |
| Fit and duplicate review | An apparently correct fit outcome could be graded without the independent reviewer’s actual response. Requisition numbers can be reused across publication scopes. | Tie fit scores to the listing and facts, and retain the independent reviewer’s exact output. Keep unsupported facts and missing criteria visible. Use source-scoped identity and reversible candidate review in `fit_task.rs`, `grade_fit_panel.py` and `duplicate_review.rs`. Measure false links and missed links alongside useful matches. |
| Documents | Selectable text can be invisible, occluded or missing rendered form values and annotation appearances. An edit accepted by extraction alone could leave every page pixel identical. | Bind each reviewed PDF to original bytes, exact pages, extracted text and independent native renders. Use the existing PDF worker and review surface for visible-edit checks and uncertainty. Keep annotation comments out of candidate facts. Test Unicode, mixed content, long documents and partial views before opening acceptance to more forms. |
| Form assistance and local learning | Reaching a review page, proving saved answers and proving the retained packet are separate observations. A previous correction can outlive the form or policy that justified it. | Reuse frozen case identity from discovery through rendered page, draft, readback and terminal receipt. Bind each reviewed lesson to its scope, revision and optional expiry. A missing final screenshot, document digest or current manifest should leave a historical observation with the exact missing proof named. Compare learned and unassisted journeys on identical frozen inputs. |
| User control and recovery | An upload gesture can be followed by a request whose purpose and delivery are unknown. A prepared `.eml` could exist locally after a lost response with no verified recovery action. | Keep user review, observed external effects and delivery confirmation as independent records. Preserve the exact prepared files, then use an authenticated read to reopen them. Retain the original stop or effect warning when ancillary evidence is missing. A restored packet can be reviewed and downloaded by the user. |
| Saved workspace | Visibility, job stage, manual review and duplicate identity have different meanings. An inactive role can make later review harder to find in a crowded active list. | Use the job-keyed archive revision as a reversible visibility choice. Preserve the role, its application stage and the files at that job identity. A stale tab must read the latest choice before changing it. Keep archive and restore available on both focused views and prove restart behavior. |
| Private storage and installers | Interrupted exports and occupied paths can prevent retries. Runtime file enumeration can retain a handle that blocks package repair. | Stage verified database files before publishing to a new name. Reuse lexical ownership for workers, directories and temporary files. Treat a full workspace recovery as database, DPAPI key, settings and referenced artifact recovery. Qualify an actual reopen on the intended account. |

HTTP validators and the W3C provenance model describe the distinction between an
address and the version that was observed. Teal documents focus through an
archive, and Huntr documents grouping the application materials for a role.
Smart Jobseeker’s useful combination to evaluate is role-versioned evidence,
correct document readback and recoverable local review. A comparative claim
needs matched observed workflows. [HTTP validators](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.8) · [W3C provenance](https://www.w3.org/TR/prov-dm/#concept-entity) · [Teal tracker](https://help.tealhq.com/en/articles/14435727-how-to-track-your-job-applications) · [Huntr packets](https://help.huntr.co/en/articles/14367332-application-hub-and-packets)

## Implementation order

1. **Qualify complete journeys.** Use the frozen representative and held-out
   inputs in R02 through R05. Record intended final review and intended manual
   stop as different successful observations. Report planned, attempted, scored
   and verified counts by family and locale. Count the exact independent
   receipts before comparing candidate improvements. Record native transport,
   output validation and observed workflow outcome at each stage. An
   interruption belongs in the run record with its failed stage.
   [Inspect AI evaluation logs](https://inspect.aisi.org.uk/eval-logs.html)
2. **Remove plausible false positives.** Reproduce the same-address stale
   contact, missing preparation inventory, and unreported attachment-network
   events. Tie route checks to the saved role. Require the current compiled run’s
   artifact evidence before awarding final-review credit. Keep historical
   material available and show the reason it needs review.
3. **Strengthen the normal review path.** Exercise a saved role from intake,
   through supported fit and PDF review, to an exact unsent packet. Reopen after
   a restart and confirm the same files, recipient and application state.
   Repeat on desktop and narrow views with keyboard input and competing updates.
4. **Recover owned resources and workspace data.** Verify that a failed
   installer or worker releases its handles and the next legitimate attempt can
   proceed. Exercise atomic publication, occupied paths and missing receipts.
   Build a backup manifest with the database and referenced evidence. Qualify
   key portability and restore semantics on disposable Windows accounts before
   exposing whole-workspace restore.
5. **Add sources and models using measured coverage.** For a new provider, test
   additional exact vacancies and current route reachability against the same
   labeled queries. For a runtime or prompt change, compare paired held-out
   outcomes with source, model, context and decoding settings bound to the
   receipt. Declare which factor is allowed to vary before attributing a gain
   to an isolated change. Use qualified outcomes to decide what hardware or
   dependency work earns its place in the supported build.

SQLite documents that `VACUUM INTO` can accept an existing empty file and can
leave incomplete output if interrupted. Microsoft documents that DPAPI usually
requires the original logon credential and computer. A consistent database
snapshot and a restorable private workspace therefore need their own evidence.
[SQLite VACUUM INTO](https://www.sqlite.org/lang_vacuum.html#vacuuminto) · [Microsoft DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)

## Token efficiency

Keep candidate history and its freshness checks intact while projecting each
exact qualification once into text-only model inputs. Give coding agents a
short common guide and load task-specific qualification rules and source excerpts
as needed. For discovery, fit, writing, form assistance and public research,
keep independent reviews, exact citations, visual evidence and bounded budgets.
Qualify further prompt or call reductions on matched native journeys before
changing those contracts. [CPU measurements and native acceptance criteria](g1/TOKEN_EFFICIENCY_2026-12-01.md)

## Verification boundaries

- The compiled CPU routes establish behavior for fictional workspaces and
  archived publisher inputs. The 84-case held-out intake is retained with 60
  intended final reviews and 24 intended manual stops. It still needs
  identity-bound qualified model receipts.
- Hosted Windows exercises browser shutdown, installation repair, the
  SQLCipher and DPAPI migration paths, and packaged asset behavior. Complete
  standard-user installation, upgrade and recovery also need a clean target
  machine with the supported dependency bundle.
- The core native model gates require the selected GGUF in the owned llama.cpp
  runtime. Record actual context, reasoning and tool behavior, memory headroom,
  failure recovery and matched case outcomes on the target hardware.
