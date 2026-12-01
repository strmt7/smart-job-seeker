# Release development checkpoint

1 December 2026. Starting source `69cd4d33399bb875495fc3b6e710fdf709737b50`. Continue the evidence trail from the exact selected requisition through review of the form and attached document. The representative and held-out gates in the stable release plan govern that work. [Prior research and ranked plan](PRODUCT_DIFFERENTIATION_PLAN_2026-11-30.md) · [Stable release plan](STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

## Round 6 · Compare the same journeys

NIST's paired binary outcome reference distinguishes the two directions of change on the same unit. HELM uses common scenarios and reports coverage by metric. Apply both ideas to the existing frozen form corpus. An expected manual stop can be a verified outcome. A missing receipt or interrupted collection leaves a case outside the paired score while preserving the original denominator. A small development panel supports descriptive counts. A comparative release claim needs representative held-out evidence and uncertainty estimates. [NIST paired binary outcomes](https://www.itl.nist.gov/div898/software/dataplot/refman1/auxillar/mcnemar.htm) · [HELM](https://arxiv.org/abs/2211.09110)

1. Regrade both sets of receipts through `summarize_form_panel.py` from the exact same corpus and partition. Retain the source, runtime and binary bindings already required by each lane. Refuse to count identical receipts as two observations.
2. Pair by frozen case ID. Report separately how many planned cases were scored on each side, how many were scored on both, and which of the paired cases verified only on one side. Preserve missing receipts, interruptions, false-ready observations and critical field errors. Include counts by family.
3. Verify with a compiled synthetic pair where the observed review matches under both profiles and only the reviewed profile qualifies. Exercise a missing candidate receipt, a harness interruption, a reused receipt and mismatched frozen inputs. Keep the six-case development panel and past receipt files available by their original hashes.

The NIST page returned the expected content with HTTP 200 through the installed Crawl4AI research tool. The native receipt is under ignored `target/continuation-2026-12-01/paired-evaluation/`. The November 30 native receipt supports the HELM reference.

The 47 form-corpus tests passed. A synthetic compiled case paired a verified 64K observation with a 32K run that reached the same expected review. The paired score recorded one baseline-only verification. Separate control cases retained a false-ready result and an interruption. The CLI smoke check ran on the six-case frozen panel with a fictional interrupted baseline and no candidate receipts. It reported six planned cases and zero scored pairs. [Paired invocation](FORM_EVALUATION.md#compiled-windows-preparation)

## Round 7 · Bind application checks to a listing revision

The HTTP semantics standard distinguishes a resource address from validation of its representation. The W3C provenance model defines entities with fixed aspects so an observation can be tied to the version that was used. Apply both distinctions inside the local application check. The same URL can point to an edited description or requisition. A new sighting or a move to the shortlist can leave the underlying role unchanged. Both standards were verified in native HTTP 200 captures. [HTTP validators](https://www.rfc-editor.org/rfc/rfc9110.html#section-8.8) · [W3C provenance entities](https://www.w3.org/TR/prov-dm/#concept-entity)

1. Bind checks of a saved listing or source-reported application link to the current source, exact listing URL, role details and separately stored description. Include the same binding when an acknowledged result is retried.
2. Verify the current version and, for board application links, the exact saved route before displaying contacts, model advice or the inspection message. Load these inputs in one read snapshot. Preserve the existing review disposition and sticky stale result if a revision mismatch is observed.
3. Use the existing loopback status fixtures to verify a changed URL, changed route, edited description and changed requisition. Verify that a newer sighting with the same role stays current and that restoring an older description after a stale response cannot revive it.

Twenty-two application-check tests passed, including the same-URL edit and stale retry. The headless loopback contact check also passed when explicitly enabled. The native source receipts are under ignored `target/continuation-2026-12-01/listing-revisions/`.

## Round 8 · Recover a rejected form inspection

The form status endpoint takes ownership of a completed browser and removes the task before checking whether the saved job and destination are current. If the check refuses the result, the pending review can remain in the workspace with no terminal task to collect. Rust's condition variable documentation describes rechecking the guarded predicate after a wakeup. Use the existing ownership handoff to record a rejection under the delivery lock and let the worker close its browser. The documentation capture returned HTTP 200 with the expected content. [Rust condition variables](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait_timeout_while)

1. Validate job state and destination while a ready inspection still belongs to the worker. A transient store error leaves the ready result available for retry until the existing deadline.
2. Send a refusal through the worker's close-and-fail path. Keep the existing pending review until the worker has closed the browser and the app can persist a terminal disposition. Retain the same failure when the response is retried.
3. Exercise the ownership transition with a blocked cleanup callback. Test the actual status route using an owned headless browser and a fictional form while the saved destination changes.

Twenty form-worker tests and the explicitly enabled headless route fixture passed. The ownership test verified that a temporary read error keeps the result ready and that a rejected handoff exposes its reason only after the owner completes cleanup. The browser fixture changed the saved route, collected a single durable review reason, and verified the same terminal failure after restoring the route.

## Round 9 · Keep fit reviews with the selected requisition

Schema.org defines identifiers as properties of an item. Google's JobPosting guidance identifies this value as the hiring organization's identifier for that job. Two vacancies can reuse a title, description and employer while carrying separate requisitions. The saved fit digest currently covers the text and candidate inputs. An old review can carry over if those inputs match after the role changes. The review revision also needs the assessment input identity so a stale confirmation cannot approve a replacement with an identical rubric. [Schema.org identifier](https://schema.org/identifier) · [Google JobPosting identifier](https://developers.google.com/search/docs/appearance/structured-data/job-posting)

1. Add the saved source, canonical URL and requisition to the fit input digest. Keep these fields outside the bounded model prompt. Reuse the current listing text format and compute the semantic pool directly from the excerpt.
2. Include the input digest, job ID and model provenance in the review revision. Use the existing stale assessment behavior for older digests. A fresh sighting time or shortlist action alone should leave the fit current.
3. Check that the bounded prompt stays identical when the requisition or listing URL changes. Verify that the fit digest and the confirmation revision change. Verify the supported legacy stale behavior through the existing assessment reader.

Ninety-three fit-related tests passed on Linux. The portable tests confirmed an unchanged prompt with a changed requisition or URL, and a distinct confirmation revision for new inputs, model provenance or job identity. The Windows reader regression covers both older digest versions. The Schema.org capture returned HTTP 200 and is under ignored `target/continuation-2026-12-01/fit-role-identity/`.
