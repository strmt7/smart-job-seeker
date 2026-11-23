# Source-grounded review of compound qualifications

2026-11-23 · R01 and R08 · Windows x64 · Radeon RX 9070 XT

## Diagnostic replay

The probe took the disputed requirement and candidate fact from the previous complete assessment. It froze their original source context and reused the compiled qualification review. The two status-only requests matched the recorded prompt hashes from the batched and isolated reviews. All seven probe requests ran through owned llama.cpp `b12631` at 65,536 effective tokens with `xhigh` reasoning. The run completed in 691.367 seconds and sampled at least 9.55 GiB of free host RAM.

| Probe | Observed result |
| --- | --- |
| Original batch | The reviewer again marked the reconciliation requirement unknown. |
| Same item in isolation | The reviewer supported it on this run. The same prompt had returned unknown in the earlier isolated experiment. |
| Source-quoted decision | Both the original context and its shorter preferred-requirement paragraph supported the exact same fact as equivalent work. The explicit sensor wording also passed. |
| Negative controls | Separate recording and filing activities stayed unknown. The original fact also stayed unknown when the requirement specified raw analogue output before instrument processing. |

The independent oracle stayed outside model input. The supported replies cited work reconciling the two sets of measurements. The metrology vocabulary distinguishes an instrument from its sensing element and gives the rotor of a turbine flow meter as a sensor example. A requirement for raw analogue output calls for evidence about that particular signal. [Measuring instrument](https://jcgm.bipm.org/vim/en/3.1.html) · [Sensor](https://jcgm.bipm.org/vim/en/3.8.html)

## Development implementation

The scorer can now send an independently unknown compound claim from a validated batch to one source-quoted review. The claim must have an initial supported judgment, a verified unique requirement span and a cited fact. The reply must use an allowed status and basis, quote the supplied text and give a bounded reason. A supported reply proceeds to the existing grouped check, which must establish the full requirement. A verified uncertain reply can provide a reason in the fit detail. Explicit contrary judgments skip the extra review. Saved scores from the previous scoring revision are stale for reassessment.

The focused regression covers verified support, fabricated evidence, an incomplete group, unresolved uncertainty and a contrary judgment. The Windows app suite passed 996 executed tests with 438 ignored. Windows Clippy and the canonical debug build passed. The later test-only checkpoint change passed its focused test and Clippy. Case results now persist privately as they finish, with an explicit pending-cleanup marker. The final report records whether the runtime stopped.

## Incomplete production qualification

The whole assessment and two negative controls ran under the original 22 GiB outer Job limit and 6 GiB host reserve. The controller reached its 1,750-second deadline during the third case. The first two cases had emitted completion counts. This run preceded the per-case checkpoint change, so no grade is available for either completed case.

The first focused follow-up was refused before process start because there was less than 24 GiB of free host RAM for its 18 GiB Job and reserve. The next follow-up used a 17.375 GiB Job and the same 6 GiB reserve. It was stopped after 51.012 seconds when free RAM sampled at 5.82 GiB. Vulkan reported 15,419 MiB free before the focused run. The controller verified that its tree drained. Both interrupted test profiles were taken out of the launch namespace and their expired runtime keys were removed.

The final host snapshot reported 25.49 GiB of free RAM and zero matching processes, tasks, startup entries or resident Ollama models. CIM service inventory was unavailable. The readable service registry and monitored firewall records had zero matching entries. No application or email was sent.

The product change has regression and targeted native prompt evidence. Live qualification through the full scorer remains open. Repeat the exact qualification stage and the unchanged complete case with sufficient host headroom, preserving each case receipt. Retain the existing oracle, held-out role comparisons and both model implementations through paired qualification.

| Private receipt | SHA-256 |
| --- | --- |
| Diagnostic fixture and independent oracle | `b9a3d10c15caa9bcafa626698da06c22c7e7dba35db70cb53d3ac6be3991c6af` · `2354812e006ccc4dd02d8cb4e2da0e50e6819c7063b74cc4f784a78a6cecbae6` |
| Diagnostic controller and native answers | `a6b6e81582400f5f71311a62af2af1c84f5e9e0b855d670ee0c0a12322d7161a` · `d939abac930a128da7f9217b52adddfbeef97b5211761bcc8e3f825e99c1d94b` |
| Graded diagnostic | `c00dd3e241df8ce167e1804f3d1bdeeb30a9e14e70625c1ebb2cfff1900666bb` |
| Product source checks | `7caf74eaed04ba00729211ed286dcf21f659b3b0657b7bd2588e0e5b9e620350` |
| Deadline and profile cleanup | `93caa133e35e0c53076fcae3b52c4b17cc068e6a4b5c63c04b414b4d0fbda297` · `c790ef1cccfb6d3438e59d293b6e24f1a2b63eaeeee40cd56111a2a12c5b5ec6` |
| Checkpoint source checks | `c62801ad32f6bb3fcf30975b6f3f1081cc0e13624de4a544ef60adde106901e2` |
| Reserve stop and profile cleanup | `7414e73d690f05fb03353be1122bd52fcc3727e2d09c580de70d41aa2233b9bd` · `64e65b545417b8eddbe6d105452886f42d7da2e00d4d4f3c262ca31ae84c6a91` |
| Closing host snapshot | `9016e5950df697108285628bebc8a9c26cf8054dbf1efd80ecb26fae8fff0906` |
| Native metrology page captures | `ebcff10c13c7d2febf18af68c20260355a00d9fad83bd95e6569d8be1834b4b6` · `36da37fe588649d782d5fdf68d137332007de7d167d4d4a5a1fdfbb39e947781` |
