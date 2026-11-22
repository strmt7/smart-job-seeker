# Native llama.cpp at 64K on Windows

22 November 2026 · Radeon RX 9070 XT, 16 GiB VRAM

The pinned Windows Vulkan server and the compiled Rust inference adapter both passed with the same Qwen3.8 27B weights used in the earlier comparison. Every successful start reported 65,536 tokens in its single native slot. The server exposed `low`, `medium` and `xhigh` in that order. The client verified that the template rendered `xhigh` differently from `medium` and required a separate reasoning field on successful generations. The runtime rejected `max`. [Pinned server documentation](https://github.com/ggml-org/llama.cpp/blob/b12631/tools/server/README.md) · [Earlier observations](LLAMA_CPP_RUNTIME_REVIEW_2026-11-22.md)

## Qualified profile

| Component | Tested setting |
| --- | --- |
| Server | Official Vulkan x64 build `b12631-e300919cc`. Executable and DLLs verified against the pinned archive. |
| Weights | `UD-Q3_K_XL`, 13,146,393,504 bytes |
| Vision | BF16 projector, 931,146,432 bytes, placed on CPU |
| Native context | 65,536, `q8_0` for both KV tensors, flash attention on, context shifting disabled |
| Placement | Vulkan automatic fit, 768 MiB target GPU margin. Single slot and zero RAM prompt cache. |
| Execution | Two CPU threads, batch and microbatch 128, explicit `xhigh` with native reasoning enabled |
| Listener | Literal IPv4 loopback, ephemeral key file, UI and UI tool proxy disabled. Only the owned process could serve the selected port. |
| Windows containment | Kill-on-close Job, aggregate 20 GiB commit ceiling and 6 GiB host RAM reserve for qualification |

The earlier 64K allocation failures remain in the comparison. The passing profile combines CPU projector placement with the app's existing maximum Job ceiling. The tests establish the combination on this host. They leave the contribution of each change open. The ceiling is a safety bound and memory admission uses live host headroom. [Prior allocation failures](LLAMA_CPP_RUNTIME_REVIEW_2026-11-22.md#native-windows-observations) · [App process owner](../../apps/web_app/src/owned_runtime.rs)

## Cold starts and outcomes

| Run | Time to readiness, including artifact verification | Lowest sampled free physical RAM | Peak server Job commit | Result |
| --- | ---: | ---: | ---: | --- |
| Authenticated server and image | 21.91 s | 15.73 GiB | 16.56 GiB | Exact fictional heading, constrained JSON, separate reasoning and natural stop |
| Extended harness, first attempt | 16.62 s | 14.99 GiB | 16.53 GiB | Image, tool proposal and overflow checks passed. A Python name collision stopped the disconnect test. Controller exit 1. |
| Extended harness, repeat | 15.79 s | 16.72 GiB | 16.88 GiB | Image, tool proposal, overflow, stream cancellation and long input passed |
| Compiled Rust client | 17.11 s | 16.24 GiB | 16.63 GiB | Capability probe, image, tool proposal and client cancellation passed. Non-streaming disconnect also passed. |

- Native rendering and tokenization counted 44,117 input tokens for a scored long request. The completion reported the same prompt usage, recovered all three separated values, and stopped normally after 175 completion tokens, including reasoning.
- The 95,051-token input returned HTTP 400 with `exceed_context_size_error`. The run observed refusal without generation or input truncation.
- The server parsed the expected fictional tool proposal and arguments. The harness executed no tools. The Rust adapter accepts proposals only for tools the caller offered, and callers must authorize and validate execution independently.
- The active generation slot became idle 143 ms after a streaming client disconnected and 1.06 s after a non-streaming client disconnected. Each figure covers one observed disconnect.
- The server Job drained and the native process handle signaled on each run, including the harness failure. The listener table had no owners for any run port after teardown. The shared runtime had zero resident models before and after each run.

The Rust adapter is bound to a caller-owned listener and requires independent owner and task checks. It verifies the native model alias, context, rendered effort and stop status, enforces token accounting, and exposes text, structured PNG readback and typed tool proposals through the local boundary. The compiled qualification used a fixture belonging to the audited Job. The current app still needs native package provisioning, its own launcher, and migration of the existing web and document inference paths. Full task quality and 4-bit placement remain to be measured. [Implementation plan](../architecture/IMPLEMENTATION_2026-11-21.md#required-local-inference-runtime)

## Verification and receipts

Windows workspace verification passed 1,533 tests with 658 ignored. The explicitly selected native adapter test passed separately. Warnings-denied Clippy and the Windows app build passed. The test executable was checked against the build receipt before launch. These runs used the library changes on top of `0ebcbc4a`.

The closing host snapshot measured 34.33 GiB available. The one matching PowerShell auditor had exited. There were zero matching scheduled tasks, startup entries, browser recovery receipts and new firewall prompt events. The service query timed out. The read-only registry fallback found zero matches in 889 readable service image paths and 241 DLL values, with four service keys inaccessible. The runs used only fictional inputs and made no application submissions.

| Evidence | SHA-256 |
| --- | --- |
| Native server documentation capture | `a602accc462fce474d8857bb3fd65d63ef05c87ed6f7a32e5c40bde5bf661512` |
| Official server archive | `f54121061f29cfcd59a3e3ca17870c41957f4a226146185ab6c5297258203fc4` |
| Server executable | `f3b28aba6339d8c966765131c6b47f5503ab8588e82f45b30d737b5837b2f73e` |
| Model weights | `7b20f0679da6f5c6ec7971e241630f44fe1e123e5c99bfea90c433268b355723` |
| BF16 projector | `83ee4f4f205fa514161778c41df1ea14144faa0f713510893b63c2395f5c2d53` |
| Frozen fictional PNG | `035e7edd1ab60883d80a7b02864c33aa858e92e9f8460b290abe713793c12cc5` |
| Authenticated server and image receipt | `fb7e943283a301aa0cccb6522fc62b9133bca86b1af7d51caefbbf16ffa31ea6` |
| Interrupted harness receipt | `90ebb7426390cd6bb8b0c5c2e82e9543c18a1db04e4171dec6aea9e4ff92ab5d` |
| Extended repeat receipt | `35866a2acfb6bc3a5366ace41980e4e97f86a79c0438c9c3ee2337f4d031bb7d` |
| Compiled client receipt | `4e7e6a9686d226bf1d01aebf9f8719b54ed6786fbb2edca557dce4f4f45a48ac` |
| Windows build receipt | `ba2c2bb5b636961907b5dc228a299a9c39627fcf1adc780014b2558171648134` |

Detailed receipts stay under ignored `target/llama-server-qualification-0ebcbc4a/`.
