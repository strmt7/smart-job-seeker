# Same-model decode and adaptive KV streaming on Radeon

26 November 2026 · Windows x64 · AMD Radeon RX 9070 XT

## Source access and applicability

Reddit's robots rules denied direct capture of the supplied discussion. The
public comment endpoint returned HTTP 403. The indexed discussion contains
collapsed replies, so its complete comment tree could not be verified.
The fork's branch page also denied the crawler. GitHub's source API returned
the pinned tree, documentation, Windows port and licenses. The full native
success and failure receipts are retained privately.
[Discussion](https://www.reddit.com/r/LocalLLM/comments/1x7wack/qwen_27b_iq4_xs_q8q4_kv_at_full_262k_context_on_a/)

| Source | Relevant evidence |
| --- | --- |
| [Adaptive KV streaming fork at `b540a4b`](https://github.com/achyudh/llama.cpp/blob/b540a4b9b150d06ce9560901dd980a59ec8b49e4/README.md) | The fork combines host-resident KV paging, RDNA 4 kernels and speculative decoding. The maintained benchmark revision reports 33.32 tok/s without drafts and 99.07 with drafts at 65,466 input tokens. At 258,019 input tokens the figures are 10.47 and 46.57. The comparison used Linux, PCIe 5.0, a condensed IQ4 model, Q8/Q4 cache and low effort on a repeated coding edit. |
| [Native Windows port at `f99d03a`](https://github.com/lnieuwenhuis/rdna4-27b-inference/blob/f99d03ad21e0be2cd508eb2a9184d13bcd8552a8/README.md) | The Windows author reports 66–70 tok/s for chat and 69–73 at 64K on their own transformed model and draft head. Their patched fork replaces Linux SDMA scheduling on Windows, chunks residency allocations and uses one slot. They report a hard reset with two streaming slots and a shared-memory spill with a larger separate decode pool. Both repositories declare MIT and publish source, with no release asset on either project at capture time. |
| [HIP prefill issue](https://github.com/ggml-org/llama.cpp/issues/31495) · [ROCm long-run issue](https://github.com/ROCm/TheRock/issues/9861) | One earlier HIP build regressed long cold prefill with drafts. The first Linux hang reporter attributed their exact-fork incident to local kernel parameters and closed it after a ten-hour replay. A second report traces a related Linux eviction under different conditions. Exercise long cold prefill, post-image requests, bounded host allocations and teardown on the actual Windows candidate. |

## Measurements with the current model

The current 13,146,393,504-byte Qwen 3.8 27B `UD-Q3_K_XL` file declares
`qwen35.nextn_predict_layers = 1` and contains the matching tensor descriptors.
Its vocabulary has 248,320 entries. The current GGUF therefore supports an
embedded draft-head experiment without changing the target weights,
vocabulary or projector.
[Earlier factual and image checks](LLAMA_CPP_DRAFT_DECODING_2026-11-25.md)

The new trials used the reviewed `b12631` Windows ROCm candidate, the same
model and projector, 65,536 effective context tokens, Q8 key and value
caches, `xhigh`, one slot and sequential owned processes. Each short request
used a fixed seed and greedy target sampling, with 128 output tokens.
Text prefill had 74 tokens and the form-image request had 440, including
image context. The native timing and output hashes are retained.

| Windows ROCm profile | Text decode | Form-image decode |
| --- | ---: | ---: |
| No speculation, two observations | 9.26–9.54 tok/s | 9.42–9.47 tok/s |
| Existing MTP head, draft depth four, two observations | 14.21–14.32 tok/s | 18.84–19.14 tok/s |
| Existing MTP head plus n-gram drafting, one observation | 14.57 tok/s | 19.51 tok/s |

The matching device-local Vulkan comparison measured 8.41 tok/s for text
and 8.76 for the image without drafts. With the embedded head it measured
6.83 and 12.79. Both Vulkan inputs returned the same output digest before
and after MTP. Their request times were 15.72 and 16.21 seconds without
drafts, and 19.97 and 13.21 with drafts. The first Vulkan launch failed in
the Windows loader with `0xc0000106` at the deep test path. The retry used
a shorter package location after all 37 runtime files matched the pinned
inventory at both locations.

The first draft run accepted 81 of 180 proposed tokens for text and 93 of
133 for the image. Its text digest matched both controls. The image digest
differed slightly across profiles. The request finished at the diagnostic
token cap, so the difference needs a complete independent visual-grade check.
In the first pair the image wall time fell from 15.36–15.47 to 9.07 seconds.
The Windows process counters after the requests showed about 8.02 GiB
dedicated and 6.93 GiB shared without MTP, and 8.14 GiB dedicated and 8.28 GiB
shared with MTP. The first bounded controller exited in 132.783 seconds,
with 15.72 GiB peak Job commit and verified process, listener and scratch
cleanup. The probes establish a decode gain on these fixtures. The ROCm
candidate leads this mixed workload. Long-input latency and whole
application readiness remain open.

### Compiled app with embedded drafting

The owned qualification launcher can now select embedded drafting for the
reviewed 64K model. Its launch digest binds the mode and draft options.
Native acceptance comes from the same completed response as the verified
output timing. The document controller checks the preflight, drafting or
template editing, and PDF review receipts against the same runtime, model,
context and launch arguments.

In the compiled paired-image fixture, the pinned ROCm runtime completed
two sequential reads at 65,536 tokens of capacity and `xhigh`. The
independently checked pre-entry field matched. Native decode measured
1,892 tokens in 124.167 seconds, or 15.24 tok/s, and accepted 1,380 of
2,048 proposed draft tokens. The two model requests took 131.288 seconds
in total. The controller recorded 15.88 GiB peak Job commit and a
minimum of 16.00 GiB available physical RAM. The separate fork build was
using CPU concurrently, so treat the timing as a diagnostic measurement.
The fixture checks one field decision. A complete frozen form and document
workflow comparison remains open.

## Windows build and replay

The private build source contains 3,891 files verified against the pinned
Git tree. The exact Windows patch passed its applicability check and was
applied there. Both licenses were retained. The Windows recipe pins the AMD
ROCm 10.1.0 SDK, builds for `gfx1201` with Clang and Ninja and uses the
Windows SDK and MSVC import libraries. The build used a private ROCm 10.1.0
environment alongside the existing host toolchains. The first build compiled
the HIP library and stopped at a missing hashed asset in the prebuilt
llama.cpp web interface. The retry reused the compiled objects with both
llama.cpp web UI options disabled and produced the headless server and
benchmark. The private runtime verifies 431 files against its import and
data inventory.
[Pinned build recipe](https://github.com/lnieuwenhuis/rdna4-27b-inference/blob/f99d03ad21e0be2cd508eb2a9184d13bcd8552a8/build/build.ps1)

AMD's package indexes currently list the Windows x64 10.1.0 core,
development, libraries and `gfx1201` wheels and the matching source
metapackage. The wheel links carry no published hash fragments. The private
download bound the official URLs and exact byte counts, hashed the archives
and verified each wheel member against its `RECORD`. The isolated
environment built the AMD SDK with hash-locked dependencies and checked all
699 development links against regular files inside that environment.
[AMD package index](https://stable.repo.amd.com/rocm/whl-next/)

The exact fork admits streaming only with Q8 keys and Q4 values, and the
paged ROCm kernel enforces that pair. The fork trials use the unchanged
Q8/Q8 cache with KV streaming off. An alternate
Q8/Q8 streaming implementation has published NVIDIA measurements. A
qualified native Radeon implementation and long-image outcome evidence are
still needed for that path.
[Fork cache implementation](https://github.com/achyudh/llama.cpp/blob/b540a4b9b150d06ce9560901dd980a59ec8b49e4/src/llama-kv-cache.cpp) ·
[Alternate streaming measurements](https://github.com/RaymondHuang210129/llama.cpp-adaptive-kv-streaming/blob/4804b404425dfbc12157ab8293b0005eff5663b7/docs/development/adaptive-kv-performance.md)

The private server separately enumerated the RX 9070 XT as ROCm0 with
16,304 MiB total and 16,152 MiB free at enumeration. The server loaded the
same model and projector and reported a 65,536-token slot. Each lane used the
same two 128-output-token requests and verified owned listener and process
exit. The replay lane enabled both embedded drafting and n-gram drafting
with the Windows port's recurrent-state replay flag.

| Private fork profile | Text decode | Form-image decode | WDDM process memory after requests |
| --- | ---: | ---: | --- |
| No speculation | 10.77 tok/s | 9.89 tok/s | 8.35 GiB dedicated, 6.52 GiB shared |
| Embedded MTP | 12.72 tok/s | 15.85 tok/s | 8.73 GiB dedicated, 7.60 GiB shared |
| MTP, n-gram drafts and recurrent-state replay | 57.45 tok/s | 71.53 tok/s | 12.32 GiB dedicated, 3.47 GiB shared |

The fast replay produced the same capped message digests as the fork's MTP
control. Native timing reported 82 of 188 accepted drafts for text and 91 of
140 for the image. Request wall time was 2.60 and 3.38 seconds after a 30.98
second startup. The controller recorded 15.58 GiB peak Job commit, with
a 6 GiB host reserve enforced throughout. WDDM counters are process
attribution. Detailed native layer placement and a concurrent engine
sample were unavailable for the fork run.

The first replay attempt reached native startup and left no completion or
teardown receipt. Windows subsequently recorded an unexpected boot at
11:35 local time with Kernel-Power event 41 and EventLog event 6008. Event
41 recorded bugcheck code zero. The available records do not identify the
cause or establish a link to the runtime. The first scratch listener was
absent after boot and its expired key was removed. The successful replay
ran after boot with a different adapter LUID and more dedicated memory
attributed to the native process. Keep these runs separate when evaluating
individual optimization flags. Further fork loads belong on an isolated
Windows qualification runner until stability is established.

### Reviewed ROCm control after boot

A fresh `b12631` control used embedded MTP and the same n-gram settings,
model and projector bytes, 64K Q8/Q8 slot, `xhigh` and identical capped
requests. The reviewed build measured **29.78 tok/s for text and 37.33
tok/s for the form image**. The image message digest matched the fast fork
and the text digest matched the fork's no-draft lane. The output reached the
128-token cap in both cases.

Native loading reported 64 of 66 layers offloaded, 11,694.90 MiB in a
ROCm model buffer and 831.99 MiB in a ROCm host model buffer. Main and draft
KV buffers on ROCm were 2,176 and 136 MiB. On the same adapter LUID as the
fast fork, Windows attributed 12.31 GiB dedicated and 4.13 GiB shared to
the controller's model process after generation. The adapter had 3.22 GiB
dedicated use before this load. The run recorded 15.89 GiB peak Job commit
and verified process, listener and scratch teardown. An earlier control
attempt failed during the Python host snapshot, before starting inference.

These measurements establish short-request peaks at this host state.
The stronger stock control and the fork's changed memory attribution
make the earlier runs unsuitable for isolating the replay flag's
contribution. The fork still has a large observed decode lead over the
stock control. Retest under comparable adapter conditions and grade full
outputs before changing the installed profile.

The scoped closing audit found zero matching processes, services,
scheduled tasks or startup entries and 36.10 GiB of free physical RAM.
The enabled firewall log recorded 18 permission-prompt events in the
observed window, none matching the qualification executables or paths.

## Qualification order

1. Continue complete held-out form and document qualification on the
   reviewed runtime. Use the unchanged model, projector, vocabulary, Q8
   caches and `xhigh`. Compare embedded drafting to its no-draft control on
   independently verified final answers, rendered fields and final PDFs.
2. On an isolated Windows runner, match adapter load and alternate the
   reviewed backend and fork. Vary recurrent-state replay and n-gram drafting
   separately. Record native layers and allocations, process compute and
   memory, host headroom, prefill, decode, and repeated close and recovery
   under the same power and driver conditions.
3. Progressively fill the existing 64K window on matched inputs. Include
   long cold prefill, post-image requests, repeated turns and complete
   workflows. A runtime promotion requires independent text, form and PDF
   outcomes, reproducible gains under normal load, verified teardown and a
   clean Windows package and install.

## Private evidence

| Source or run | SHA-256 |
| --- | --- |
| Reddit robots denial | `99ee0b62e504abb94c69bfbb30313ea07282c44ae0d08d5f98ac291ba2456c32` |
| Fork tree API response | `b638961a2b3df632bac3c760d3262e51dfebf2cc85a647b3c8f57958b713bc86` |
| Exact fork README | `97f104233f21a724d2834843bd48c3811b3da3a09b892d9755dfa1c35935fcf4` |
| Exact Windows README | `f3bc2a5afe6052c0b6b0560054ff0a3a0d1d6eed5800420da546c77673442f1b` |
| Windows diff | `4fc428142fa0d8f96eee106aa66daaf9503f06f2edd9fb8cbcca2e828ad4f5b9` |
| Current model header summary | `318427e3bb7e900793adea4d9779af3fd395ad0c6b36f50fea384d3295a89d39` |
| First ROCm controller | `76603a790009026726713db7e0eae6451ce018b5e6dc94f92009fc4dfff94c07` |
| Second controller, ROCm rows passed and Vulkan path refused | `17479e35f4b58a3e28e3f92f0816d608119fb27e32a8ca27bc4bca0e016ec893` |
| Short-path Vulkan controller | `958656b692add1630ed9462227863de76fdc10f2b8314f1e7a22194338d20ce2` |
| Windows source staging | `0540a9dcb5eb27bb1630e7b386fb07f4089af39172d7e64e4490fe3ba727480a` |
| AMD package index capture summary | `c4dc6d2c2d54acc256dd446cfa6b162aa63ac5f59e1e886cd38a81975a23930a` |
| Verified AMD SDK archive lock | `bee609db54ebdd6df8e18dd6cdaeffa91dfa3f988d276e1034c3b04db98994e8` |
| SDK Python build dependencies | `de1fe725aa25220a56c983e0402cc69731d955aaddfdc4237ba21f6e1f3c19de` |
| Compiled paired-image controller | `5a89526c250b20298ef8cdda22ca6bb5a670a6e24413082b183308a4070b9077` |
| Native paired-image result | `49e5d9a531835f83b48a656e27337afd4bdc2ec7e7ec9cefe4a034174b07dc01` |
| Targeted native regression log | `9effe76a77036f29d0a82dcecfe877d85a16b187678eb7c97d348964f4034fab` |
| Workspace Clippy controller | `8b0053453e6311204712eacf1072119f9978b69c11aef45089f05094cb90b584` |
| Headless fork build | `39b2504ae6daf0eb9ee481a2c7a05a034f0dda59aa66bc534a1ffe22b85b2b52` |
| Headless fork build controller | `06aa6b87a46d64f5ccccf45a538c9b4b77f11a27559019aeecddcd7779ca0f52` |
| Private fork runtime and imports | `4693d7a231e38de8afe8cd0ac9c6e925a8d2512a8f5320cc2a12c5b5c37b1152` |
| ROCm device enumeration | `324342eed08485b707174b12cd3ec2345b53cbf70ae48e58d95387a0ebf32c8a` |
| No-draft and MTP fork controller | `4941b74226db5f36cd249fab0fd1b37d3764517bc8541e5c16b76475c9a7401a` |
| First replay interruption and Windows event records | `f0efdfd3e717de08543ed68c48061a4edd31e62044e4bf9b6810d1e973a681f6` |
| Successful replay controller | `a20888b6ca163d61f1a49efd87c15128f1f77068c60ef52a7a4ad58abe53b21d` |
| Successful replay native timing and output digests | `5e668a309ca6028d99fdbf0bf210a0deda765e4d84c2a962e1728ddc59632168` |
| Post-boot stock controller, snapshot failure | `a1f28fb7b3c011304e01cd5277c96cbd714abc6e7236b97d11f16e1a2ae2cc3d` |
| Post-boot stock controller, successful probe | `4a62a460108ccd69f515c62da415bc7b909769fb3c20a0923d793c151d291e87` |
| Post-boot stock native timing and output digests | `f357a067c7570acdcd272ef44656daac908b864bcd1a297e54eaf4fc555ddbc1` |
| Closing host snapshot | `e86d071ace4645c7023cbb403e9c15c956adb0f192bb78cbfd646f7f82e4c113` |
| Firewall event summary | `86da2788022b1797a25993649c717c49ff747af3d1bf3629e8b86ff4aa3ae05c` |

The source captures and launcher are under ignored
`target/reddit-1x7wack-research-4751147c/`. The build and replay reports
remain in the separate private `target/kvwin-*` and `target/kvprobe-*`
directories created by their corresponding controllers.
