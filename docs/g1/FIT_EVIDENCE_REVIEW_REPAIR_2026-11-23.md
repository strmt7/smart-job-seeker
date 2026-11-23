# Fit evidence review and repair

2026-11-23 · R01 and R08 · Windows x64 · Owned llama.cpp

## Frozen comparison

This check reuses the assessment and ordered facts from the prior district-heating case. Four additional verifier controls hold the tested capability or overlapping words constant while changing the evidence. The controls cover a literal match, equivalent wording, disconnected mentions and a reversed relationship. The independent answers were frozen before either run and excluded from the model input. The fixture design draws on controlled label changes and high-overlap nonmatches. [Contrast Sets](https://aclanthology.org/2020.findings-emnlp.117/) · [PAWS](https://aclanthology.org/N19-1131/)

The same production assessment and evidence-review functions run through the owned native runtime. The instrumented test emits bounded final model replies, request hashes, stop and token metadata and whether reasoning was present. It excludes prompt text, hidden reasoning, request headers and other context from the native trace. All inputs are fictional and inference uses a private loopback session with the configured 6 GiB RAM reserve.

Fixture SHA-256 `40b48570deff4d90af050596fc17d0075be8196804c167f809fc98f030fea7b4`. Control oracle SHA-256 `b33baeb3d1b7ed327019c8d73d633c26b119a79e939e11a6b3df93d36a7c5a19`.

## First divergence observed

The instrumented baseline scored the complete case at 55% with a 40–70% range. Both independent reviews supported the reconciliation experience on that run. The earlier installed run stopped at 50% after the independent qualification review left the same experience unknown. That earlier result remains part of the evidence. A later run with the expected result does not establish repeatability.

The literal control exposed a separate failure. The first verifier accepted the relationship. The grouped reviewer returned one grounded quote spanning both sides of the comparison. The parser requires a distinct quote inside each conjunct and rejected the reply as malformed. The equivalent control passed both review stages. The disconnected and reversed controls stayed unknown. Baseline controls passed 3/4.

## Changes

The group prompt now asks for separate, source-anchored requirement quotes and preserves the action linking them. Both component responses can cite the same authentic span when that span establishes the relationship. The independent verifier checks the action, objects, direction, scope and qualifiers when evidence uses different wording. Overlapping words alone cannot prove the required work.

The grouped review distinguishes malformed output from a valid but incomplete judgment. It can repair malformed output once. It retains unknown after a checked incomplete response and stops on cancellation or runtime refusal. The existing checks for quote identity, complete segments, supported evidence and alternatives still apply to the repaired reply. The assessment revision changes so saved scores using the old verifier appear stale.

## Verification and remaining run

The focused regression confirms that a connector-spanning quote can be repaired once using the same cited fact. A checked incomplete reply and a cancelled request both remain unknown without a second call. The canonical Windows build and workspace Clippy passed. The workspace passed 1,565 tests and reported 670 ignored.

The owned baseline completed 13 verified model calls with llama.cpp `b12631`, matching the 65,536-token context and `xhigh` configuration from the installed comparison. Its model session sampled at least 13,857,169,408 bytes of free physical RAM. The enclosing Windows Job peaked at 18,033,426,432 bytes of commit. The controller verified termination and temporary profile removal. No application or email was sent.

The revised live comparison was refused before launch. Its outer Job admission requires 28 GiB of available RAM for a 22 GiB envelope and 6 GiB host reserve. The refusal occurred with about 21.8 GiB free. The observed baseline peak plus the host reserve also exceeded that amount. The workspace snapshot showed no matching processes, startup entries, scheduled tasks or resident Ollama models. The separate service registry check found no matching paths and four inaccessible entries. The two new firewall records were unrelated blocklist updates. No host process was stopped to make room for the test.

The first cold source index hit its 160-second deadline. Refreshing the existing index restored source-bound search, and both research pages returned substantive native captures. The build and raw test evidence are retained in ignored `target/fit-meaning-e58b3ec4/`.

| Retained evidence | SHA-256 |
| --- | --- |
| Baseline native assessment and controls | `23fab35cbe83cccfdea25f2bf9c6569f4d3eef442cecdf01b779028e782c4002` |
| Baseline complete assessment from the original oracle | `41279617262e8c256d5fbc5a2304aaec6c29bde68b7190a7aad2c29d0c418348` |
| Baseline source and lifecycle receipt | `b11ae47868b9e48250d35417c8c944cffb4a2bb8b9403a5ef449de95d64ab2c8` |
| Revised focused test, build, lint and workspace receipt | `25ee9d79f2b131a45fa4be274c9762d67ddb6e0710c1e1208d034bdd34c7213a` |
| Host snapshot after the admission refusal | `5a7306418ec75d6eec50a4619d7a22e33f214c183cbdba5a25ca5f8c447cee4f` |

The new repair has deterministic acceptance evidence. Its live model outcomes and repeatability across additional jobs remain open. Resume the same frozen revised comparison when host admission succeeds. Keep the Ollama comparison implementation and fixtures through the remaining migration gates.
