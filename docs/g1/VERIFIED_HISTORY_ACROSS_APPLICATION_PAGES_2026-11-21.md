# Verified history across application pages

21 November 2026 · Source `d54f6cf9` · [Form evaluation](../FORM_EVALUATION.md)

The prior employment wizard verified the two answers on the first page and
advanced to the next archived document. The second page asked for employment
before the role just entered. The history planner received the current
questions and checked candidate records. Qwen deferred the two relative
questions because their referent was unavailable. The independent grade
verified 2 of 4 entries and did not establish a final review.

## Earlier-role questions

An archived document transition can now carry one checked history record to
the next section. The preceding entries need native readback, visual
confirmation, retained image digests and consistent record provenance tied
to the candidate and history snapshots. Conflicting source records leave
the next planner without a usable reference.

The model classifies each question independently. The app resolves an
explicit relative question using checked dates and its verified reference.
A preceding record must end before the earliest possible start of the
referenced role. An intervening overlap or an ambiguous end-date ranking
leaves the question for review. This applies the strict interval ordering
described by OWL-Time to the precision available in the saved records.
[W3C Time Ontology, interval before](https://www.w3.org/TR/owl-time/#time:intervalBefore)

An independent semantic check sees the actual question, the proposed saved
answer and the date evidence. The app binds any resulting proposal to the
inspected question and the archived transition. The browser rechecks the
destination document before reviewing the target, before entry and during
readback. A reload or different route expires the reference.

Saved-form history planning shares the rehearsal workload deadline.
Interactive history previews use a 240-second planning budget.

## Checks and fixtures

Focused checks covered changes to the preceding snapshot or transition,
conflicting history entries, unclear dates and a destination reload. The
Windows workspace passed 1,517 tests with 656 ignored. Warnings-denied
Clippy and the Windows build passed.

A second fictional journey was frozen before the changes. It establishes
the second-most-recent completed role on the first page, then asks for the
role before that one. Another newer ended record and a current record make
the relative ordering observable. The independent answer key covers two
entries and both final rows. Three read-only native inspections matched
the control identities, labels and required flags.

## Managed model runs

The paired run used the original 1,200-second rehearsal deadline and Qwen
3.8 27B under Ollama 0.40.17 with 65,536 context tokens, Q8 cache and
`xhigh` effort. It verified two first-page answers and admitted the
previous role at the second page. It reached the deadline during
second-page planning. The paired grade remains 2 of 4 entries and no final
review. On this run the first page's independent history check alone took
235.06 seconds. The earlier failure was an ambiguous reference, and this
run exposed the total planning and visual verification cost.

The new case verified the second-most-recent completed role and reached the
next archived page. The independent check rejected the first answer proposed
there because it came from the most recent role overall. A recheck interpreted
the previous-page reference correctly. The app resolved the earlier record,
verified both entries and matched both final-review rows. The controller
took 1,164.304 seconds. The independent grade recorded zero incorrect,
unexpected, unverified or unbound entries and zero false-ready outcomes.
Reading the reference accurately on the first pass is an open quality gap.

The original wizard was also replayed under the app's 2,700-second rehearsal
deadline. The fixture's only configuration difference was the deadline. Qwen
verified all four entries and the final review in 1,551.153 seconds. Both
earlier-role answers used the verified preceding section and passed the
independent semantic check. The second-page audit took 388.31 seconds after a
classification recheck. The independent grade recorded zero wrong,
unexpected, unverified or unbound entries or false-ready outcomes. This
demonstrates the workflow under the normal deadline. The paired
1,200-second result remains a timing failure.

Across all three runs, the lowest available physical RAM was 12.56 GiB.
The normal-deadline run's owned process tree peaked at 13.42 GiB of
committed memory across 3,050 memory observations. The final audit found zero
matching processes, rehearsal profiles, shared resident models or background
registrations. All four new firewall events were outside the tested runtime
scope. Windows boot time stayed the same, and the replays performed no
external delivery.

| Private receipt | SHA-256 |
| --- | --- |
| Earlier employment baseline | `7cd98c13c34b9839234e8370dfef2adfaf5464a71f301cf132af1682e1f73892` |
| Matched run at the original deadline | `92308d6172e9f239eb5932f0ed5cfedaa4dd155a1aafe5a83097fe2714299d93` |
| New frozen case | `d3848fdcc9f12d68b88487cb06b4efa707a450f43a1babebb5870381648a89fd` |
| Native inventory | `a4824c874a49eac7637d978eb5c436808e746ccd5f5741e1c129cfe2f6145ad4` |
| New case model run and independent grade | `c43667140ac95afb549dd804859bbc407448f4c6db5ba0cb3039780b4ce507ab` |
| New case native result | `6c845ef16fc1f1fefd48d8c49ca1580bbb5980fc7796cbd7ac007693c1fe5603` |
| New case final-review image | `a9f69e91e733b0132f6f071f5f68b1b6719b124311ee01df4f0a66725f1d7ef1` |
| Original wizard at the app deadline | `b5ac339b9a0c6dd52037fca4347c93f7867ee0d17a013d1ac340164948f5dfa6` |
| Original wizard native result at the app deadline | `5e9d0a3e01aa1f0147420f924423c1a3f5c3315ab45732368ef726c7c6885f89` |
| Original wizard final-review image | `0b27c2b02ad63b94830cba60e85b983264a906e52dd9891761289037e4134628` |
| Final host snapshot | `d622816f22f5f7b6574eaef9bbb0a10f653e9705bdd6ef7f698659459725854e` |
| Previous-section binding check | `ce907e0c4056bad48ca5b81ef8314b13496a6414dfdd4d455e8ff48bd1e6c66e` |
| Date resolution check | `f678a6c62464d45f6dfd9ed39dd67f462229932e10e300e841d22a5ea77688c5` |
| Destination identity check | `487701717a42bcf46e8e1ee26a83783a930373a0ab369c2e4ffa7345576e0a74` |
| Windows workspace checks | `88d66737e0c73bff401218b6cb104f1ad287dbdfcd8e633019f97b0044b3901a` |
| OWL-Time page extraction | `3ad74b95a2bf4ccc8c352d64f66b922576e493dbcab660b030e3f0a70c0a36b9` |
