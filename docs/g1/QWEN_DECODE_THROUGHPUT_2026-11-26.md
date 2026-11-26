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

Windows identifies the RX 9070 XT on driver `32.0.32029.2010`. The installed
AMD HIP 7.1 `hipInfo` independently reported `gfx1201` and 15.92 GiB of device
memory. The official `b12631` Windows ROCm archive lacks `hipblas.dll`,
an import of its `ggml-hip.dll`. That dependency failure left the tested
llama.cpp process with RPC and CPU backends. A package enumeration error
describes that process's available backends. Other applications on the
same host can use HIP successfully.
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
and 6.80 GiB shared for the owned process.

### Compiled app comparison

The headless Settings check ran once on each backend from source
`b5cf50859c034bec3edfaa9145a465ce609d59c9`. The ROCm build accepted only the
sealed candidate inventory and used the same model and projector digests,
64K context, `xhigh`, loader policy and probe questions as the baseline.
The staged ROCm inventory contains 448 files. Its static import inventory
resolved all 501 imports from 43 executable images. Both runs verified
text and vision, passed 1,360- and 320-pixel Settings layout checks,
returned the highest reasoning effort and confirmed owned shutdown.

| Backend | End-to-end check | Dedicated GPU sample | Shared GPU sample | Peak Job commit | Minimum free host RAM |
| --- | ---: | ---: | ---: | ---: | ---: |
| Pinned Vulkan | 128.318 s | 3.04 GiB | 11.51 GiB | 17.05 GiB | 15.48 GiB |
| Matched ROCm 10.0 | 85.859 s | 8.14 GiB | 6.80 GiB | 14.61 GiB | 20.15 GiB |

Each lane confirmed two natural-stop completions. Completion lengths and
startup conditions can vary, so the durations measure the Settings
check. The fixed-length native probes above supply the decode comparison.
Portable dependency installation, component notices and representative
workflow parity remain open for the ROCm package.

### Source and notice provenance for the candidate

The candidate inventory contains 403 device files and five library files
from the two AMD 10.0.0 Windows wheels. Both wheels omitted license and
notice members. The source directories and exact component notices are
tracked separately from those binaries.

The upstream wheel builder reads `therock_manifest.json` from its base
artifact. An exact byte-range capture of AMD's stable Windows core wheel
retrieved its manifest with 65,341 bytes of transfer. The wheel headers,
ETag and range responses bind that observation to the 758,050,981-byte
release asset. The manifest names TheRock revision
`16adc4d875fd4f65ea23c7c84e1c66706fde3047`, build run `32424980240`,
and ROCm Libraries revision `8d1ae90eff7d022f26019ec55b2ec6a7674b3112`.
[Upstream wheel builder](https://github.com/ROCm/TheRock/blob/main/build_tools/build_python_packages.py) ·
[Release and component versions](https://github.com/ROCm/TheRock/blob/main/docs/packaging/versioning.md)

At that library revision, the component notices for hipBLAS, hipBLASLt,
rocBLAS, rocSOLVER, Origami and Tensile resolve to four distinct Git blobs.
Exact archive and Git API responses, the verified notices and the manifest
are retained under `target/rocm-wheel-provenance-b35ddb4c/`. The core
manifest supplies the component source leads. To qualify an installable
package, bind the two supplemental wheel bytes and the upstream ROCm ZIP
to their release provenance, account for the transitives and include the
reviewed notices. Repeat the installation and load checks on a clean
Windows image.

| Source record | SHA-256 |
| --- | --- |
| Core wheel ranged receipt | `5d36c8963d61ee58eb033554d4b007e62ce872b05e91f81c891541fb20789383` |
| Native build manifest | `ca2b96739adf5726a3a5601c36b9e619ee21a0a77872518839d24dd8a738f27d` |
| Six component notice bindings | `97778f0ea5376b4bce83b3b20c081ac950a92a4b5e027f7ef2a246fbfd19c196` |

The Python packaging page returned a 503 challenge. The workflow-outputs
capture missed its expected content marker. Both native results are
preserved beside the admitted wheel-builder and versioning captures.

### Vulkan allocation policy

The shipped `b12631` backend prefers host-visible device memory when
its Vulkan device reports a suitable heap. Its built-in
`GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM` setting selects device-local
allocations first. A private paired run changed only that setting.
The pinned server, 64K context, Q8 cache, model, CPU projector, `xhigh`
and three 128-token request bodies were identical.
[Pinned Vulkan allocator source](https://github.com/ggml-org/llama.cpp/blob/77026f6e6184730c060727c52dd0fe306cd77f2e/ggml/src/ggml-vulkan/ggml-vulkan-buffers.cpp#L220)

| Buffer selection | Text | Form image | Repeated image | Dedicated GPU sample | Shared GPU sample |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 4.72 tok/s | 4.20 tok/s | 4.50 tok/s | 3.07 GiB | 11.51 GiB |
| Device-local first | 8.96 tok/s | 9.57 tok/s | 10.04 tok/s | 8.41 GiB | 6.16 GiB |
| Device-local first, memory priority | 9.48 tok/s | 9.18 tok/s | 9.39 tok/s | 8.53 GiB | 6.05 GiB |

The allocation setting more than doubled average decode throughput in
this pair and raised the dedicated sample by 5.34 GiB. An independent
Windows engine sample attributed active compute to the owned stock
Vulkan process on the same adapter. It verifies GPU work even in the
slower lane. The Windows PCI driver reported Gen5 x16 for both the
current and maximum link. The allocation effect is verified. The
remaining difference from the published rates still needs attribution.
The adapter advertised `VK_EXT_memory_priority`. Enabling it in the
same device-local lane produced overlapping rates and a similar memory
split. Keep this additional setting out of the candidate profile.
[Microsoft PCI Express link status reference](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntddk/ns-ntddk-_pci_express_link_status_register)

A later Windows sample attributed 4.91 GiB of dedicated use to the
same adapter with the model server closed. That separate snapshot makes
desktop GPU load an important control for the next matched run. Use the
adapter total for that control because process counters can count shared
allocations under multiple processes. [Windows graphics memory accounting](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/calculating-graphics-memory)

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
| Windows ROCm on RX 9070 XT, base Qwen 3.8 27B `IQ4_XS` | 36 tok/s without speculative decoding | Author's stock comparison uses different quantized weights and chat prompts. Their higher fine-tuned, draft-assisted runs are separate conditions. [Published stock reference](https://github.com/lnieuwenhuis/rdna4-27b-inference#what-it-actually-does) |

The references show achievable rates well above the current Windows run.
Retained local results provide the test for changes on this host. External
rates differ in resident context, artifacts or driver.

## Production path reviewed

| Stage | Verified behavior |
| --- | --- |
| [Setup and package catalogue](../../apps/web_app/src/runtime_setup.rs) | The managed and installed paths resolve the same pinned Vulkan artifact. A stock archive elsewhere on the host cannot affect the production selection. |
| [Bundle verification and device selection](../../apps/web_app/src/llama_cpp_runtime.rs) | Files stay locked while verified and in use. The headless child enumerates Vulkan devices with a private environment. A recognized adapter reporting zero free memory is diagnosed separately from missing device details. The probe's capacities are startup estimates. |
| [Fit and process ownership](../../apps/web_app/src/llama_cpp_runtime.rs) | The requested 64K context, Q8 cache, CPU projector, native fit, 6 GiB host reserve and owned Job limit apply to the measured profile. The current default loader conserves host RAM. |
| [Native inference adapter](../../crates/waypoint_inference/src/llama_cpp.rs) | Requests use the owned loopback listener. The adapter validates the actual context, reasoning control, model identity, natural stop and token accounting. It accepts native decode time only when the token count agrees with usage and the time fits within the request. |
| [Windows process sampling](../../apps/web_app/src/gpu_resources.rs) | Settings separates the selected device, measured native decode rate and process-bound dedicated/shared observations. Layer placement, measured throughput and Windows memory counters answer different questions. |

The recompiled Settings check recorded the RX 9070 XT as the selected
device. Its two verified responses produced 272 tokens in 56.095 seconds
of reported decode time, or **4.85 tok/s** on the current production
Vulkan profile. The saved record and the rendered 320-pixel view show
the same result. The check also verified text, vision, the 65,536-token
context, `xhigh` and shutdown. A check saved before the timing change
continues to show its available device and memory evidence.

The read-only review of the adjacent Windows HIP and filesystem projects
confirmed two useful practices already established there. A selected
package must bind every native dependency and the GPU target. Windows
memory budgets must be associated with the adapter and observed process.
Carry those two properties into the supported ROCm installer and the
remaining residency investigation.

The complete repeated-upload regression on `639a40cd` recorded 11,381
generated tokens across 20 verified responses at 4.90 tok/s. Native
decode accounted for 2,321.686 of the 2,529.532 UI-stage seconds.
This gives the compiled allocator comparison a complete workflow
baseline with verified final PDF digests and review rows.
[Compiled replay and grade](SCROLLED_TEXT_READBACK_2026-11-25.md#full-compiled-replay)

The private device-local Vulkan build uses the same `639a40cd` source
apart from the documented allocation setting. Its compiled Settings
check verified both text and vision at 65,536 tokens and `xhigh`.
The native runtime decoded 291 tokens in 28.396 seconds, or **10.25 tok/s**.
Windows sampled 8.50 GiB dedicated and 6.05 GiB shared for the owned
server. The check finished in 143.003 seconds and verified shutdown.
Settings timing includes startup and prompt handling.

The private build and original frozen test inputs are under
`target/device-local-compare-kniw94e5/`. The source binding has SHA-256
`489746bc9439c1d1e8c669cdae15231680a703c1933cacb141f8e0562323727c`.
The compiled Settings wrapper receipt has SHA-256
`9fa4ff672e1b2e03e109eec13c941a56f6b2828ec22b4ddc171f79104aecfd97`.
The closing checkpoint audit observed 29,603,061,760 available RAM bytes
and zero matching processes, services, scheduled tasks or startup
entries. The enabled firewall log had zero matching test-runtime
records. Its host audit has SHA-256
`86c91c8d9d932ff598cf072f753da7896ce2e1e09364e7872b5584acff5be15e`.

### Compiled replay with the device-local allocation policy

Both builds reached the independently verified final review on the same
frozen case. All three supported fields and both PDF digests matched, and
the optional license stayed empty. The model and projector bytes, context,
cache, reasoning effort and native server package were identical. The
candidate was built from the same app source with one change to its private
environment, `GGML_VK_DISABLE_HOST_VISIBLE_VIDMEM=1`.

| Measurement | Stock | Device-local first |
| --- | ---: | ---: |
| Verified native completions | 20 | 20 |
| Generated tokens | 11,381 | 7,077 |
| Native decode time | 2,321.686 s | 672.619 s |
| Weighted native decode rate | 4.90 tok/s | 10.52 tok/s |
| Complete UI stage | 2,529.532 s | 869.584 s |
| Lowest sampled free system RAM | 12.02 GiB | 18.90 GiB |
| Peak native Job commit | 17.42 GiB | 17.40 GiB |

The rate gain was 2.15×. The elapsed workflow gain also includes a different
number of generated tokens. This is one matched archived regression. The
candidate closed its runtime, reopened the workspace and recorded zero external
requests and replay transport failures. Windows independently sampled 92%
on a compute engine of the owned server with 8.60 GiB dedicated and 6.05 GiB
shared GPU memory during the candidate replay. The sample binds the server's
PID and creation time to the compiled app. It is a point observation.

| Candidate evidence | SHA-256 |
| --- | --- |
| Compiled executable | `5da8f480c12dd9b03dce8e6bde56afbb4a500cd6d3dc3ca043d364e8aa5f42ee` |
| Complete qualification | `1a4104a729b3752445f4c9ffbe4e0ad53a2f64466223bf56f76ab17853e7da71` |
| Terminal result | `1296cc4fd89875f0c87eb5fd58efbd50d83ec2598c44859e012370e6e6904d2a` |
| Workspace reopen and app closure | `4ac5d619db3bedaf0e453b4f73ab4bc3606ca39c0c475c8394fbbb38788f9561` |
| Independent single-case panel | `8e7bb4a704ed91a9c36266ecc1664d5c19959f08577d5e84f63555202c6a0d5b` |
| Process and GPU sample | `54d320d28ff41dec3996cbe1eab5dab60afbcc6b60491fc2c07d98d15f31ec75` |

### Evidence across backends

The Windows display inventory confirmed an RX 9070 XT on driver
`32.0.32029.2010`. AMD lists that card as `gfx1201` with Windows HIP SDK
support. The direct `b12631` ROCm archive failed its library load by itself.
The package with the matched AMD libraries and kernel data ran the same Qwen
weights and offloaded all 66 model layers. The stock and device-local Vulkan
processes both showed active GPU compute. Device detection, runtime readiness,
layer assignment, activity and physical memory placement are independent
observations. [AMD Windows hardware support](https://rocm.docs.amd.com/projects/install-on-windows/en/latest/reference/system-requirements.html)

The closest public Windows Vulkan report used Adrenalin 26.8.1, `b11457`,
and three text repetitions with 512 prompt tokens and 128 decode tokens.
The Windows ROCm operator report used `IQ4_XS` and recorded about 2.3 GB
of desktop VRAM. Both are useful speed references. Their artifact digests
and complete 64K vision workflow remain unpaired. A separate two-card
Windows ROCm experiment observed paging at long context with free memory
still reported on the adapter. This motivates collecting OS allocation
and timing data together, with the existing desktop workload recorded.
[Windows Vulkan operator report](https://github.com/ggml-org/llama.cpp/issues/27097) ·
[Windows ROCm operator report](https://github.com/lnieuwenhuis/rdna4-27b-inference) ·
[Two-card Windows paging experiment](https://github.com/MrLordCat/llama.cpp-rdna-lab/blob/master/docs/research/experiments/E338_rocm_dual_long_context_scheduler_residency.md)

### Launch and Settings evidence

A stock production-path Settings run recorded the RX 9070 XT as `Vulkan0`
and retained the probe's 16,304 MiB total and 15,419 MiB free estimates.
Windows separately sampled 3.04 GiB dedicated and 11.51 GiB shared for
the process. Native decode produced 248 tokens in 50.813 seconds at
4.88 tok/s. Text and vision passed at 65,536 tokens with `xhigh`.
The Settings endpoint returned the saved result. The worker closed the app
and workspace listener in 130.909 seconds. The 320- and 1,360-pixel headless
checks and a separate database-reopen regression passed.

The launch record now identifies the verified runtime inventory and hashes
the ordered nonvolatile CLI arguments. An independent observation read
the actual Windows command line of the owned process and recomputed the
argument hash after excluding the port, key filename and the two artifact
paths. The model and projector have their own content digests. The native
profile digest covers the inventory and arguments. Environment changes in
a development comparison still need a separate source and launch binding.

| Settings evidence | SHA-256 |
| --- | --- |
| Compiled application | `0533dcabe93a6c2f43b23cd1af187c954100de1e65b54ed532376b8936b41f13` |
| Verified runtime inventory | `764beb1d88fdc647f63c89ce02ecc62e9339269c857abc0f890b9ad85464d998` |
| Persisted and independently observed arguments | `c58bd51a94549d7e0f6f6b6762272dab29b2dfb3d33d5ef68458a0d4e39070d6` |
| Settings result | `b95bb7a263a6b0cd2be894a29e1271c175cadada8c28f52a00b32c57dac7c252` |
| Owned worker controller | `29afc7902d8ec4b98fc0cd9f2df43b3d7709829cbfcc42b726ad1e6ba3d6cb4e` |
| Independent launch observation | `a2fc843fc703787a8ee7efc2ed5dd6a040e75e85d63402fb20bc7ce738d7ba60` |

The final compiled GPU status worker reported one adapter, the RX 9070 XT.
After the inference runs closed, the adapter-wide WDDM sample showed 4.91 GiB
dedicated use. A failed counters query now returns an unknown adapter count.
It preserves a reported zero only when enumeration completed with zero records.
The worker's result has SHA-256
`a73bdfdbbc0b74dacd525479879dbe5cf19a375e78b4d7ad70ad788e547cc24f`.

The closing host audit found 29,603,381,248 bytes of free physical RAM
and zero matching processes, services, scheduled tasks or startup entries.
The enabled Windows firewall log recorded zero prompt events during the
replay and final checks. The audit SHA-256 is
`4b8f44e3dd1ba2673793add0be9088e036fabea1f3aa306246494dcdaa8c93ea`.

## Next comparisons and adoption criteria

A separate stock run verified the full conditional-residence application at
4.88 tok/s. Its résumé pre-entry visual stage consumed about 31% of total
wall time. This is a measured candidate for reducing unnecessary image
context while preserving native control identity and independent visual
confirmation. [Conditional replay](SCROLLED_TEXT_READBACK_2026-11-25.md#full-replay-after-the-capture-repair)

1. Retain the exact native payloads and complete regression as paired
   baselines. Alternate independent cold runs of the candidate and matched
   ROCm package with the same weights and projector, 64K, Q8 and `xhigh`.
   Record native decode, prefill, process-local and nonlocal accounting,
   adapter-wide use and physical host headroom at the same points before
   load, during work and after exit. Separate device enumeration, execution,
   budget charge and residency. Compare results obtained during natural
   variation in the host's desktop GPU use. A published Windows HIP report
   measured this distinction with a different driver.
   [AMD HIP residency report](https://github.com/ROCm/TheRock/issues/7221)
   The local comparison runner has verified artifact names, the retained
   diagnostic inputs and the ownership sampler on a loopback fixture. Launch
   the live cold pairs when at least 25 GiB of physical RAM is available for
   the bounded diagnostic Job and existing 6 GiB reserve.
2. Qualify any faster candidate on the exact artifact bytes, native
   renderer, JSON/vision parsing and actual highest reasoning effort.
   Use the newly frozen conditional layout, document and factual-answer
   gates for the Vulkan candidate. Run the matched ROCm package through
   the same gates. Both candidates are faster in the fixed-length probes.
   Bind ROCm dependencies and GPU target to reviewed setup metadata before
   exposing runtime selection. Qualify supported Windows installation,
   other supported adapters, memory pressure and sustained ownership.
   Track complete workflow rates and resource stops before promotion.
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

The compiled comparison is under ignored `target/rocm-app-pair-7wljyjwr/`.
The Vulkan controls and process activity snapshot are under
`target/radeon-recheck-b09aa0c8/`. The updated Settings check is under
`target/native-cutover-y7_ikat0/`.

| Recheck receipt | SHA-256 |
| --- | --- |
| Comparison source binding | `c3078495988e3a180ee57f8fef87554588a7f4544a1cd86d766e6531439946bb` |
| Candidate runtime inventory | `96d10db7b8130c843fe30c9a0f87021405d3ad29dbc8983a5874606e1c2f17e1` |
| Candidate import audit | `93ed6e5bd6c1636bdce9a386d4ec13b652799a6dba693a1c0eaa87d96d13a5ee` |
| Both compiled Settings checks | `5f71f009356348bffae3dd84e21456fd553e1e443c64a3787603ea7318e15e6f` |
| Stock Vulkan native decode | `ccd949ad8e850ea3f98e0803102f1d1472da4ca673697124cae7ae78a29fba14` |
| Device-local native decode | `d91d94aaa979af6ae5b348074642739281be199b9646b418e53b9d0333d51d13` |
| Device-local with memory priority native decode | `73627c7596beb49b4a151c7243d7a90a60bd49d04eb877fce1dd4a088d42417a` |
| Owned stock Vulkan compute and memory sample | `b571768c561a438eb9122b69ad5766637ce89c69f17e9d48190b00391456140f` |
| Windows adapter and PCIe link observation | `4154ae6b50f8546d78be1b988c68b232b214dd25c1ff2be6aaf8f04330ea0547` |
| Updated Settings verification | `d21ba9dfcf7e27839676c56f9eae34ed763e8b6d2cd2f9c9065dd16c661cf812` |
| Updated narrow Settings capture | `92f13a2cd55538d098d9c58ccfc0e8ae5d0fd959ffaa4015637f0a5aa08371a1` |
| Closing host audit | `f920776fe64b8b808e0da860fd7277679bcbaed971de645995d93e0a40eec5df` |
| Windows firewall event check | `5a0240b9103e91fd5b186720c4b47ee40a18162becff56f383ac7cfa0494121f` |

The closing audit observed 31,768,977,408 bytes of available RAM and
zero matching processes, services, tasks or startup entries. The enabled
firewall log recorded two events in the window, neither matching the
app, inference runtime or controlled headless browser.
