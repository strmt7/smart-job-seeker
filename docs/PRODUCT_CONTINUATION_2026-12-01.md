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
