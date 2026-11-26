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

## Windows source staging

The private build source contains 3,891 files verified against the pinned
Git tree. The exact Windows patch passed its applicability check and was
applied there. Both licenses were retained. The Windows recipe pins the AMD
ROCm 10.1.0 SDK, builds for `gfx1201` with Clang and Ninja and uses the
Windows SDK and MSVC import libraries. The host's discovered Python 3.12
ROCm SDK reports 7.2.0.dev0. The next build needs the pinned private SDK and
verified import inventory. The patched binary and its device behavior
still require qualification.
[Pinned build recipe](https://github.com/lnieuwenhuis/rdna4-27b-inference/blob/f99d03ad21e0be2cd508eb2a9184d13bcd8552a8/build/build.ps1)

AMD's package indexes currently list the Windows x64 10.1.0 core,
development, libraries and `gfx1201` wheels and the matching source
metapackage. The wheel links carry no published hash fragments. Use the
exact package URLs and retain a verified archive and import inventory
before compiling the candidate. [AMD package index](https://stable.repo.amd.com/rocm/whl-next/)

## Qualification order

1. Continue with the unchanged model, full vocabulary, Q8 caches and maximum
   effort. Compare the existing backend profiles on complete factual and
   visual outcomes using the prior typed short-workload fixture and frozen
   document and form cases. Run enough alternating repetitions to distinguish
   a gain from load variation. Record cold prefill, first output, decode,
   accepted draft length, workflow duration and independent final state.
2. Build the staged Windows fork using a private hash-locked SDK and build
   tools. Verify runtime imports, license notices and paired build identity.
   Start with one slot and a bounded, fixed resident pool. Compare plain
   decode, then MTP, then n-gram drafting at the same model, prompt and
   cache settings. Record dedicated and shared memory with host RAM and
   native allocation evidence. Qualify elapsed time and cleanup before
   allowing a larger allocation.
3. Add longer prompts progressively after the 64K profile passes. Distinguish
   allocated context capacity from occupied context. Measure native grounding
   at different image token budgets in a separate comparison and hold the
   chosen input treatment fixed for speed trials. Require a representative
   form, text and PDF pass before any default or installer change.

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

The captures, source snapshots, benchmark controller and native lane reports
are in ignored `target/reddit-1x7wack-research-4751147c/`.
