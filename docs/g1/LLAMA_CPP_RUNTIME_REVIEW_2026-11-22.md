# Native llama.cpp on the 16 GiB Radeon host

22 November 2026

Native llama.cpp is now required for all supported local models, with 65,536 tokens as the default context target. The measurements below precede that decision. The measured Ollama profile provides a comparison during migration. Start native qualification with Vulkan and the exact existing model and projector. Run ROCm when the portable Windows bundle includes its loadable dependencies. Compare a higher-precision model after qualifying a reliable backend with the same weights. [Ollama comparison](QWEN_64K_CONTEXT_2026-11-21.md) · [llama.cpp build b12631](https://github.com/ggml-org/llama.cpp/releases/tag/b12631) · [AMD llama.cpp guidance](https://rocm.docs.amd.com/projects/ai-ecosystem/en/latest/inference/llamacpp.html)

The server follow-up qualified 64K with a CPU projector and the app's maximum Job ceiling. [Qualified Vulkan server and Rust client](LLAMA_CPP_SERVER_64K_2026-11-22.md)

## Model and memory

Qwen publishes native vision, a 262,144-token context and named reasoning controls with `xhigh` for its deepest advertised setting. The card describes model capability. The installed runtime must still prove its allocation and generation behavior at each admitted context. The scoped official inventory contained no Qwen4 weights. Qwen3.8 Flash-Next has 125B parameters plus its separately described embedding and MTP weights. Its 6B activated parameters do not give it the storage footprint of a 6B dense model. [Qwen3.8 27B card](https://huggingface.co/Qwen/Qwen3.8-27B) · [Qwen3.8 Flash-Next card](https://huggingface.co/Qwen/Qwen3.8-Flash-Next)

The existing weight and BF16 projector identities match the quantizer's published inventory at revision `4af51b3542f775b0a8e4b310bfb3f17e01c306c9`. The figures below use its exact file sizes in GiB. The last column adds the observed 2,176 MiB of Q8 KV cache at 65,536 tokens. It is a sizing estimate before recurrent state, compute buffers or other GPU users. [Quantized file inventory](https://huggingface.co/unsloth/Qwen3.8-27B-GGUF/tree/4af51b3542f775b0a8e4b310bfb3f17e01c306c9) · [Measured Q8 cache](QWEN_64K_CONTEXT_2026-11-21.md)

| Weight file | Weights | With BF16 projector | With projector and 64K Q8 cache |
| --- | ---: | ---: | ---: |
| UD-Q3_K_XL | 12.24 GiB | 13.11 GiB | 15.24 GiB |
| UD-Q4_K_M | 15.43 GiB | 16.29 GiB | 18.42 GiB |
| UD-Q4_K_XL | 16.45 GiB | 17.31 GiB | 19.44 GiB |

The reviewed 64K Ollama run reported 15,133,468,261 GPU bytes and 759,452,138 CPU bytes. A 256K Q8 allocation in the earlier test reported about 8.7 GiB on CPU and completed a short request. Paired long-input quality and host behavior are still separate requirements. Both 4-bit candidates need placement and memory measurement. The Rust model selection and Python cache worker currently cap installed model bytes at 16 GiB. Both 4-bit packages exceed that cap with the projector, before the runtime can estimate placement. [Physical context measurements](QWEN_256K_CONTEXT_2026-11-17.md) · [Model selection](../../apps/web_app/src/model_preferences.rs) · [Cache worker](../../apps/web_app/src/local_model_worker.py)

## Native Windows observations

The official Vulkan x64 prerelease package matched its published digest and reported build 12631, commit `e300919cc`. It detected the RX 9070 XT with 16,304 MiB total and 15,419 MiB free at the device probe. The pilots reused the exact reviewed `UD-Q3_K_XL` file and BF16 projector, independently hashed in the existing private cache. They used the same fictional image and held the weights, Q8 cache settings, explicit `xhigh` request, sampling and prompt constant. The third run moved the projector to CPU and enabled detailed native logging. The measured time includes startup and the short vision request. [Pinned native package](https://github.com/ggml-org/llama.cpp/releases/tag/b12631)

| Vulkan pilot | Result | Elapsed | Minimum sampled host RAM available |
| --- | --- | ---: | ---: |
| 65,536 requested, GPU projector | Vulkan allocation of 147,087,360 bytes failed before generation | 20.87 s | 14.87 GiB |
| 32,768 requested, GPU projector | Exact fictional heading returned as JSON. Separate thinking appeared. CLI reported 12.2 generation tokens/s | 25.14 s | 16.42 GiB |
| 65,536 with CPU projector | Native slot and Q8 cache confirmed. Prompt processing finished and generation returned a bad-allocation error | 30.16 s | 15.49 GiB |

The failed runs' peak Job commit counters were slightly above their respective reported ceilings. The native errors and counters establish the observed failures and leave their precise allocation causes open. The 32K observation covers one image and a short completion. Effective 32K allocation, the rendered `xhigh` binding, API schemas, tool-call parsing and long-input behavior require separate verification.

The matching ROCm x64 package returned zero devices in both inherited and cleaned process environments. Its `ggml-hip.dll` imports `hipblas.dll`, which was absent from the verified archive and System32. A package-local and System32 loader probe returned Windows error 126. AMD lists the RX 9070 XT as a supported Windows HIP device. Require a complete, pinned redistributable and a positive native device probe before attempting inference on that backend. [AMD Windows hardware support](https://rocm.docs.amd.com/projects/radeon-ryzen/en/latest/docs/shared/hipsdk/reference/system-requirements.html)

All pilot processes exited and the shared Ollama inventory remained empty. The closing host snapshot reported 32.42 GiB available, zero browser recovery receipts and zero matching new firewall events. The process match was an audit-time PowerShell instance and its exit was confirmed. Service inventory was unavailable. The registry fallback found zero matches in 889 readable service image paths and 241 service DLL values, with four keys inaccessible.

## Implementation and promotion

1. Package a private Windows runtime with verified executable and dependency digests. Probe the actual GPU, version and backend before reserving work. Use a single owned Windows Job, loopback-only inference, a disabled server UI and one model at a time. Measure start, cancel, owner loss, port release and RAM recovery. Qualify a complete pinned ROCm package as a separate profile. [Native server documentation](https://github.com/ggml-org/llama.cpp/blob/v1.0.0/tools/server/README.md)
2. Extend the existing inference interface with `/v1/chat/completions` for text and image requests. Use `/apply-template` and `/tokenize` to check rendered input against actual context usage. Bind the exact weight, projector and chat template. Verify `xhigh` in the rendering path and keep `reasoning_content` separate from answers and tool calls. Exercise native schemas and tool proposals, disable context shifting, and reject incomplete output or context overflow. Keep candidate data on the owned loopback connection. [Inference interface](../../crates/waypoint_inference/src/lib.rs) · [llama.cpp multimodal documentation](https://github.com/ggml-org/llama.cpp/blob/v1.0.0/docs/multimodal.md)
3. Compare the same Q3 artifacts on the current Ollama profile and native Vulkan. Verify 32K and 64K separately. Tune GPU placement and the projector placement at the same cache precision and keep native RAM and VRAM observations. Change one parameter per comparison. Preserve the existing evidence and 64K availability while evaluating alternatives.
4. Test UD-Q4_K_M with the same projector and task set, starting at 32K Q8 and measuring actual CPU offload. Separate artifact size and disk validation from runtime memory admission in both Rust and Python before integrating a larger file. Add the 64K Q4 case only after native measurements support it. Evaluate UD-Q4_K_XL if the extra footprint is justified by the prior comparison. Avoid lowering weight or KV precision just to satisfy an advertised window size.
5. Freeze and repeat representative and held-out saved-form and document journeys. Track complete journeys, incorrect entries, unsupported claims and correct manual review separately. Bind failures and denominator to the exact build and model. Measure cold and warm time, prompt and generation speed, and host headroom with each run. Promote a profile when repeated task quality and lifecycle results support it. A correct image caption alone qualifies the component smoke test. [Evaluation contract](../FORM_EVALUATION.md)

## Native receipts

| Observation | SHA-256 |
| --- | --- |
| Official Qwen model card | `04173302ece20842de5f75a663c2843831a83bc747d19de93627df373617b67f` |
| Quantizer artifact metadata | `cf98c963e2ffbfdf36d9ca9db3d6036dbde611c6db5e1f4ae99c8ab36e1713ec` |
| Native release inventory | `4b6b58e303cf21065d276b35373d52415bfbe0d1686326542c124b7add19eb32` |
| Vulkan device and version probe | `96b58badacafc465e19ea8387707ba593562ef356e26b2c3fec2ad9917a1a47a` |
| 64K GPU-projector pilot | `05397263d700386a2e488d88f71637bb2a5350033a34bed12567b34e38d2a2ea` |
| 32K vision pilot | `e00943fc0d15806b8ca2e3b1388ea80a85634aa9e8c838b739a51f849b837a5c` |
| 64K CPU-projector pilot | `9bf2f499a8a1ca80e714ee5c1af7ff892248b0fcc5069f6c57c46f4753322274` |
| ROCm device probe, clean environment | `fbc7faf63228b9ef82cd8056d11311a5c65cb7af8d76089d5c497aa054c218f9` |
| ROCm package dependency inventory | `e6d0c54a55fcdad387b8d562008ea9c3c7464281c79f2ce6e3cec295cc5c8dbc` |
| ROCm native loader result | `4fa24dd6a4561745746f6c7d2427a6a0317c467756c4027ae5829facc7636474` |
