# Draft decoding on the managed Windows model

The installed Qwen 3.8 27B model carries an embedded prediction layer. Its
GGUF header declares `qwen35.nextn_predict_layers = 1`. The inspected tensor
table contains four `nextn` tensor names. The file is
`Qwen3.8-27B-UD-Q3_K_XL.gguf` from the current managed catalogue, with
13,146,393,504 bytes. The read covered 10,996,621 bytes of metadata and tensor
descriptors. It skipped the weights and allocated no second model.

| Binding | Observation |
| --- | --- |
| GGUF architecture | `qwen35` |
| Declared block count | 65 |
| Tensors and metadata fields | 866 tensors and 50 metadata fields |
| Table SHA-256 | `93693a3a27deaefde32edc90037d5b68d647a90f8d5e09aaac8cc25c5bc63419` |
| Pinned runtime | `b12631`, commit `e300919cc704ddde3a8a8346a8714f57eeeee71b` |

The pinned native help exposes `--spec-type draft-mtp` and a default draft
length of three tokens. Its documentation describes using prediction heads
inside the target model. The pinned revision descends from the merge that
fixed MTP processing of multimodal embeddings. GitHub's compare endpoint
returned that merge as the common ancestor and zero commits behind it.
[Pinned decoding documentation](https://github.com/ggml-org/llama.cpp/blob/e300919cc704ddde3a8a8346a8714f57eeeee71b/docs/speculative.md) ·
[Multimodal MTP change](https://github.com/ggml-org/llama.cpp/pull/30257)

Two upstream reports motivate the mixed-workload test. One observed a
draft-context graph reallocation after an image on CUDA and HIP. The other
observed slower processing when a target compute buffer moved into shared
memory on an earlier Vulkan build with Q6 weights. Both observations are
specific to their reporters' setups.
[Post-image allocation report](https://github.com/ggml-org/llama.cpp/issues/31302) ·
[Vulkan residency report](https://github.com/ggml-org/llama.cpp/issues/30688)

## Qualification sequence

1. Compare the current no-draft profile with the embedded head at a draft
   length of three. Keep the same GGUF and projector, Vulkan device, 65,536
   effective context tokens, Q8 KV cache, maximum `xhigh` effort, completion
   budget and loading mode. Use one owned server at a time under the existing
   Job and 6 GiB physical RAM guards.
2. Exercise structured text, screenshot transcription, text after the image
   and independent focused image readback within one session. Grade the actual
   outputs against the frozen text and image criteria. Retain response and
   rejection counts, native decoder timing, available RAM, Job commit and
   dedicated and shared GPU residency.
3. Repeat the matched comparison in alternating order if the initial pair
   completes. Preserve setup and generation failures. Use comparable decode
   and prefill times separately, including any slowdown after the first image.
4. Consider a runtime profile change only after otherwise identical native
   workflow runs preserve field, abstention and final-review outcomes. Keep
   optional acceleration independent of clean-host and workflow release gates.

## Matched short-workload measurements

Four owned runs used the same binaries, weights, projector, fixture, seed and
`xhigh` renderer. Each answered two checked-history questions and transcribed
one screenshot in between. All 12 criteria passed and the system measured
65,536 effective context tokens in every run. All sessions closed and
released their listeners and scratch directories.

| Mode and order | Weighted decode | Three requests | Startup | Whole controller | Peak native Job | Minimum free host RAM |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Embedded head 1 | 13.46 tok/s | 69.877 s | 35.612 s | 106.921 s | 18.84 GiB | 19.51 GiB |
| No draft 1 | 8.05 tok/s | 93.000 s | 15.724 s | 110.041 s | 17.02 GiB | 20.69 GiB |
| No draft 2 | 7.80 tok/s | 95.713 s | 15.710 s | 112.612 s | 17.01 GiB | 20.05 GiB |
| Embedded head 2 | 13.53 tok/s | 70.223 s | 17.429 s | 89.044 s | 18.80 GiB | 19.97 GiB |

The weighted rate divides total decoded tokens by total native decode time.
Each embedded-head run accepted 433 of 588 proposed draft tokens. It used
about 1.8 GiB more peak Job commit. At the lowest host headroom sampled
while the server was alive, the no-draft runs used 7,164–7,182 MiB of
dedicated and 7,737 MiB of shared GPU memory. The embedded-head runs used
7,744 MiB dedicated and 8,310 MiB shared. Startup varied across the pair,
and the seeded runs generated different reasoning lengths while meeting the
same answer criteria. These short requests establish a repeatable decode
effect on this setup. The full application needs its own correctness,
latency and memory comparison before promotion.

| Private native run | Native result SHA-256 | Controller receipt SHA-256 |
| --- | --- | --- |
| `mtp-preflight-mtp-8306be25` | `e318afd3e38c3b76d57d16a839f400855780be6d74d6e2c8a7cd6c8120ac921d` | `f131fc2b105b0afd12aad9043c63d301279068d8673b9b2b4520ac7373c51155` |
| `mtp-preflight-none-d4b3fd16` | `6263c3f3cce7357ad6d8b86ec7c2c07d4e84db269af438f5c8aef6de3ff1a369` | `21305a726148a17c8383bea614829d748e795b2b5414b98de143efd85adf9b1f` |
| `mtp-preflight-none-fb7c9a01` | `e6fd89cadcd8bac72e4c9e5b82e6b17ef3b3fdba4d62c193bbd90fd20c24eca5` | `7d1549c635c4f7a87345872b1b6096fb085c5d891ae7498c5e819f5ee3bee2b2` |
| `mtp-preflight-mtp-ff143149` | `7b9f7b1651bf21a336fdb54e9a2e31b99968fcd73c259ac4e2c49bf61cc7e43c` | `52bb06d0eea3b99d2eae8bd7823ad9ff620e1550719736d3e02297bfc5a19da7` |

The native reports are in ignored `target/llama-server-qualification-0ebcbc4a/`.
The controller and source receipts are in `target/mtp-research-087362c1/`.

## Retained primary evidence

Native captures are under ignored `target/mtp-research-087362c1/`.

| Evidence | SHA-256 |
| --- | --- |
| Pinned runtime documentation | `e53c5ada1dc5500b7fff2c57a3bd162303f6893c0d3a8050b812a2d8803b1729` |
| Multimodal fix | `5f2146a7783873ad620d00e35f9341392caab5c76f44d88b3c14428ed00f5aa2` |
| Post-image observations | `7cd7534557e259db826a12e250abc49464f3816f274d399d550f8e3ddeef9c97` |
| Vulkan observations | `d3e24c797b13e3bb1c30511b6013fe97b4472dfbcea78fbd7567ba35df55bb1e` |
| Ancestry comparison API | `54e8266b6eb38e2592f41cf0545e097ca69dbac7a74e32ac9704f29d87a0d08e` |
| Pinned GGUF constants | `f31289cf677a5125cc37cd58d87228199d5f0a124f583deb95a93fcfd79e086b` |
| Pinned GGUF reader | `9501f9df1f81ba5697600e5ee668c82588945d558e0974e506011af64cd76e7c` |
