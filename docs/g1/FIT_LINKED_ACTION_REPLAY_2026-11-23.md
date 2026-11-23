# Linked-action review in job-fit scoring

23 November 2026 · R01 and R08 · Windows x64 · Radeon RX 9070 XT

## Frozen qualification stage

The original two cases ran to completion through the compiled qualification
and grouped-evidence stages. The replay used the pinned Qwen 3.8 27B profile
with llama.cpp `b12631`, Vulkan, 65,536 effective context tokens and `xhigh`
reasoning. The independent oracle stayed outside inference. The first batch
request matched the prior prompt hash.

| Case | Observed result |
| --- | --- |
| Reconciliation across two records | The source-quoted check supported the exact fact and forwarded it. The native run completed the language group and retained no native reply for the linked-action group. The grouped review kept that criterion unknown. The positive case failed its oracle. |
| Separate finance activities | The source-quoted check found no supported connection and kept the criterion unknown. The negative case passed its oracle. |
| Runtime | Five verified native completions. The controller took 1,113.634 s, peaked at 16.73 GiB of Job commit and observed verified model shutdown. The native memory monitor sampled at least 7.80 GiB of free physical RAM over 1,042 observations. |

A captured adapter sample during the run reported 14,516 MiB of dedicated
memory in use across the adapter. The result describes total adapter use.
The original scoring report lacked the failure type for the missing reply.

## Scorer change

The grouped check now demonstrates how to ground a single action involving
two objects. It gives a positive example with a shared fact span and a
negative example with separate activities. The current source, cited fact
and independent grouped validation still control the score. A structurally
invalid answer can receive the existing repair. The assessment records
which group hit a deadline, was cancelled, exceeded a budget, or lacked a
verified answer. The assessment input revision changed so earlier scores
become stale for reassessment.

The focused regression distinguishes checked missing evidence from an
invalid reply, cancellation and a runtime deadline. The Windows app passed
998 tests with 439 ignored. Windows Clippy and the canonical debug build
passed.

## Isolated native retest

The diagnostic ran the production grouped check directly on each frozen
claim. It kept the original listing, exact claim and candidate fact for
each case and omitted unrelated groups. Both Qwen calls completed with
observed reasoning at 65,536 tokens and `xhigh`. The reconciliation claim
was supported in 288.514 s. The separate activities remained unknown after
a completed check in 117.315 s. Both completed on the first attempt.

The 440.033 s controller run confirmed shutdown and the native monitor
sampled a minimum of 7.91 GiB of free physical RAM. Outer Job commit peaked
at 16.73 GiB. A fixed 26 GiB test preflight declined the first start. The
successful retest based startup headroom on the prior observed footprint,
adding 512 MiB above the existing 6 GiB reserve. The reserve remained
enforced throughout.

## Complete assessment and restart

The compiled headless app assessed the same fictional listing and candidate
in a fresh isolated profile. The
test reached its 1,200-second observation deadline while the assessment was
running. The controller completed teardown in 1,215.726 s and recorded
16.70 GiB of peak Job commit. The app exited gracefully, its listener closed,
and the process tree drained. A new app launch found the same listing with
an absent score, zero pending assessment tasks and an idle runtime. The
complete case remains ungraded.

Record stage timings and native terminal reasons through the full scorer
before the next replay. Keep the frozen input and oracle, and use the same
scoring source for both engines. The isolated check establishes the repaired
grouped behavior on these two cases. The complete assessment, the new
[five-case panel](FIT_PANEL_PROTOCOL_2026-11-23.md), repeatability and paired
parity remain open.

The final host snapshot found zero matching processes, tasks, startup entries
and resident Ollama models, with 26.61 GiB of free physical RAM. Eighteen
disposable profile directories were removed. CIM service inventory was
unavailable. The readable service registry and the four monitored firewall
records had zero matching entries. All scoring inputs were fictional and the
test used application endpoints for assessment and readback.

| Private receipt | SHA-256 |
| --- | --- |
| Original stage controller and source snapshot | `3f8ba5c61b860ae16a0eb2dcf44522f680d96cbe8cb568cfb41337bc5c4fd9d1` |
| Original native stage and independent grade | `23228a0fde8051fa5c4a16ced76e3b49a94da5ab8141f09403255c651fa8855c` · `0afd82949b3e55de5a5ca07f6807a24a0a61c699acde277f04a3a21010f0ac4f` |
| Adapter observation | `0628101c994f3afe2d4f8d9776a1b7e93888338152f735f7475f1c7ccef2b0e2` |
| Source-bound Windows checks after the change | `7e0c3b3a5c140d42c11812f9dffac23f183a7f9a9bb676235fe5b11e23ff86c9` |
| Isolated input, oracle and memory preflight | `ddf8de585b5b022996eda65b2e4c762cb761218a21c92a981de2d6ad7f0f06e7` · `70a08b94a8b456de3ba17e9c5a6a4635dcfde16687874c5309ef13923ff8abbe` · `da81bc731e7626d23e81d8685826c425b2769f8ef7b430767baff15aec23df7c` |
| Isolated controller, native output and grade | `e53f11dfc3410cb5c0ff8a1af79379440a499e418e4740ee1636c59f5ff54cee` · `301f80e1dccf15dbeca835a468717a9aea694c56465609d665e78387b3e779e7` · `741a1141642c90cd0c9c44eca28303b4d2473760413cc22d723f0d1f5e998441` |
| Complete assessment controller and observation deadline | `3ba7353cb9d21bb13477a4724980fc798685ae761c91f3efc4d648362abaa196` · `e4aa434c750a5c6a28459a1c60a923a4d1a233acfaabec5956221a7cbe81a6db` |
| Application shutdown and restart | `b05656047a759df5b16d1cda4e6130bb728b9b56783a7655efc0270dab502203` · `40f8309f2cea7e2ba6194321b73ae86a323ddc5199ed068ec29c03468b3f3651` |
| Closing host observations | `0a011b8e98c0cc1c3f3493f1b1a4588b68718563a5c6ea712fb0459e8f09e237` · `d862170ed30d27f8fcb170682821525f9d3f431109582085f64a8ad4bb89800f` |
