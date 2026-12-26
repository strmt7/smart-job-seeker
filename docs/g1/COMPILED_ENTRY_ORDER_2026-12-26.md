# Field order in the Windows workspace, 26 December 2026

R02 development experiment on fictional forms. The application reopened
each saved job after preparation. Chromium ran headless in an isolated
AppContainer. The experiment did not contact employers.

## What the experiment measures

The [address reset experiment](CONDITIONAL_ENTRY_2026-12-26.md) showed
that a model could recognize a prerequisite in the direct rehearsal.
The next question was whether that choice survives the compiled app,
including job selection, candidate restoration and a restart.

[WorkArena's form evaluator](https://github.com/ServiceNow/WorkArena/blob/main/src/browsergym/workarena/tasks/form.py)
watches for changes to unintended fields. A separate [record validation
report](https://github.com/ServiceNow/WorkArena/issues/155) illustrates how
matching the wrong record can fool a task grader. A [Stagehand issue](https://github.com/browserbase/stagehand/issues/1555)
describes selectors breaking when page elements move. These informed
three checks here. Identify each job and attempt, verify all affected
answers after a change, and discard stale decisions on a refresh.

Use the [compiled preparation procedure](../FORM_EVALUATION.md#saved-candidate-cases-in-the-compiled-app)
with revision 7, development partition and the first four cases in ID
order. Corpus SHA-256 `0f7237c442b3ff81466fca2c9eaf99eac4d784ae4d64689ff7c764a146235399`.
The shared Qwen4 Strata configuration uses 65,536 tokens and xhigh
reasoning. The two settings differ in whether the planner can order the
current supported answers. No fixture labels enter the controller.

## Initial run

With the default order, the account handoff stopped as declared.
The address page cleared an already entered city when the country
changed. The app detected the loss and withheld final review. The
closed vacancy stopped before inference. The grader required an engine
identity for an unused session and interrupted collection before the
fourth case. The archived results retain one manual success, one
unqualified journey, one harness failure and 17 missing receipts.

The revised grader recognizes the empty stop only on a declared
fictional development page. It verifies the closed session and the
absence of entries, plans, omissions and barriers alongside the normal
snapshot, image, isolation and journey checks. This case cannot
establish that a model ran. The earlier failed receipt stays unchanged.

## Compiled model ordering

The independent regrade verified six of six supported fields. Both
unknown fields remained empty. No case claimed a false final review.
Two of the 13 planned final reviews and two of the seven planned manual
stops have evidence on this build. The other 16 are unmeasured.

| Case | Verified outcome | Model generations | Planned views | Changed order | UI seconds |
| --- | --- | ---: | ---: | ---: | ---: |
| Account handoff | Manual stop | 7 | 0 | 0 | 293.96 |
| Address reset | Final review | 19 | 2 | 1 | 439.00 |
| Closed vacancy | Manual stop | 0 | 0 | 0 | 26.90 |
| Confirmed email | Final review | 13 | 1 | 0 | 373.93 |

On the address page, the first plan put country ahead of city. The
page changed, so the app discarded the remaining choice. The second
plan covered city and province. All three values matched on readback
and in the final review. On the email page the original order stood,
and both independently scoped answers matched. The lowest reported
free host RAM across active model sessions was 21.41 GiB. Staging
removed 2,009 files per case. The four-case evidence directory used
4,105,240 allocated bytes at the first comparison, with no DLL or GGUF files.

| Private artifact | SHA-256 |
| --- | --- |
| Build inputs | `a6a1bc6f5b27cfdecf3ed0ac3fe15219dd159613664af5f0519ce6bff0acb897` |
| Application | `d3c09a7c0c84ab6865b4a7e222b4d2d4763dbb6bd4ba9a5a8b54647fb6a29e34` |
| Account receipt | `c52649ce6861d21ace2d0eaebb772d9452e97cbbd9ecadda041a232ff655336c` |
| Address receipt | `fe6c16c1862875a402e751a066cb3a85934671fd485e61c3c06905ae69853991` |
| Vacancy receipt | `c6d1cb7baf147d295b28695aa64b77a2fbeb506ba83c1f5c62c7d7f6c53f9e14` |
| Email receipt | `03c4f9a062bf4c0cacc01e3c778913499e3f7ac5f499147d10458d427e4f3316` |
| Same-build default address receipt | `18564989734f9dd622f853ffade946a6fe381ca79a53d713720c423f78cb42b5` |

## Same-build comparison and next work

The default address replay used the same original case, application,
browser, package, sources and Qwen4-35B-A3B-Unbound-Compact on Strata
0.1.83. Only the ordering setting differed in the observed runtime
configuration. With default ordering the city changed after entry and
the country remained unverified. The app stopped without claiming
readiness after seven generations and 308.26 UI seconds. This comparison
has one scored pair. The earlier attempts used a different build.

1. Continue with `--strata --model-entry-order` and `--after-receipt`
   pointing to the fourth receipt. Start with deferred validity, telephone
   formatting and a framed contact. Regrade both segments together.
   Never merge an older binary or a different controller into this run.
2. Compare the same inputs with default ordering, alternating which
   controller runs first across new pairs. Retain stops and compare
   confirmed fields, unintended edits and complete final reviews.
3. Before any default change, test swapped layouts, repeated field owners
   and delayed replacements on unseen forms. The remaining development
   cases and all held-out cases still need independent evidence.
