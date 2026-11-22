# Job-fit assessment with the owned llama.cpp runtime

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The fit worker uses the selected native profile for qualification selection,
criterion extraction, evidence review and scoring. The deterministic rubric
uses the same reviewed facts, listing citations and preference inputs. The
assessment stores the native build, artifact digests, effective context and
reasoning effort. Its profile digest distinguishes runtime configurations in
the existing repeatability check. The API saves results only after the job
and candidate inputs have been checked again and the worker has released the
native session. [Fit worker](../../apps/web_app/src/fit_task.rs) · [Native runtime](../../apps/web_app/src/llama_cpp_runtime.rs)

## Live Windows workflow

The compiled app ran headlessly in a private installed layout using the
managed Qwen3.8 27B GGUF pair from the installation qualification. The test
cache used hard links to the validated files. The runtime opened them read-only.
The workspace contained one
fictional Flight Telemetry Engineer listing and two reviewed facts. The
independent case expected support for required Rust experience and preferred
SQL query experience. It expected the mandatory commercial pilot licence to
stay unknown. The benchmark supplied the facts and listing through the
normal local endpoints and graded the saved assessment against those
expectations. [Model installation qualification](LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)

| Check | Observed result |
| --- | --- |
| Stop during model verification | Terminal stop in 0.146 s. The verifier and its temporary profile had exited. |
| First assessment | 79% with a 57–100% range in 346.386 s. Both supported criteria cited the exact reviewed fact. The mandatory licence stayed unknown. |
| Stop during assessment | Terminal stop in 2.626 s after observing the owned native server. The runtime, its listener and temporary profile were released before the result returned. |
| Repeat assessment | 79% with the same range in 325.458 s. The saved comparison reported the same three criteria, judgments, weights and evidence, with zero score change. |

The control plane served a separate storage-status request during both
cancellation checks and refused cancellation of a different task ID.
Each stopped task returned without an assessment. A cleanup failure stays
visible as a failed task in the regression test. The repeat compared against
the first stored assessment after the intervening cancellation.

The model profile reported llama.cpp `b12631`, Vulkan, 65,536 effective
context tokens and `xhigh` reasoning. Each supported criterion carried
verified authored evidence. The percentage uses 3 points for each required
criterion and 1 for each preferred criterion. Giving the 3 unknown points
zero, half or full weight yields 57%, 79% or 100% after rounding.

## Qualification and host cleanup

The Windows build and warnings-denied Clippy passed. The workspace passed
1,535 tests with 659 ignored. The focused fit suite passed 79 tests with 49
ignored. Two separate isolated fit and form preflight tests exercised the
retained legacy control path against fictional runtime endpoints.

Minimum sampled available RAM was 13.46 GiB and peak app Job commit was
16.67 GiB. The controller confirmed app and process-tree exit, listener
release and sampler exit. The closing audit found 34.54 GiB available RAM,
zero matching processes, tasks, startup entries, temporary profiles and
firewall events, and zero resident models in the shared runtime. The service
inventory was unavailable. The read-only registry fallback found zero matching
paths among 889 service image paths and 241 service DLL paths, with four
keys inaccessible. No applications or emails were sent.

These cases cover the reviewed default profile on a provisioned Windows
installation. When implicit dependency setup is required, the assessment
checks Stop at its next checkpoint after setup. Alternate native profiles
and matched comparisons across Ollama and llama.cpp remain open.
[Runtime migration and retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Source-bound build and test checks | `b748976ed6afd9c6311be87d06754b67a4d8d7bf92d76be04ace162d39862fd3` |
| Frozen case and independent expectations | `196258cd1648b572744784867c266d1a1dcd07991a7e4d0f152f2b7ce52b2f47` |
| First saved assessment | `89607554a9dc7a4900541b5eea9ccbf27d54d65ed500dfb1ac31dcf10b100edc` |
| Repeated saved assessment | `9b7dcc671d61673298300baaa37d9be54ac23732ca2798ed1ef94ee0429cbb57` |
| Live result and lifecycle checks | `5826b81dd3d288965628939ddedf4eecb2f3b3927ee4c29fc2ba0339d3c40feb` |
| Live containment receipt | `c3a04411e398c6d964c3a376f29532c04b387905b3fed6bcb7e142c4615c5f16` |
| Isolated legacy control receipt | `14533b3a2de7186e1d49caeefca1e85289189fee7e6880b7256fa0e49dc146f9` |
| Closing host audit | `58b192de8eb81fc7814158ac37929129fd203c30936d7dd860e7c5404577f415` |
| Service and firewall observations | `cda2cec60b9e5a1dd9261904eeaaff059c39023afe3f1d85d32888880aa19498` |

Private receipts remain in ignored `target/native-fit-94f3a63e/`.
