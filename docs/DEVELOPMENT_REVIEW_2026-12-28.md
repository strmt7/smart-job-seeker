# Smart Jobseeker development review · 28 December 2026

The [29 December review](IMPLEMENTATION_PLAN_2026-12-29.md) updates the
repository inventory, evidence and implementation sequence.

**Continue development.** The next useful milestone is a supervised
search-to-packet journey with the correct vacancy, exact attachments and
an honest review screen after reopening. Automatic delivery still has
separate unresolved requirements. No release or employer interaction is
part of this plan.

This update refines the [release review](RELEASE_READINESS_REVIEW_2026-12-27.md)
and [execution plan](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md).
The [queue](ACTIVE_DEVELOPMENT_PLAN.json) retains all 14 packages and
47 acceptance criteria. All packages are in progress. There is still no
independent end-to-end rate from which to estimate product completion.

## What changed the priorities

At `b06a15fe`, the inventory covered 1,827 tracked files, 15 library
crates and the Windows web app. The app alone contained 226 files under
`src`, 333 under `tests` and 14 in `web`. These counts come from
`git ls-files` and the workspace manifest. The review traced selected
execution paths and compared all package criteria with the previous
assessment. It did not revalidate every source line or run every suite.

1. **Entry.** A fictional form cleared the first answer on focus.
   The browser still typed the next six characters. The shared recorded
   entry path now checks retained answers, control ownership and the
   document during editing. It stops before the next character when a
   change is observable. A handle lifetime check also caught a missing
   cleanup path during code review. A follow-up test exposed a second
   blocker when a hidden required input became visible. Native identity
   checks now distinguish that reveal from replacing the input. See the
   [experiment](g1/ENTRY_AND_RECOVERY_2026-12-28.md). The subsequent
   [long-form test](g1/LONG_FORM_INSPECTION_2026-12-28.md) finished five
   entries on a 130-control page twice, after two earlier timeouts.
   The [matched check](g1/RETAINED_ANSWER_COST_2026-12-28.md) removed
   six repeated page scans when checking four earlier answers. The
   longer entry still took about 11 seconds on the first revised run.
2. **Recovery.** The saved review could display the original image, but
   an aggregate report could not establish which changed answer it showed.
   The grader now links the observed warning to the stopped section,
   original control, invalidated answer and image. The failed journey
   stays in the denominator. The separate [preview recovery
   check](g1/FIELD_INSPECTION_STOP_2026-12-28.md) stopped a running
   inspection, reopened the cancelled record and previewed the same
   saved page in a new attempt.
3. **Evaluation.** The minimum exclusion inventory still contained five
   panels after further development. The focus, style and typing
   corpora now reproduce byte-for-byte and count as development exposure.
   Including both scrolling panels, the independent launcher checks
   ten panel identities before opening the study.
   A different digest alone cannot establish independence.

Three external comparisons informed the priorities.
[Simplify](https://help.simplify.jobs/help/articles/2415391-use-copilot-to-autofill-applications)
separates filled fields from submission confirmation.
[Huntr](https://help.huntr.co/en/articles/9859408-the-huntr-chrome-extension)
lets users correct job information saved from a page.
[Stagehand](https://docs.stagehand.dev/v4/basics/observe) exposes proposed
actions for inspection. Our review should identify the exact answer or
step that needs attention, show the page where it appeared, and retain
the decision after restart. A corrected listing or answer must invalidate
affected preparations. These comparisons establish no relative success rate.

## Follow-up evidence

The [six compiled rehearsals](g1/COMPILED_ENTRY_PAIRS_2026-12-28.md)
on one executable completed the four stable cases. Both changed-answer
cases reopened at the right warning and remained incomplete. The
[localized timing comparison](g1/RETAINED_ANSWER_COST_2026-12-28.md#longer-localized-answers)
measured up to eight earlier answers. An independent
[screenshot experiment](g1/WHOLE_PAGE_REVIEW_2026-12-28.md) found that
seeing the footer changed one incorrect final-review decision. This
motivated a scrolling document capture and a second check after
inference. The six compiled rehearsals predate that change.

The [scrolling pair](g1/WHOLE_PAGE_REVIEW_2026-12-28.md#compiled-follow-up)
then separated step recognition from answer verification. Both steps
were identified correctly. The final review failed twice because Muse
reported one printed answer twice. Three prompt variants did not resolve
it. Both reopened images matched their originals. An image match does
not make the answer correct.

The [next five cases](g1/SPARSE_REVIEW_2026-12-28.md#compiled-workspace-and-restart)
kept the original to identify the step. Where a large white gap
separated content, a second copy shortened the gap for transcription.
Both valid reviews verified, including the previous failure. Three
other pages stopped correctly. All five reopened. This covers one
English template and leaves independent evaluation open.

## Implementation sequence

The [deployment assessment](DEPLOYMENT_PLAN_2026-12-28.md) moves the first
vacancy trace and batch comparison ahead of further single-form tuning.
The table below retains the acceptance work for each area.

Use the queue's start requirements and dependencies. Prepare independent
work when the next step requires unavailable inputs or a busy host.
Run heavy work serially. Capture source, fixtures, settings, attempts,
failure class, teardown and exact artifact identities at each step.

| Priority and scope | Next engineering work | Evidence needed before advancing |
| --- | --- | --- |
| 1 · R03, R04 · recorded entry | Extend the [sparse review comparison](g1/SPARSE_REVIEW_2026-12-28.md) to unfamiliar layouts, clipped frames, independently scrolling sections, changing footers and oversized pages. | Preserve contradictions and originals. Reject ambiguous and extra rows. Require exact answers and the right step after reopening. Keep prior invalidations, wrong actions and incomplete attempts visible. |
| 2 · R01, R13 · runtime and cost | Test a reset during the first Unicode insertion. Measure frame remounts and cancellation inside an outstanding browser request. Separate protocol calls, startup, model time and storage. | Preserve every mutation refusal and the stable case on matched inputs. Cancel while busy, recover only the same durable task and prove child exit, memory headroom and scratch cleanup. |
| 3 · R02 · independent evidence | Obtain a separately curated, frozen schema 6 corpus. Verify permissions, family ancestry and archive bytes against every development exposure. Pin settings and keep expected answers outside model input. | Apply the [existing decision criteria](STABLE_RELEASE_EXECUTION_PLAN_2026-12-27.md#candidate-assessment-and-stop-rules--r14). At least 60 eligible journeys, ten families and 24 deliberate stops. Report exclusions, family rates and uncertainty. A failed blind case becomes regression material for the next revision. |
| 4 · R05 · external effects | Test actual product routes against fictional receivers for input, attachment, navigation, cancellation and reconnection. Exercise revoked, changed and consumed approval bindings. | Demonstrate prevention before any unapproved effect, including script-triggered writes. Preserve ambiguous outcomes across restart. Keep real sites read-only. |
| 5 · R07, R08 · discovery through selection | Repeat the 60-route and 120-result pilot with new employers. Follow a listing through canonicalization, availability, route check, constraints and ranking. Add near-duplicate ads and genuine second openings. | Measure active openings and reachable applications separately. Retain stale and inaccessible results in reporting. Compare fit with independent labels and count both merged distinct jobs and missed duplicates. |
| 6 · R06, R10 · reviewed packet | Carry the selected ad through a fact correction, PDF and DOCX edits, document rendering and the attempt archive. Reopen browser and email preparations offline. | Inspect every final PDF page and text layer, verify filenames and bytes, preserve the original listing, answers and captures. An edit invalidates approval. Interruption cannot produce a false confirmation or an automatic retry. |
| 7 · R09 · reuse | Compare no guidance, selected guidance and automatic retrieval on disjoint layout variants. Include stale, revoked and unrelated corrections. | Show an improvement on complete journeys without new critical errors. Keep uncertain lessons reviewable. |
| 8 · R11, R12 · Windows and UI | Exercise install, repair, relocation and restore on a clean Windows host. Walk settings through persistence and actual behavior. Recheck drag limits, narrow widths, zoom, long translated text and restart. | Verify the installed tray, browser, Strata profile, storage and teardown together. Pair screenshot checks with functional assertions and retained data after upgrade. |
| 9 · R14 · decision | Bind the candidate artifact to the tested revision. Reconcile hosted checks, detector reports, permissions, licenses and rollback evidence. | Publish an internal evidence matrix for the maintainer. Keep missing or failed criteria open. Only the maintainer decides whether to release. |

The immediate constraints are the independent corpus and proof of
prevention on consequential routes. Development examples cannot resolve
the first. Observing traffic after a browser action cannot resolve the
second. Both remain explicit even when the local workflow succeeds.
