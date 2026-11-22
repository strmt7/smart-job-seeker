# Native reasoning controls across model families

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The shared client reads the pinned server's template capabilities and verifies
the selected reasoning control through native prompt rendering. A template that
publishes named levels gets its highest verified level. A template without
named levels gets `enable_thinking` when toggling it changes the rendering.
If both toggle settings render identically, requests use the template default
and the probe reports whether the response contained separate reasoning.
[Pinned server contract](https://github.com/ggml-org/llama.cpp/blob/b12631/tools/server/README.md)
· [Pinned capability definition](https://github.com/ggml-org/llama.cpp/blob/b12631/common/jinja/caps.h)

The reviewed Qwen app profile still requires a verified named effort. The
client requires separate reasoning content for every generation that requests
an explicit effort or enables thinking. Alias, completion bound, token use,
stop state and response structure checks apply across all modes.

## Owned native checks

The same compiled Rust contract used the pinned Vulkan b12631 server with
each model's verified weight and projector files. It checked a schema-bound
answer, the exact heading from a fictional screenshot, an exact tool proposal
and cancellation. The tool check ended after validating the proposal.
Ollama stayed at zero loaded models.

| Model | Verified control | Native slot | Contract | Minimum free host RAM | Peak server Job commit |
| --- | --- | ---: | --- | ---: | ---: |
| Gemma 4 12B QAT | `enable_thinking` | 65,536 | Passed | 26.61 GiB | 8.26 GiB |
| Qwen 3.8 27B UD-Q3_K_XL | `xhigh` | 65,536 | Passed | 15.74 GiB | 16.52 GiB |

The raw Gemma pilot also returned the exact fictional heading and a separate
reasoning trace. Gemma reported an empty named-effort list and distinct on/off
renders. Qwen reported `low`, `medium` and `xhigh`, and recorded rejection of
`max`. The synthetic metadata regression separately verifies that an advertised
and distinct `max` is selected. The automatic mode has unit evidence for
unchanged toggle renders and completions with absent reasoning.

Both owned servers exited and their listening ports were released. The
controller also verified the selected test executable's digest and released
private runtime keys. Raw fictional outputs stay under ignored `target/`.

## Default Windows Settings check

The compiled app's authenticated Settings request passed at 65,536 tokens and
`xhigh` in 56.058 seconds. It reported one verified completion, the reviewed
artifact digests and successful native shutdown. Its Job and app listener
drained. The lowest sampled free RAM was 16.15 GiB. Peak app Job commit was
16.45 GiB. The Windows build, warnings-denied Clippy and workspace tests
passed with 1,549 Rust tests passed and 666 ignored.

The final host snapshot recorded 33.25 GiB of free RAM, zero resident models
in the shared engine, zero matching startup entries and zero matching tasks.
The two observed process matches had exited when rechecked. Two new firewall
records named `cs-windows-firewall-bouncer.exe`. The service query was
unavailable. A registry review found zero
matching paths among 889 readable service image paths and 241 service DLL
paths, with four inaccessible keys.

## Remaining selection work

Gemma's result covers the shared inference client. Add a separate encrypted
native model choice containing the two GGUF identities and verified context.
Admit it through the app's native launch, text and vision checks before making
it active. Preserve the saved Ollama choice for comparison and keep default
Qwen selection explicit. Clean Windows setup and matched held-out workflow
outcomes still govern retirement.
[Retirement gate](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Gemma native survey | `8165c3e0b13fd7351ea0cb53bfbd238188967b8364ccd7418db829a97f0d00c1` |
| Gemma compiled client | `e07b52f135ed8c85912e1c66e5c9f103ab6bdd1263dffa382339e2a8e05996b2` |
| Qwen compiled client | `59ceeabafd120b92fd108c468aa27d7ec8c292ff2b8039ba2b38739ac05d1326` |
| Compiled client source and executable binding | `77ef070e762faf411b8ae69b78308a0eaf64691cd8acd28f0a4fd07afe37ddb4` |
| Default Windows Settings check | `0862456b79bf30559c3d9abf4979a794fb025180700dd04a795969788381d0d3` |
| Windows build and checks | `97618d3fe12c0196be327580713776a9d500c15008b22a1f29a53a8b6f019e54` |
| Closing host snapshot | `146a8ce711727d4110ece7cc0ca2f919cd6077d710f7e1f9faddb7b490803163` |
| Firewall and service registry observations | `5606d09d44a24d3f69ecf18f4a7ac2eca42c86315ffd6ee82aa64fb3677c543e` |
| Pinned template capability source | `2bdbacbbab0f52cec505faeb28b070b3dae46c13ddfeaa732c3f599d396c12d1` |
| Pinned native thinking setup source | `a407a3ea51aeb8d0e4a257c8053be4b475de22c337e7e09c55354d89f0e3b9a96` |
