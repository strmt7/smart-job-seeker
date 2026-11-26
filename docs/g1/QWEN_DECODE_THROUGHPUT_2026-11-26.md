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

The release workflow at `e300919cc` selected ROCm `10.0.0` from AMD's
Windows wheel index. A bounded read of the core wheel's `RECORD` matched the
sizes and SHA-256 digests of the candidate's `amdhip64_7.dll`,
`amd_comgr.dll` and `rocm_kpack.dll`. The manifest identifies the ROCm
Systems and LLVM revisions. The COMGR notice in the wheel matched its
source notice after newline normalization. TheRock built Zstandard 1.5.7
statically on Windows for Kpack. Its pinned source archive's license
matched the upstream Git file byte for byte.
[llama.cpp release workflow](https://github.com/ggml-org/llama.cpp/blob/e300919cc704ddde3a8a8346a8714f57eeeee71b/.github/workflows/release.yml) ·
[TheRock Zstandard build](https://github.com/ROCm/TheRock/blob/16adc4d875fd4f65ea23c7c84e1c66706fde3047/third-party/sysdeps/common/zstd/CMakeLists.txt)

| Source record | SHA-256 |
| --- | --- |
| Core wheel DLL and COMGR notice bindings | `fde7dcbdc85278998cf574bd67647ea120cf7701be72a54bd65623d684068f0a` |
| Pinned CLR, HIP, Kpack and COMGR notices | `886f3a1866d24bb47ca7db209191375fbce194cd04e454e7e2a7d4b688bbc4e8` |
| Zstandard source archive and notice binding | `b81e7b7a528a52080e857c3b82f04bc40034fc33bfe947359536be7f297125bc` |

### Reproducible qualification package

The [Windows ROCm assembler](../../tools/assemble_windows_rocm_candidate.py)
spools and verifies the official llama.cpp ZIP and two AMD 10.0.0 wheels,
then selects the reviewed runtime and `gfx1201` kernels. Each extracted
wheel member is checked against its `RECORD`. The assembler uses the
existing app-local MSVC package and verifies the complete staged tree
before moving it to the output directory. The GitHub asset digest and tag both match the recipe's
llama.cpp release identity. The AMD wheel digests bind the captured
archives from the stable index, whose listing supplied filenames.
[Official release asset](https://github.com/ggml-org/llama.cpp/releases/tag/b12631) ·
[Wheel integrity specification](https://packaging.python.org/en/latest/specifications/binary-distribution-format/)

The new bundle reproduced all 448 native file hashes from the compiled
ROCm trial, with 1,659,301,439 runtime bytes and 467 verified files including
app-local copies and notices. Assembly took 14.963 seconds with a 25,960,448
byte peak Job commit. A separate direct-source check retrieved and matched
all six supplemental notices. The notice recipe traces those notices to
the reviewed ROCm Libraries revision from the core wheel's build manifest.
The upstream Windows guide identifies the separate HIP dependencies.
Microsoft's workflow checks the selected backend and device. [Windows ROCm guide](https://github.com/ggml-org/llama.cpp/discussions/27047) ·
[Microsoft's backend selection workflow](https://github.com/microsoft/WindowsDeveloperConfig/blob/main/src/Workloads/llama.cpp/install.ps1)

The same staged executable reported build `12631` at `e300919cc` and
enumerated the RX 9070 XT as `ROCm0` in a private working directory and
environment. Both owned commands exited successfully. This package
check covers binary identity and enumeration. Clean-host qualification
still needs installer and driver coverage, full transitive notice review
and matched model workflows. [Reproduction instructions](../agent-tools.md#rocm-qualification-package)

| Record | SHA-256 |
| --- | --- |
| Archive recipe | `724bd3650a2334e067ab74bc053bdece4639adc770f3eb200eb52c7418c63b9e` |
| Official llama.cpp release asset metadata | `817503a3a18bc5d387bff50809f41051ed1637b3b17f7caf9dcfd4a51354d648` |
| Assembly controller | `04ff5cb82e132c7ef389b595c24a603764b2d4e61d320a2797d0b03094c2d19d` |
| Candidate inventory | `9078c14e9715d88ed4775f4dfceb0ecb052614876cd323624bd04584852b68c9` |
| Private version and GPU enumeration receipt | `e8351ef9fe3e2732b1353a23c835dcba67409a2c9bf94e381b47c6a51595bb35` |

The staged bundle is under `target/rocm-candidate-8ff327e6/`. Controller
and source captures remain under `target/rocm-packaging-test-ngim6l3a/`,
`target/rocm-device-smoke-a546fjvk/` and
`target/rocm-portable-sources-8ff327e6/`.

The rebuilt candidate includes all eleven pinned ROCm source notices. The
assembler checks the three core DLLs against AMD's wheel `RECORD` and publishes
472 inventory entries. All 448 files in the native inventory match the earlier
candidate. The rebuilt server identified the RX 9070 XT and `gfx1201` with a
private process environment containing the Windows system paths. This verifies
the bundle on the measured host. Installation on a clean Windows image and
the remaining transitive notice review are separate release checks.

| Rebuild evidence | SHA-256 |
| --- | --- |
| Candidate inventory with eleven ROCm source notices | `a44a5633a57d58cf4ce9aa58451b34f1fe55f902742ecf0d35776def48f9448b` |
| Owned assembly, device check and regression results | `933b38d842328b08f68697e62dbb020c7e2f6c18409b922a1a244a910c4fbeda` |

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
| Windows Vulkan on Radeon AI PRO R9700 (32 GiB), Qwen 3.8 27B `UD-Q4_K_XL` | 30.50 tok/s | `b10711`. The discussion title refers to the RX 9070 XT, while this particular Qwen measurement comes from a reply on the R9700. [Reporter measurements](https://github.com/ggml-org/llama.cpp/issues/26663) |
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

## Follow-up cold comparison

The four accepted runs used the device-local Vulkan, ROCm, ROCm, Vulkan
order. Both native servers reported a 65,536-token context and `xhigh`
as the highest advertised effort. The sampler retained three identical
request hashes per lane. Each request generated 128 tokens and returned
separate reasoning. These requests measure decode at a fixed output length.

| Lane | Decode rate | End-to-end time | Dedicated GPU sample | Shared GPU sample | Peak Job commit |
| --- | ---: | ---: | ---: | ---: | ---: |
| Device-local Vulkan, first | 10.64 tok/s | 66.464 s | 8.51 GiB | 6.02 GiB | 17.11 GiB |
| Matched ROCm 10.0, first | 9.96 tok/s | 56.628 s | 8.23 GiB | 6.68 GiB | 14.65 GiB |
| Matched ROCm 10.0, reverse | 10.00 tok/s | 58.986 s | 8.23 GiB | 6.68 GiB | 14.65 GiB |
| Device-local Vulkan, reverse | 10.94 tok/s | 53.029 s | 8.52 GiB | 6.02 GiB | 16.95 GiB |

Rates use the completion token counts divided by reported decode time.
Pre-load dedicated use on the same adapter stayed within 4.894–4.896 GiB.
Windows bound compute samples of 91–100% to the two ROCm process identities
and 99% to the second Vulkan process identity. The first Vulkan sample
captured memory only. All four owned listeners and
processes closed. Vulkan decoded faster in this set. ROCm used about 2.4 GiB
less peak Job commit. End-to-end times included startup and prompt processing.
The 20+ tok/s target remains open.

Available physical RAM fell to 22.82 GiB after the first ROCm run. The
controller preserved that completed pair and refused another load at the
25 GiB admission threshold. During continuation, one observation failed
before starting the model. The counter query passed when rechecked. The
reverse pair reused the exact probe and input hashes, with the failed
observation retained separately.

| Source-bound artifact | SHA-256 |
| --- | --- |
| First two lanes | `6098ed39eb608a60d9537c3527396eeb476a76bafbd277bcdfb6228d33283734` |
| Diagnostic probe | `07eefab6a1022a31d26ab15d09a2701806b7ccd647318084fa72e9bf91b628ff` |
| Complete four-run comparison | `3c66c28c7e37865b503f0509b5210d86c448f0416482b3f683ce05d8df433e55` |
| Failed pre-load observer controller | `858e2012d0119ea60f35454287aabe9e69e257a0326b583d5df846fecdf01eb0` |

## Same-build public reference recheck

The closest public comparison uses the RX 9070 XT, Adrenalin 26.8.1,
llama.cpp Vulkan `b11457` and Qwen 3.8 27B `UD-Q3_K_XL`. It reports 20.58 tok/s
at stock allocation and 34.89 tok/s with the host-visible preference disabled.
The report specifies three `pp512` and `tg128` repetitions. Its exact GGUF hash
and cache configuration are unavailable. The Windows ROCm operator's 36 tok/s
without speculation uses `IQ4_XS` and reports roughly 2.3 GB of desktop VRAM use.
[Windows Vulkan benchmark](https://github.com/ggml-org/llama.cpp/issues/27097) ·
[Windows ROCm benchmark](https://github.com/lnieuwenhuis/rdna4-27b-inference)

The local recheck used the same official `b11457` build, verified managed GGUF,
16 CPU threads, Flash Attention, direct loading and Q8 K/V. Both lanes
completed all three repeats on the RX 9070 XT with 4.90 GiB of adapter-wide
dedicated memory use before load. Both native logs reported 66 of 66 layers
assigned to Vulkan, including the output layer.

| Allocation preference | `pp512` | `tg128` | Decode SD | Peak Job commit |
| --- | ---: | ---: | ---: | ---: |
| Stock | 224.17 tok/s | 4.93 tok/s | 0.09 tok/s | 13.72 GiB |
| Device-local first | 303.42 tok/s | 9.23 tok/s | 0.41 tok/s | 13.61 GiB |

The short native test reproduced much of the decode deficit without the app,
vision projector or 64K server. Matched 64K server tests still show substantial
shared-memory use with both backends. Keeping the 14,055 MiB native fit
projection and 4.90 GiB of pre-load dedicated use wholly resident at the same
time would require about 18.6 GiB on a 15.92 GiB device. Windows can rebalance
allocations after launch. The current evidence establishes an allocation-policy
effect and leaves its remaining driver, memory-placement and kernel costs
unresolved. The upstream Windows HIP observation used a different driver.
[Windows memory accounting](https://learn.microsoft.com/en-us/windows-hardware/drivers/display/calculating-graphics-memory) ·
[Windows HIP residency observation](https://github.com/ROCm/TheRock/issues/7221)

The recent upstream release listing identified `b12755`. The compare
receipt covers 17 commits after the locally tested `b12738`. It contains no
Vulkan or ROCm backend source changes. [Upstream commit comparison](https://github.com/ggml-org/llama.cpp/compare/b12738...b12755)
The latest Windows ROCm archive's central directory lists 56 entries,
including the HIP runtime and no `hipblas.dll`, `hipblaslt.dll`, or
`rocblas.dll`. This was a bounded archive inventory. Live loading and its
transitive imports need separate verification before using the package.
[b12755 release assets](https://github.com/ggml-org/llama.cpp/releases/tag/b12755)

The retained source captures and native logs are under ignored
`target/radeon-source-recheck-862f4963/`.

| Receipt | SHA-256 |
| --- | --- |
| Windows Vulkan benchmark capture | `b7d90ca659d7bb9b51e855d3c666b8e0d319b64845b1280491da5c14636b2762` |
| Windows ROCm benchmark capture | `ee2887f873a5b66ef51aadfd3e3ee38986a498a90cced8ca2660570e83881084` |
| R9700 benchmark correction source | `00c924ff30eb2b39bdcb8ae1b0968c0798556dc6331453f2439885b9ce933c05` |
| Windows HIP residency report capture | `360b01f5af95cfec0c0fb1ea5469bf81b088e4f519f9a2fc30cf8cb49bf72831` |
| Windows memory documentation capture | `ca235b6803ffa30b5df2d6e18b5bf2b73df8c9c37d871ecbb5b485828804c389` |
| Upstream commit comparison inventory | `323d1227884c7f748abdd9cba9118071e1480109b2160a55babcc0f9335857ab` |
| Latest ROCm ZIP inventory | `98499fa4af3672b8b3d94bc087a4a2d166d739ad1dede4d10c701a26f54a1a62` |
| Stock native recheck | `7d18ae01dff305ee09b3dbba27bc96188235f666bba9fe251af9525b9818e03d` |
| Device-local native recheck | `8905fdfe3b4eb5aedb6f4e9b05190ec83621513ca4f03a3dee27bc6a16002810` |

### Windows loader portability

The nested compiled candidate reported a failed device check. An owned probe
of that same binary at a 248-code-unit executable path exited with Windows
`STATUS_NAME_TOO_LONG` before printing a device. The identical binary at
204 code units enumerated the RX 9070 XT. An explicit extended path passed
the direct Win32 launch at both tested working-directory depths. Rust 1.99.1
passes regular executable paths through its Windows path normalization, which
can remove the extended prefix on a locally canonical path within 260 code
units. [Rust process launch source](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/sys/process/windows.rs#L488) ·
[Rust path normalization source](https://github.com/rust-lang/rust/blob/58cf8f9c35b355199727627d07ae34a4e2846d67/library/std/src/sys/args/windows.rs#L351)

The launcher now handles that status by staging the same locked, verified
runtime files in a shorter private directory and retrying the device check
once. The first recovery reached the capture worker's deeper temporary
directory and declined to stage there. Recovery now chooses the shortest
verified app-data or temporary directory. The staged bundle is reverified,
retained through listener teardown and removed before returning the result.
A successful run records when it used this path. Cancellation and
existing-file refusal passed focused tests.

| Owned device probe | Controller SHA-256 |
| --- | --- |
| Nested regular path | `7b85a2e6610bd47edbcd2711ac70d50b54bad258ebfd6fea119c5459d5a87978` |
| Extended executable path | `4763c58a9aa2c47206b1c3b321b7be23dbe984662755bae5353f8f80586437a1` |
| Extended path with a deep working directory | `ce3f90fb406f2b883f5cecdf7be05f1a5484af198feb45f3154c4ce4e4f9affe` |

### Compiled long-path and allocator qualification

After the build and seed completed, the first UI launch was refused by the
20 GiB enclosing Job and 6 GiB reserve. The next admitted run resumed those
same prepared inputs and binary. The corrected app took the path recovery,
loaded the same package and GGUF pair with device-local allocation, and
reported 65,536 tokens and `xhigh`. Windows bound a 100% compute sample to
the staged server's exact launch identity. A later sample recorded 8.38 GiB
dedicated and 6.20 GiB shared for that server. A separate Ollama-owned model
started using the same adapter during the replay.

The independent grade verified four supported entries, the exact résumé
digest and final review. The unsupported referrer stayed blank. The app
reopened the workspace, closed the listener and model, removed the staged
bundle, and recorded zero external browser requests and page errors.
Minimum sampled free RAM was 11.61 GiB against the 6 GiB reserve.
The run used 27 native completions and 8,054 generated tokens. It averaged
5.93 decode tok/s, and the UI stage took 1,607.286 seconds. The scoped
capture's stock replay generated 5,840 tokens and took 1,424.308 seconds.
The candidate replay qualifies the recovered launch and final outcome.
Its variable output lengths and concurrent adapter workload make the
fixed-length server comparison the throughput reference.

Evidence is retained under
`target/vulkan-qualification-tpfjvvgk/source/target/preparation-ui-je9z2vas/`.

| Compiled long-path result | SHA-256 |
| --- | --- |
| Compiled application | `331100df47047a04745de4c55013df46e4c9e88fcd33472f6f35c9d7faf65225` |
| Resumed qualification and independent grade | `3c2d5dc7fd82b0d2b37a916a8271a2ab85e04ae313e519c4455c3348d98f2cd3` |
| Terminal result | `d6b6d01224f0046dfe8c04c50097d84ab3fe4af136565d13be5686697b97336a` |
| Workspace reopen and app closure | `b3a07d7b3dd4836a665c6493ed07e78ed3347ac4ded044402783c266f91f8163` |
| Staged server compute sample | `f00ebf93064beea5ab31f6b9b333c7426cc22557cd538559d370f5f92c3b352e` |
| Staged server memory and compute recheck | `3965b192a9b948b36dfbecc39b5eb0ae730a2ebee58a1a781362bf95f1348846` |
| Second process GPU observation | `77d5e50528380fd34063d97ee0fe360c1546bd97f646ab7e1bf533020e42e924` |

## Compiled ROCm qualification

The Windows test harness verifies and holds all 448 files in the assembled
ROCm bundle against the reviewed 1,659,301,439-byte inventory. It requires
the `gfx1201` architecture in llama.cpp's native diagnostic for the same
adapter index and name returned by device enumeration. The owned probe
identified `ROCm0`, AMD Radeon RX 9070 XT, with 16,304 MiB total and
16,152 MiB free reported by the backend. The probe process tree and its
private profile were released. The ordinary app still uses the pinned
Vulkan package. The runtime receipt now identifies the selected backend.
[Owned qualification commands](../agent-tools.md#rocm-qualification-package)

The host reported Windows display driver `32.0.32029.2010`, corresponding
to AMD Software 26.11.2. During the fictional grounded-answer run, four
one-second Windows samples attributed 95.93–97.29% compute-engine use to
the verified ROCm server PID. The same samples attributed 8.27 GiB of
dedicated and 6.68 GiB of shared GPU memory to it. The probe's free-memory
estimate and Windows process counters describe different observations.
Windows documents cases where process memory counters overstate actual use.
[AMD display driver release notes](https://www.amd.com/en/resources/support-articles/release-notes/RN-RAD-WIN-26-11-2.html) ·
[Windows process counter caveat](https://learn.microsoft.com/en-us/troubleshoot/windows-client/performance/gpu-process-memory-counters-report-wrong-value)

The factual-answer test passed all three fictional cases. It used the reviewed
Qwen weights and projector, 65,536 effective context tokens, Q8 K/V and `xhigh`.
The native response counters recorded 3,207 tokens in 322.77 seconds of
decode across seven verified completions, or 9.94 tok/s. The whole test took
406.89 seconds. Peak enclosing Job commit was 14.90 GiB and the lowest sampled
available host RAM was 18.00 GiB. The controller verified release of the native
process and listener and removed its scratch directory.

An earlier stock Vulkan run of this test also passed all three cases. Its seven
completions covered 4,617 tokens at 7.86 tok/s and the whole test took 646.15
seconds. The model, context and runtime revision matched. Answer assembly and
inference code had changed between runs. Use the fixed-length four-run test for
a comparison with matching inputs and launch settings.

An earlier attempt missed the existing 20 GiB test-job and 6 GiB host RAM
admission thresholds and started no model. The test controller now removes
its unused scratch directory on a prelaunch refusal. It still retains scratch
if a launched process tree's teardown is unconfirmed.

| Evidence | SHA-256 |
| --- | --- |
| Compiled ROCm device test and shutdown receipt | `17af2fc35f9e1553691f68efa75dd20b04b95d1d2003f26c89c6eda9b5d21243` |
| Grounded-answer server process and GPU counters | `a5d658b54cc92f629f7f2b7ef2a73b0d41d467c8547042fb07a52cb08e00f647` |
| ROCm grounded-answer controller | `e17f5d6f6928142e779b1d6d07fcc07d08c2cbcb23e95ebe630e7b493e1b7fbd` |
| ROCm grounded answers and native timings | `23b2d1c69ade7055fd5fbc9cea7e20b89caafb5c831904be74bfd91f2960b295` |
| Earlier Vulkan grounded answers and native timings | `2e2ffec0252f039074c1dc29abbf4dca8ce7272834defcc5e18666de4b2c8d87` |
| Pinned Vulkan device and heap diagnostics | `a97fb23ea748ecb87f103b80c76410b6a98dab60795557ad96988abf1c0b1a71` |

The pinned Vulkan server identified the same Radeon adapter and logged
`rebar: 1`. Upstream derives this value from the Vulkan memory heap's flags.
Its November 6 change prefers device-local allocations when that heap appears
to lack ReBAR. The local diagnostic describes the driver's reported heap
support. The observed Windows memory placement and throughput still need
investigation. The short benchmark in the upstream report used a different
display driver with a reported 256 MiB host-visible device-local heap.
[Upstream allocation change](https://github.com/ggml-org/llama.cpp/pull/31658) ·
[Reported RX 9070 XT comparison](https://github.com/ggml-org/llama.cpp/issues/27097)

### Same-source factual-answer comparison

Both runs used the same compiled test executable, Qwen files, three fictional
cases and highest advertised effort. Both used `b12631`, a 65,536-token context
and Q8 K/V. The 19 GiB enclosing Job was chosen from measured peaks. The
controller required 25 GiB of available physical RAM at admission and monitored
the same 6 GiB reserve throughout. The launch receipt now covers the allocator
environment. Vulkan used the short-path staging recovery and retained the
selected allocator with the same runtime inventory.

| Runtime profile | Cases passed | Verified completions | Generated tokens | Native decode | Test duration | Peak Job commit | Lowest sampled free RAM |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Device-local Vulkan | 3/3 | 7 | 4,896 | 10.53 tok/s | 521.47 s | 17.41 GiB | 13.37 GiB |
| ROCm 10.0 | 3/3 | 7 | 5,979 | 9.91 tok/s | 658.98 s | 14.96 GiB | 18.14 GiB |

Each run verified process and listener release and removed its scratch profile.
Test duration includes runtime setup and the different generated lengths. Use
the earlier fixed-length tests to evaluate decode with matched token counts.

Dedicated adapter usage was about 5.12 GiB in the observations before the
runs. Four one-second samples on the active Vulkan PID showed 97.24–98.46%
compute use and 8.54 GiB dedicated plus 6.02 GiB shared memory attributed to
the process. The ROCm samples showed 96.51–97.86% compute use and 8.32 GiB
dedicated plus 6.68 GiB shared. Adapter-wide dedicated use during those
sample windows was 13.63 GiB on Vulkan and 13.44 GiB on ROCm. Investigation
still needs a controlled comparison at a materially different adapter load.

| Paired evidence | SHA-256 |
| --- | --- |
| Matched source, inputs, binary identity and outcomes | `a64bfb36f986e363dad0ecbb32a1c2759c9c5ab858fe500c9fbcabe0d7f8ed0e` |
| Device-local Vulkan process and GPU counters | `16daa709463ef866d5c9ce9e17b8a69a70fb87d7f605cf09b017880670b40a42` |
| ROCm process and GPU counters | `225e7913b9e3bc43998a0952840d77e8e7c7ac0cf03cad4a8549fc9d3859e769` |

## Next comparisons and adoption criteria

On the compiled conditional-locality holdout, the current Vulkan profile
averaged 36.34 tok/s across 17 native completions. The 411.244-second UI
stage verified three supported entries and the expected manual stop. This
is actual workflow evidence for the current host state.
[Held-out conditional locality](CONDITIONAL_LOCALITY_HOLDOUT_2026-11-26.md)

On two short same-model requests after an unexpected Windows boot, the
reviewed ROCm runtime with embedded MTP and n-gram drafting measured
29.78 tok/s for text and 37.33 for a form image. The private Windows fork
with recurrent-state replay reached 57.45 and 71.53 at 64K Q8/Q8 with KV
streaming disabled. The fork needs isolated stability and matched-load
quality checks before using it in an installed workflow.
[Speculative decoding and the Windows fork](LLAMA_CPP_ADAPTIVE_KV_2026-11-26.md)

On the stock allocator, the conditional-residence application verified
the same four entries and final review after the scoped résumé capture
change. Its visual verification stage dropped from 618.396 to 246.309
seconds in the matched pair. Native decode ran at 4.88 and 4.85 tok/s,
respectively. The workflow timing gain came with fewer generated tokens.
[Matched conditional replay](SCROLLED_TEXT_READBACK_2026-11-25.md#wide-file-detail-follow-up)

The earlier device-local candidate's replay admission stop remains
recorded under `target/vulkan-qualification-tpfjvvgk/` with SHA-256
`76922e92e72230a872b74afec4f24de57b91a799baa0d3b38de47ad977769eed`.
A read-only checkpoint after it found zero matching repository processes
and 20.64 GiB available. The later completed case has its own receipt.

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
   The completed four-run set binds artifact names, native context, identical
   requests and teardown. Use its 25 GiB physical RAM admission threshold
   and 6 GiB reserve for a follow-up at a materially different natural GPU
   memory load. A lower-load comparison can use the observed 2,249 MiB
   difference between the device capacity and the native fit estimate as
   a reference. Keep the whole conditional replay and short diagnostic sets
   separate.
2. Qualify any faster candidate on the exact artifact bytes, native
   renderer, JSON/vision parsing and actual highest reasoning effort.
   Keep the conditional replay as a passed Vulkan candidate regression,
   and use the paired factual-answer run as the text baseline for both
   candidates. Run the corresponding document and saved-form evaluations
   before promotion. Finish verifying transitive ROCm dependencies and notices
   before exposing runtime selection. Qualify supported Windows installation,
   other supported adapters, memory pressure and sustained ownership.
   Track complete workflow rates and resource stops before promotion.
3. Read prompt throughput separately when changing batching or scheduling.
   The effect of prefill improvements is bounded by the measured prefill
   share. Use exact native-bound evidence if reducing redundant form
   requests. Avoid conflating fewer calls with higher decode tokens/s.
4. Profile resident decode before changing GPU kernels. The published Q3_K_S
   dequantization result used a different model and GPU layout. The sparse KV
   allocation proposal is experimental and its published tests used Linux and
   smaller models. Any candidate needs to preserve the 64K allocation contract,
   Q8 cache precision and exact weights and pass the same deep-context,
   structured-answer and visual evaluation.
   [Q3 kernel report](https://github.com/ggml-org/llama.cpp/discussions/22663) ·
   [Sparse KV proposal](https://github.com/ggml-org/llama.cpp/discussions/32285)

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
