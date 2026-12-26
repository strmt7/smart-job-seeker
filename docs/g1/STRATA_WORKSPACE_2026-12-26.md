# Strata workspace routing, 26 December 2026

The [development profile](../RUNTIME_SETUP.md#strata-workspace-profile)
selects one backend at workflow admission. It leaves the installed default
and saved model choices alone. A session with a saved selection refuses
the global override. The individual task switches still support controlled
comparisons.

## What changed

| Workflow | Route with the profile selected | Evidence still required |
| --- | --- | --- |
| Search planning and job fit | Existing text sessions | Query privacy, constraints, citations and coverage |
| Contact and history suggestions | Existing mapping and history sessions | Exact field ownership, supported facts, current form |
| Saved application | Private rehearsal with mixed turns | Current control identity, readback, visual agreement, final review |
| Form fields and control labels | Screenshot session | Current capture, independent field or option validation |
| Page assessment | Mixed session when a viewport exists | Visible quotation, text agreement, fresh page and link snapshots |
| Candidate, duplicate, link, choice and contact advice | Shared text adapter | Original validator for the specific request |
| Answer, document suggestions and editing plan | Shared text adapter | Source claims, citation and edit checks, time to finish |
| PDF transcription, drafting with a PDF, rendered document review | Mixed worker with the verified projector | Page binding, field validation and factual review |
| Settings check | Two requests in one worker | Exact fictional reference and exact location from a separate image, then worker exit |

The worker receives only one workflow. The first request triggers model
loading. An idle close returns an unused outcome. The text route cannot
accept images. A mixed request binds the PNG by digest, length and
sequence. Each image gets its own receipt. A caller-supplied JSON schema
is included once. Otherwise registered text contracts are attached when
available. Local validators still determine whether the answer is usable.
No model request authorizes an external action.

## Runtime decision

See the [installed Strata measurements](STRATA_INSTALLED_2026-12-26.md)
for the separate Desktop and Control runs on HIP 0.1.94. Those results
do not establish workspace compatibility.

The verified Windows HIP Lite 0.1.83 profile keeps the selected Unbound
Compact weights, mapped PLE, INT8 KV cache, 65,536 tokens, `xhigh` and
the CPU vision projector. Exact inventory checks precede engine startup.
The [earlier template audit](QWEN_RUNTIME_2026-12-18.md) and
[current rehearsal results](RECORDED_CONTROL_CHANGES_2026-12-26.md)
bound the evidence. Neither measures the accuracy of newly routed tasks.

* [Strata Desktop 0.2.44](https://github.com/Niko1221/Strata/releases/tag/v0.2.44)
  and the [Qwen4 HIP component published with 0.2.42](https://github.com/Niko1221/Strata/releases/tag/v0.2.42)
  have separate version lines. The latter lists Lite 0.1.94. A desktop
  installation does not qualify or replace a pinned worker.
* [AMD backend notes](https://github.com/Niko1221/Strata/blob/v0.2.44/docs/AMD_HIP.md)
  and [the Windows PLE memory report](https://github.com/Niko1221/Strata/issues/9702)
  support checking actual system and adapter headroom. The memory report
  used a different context. It does not predict this host's capacity.
* [The RX 9070 XT benchmark](https://github.com/Niko1221/Strata/blob/v0.2.44/docs/bench-results/2026-12-06-community-rx9070xt-qwen4-reserve1280/README.md)
  and [community fork](https://github.com/jordan01236/strata-qwen4)
  differ in weights or decoding strategy. Compare on identical form
  captures and separate prefill, decode, discarded work and wall time.
  [Cache regression report](https://github.com/Niko1221/Strata/issues/9270)
  and [startup report](https://github.com/Niko1221/Strata/issues/11764)
  describe different configurations. They warrant tests before promotion.
* [ROCm compiler cache configuration](https://github.com/ROCm/llvm-project/blob/amd-staging/amd/comgr/src/comgr-env.cpp)
  permits explicit cache selection. Compiler artifacts appeared during
  initialization. That observation alone cannot isolate compilation cost.
  Keep the private scratch boundary until measuring startup, digest checks
  and first token separately. A shared writable kernel cache would need
  independent integrity and lifetime controls.

## Settings checks

The Windows test binary read the exact fictional reference and location
on the RX 9070 XT. The check finished in 54.98 seconds. A separate
compiled app run sent the request through the Settings API in an isolated
workspace. The app returned both exact answers, confirmed the exit of
the HIP worker, and reported 513 image tokens. The supervisor verified
the source image digest, app exit and loopback listener closure.

| Measurement | Test binary | Compiled workspace |
| --- | ---: | ---: |
| Generated tokens, including reasoning | 65 | 65 |
| Reasoning tokens | 46 | 46 |
| Prompt processing, seconds | 4.861 | 5.042 |
| Native decode, seconds | 1.083 | 1.139 |
| Supervisor wall time, seconds | 55.100 | 114.288 |
| Peak job commit, bytes | 6,290,632,704 | 6,269,124,608 |

The compiled run reported 28,767,318,016 bytes of free host memory
at its sampled minimum. The wall time includes workspace setup, file
verification and teardown. CPU tests were running on the same drive.
This short check cannot establish sustained throughput.

The first unconfigured start exceeded the harness's 30-second readiness
deadline. The application returned exit code zero. The harness had not
retained the opening port and could not verify listener closure. After
separating the opening announcement from database readiness, a new start
reported the missing Python path and verified listener closure in 33.916
seconds. The negative case performs no inference. A mismatched second
announcement now fails before any request and still checks the opening
port on exit.

| Identity | SHA-256 |
| --- | --- |
| Windows application | `48ac2b24ec25c37a74275e3dd07b588517b32068dd79073d57793457ecc53671` |
| Mixed profile in both runs | `66afc239c1296b3235c7f422b0f6e8e5df8fd7e645c55ee7dfbb29063876851e` |
| Private Settings result | `6258adbedf6b3a97d01cdf9c884f28e64d73307709469a44638d04856883e34d` |

## Bilingual document

The compiled app accepted a fictional UTF-8 document with one English
and one Greek qualification. One text-only generation returned both
sentences verbatim without truncation, omitted sections or rejected
excerpts. The task bound the exact document hash. Repeating the original
request and collecting its result returned the same admission and result.
The engine reported no image or projector. The application and listener
closed and the supervisor removed scratch.

The run used 151 output tokens including 121 reasoning tokens. Native
prefill took 0.678 seconds and decode took 2.572 seconds. Supervisor wall
time was 107.306 seconds. Minimum sampled available memory was
30,456,516,608 bytes. The private result SHA-256 is
`51b69b0bb6022398f78b8f9b9f00bca6401f1611fc28d61a4e921598b1a4ecbc`.
This verifies short text extraction. It leaves page layout, rewriting
and visual PDF inspection unmeasured on this build.

## Ordered employment replay

The compiled 0.1.83 profile followed the proposed field order. Only
two of four fields passed both checks. The browser read back the third
value but visual review could not confirm the previous employer. The
attempt stopped for review before the final field. This counts as an
incomplete journey, including when a later isolated image test succeeds.

## Verification order

1. Compare the same grounded answer, duplicate and template tasks on both
   profiles. Include insufficient evidence, misleading instructions,
   changed inputs, cancellation and a scanned multilingual PDF.
2. Resume the frozen form panel with a single build identity. Keep
   previous resource stops and separate manual walls from model errors.
3. Compare the newer Lite component against that baseline in isolation.
   Hold weights, projector, context, reasoning, image scale and cases
   fixed. Promote only after startup, cleanup, quality and memory checks.
