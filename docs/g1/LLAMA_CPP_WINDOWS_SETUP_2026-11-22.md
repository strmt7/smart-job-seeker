# Windows setup and ownership for llama.cpp at 64K

22 November 2026 · Radeon RX 9070 XT, 16 GiB VRAM

Windows packaging and in-app repair use the same pinned Vulkan server. The bundle installs `llama-server.exe`, its loadable backends, app-local Microsoft C++ DLLs and the MIT and LLVM OpenMP notices. The launcher checks the actual file hashes and holds read-only handles to the executable, DLLs, weights and projector while they are in use. [Windows runtime catalogue](../../apps/web_app/windows-runtime-artifacts.json) · [Official b12631 release](https://github.com/ggml-org/llama.cpp/releases/tag/b12631)

## Installed app path

1. **Settings > Check llama.cpp at 64K** checks the reviewed Qwen3.8 27B weights and BF16 projector in the configured local model store. The weights are imported read-only. The same streaming SHA-256 verification runs on both files before native admission.
2. The app verifies its private or bundled server and provisions the pinned package if needed. The native device probe selects the Vulkan adapter with the most reported free memory. The tested profile uses the CPU projector, Q8 KV cache, one slot, no context shifting and highest advertised reasoning effort.
3. The app retains the model lease and a kill-on-close Windows Job. It checks the process creation identity and native loopback listener, authenticates the client with an ephemeral key and requires native 65,536-token context and a successful structured reasoning probe before reporting success.
4. The check finishes after process-tree exit, port release and private key cleanup are observed. Admission uses a 20 GiB Job ceiling plus a 6 GiB system RAM reserve. A host with less than 26 GiB available at startup receives an explicit refusal for this profile. [Previous server qualification](LLAMA_CPP_SERVER_64K_2026-11-22.md)

## Observations

| Check | Result |
| --- | --- |
| Package and per-user install | 37 pinned files matched at the destination. The installer refused a fixture with an unexpected file before copying. The development package contained the native engine and excluded the legacy engine, browser and converter. |
| Private repair | One selected native integration test downloaded, validated and activated the package in an isolated app directory. The version probe reported build 12631, commit `e300919cc`. The complete repair inventory contained 50 files, including the root C++ DLLs and license. |
| Native Settings request | The installed app refused a request missing its workspace token. The authenticated request reported `Vulkan0`, 65,536 tokens and verified shutdown. The complete check took 62.55 seconds and included hash verification, launch, inference and cleanup. Minimum sampled free RAM was 15.88 GiB. Peak commit for the app and its contained processes was 16.46 GiB. |
| Interface | 172 UI suites passed. The rendered settings actions were reachable at widths 320, 390, 768 and 1440 px and at browser zoom of 80%, 125%, 200% and 400%. The final 400% capture confirmed the shared action spacing. This last build changed only the rendered settings assets. |
| Windows source verification | 1,534 workspace tests passed with 659 ignored. The Windows app build and warnings-denied Clippy passed. The Python model worker passed 17 tests, including same-size model corruption refusal. Packaging and private setup tests passed. |

The first app harness stopped at an incorrect HTTP status assertion. The next run received a successful native 64K result after 282.67 seconds, then failed a harness assertion that used POST for a GET endpoint. Both app trees were reaped. The unoptimized Rust model-file read dominated the second run, so the final code uses the existing bounded streaming verifier while retaining file locks. The durations are single observations with different cache states. The headless shell lacked the native extension command for changing browser zoom. A privately contained full Chrome 156 build supplied that command for the layout checks.

The package build also exposed a missing license text in the published `selectors` crate. The package now includes the publisher-declared MPL 2.0 text and links to the exact source archive and upstream revision. [Mozilla license](https://www.mozilla.org/MPL/2.0/) · [Pinned selectors source](https://github.com/servo/stylo/tree/34d25f741765a0bdb894f8271852e633299352d8/selectors)

The closing host observation reported 33.17 GiB available with zero resident models in the shared service and zero matching firewall events, startup entries, scheduled tasks or browser recovery receipts. Both matching PowerShell auditors exited. The service inventory timed out. A read-only fallback inspected 889 service image paths and 241 DLL values and found zero matches, with four service keys inaccessible. Browser profile folders remain in ignored evidence storage after the automatic review blocked recursive cleanup. Native process and listener exit were independently verified.

Direct GGUF downloads, model selection for arbitrary compatible artifacts and migration of search, drafting and application workflows remain in progress. The runtime check used fictional input and involved no applications or emails. [Runtime migration plan](../architecture/IMPLEMENTATION_2026-11-21.md#required-local-inference-runtime)

## Evidence digests

| Receipt | SHA-256 |
| --- | --- |
| Source-bound Windows tests and build | `46aad631599678a5d85f0e6b4e1ea331573fb23116f5096762624610b43e14c3` |
| Package and install checks | `36e318f0f8f685ee6ce5cb4a8e1793970696e01f2d7aac7284c32eafcffc23a3` |
| Private repair qualification | `fd5af3bb29a5c7cdef790a8d7132b71c2c29ecd271778ecf4e066285874f564a` |
| Earlier native app receipt | `a67887c9a3e289c0242617ad5c1b6b936d7402c19cbf04ad8e90095f02bc8735` |
| Final native app receipt | `195176468b74e399875222230946dd914048e8c36d03584463b3d444534441e0` |
| Scoped interface build | `5d63640ad56b66a647c15f6f946a7c1621987968356eee187a11c78f54db4b89` |
| Rendered settings checks | `4b3239d53660b98f25fc5e05149927ff5a98bc43fb6f4444bdcc7754f5145894` |
| Settings capture at 400% zoom | `b8b1a7d97b84948aea8ef81ca4b3c135fefbcdb31724c4aa82c314365221561a` |

Detailed receipts stay under ignored `target/llama-app-runtime-3364676a/` and the isolated repair evidence folder.
