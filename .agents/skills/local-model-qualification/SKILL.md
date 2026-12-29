---
name: local-model-qualification
description: Qualify changes to local-model reasoning, vision, tool use, prompts or learned browser/document procedures using actual runtime configuration and source-bound task outcomes.
license: MIT
---

# Local model qualification

This optional guide covers changing the local actor or comparing models, prompts, inference
profiles or reusable lessons. Follow repository `AGENTS.md`; this skill grants
no new browser, network, submission, process or delegation authority.

## Current project model

Use the installed Muse Glimmer profile exclusively for new project work.
Retain earlier Qwen results as historical evidence. Follow the
[Strata contract](../../../docs/RUNTIME_SETUP.md#strata-workspace-profile) for
profile verification, the three-task total and the 90% physical RAM ceiling.
Measure reservations across projects on the server. Keep one model copy.
Use the existing saved settings. The client must leave the registered server
running and the queue available to other projects. Check the inherited
sampler, effective template and live engine. Count idle reload separately.
Do not start a fallback server or add generation options for qualification.

## Check the effective model, not its label

Check for an existing pinned local runtime, pack, tokenizer and matching projector before
downloading large files. Keep them read-only and use separate private scratch. For Strata,
verify the actual READY context, complete token stream, terminal reason, token accounting,
process exit and memory reserve. A settings label or an engine's throughput line alone
cannot establish the model's task accuracy. Separate base-weight training, adapter training,
learned ranking and prompt examples in all reports.

Run native qualification separately from builds, linkers and index refreshes.
The host monitor measures system-wide changes as well as the owned Job. Keep
stopped trials and compare the same inputs after other work finishes. Verify
that a caller's response schema actually reaches the adapter, especially
when the inference trait supplies a generic default implementation. Include
an unrelated fact change in the evaluation and check unaffected judgments.

For [career history](../../../docs/LOCAL_VISION_QUALIFICATION.md#career-history-suggestions),
check each proposal against the intended person, period and exact saved
component. Reuse an isolated rendered page for the model and lifecycle
checks. A successful answer check only establishes a suggestion. Grade
browser entry and screenshot evidence separately.

For screenshot review, run the [frozen form checks](../../../docs/RUNTIME_SETUP.md#strata-screenshot-review)
before launching a new capture. Bind the actual PNG, rendered request, projector,
ordered image acknowledgment and expanded token count. Keep the answer key out
of the request. Record wrong matches, correct differences and abstentions separately.
Retain the original outcomes after tuning. Repeat on untouched cases and verify
live control state before claiming workflow coverage.

For interrupted workflows, distinguish model output, browser ownership,
UI state and archive recovery. Record the last confirmed transition before
a failed check. Exercise storage recovery without starting another browser
or model. Use recorded replies to diagnose UI problems, then verify the
changed path with the actual worker. A cancelled proposal earns no credit
for a completed visual review.

Bind the weight/projector digests, imported model manifest, runtime version,
renderer/parser, context, sampling and actual generation settings. Imported
weights can advertise vision/tools/thinking while lacking the native parser
needed to separate reasoning, final answers and tool calls. Check the selected
runtime's current model metadata and a real response for each capability used.

Choose the highest **advertised** reasoning level for every model generation,
including structured JSON and visual readback. An advertised `max` takes
precedence over `xhigh` for runtimes that offer it. Boolean thinking can select
a runtime's medium default when there are named options. Do not invent an
effort setting or silently fall back after a refused one. A 200 response or
correct answer alone does not establish that thinking controls took effect.
Preserve native completion evidence and observable thinking presence without
printing private reasoning or candidate information to public logs.

When a request reaches the context limit, retain the native result and measure
the rendered token count. Keep truncation and context shifting disabled for
evidence-bearing generation. Compact repeated or irrelevant input before
inference while preserving checked facts and their associations. Qualify a
larger window with real long inputs and concurrent host-headroom observations.

Keep reasoning and final structured extraction distinguishable. Give deliberate
reasoning enough admitted context/output budget; retain length stops, missing
final answers and malformed output. Never convert an interrupted response into a
complete answer, strip unexplained prose to manufacture a pass, or infer that
every typed primitive benefits from another reasoning call. Use the current
native output contract and qualify the actual production path.

## Compare complete behavior

Freeze independent task truth, source/input/image hashes and grading contracts
before tuning. Keep answer oracles outside the model-visible task. Verify that
the grader accepts valid outcomes and rejects plausible wrong, incomplete and
unsupported outcomes. Label an ambiguous prompt/oracle contract honestly.

Use the same task inputs, permissions and declared budgets across paired
conditions. Record intentional configuration differences, cold/cache state and
all failed attempts. A response reused from another model cannot measure the
new model. Changing renderer, effort, context and model together tests a complete
configuration; it does not isolate any single cause.

Prioritize complete source-to-final-review journeys, correct facts/documents and
appropriate abstentions. Separate field matches, complete-workflow outcomes,
manual walls and harness/resource failures. Preserve planned/attempted/scored
denominators and paired regressions; a selected retry is not pass@1. Promote a
model or learned correction only after repeated representative and untouched
held-out qualification, not a vendor score or a few development probes.

Use `tools/form_corpus.py` for existing independent form truth. A native-bound
detail capture may clarify a clipped label; preserve the original failure and
never provide the expected label/value as a visual hint. Scope learned procedures
to their source, dependencies and expiry; they cannot replace current perception
or the authorization checks defined in `AGENTS.md`.

For browser perception, use [form perception](../form-perception/SKILL.md) to
isolate the first mismatch between the active control, rendered text and value.

## Measure guidance separately

Keep runner qualification, skill selection and task effectiveness separate.
First use positive and adversarial native controls to verify custody, cleanup
and grading. Then compare the same task with no optional guidance, the curated
procedure and automatic selection from a frozen catalog. Use equal-length
irrelevant guidance when testing whether extra context explains a gain. Keep
mandatory safety constraints, granted tools, model settings and budgets fixed.
Record which skill version was selected and which instructions reached the
actor. A catalog entry or skill authoring pass alone establishes neither.

Run the same independent oracles across conditions. Report coverage and
precision of skill selection, answer correctness, full journey completion,
manual walls and harness failures. Preserve conditions that produce no work,
artifacts outside the requested output and failed attempts.

## Compare fresh decisions

Freeze one baseline and the changed condition on the same input before
running either. Alternate the order. Regrade retained recordings when
only the evaluator changed. Keep the original result and the new grade.
Distinguish a proposed order from the prefix actually attempted. A redraw
ends that plan. Bind each attempted target to its observed scoped control.

Use the [paired report](../../../docs/FORM_EVALUATION.md#paired-outcomes)
to separate completed journeys from correct manual stops. Count interruptions
and missing pairs. Never pool retries as independent tasks or interpret a
power calculation as observed performance.

## Keep continuation reliable

At a substantial checkpoint retain the source/configuration identity, frozen
inputs, measured outcomes, unresolved failures and next executable step. Record
owned PID/creation/job/profile/port identities, model pre-state, actual teardown
and available RAM. Recheck volatile ownership on resume; do not rerun unchanged
qualified work simply because context changed. Do not install global hooks or
write personal memory as part of this workflow.

Adapted from the experimental MIT `eval-harness` and `strategic-compact` overlays
in the user's AI Skills Collection Benchmarked. Their upstream source is
`affaan-m/everything-claude-code` at
`846ffb75da9a5f4e677d927af1ad4a1951652267`; the reviewed overlay SHA-256 values
are `c598eed23babdb8fcc2eea2498c5841516bd641e7d0e373aeadb504201daf1d9`
and `3f53ae09458f05fd1938198c8266e578463eb68146ffeae8443f910b6ab1c875`.
Retain the accompanying MIT notice. The catalog's packaging/grader evidence
does not establish an isolated skill-performance gain. See the
[current research checkpoint](../../../docs/AGENT_RESEARCH_CHECKPOINT_2026-11-15.md)
for measured application scope and remaining work.
