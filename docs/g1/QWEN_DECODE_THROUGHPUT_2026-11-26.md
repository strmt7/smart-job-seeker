# Qwen decode throughput on Radeon RX 9070 XT

Measured on Windows with an RX 9070 XT, a Ryzen 9 9950X and AMD driver
`32.0.32029.2010` (Adrenalin 26.11.2). The app uses llama.cpp `b12631` and
Unsloth Qwen 3.8 27B `UD-Q3_K_XL` from revision `4af51b3542f775b0a8e4b310bfb3f17e01c306c9`,
its BF16 vision projector, 65,536 allocated context tokens, `q8_0` K/V
cache, Flash Attention and `xhigh` reasoning.
[Pinned model](../../apps/web_app/native-model.json) ·
[Pinned runtime](../../apps/web_app/windows-runtime-artifacts.json) ·
[AMD driver release notes](https://www.amd.com/en/resources/support-articles/release-notes/RN-RAD-WIN-26-11-2.html)

## Local measurements

Native `predicted_per_second` measures decoding, including reasoning tokens.
The three archived app requests produced 214, 1,164 and 2,171 tokens.
They used 747.976 seconds of app-observed request time. Native decode
occupied 735.564 seconds and prefill occupied 11.967 seconds. The
remaining 0.445 seconds cover the measured gap between the app's request
clock and the engine's two clocks.

| Path | Native decode rate | Scope |
| --- | ---: | --- |
| Compiled application | 4.72–4.91 tok/s | The three complete archived vision requests |
| Same packaged binary, direct text | 4.82 tok/s | Fixed-length 128-token sample |
| Same packaged binary, direct form image | 4.98 tok/s | Archived overview and its original structured request, 128 tokens |
| Same packaged binary, repeated form image | 5.03 tok/s | Identical 128-token sample with 478 prompt tokens cached |
| Newer stock Vulkan `b12738` | 4.50–4.96 tok/s | The same three direct requests with the same dedicated/shared split |
| Complete ROCm `b1388`, CPU projector | 9.77 tok/s | Text request. The next request reached image encoding and timed out |
| Complete ROCm `b1388`, GPU projector | 6.01–6.09 tok/s | The same three requests reached the diagnostic token cap. Native fitting offloaded 65 of 66 model layers |
| ROCm GPU projector, 64-token microbatch | 6.14–6.17 tok/s | The change saved 20 MiB in the fit estimate. One layer stayed on the CPU. |
| ROCm CPU projector, eight CPU threads | 9.82–9.92 tok/s | All three requests reached the diagnostic token cap. All 66 model layers stayed on ROCm. |

The direct baseline reproduced the launcher profile in an owned Windows Job.
Each comparison kept the same model bytes, native context, KV precision,
reasoning configuration and request content. The fixed completion length
keeps timing comparable and gives no credit for completed answers or visual
accuracy. The rates establish a decode shortfall independently of browser
work, image preparation and workflow coordination.

Changing only `--load-mode none` to the engine's automatic weight loader
hit the 6 GiB host RAM reserve before any decode sample. This agrees with
the earlier paired [loader working-set measurements](LLAMA_CPP_LOAD_RESIDENCY_2026-11-25.md).
The four retained 84-token completions from that paired run decoded at
7.61–7.80 tok/s with automatic loading and 7.63–7.73 tok/s with direct
loading. Windows sampled around 7.00 GiB dedicated in those runs.

Three repeats of llama.cpp's short native `pp512` and `tg128` benchmarks used
the same weights, Q8 cache, flash attention, batch sizes and two CPU threads.
This test runs without the app, the vision projector or the 64K allocation.

| Native package | `pp512` | `tg128` |
| --- | ---: | ---: |
| Vulkan `b12738` | 369.88 tok/s | 5.06 tok/s, SD 0.03 |
| ROCm `b1388` | 416.46 tok/s | 9.89 tok/s, SD 0.06 |
| Vulkan `b11457`, the community report's build | — | 4.41 tok/s, SD 0.21 |

Short-context decode closely reproduced the 64K server rates for the newer
packages. The `b11457` run completed three `tg128` repeats with two CPU
threads. Its follow-up 16-thread case ran out of the enclosing time budget.

## Windows HIP and ROCm package findings

The installed AMD HIP 7.1 `hipInfo` reported `gfx1201`, the RX 9070 XT and
15.92 GiB of device memory. The official `b12631` Windows ROCm download
reported no devices. Its `ggml-hip.dll` imports `hipblas.dll`, which the
archive lacks. The dynamic loader reported RPC and CPU only. This result
applies to the tested package and dependency set. The upstream project has
reports of the same package behavior.
[AMD Windows requirements](https://rocm.docs.amd.com/projects/install-on-windows/en/develop/reference/system-requirements.html) ·
[Official b12631 assets](https://github.com/ggml-org/llama.cpp/releases/tag/b12631) ·
[Upstream packaging report](https://github.com/ggml-org/llama.cpp/issues/26996)

The separate, digest-verified Lemonade llama.cpp `b1388` Windows `gfx120X`
package bundled ROCm `10.3.0a20261125` and enumerated this card as `ROCm0`.
The CPU-projector run confirmed 66 of 66 model layers on ROCm and recorded
about 8.09 GiB local and 6.80 GiB nonlocal GPU memory. The GPU-projector
run reserved an additional 1,136 MiB for vision. Its fit estimate exceeded
the available device target by 61 MiB, so fitting placed one model layer
on the CPU. It finished all three timing probes, with about 8.31 GiB
dedicated and 8.12 GiB shared GPU memory. With the projector back on the CPU
and eight CPU threads, the decode advantage carried through the image cases.
The first image took 19.09 seconds of native prefill.

The current compiled inference adapter ran against that same eight-thread
profile with its existing fictional heading fixture. The native text check
decoded 162 tokens at 9.82 tok/s. The larger image entered the CPU vision
encoder and was still there at the 165-second adapter deadline. The adapter
and runtime exited. The previous pinned Vulkan qualification completed this
fixture's text, vision and tool-call checks in 43.04 seconds. The two builds
also advertise different CPU capabilities. The pinned Vulkan backend reports
AVX2, AVX-512 and FMA, while this ROCm bundle's single CPU backend reports
only `LLAMAFILE` and `REPACK`. This is a lead for CPU projector performance.
Production stays on the qualified Vulkan profile while those checks remain
open.
[Lemonade distribution and qualification method](https://github.com/lemonade-sdk/llamacpp-rocm) ·
[Lemonade b1388 artifacts](https://github.com/lemonade-sdk/llamacpp-rocm/releases/tag/b1388)

### Same upstream build with the matched AMD components

The original `b12631` ROCm ZIP worked after the development harness staged
its missing libraries and `gfx1201` kernel data from AMD's stable 10.0.0
Windows wheels. The host stayed on the same installed driver and HIP SDK.
The captured AMD index did not advertise archive digests. The harness
recorded the HTTPS artifacts' hashes and checked every selected member
against its wheel record. The GitHub action page was denied by robots rules.
Package identity came from the official release asset, the bundled HIP DLL
version, AMD's package metadata and the native loader result.
[AMD ROCm release and component layout](https://github.com/ROCm/TheRock/blob/main/RELEASES.md)

The completed package loaded `ggml-cpu-zen4.dll`, detected the RX 9070 XT,
and offloaded all 66 model layers. The unchanged 64K profile with two CPU
threads decoded the matched text and image cases at **9.55–9.76 tok/s**.
The first image needed 2.976 seconds of prefill. The compiled adapter's
larger-image and typed tool-call contract passed in 56.95 seconds. The
controller recorded a 15,917,654,016-byte peak Job commit and verified
process exit. Windows sampled approximately 8.14 GiB dedicated GPU memory
and 6.80 GiB shared for the owned process. The candidate is ready for
app-level parity evaluation with the pinned Vulkan path.

## Memory placement

The loader assigned all 66 layers to Vulkan. It projected 14,055 MiB of
device memory against 15,419 MiB available. It reported 11,671.15 MiB for
the Vulkan model buffer, 2,176 MiB for the Vulkan KV cache and 521 MiB
for the Vulkan host model buffer. The model loaded at the full requested
context. The stock fit calculation retained its existing memory target.

Windows attributed approximately 3.14 GiB dedicated and 11.51 GiB shared
GPU memory to the live app server. The direct Vulkan server reproduced
the split at 3.07 GiB dedicated and 11.51 GiB shared. These are Windows
accounting samples. A backend's layer-offload count describes execution
placement. Windows video memory accounting describes the memory segments
used to supply the GPU. The two observations support investigating
residency in the Vulkan and Windows driver path. A Windows compute-engine
sample reached 100% for the app-owned server while decoding.
[Windows graphics memory accounting](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/calculating-graphics-memory)

Five additional kernel queries of the owned process during the repeated-upload
replay recorded 14,796,066,816 bytes charged to the local segment against a
16,168,480,768-byte budget. Process counters for the same instance in that
run showed roughly 3.0 GiB dedicated and 11.4 GiB shared. These measurements
distinguish the budget charge from the dedicated/shared use reported by
Windows. The sampled local allocation was within its budget. The exact
physical placement mechanism remains unresolved.
[Windows per-process video memory query](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_queryvideomemoryinfo)

The PCI resource query included a 256 MiB range. The Vulkan API exposed
a 15.92 GiB device-local heap with host-visible memory types. The small
Windows range therefore leaves the firmware state unresolved. Upstream
reports describe substantial slowdown when the Windows driver backs
Vulkan allocations with system memory, including an RX 9070 XT case.
Their exact memory layouts and driver versions differ from the local
observations. [llama.cpp decode measurements](https://github.com/ggml-org/llama.cpp/issues/27097) ·
[Windows Vulkan residency report](https://github.com/ggml-org/llama.cpp/issues/30888)

## Comparable public measurements

| First-party report | Decode | Comparison scope |
| --- | ---: | --- |
| Windows Vulkan on RX 9070 XT, Qwen 3.8 27B `UD-Q3_K_XL` | 20.58 tok/s stock, 34.89 tok/s in the reporter's allocation experiment | `b11457`, `tg128`; exact GGUF revision and allocated context are unpaired. [Reporter measurements](https://github.com/ggml-org/llama.cpp/issues/27097) |
| Windows Vulkan on RX 9070 XT, Qwen 3.8 27B `UD-Q4_K_XL` | 30.50 tok/s | `b10711`, different quantization and benchmark. [Reporter measurements](https://github.com/ggml-org/llama.cpp/issues/26663) |
| Linux Vulkan on RX 9070 XT, Qwen 3.8 27B `IQ3-MIX` | 36.7–37.5 tok/s on the shown text cases | Different OS, quantization and packaged backend. [Quant author's measurements](https://huggingface.co/vmarcelo/Qwen3.8-27B-MIX_GGUF/blob/0f706d74ccd09c0c2b1fdba1820b6f5ac70bad65/README.md#performance-rx-9070-xt-vulkan) |
| Linux ROCm on a single RX 9070 XT, Qwen 3.8 27B Q3 | 29.5 tok/s in the cited configuration | Stock-style decode at a different context and platform. [Operator benchmark](https://github.com/kr4ckhe4d/local-llm-benchmarks) |

The references show achievable rates well above the current Windows run.
Retained local results provide the test for changes on this host. External
rates differ in resident context, artifacts or driver.

## Production path reviewed

| Stage | Verified behavior |
| --- | --- |
| [Setup and package catalogue](../../apps/web_app/src/runtime_setup.rs) | The managed and installed paths resolve the same pinned Vulkan artifact. A stock archive elsewhere on the host cannot affect the production selection. |
| [Bundle verification and device selection](../../apps/web_app/src/llama_cpp_runtime.rs) | Files stay locked while verified and in use. The headless child enumerates native devices with a private environment, selects a Vulkan device from its reported free memory and refuses a missing device. |
| [Fit and process ownership](../../apps/web_app/src/llama_cpp_runtime.rs) | The requested 64K context, Q8 cache, CPU projector, native fit, 6 GiB host reserve and owned Job limit apply to the measured profile. The current default loader conserves host RAM. |
| [Native inference adapter](../../crates/waypoint_inference/src/llama_cpp.rs) | Requests use the owned loopback listener. The adapter validates the actual context, reasoning control, model identity, natural stop and token accounting. The raw native response supplies the independent decode clock. |
| [Windows process sampling](../../apps/web_app/src/gpu_resources.rs) | Settings can retain process-bound dedicated/shared observations. Use those observations with native layer placement to assess actual use of video memory. |

## Next comparisons and adoption criteria

1. Retain the exact native payloads as a paired baseline for a materially
   different released backend or allocator. Record native decode, prefill,
   actual per-process local/nonlocal memory and host headroom at the same
   points during active work and after an idle interval. Distinguish memory
   allocation from paging and reuse of the model across requests. A published
   Windows HIP report measured this distinction with a different driver.
   [AMD HIP residency report](https://github.com/ROCm/TheRock/issues/7221)
2. Qualify any faster candidate on the exact artifact bytes, native
   renderer, JSON/vision parsing and actual highest reasoning effort.
   Use the version-matched ROCm package as the candidate for a compiled
   app comparison. Bind its dependencies and GPU target to reviewed setup
   metadata before exposing runtime selection. Qualify owned shutdown,
   supported Windows installation and the frozen form, document and
   factual-answer gates. Track complete workflow rates and retain resource
   stops. Promote a supported runtime after those checks pass.
3. Read prompt throughput separately when changing batching or scheduling.
   The effect of prefill improvements is bounded by the measured prefill
   share. Use exact native-bound evidence if reducing redundant form
   requests. Avoid conflating fewer calls with higher decode tokens/s.

## Reproduction evidence

The application timing samples came from source `2877db801c746014ce48ffe11ee755131619bc2e`.
The direct runs reused the archived request and image identities. The model
and projector SHA-256 values match the pinned model manifest. The complete
ROCm package was built from upstream llama.cpp `77026f6e6184730c060727c52dd0fe306cd77f2e`.
Its ZIP digest is `7dbbde0a683a652db5b538fea60907855ee41c20e0045942e11f2839c2c75b14`.
Full native logs, source captures and owned-process reports remain under
ignored `target/qwen-throughput-research-236a61b6/`.

The closing host snapshot found zero matching processes, services, tasks or
startup registrations and recorded 31,227,994,112 bytes of available RAM.
Four Windows firewall prompt records followed the previous checkpoint. None
matched the tested model, browser or repository runtimes.

| Result | SHA-256 |
| --- | --- |
| Installed `hipInfo` output | `e92a89b3f2fce9397e70718ffe5b3a20a0f54b60cf7bf2cc47d14a653b5ec5a9` |
| Official Windows ROCm package device probe | `407345f89f8853fcfd0b6c4cf6d503a70112ff136a362c6108e81f3c85241f49` |
| Pinned direct Vulkan decode | `f7011c5113397555a07012577e6f6f4cdb61da5254d8d261863f268a86eb534c` |
| Newer stock Vulkan decode | `9ddaf5bbfc3abe497e90ddeb84eb7bf492d249379a7f4e5ae54c2ceae76cdac3` |
| Community-build short native raw output | `4dfdc8c3569047aa75de4b6aa3d41b453c1496aa059143855ce914a18495ebaf` |
| Short stock Vulkan controller | `28a856311428acfd4caf567da0127ed784197b5e94772e41f5193f90e894079e` |
| Short complete ROCm controller | `3bf4f1974216ebd92ba3dd4302c6bf647ced9a7ab37c297fbbde72c1f3a21764` |
| ROCm CPU projector, eight threads, direct decode | `95602e786b586f43b78a0c79618188819475d5e24061729839d97bce91feb6a0` |
| ROCm CPU projector, eight threads, controller | `14151ee1020e75ae9029c0b927d52dc71191ff23ad55ab960101e04074caf828` |
| Compiled adapter against ROCm, timeout controller | `0188d5458f7d52666c6e986faf53b039dd4573d0e6c0253869bab9f3a0adb4d4` |

The matched upstream ROCm and WDDM receipts are in ignored
`target/preparation-ui-nf2o0t6v/`.

| Result | SHA-256 |
| --- | --- |
| AMD wheel captures | `21ef1e8ee3e8b244cdb45f9f5c13595bd61b1917389dbfbef9b66765080aa06b` |
| Selected file manifest | `66c93bfdeca97dc145078a3c073ed22c9ff3faeb195d7be8222c2beb3c7bece8` |
| Owned device probe controller | `2af22d0b512ef499d2ef6ec7b055d35f1bf81f999471990cf654478da8930c46` |
| Matched decode probes | `891b71dd9efb65c7643ac150d6f7fee6d39d90e714923ee4519870d33c99c538` |
| Compiled adapter result | `8068276b98ab091db284fa14b6df3f767399163e166d5e00c833da120d9dbf10` |
| Qualification controller | `a928f4b64396814a66fc1067837a9e80514ca45bcb2b81ae9384b241948955e9` |
| Live video memory budget | `3c9b33a0ca3c00ee59e291c0238990f2ca01282be55e4637a4f6d3225af949b3` |
