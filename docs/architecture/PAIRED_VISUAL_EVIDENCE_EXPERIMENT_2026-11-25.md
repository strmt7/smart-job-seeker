# Paired visual evidence experiment

## Measured baseline

Two compiled rehearsal journeys used Qwen 3.8 27B with 65,536 context
tokens and `xhigh` effort. The timings include all inference calls and
processing within each measured stage.

| Journey | Field visual checks | UI stage | Share of UI time |
| --- | ---: | ---: | ---: |
| Choice and résumé attachment | 1,094.720 s | 1,722.813 s | 63.5% |
| Delayed residence options | 1,625.658 s | 1,938.927 s | 83.8% |

The delayed case spends 851.984 seconds at the check immediately before
entry. This is the first comparison target. Opening the list changes the
evidence and the native options. Both the overview and detail fingerprints
differ between the two actions. The production path must capture and
verify each action separately. [Measured runs](../g1/RECORDED_SELECT_ONLY_2026-11-25.md)

## Proposed implementation

The ordered transport passed on two distinct crops. Its first paired
label read took 75.323 seconds, compared with 51.643 seconds for separate
reads. The same-state comparison then verified both observations in each
mode. Separate reads took 296.337 seconds and the combined request took
451.639 seconds on the same model and input images. Use separate reads
for the next full-journey tests. [Native comparison](../g1/ORDERED_IMAGE_TRANSPORT_2026-11-25.md#same-state-pre-entry-comparison)

1. The owned llama.cpp client now accepts an ordered pair of PNGs through
   the same serializer as a single image. The encoded request is still
   limited to 8 MiB. Native receipts bind the model, projector, effective
   context, reasoning level and observed image order. [Transport](https://github.com/strmt7/smart-job-seeker/blob/4da332fd4cf157e33a009c06608a09c4418595ce/crates/waypoint_inference/src/llama_cpp.rs#L359)
2. Start with pre-entry controls whose native capture binds the control,
   visible label and all required captions in one current state. Retain
   the full overview and the existing separated regions with their
   individual hashes. Preserve the native frame, control, scope and
   selected-option identity. Use the current flow wherever those
   prerequisites or transport capacity are unavailable. [Capture and retention](https://github.com/strmt7/smart-job-seeker/blob/8bd329fcec19ae510aa32edd6833a7ab99195f63/apps/web_app/src/recorded_preview.rs#L1000)
3. Require separate structured observations for each image, including
   the overview's coverage signal and the detail's literal labels and
   control type. Images enter in the declared order. The expected labels,
   values and answer key stay outside the prompt. Compare each result
   with the native record under the existing coverage, duplicate and
   conflict checks. A matching detail cannot authorize a control whose
   overview is ambiguous or contradictory. Revalidate the native target
   before acting. [Current comparison](https://github.com/strmt7/smart-job-seeker/blob/8bd329fcec19ae510aa32edd6833a7ab99195f63/apps/web_app/src/visual_review.rs#L1440)
4. Keep opening, entry and readback as distinct actions with fresh
   evidence. Preserve existing post-entry and final-review verification
   in the first experiment. Subsequent work can qualify paired value
   readback separately. Keep the functional default until measured
   field and workflow outcomes support promotion.

```mermaid
flowchart LR
    Capture["Native capture for one action"] --> Overview["Overview image and digest"]
    Capture --> Detail["Bound label and control regions"]
    Overview --> Request["One structured vision request"]
    Detail --> Request
    Request --> Checks["Separate observations and existing comparison rules"]
    Checks --> Recheck["Revalidate the native target"]
    Recheck --> Action["Act in the isolated rehearsal or stop for review"]
```

## Paired qualification

- Freeze exact overview and detail images, native bindings and independent
  expected outcomes before changing the prompt. The sequential and paired
  paths use the same images and approved native context. Record every
  model request, prompt and completion token count when supplied, wall time,
  memory observation, disagreement, and unobserved or refused outcome.
  Keep `xhigh`, the model, 64K context, resource policy and workflow
  deadline fixed. Run each profile in its own owned session.
- Compare the unequal before-open and before-entry images from the
  delayed case, the attachment case and the same-caption manual-review
  case as measured development controls. Add independent cases with
  duplicate captions, a misleading nearby control and incomplete detail.
  Freeze the untouched layout partition before tuning. Treat fallback
  outcomes separately from the raw paired decision.
- Score each image role against its own visible evidence. Include an
  overview that clips a caption visible in the detail and a detail that
  omits information visible in the overview. Revisit combined requests
  when they offer a plausible correctness or completion gain.
- Grade native scope, exact choice and text values, unknown abstention,
  visual disagreement and final-review outcome from the independent key.
  Reject new wrong or unbound entries and any false-ready outcome.
  Repeat on matched and untouched layouts before evaluating the elapsed
  time gain. Retain refusals, incomplete journeys and resource stops in
  the comparison denominators. Compare elapsed times by action as well as
  total workflow time and confirm clean teardown.
