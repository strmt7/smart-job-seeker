# Native model checks in Settings

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The default startup request and **Check native model** use the owned llama.cpp
launcher. The check verifies the selected files, actual context, a structured
text answer and the exact value shown in a fictional form image. The response
requires verified runtime shutdown. Both the reviewed-model check and
**Check and select** can be stopped.

The status endpoint reads the current selection and its last successful check
without launching a model. The encrypted workspace keeps the dated check
with the selection revision, model digests, effective context and reasoning
setting. Selecting a custom GGUF pair commits the choice and its verification
together. A settings change invalidates the previously displayed check for
the new selection. A failed or stopped check cannot write a successful result.

Ollama inventory and runtime commands remain accessible through **Ollama
comparison**. The legacy resident report is now `/api/model-comparison/status`.
Starting the comparison service requires `engine: "ollama"`. The default
missing-tools setup provisions the core native tools. [Runtime setup](../RUNTIME_SETUP.md)

## Compiled Windows observations

The headless app used the reviewed Vulkan b12631 runtime, the pinned Qwen 3.8
27B weights and BF16 projector, and an encrypted fictional workspace. The
packaged test directory held the native runtime and Python. The shared
comparison runtime had zero loaded models before and after the check.

| Case | Observed result |
| --- | --- |
| Missing files | The default startup request refused an absent GGUF pair, suggested native model installation and created no native server. |
| Stop | The matching request stopped an observed owned server. The Stop response took 1.200 ms and terminal cleanup was observed after 0.150 s. The wrong task ID was refused. The check history remained empty. |
| Reviewed Qwen | The default check used 65,536 effective tokens, `xhigh` and Vulkan0. Both native completions passed and the result was saved after shutdown. The run took 50.274 s. The status request while the server was live took 15.677 ms. |
| Custom selection | The same verified files were explicitly selected at 32,768 tokens. Text and vision passed and the checked choice committed with its settings revision. |
| Reopening | Each successful check reopened with the same receipt and no running model. Restoring reviewed Qwen hid the custom check for the new revision. |
| Existing workspace | A copied encrypted workspace retained its previous native revision and comparison choice. Its new check history was empty. The source workspace and key were checked byte for byte after the run. |

All three native app Jobs shut down gracefully. Peak app Job commit was
16.53 GiB and the minimum sampled host free RAM was 14.80 GiB. The contained
native run completed in 107.95 s. The final read-only host snapshot recorded
30.33 GiB free RAM, zero matching scheduled tasks or startup entries and zero
surviving task processes after identity rechecks. The service inventory was
unavailable. The registry fallback found zero matches in 889 readable image
paths and 241 DLL paths, with four keys inaccessible.

## Settings and regression checks

Headless Chrome 156.0.8078.80 exercised custom-file refusal, restoring reviewed
Qwen and the Stop workflow with a controlled running-task response. The
comparison controls remained behind their disclosure. Checks passed at widths
320, 390, 768 and 1,440 px and browser zoom of 80%, 125%, 200% and 400%. The
primary status and form screenshots were inspected. An initial primary status
measurement sampled before the layout settled. The repeat waited two rendered
frames and verified the action and status at narrow and desktop widths and at
400% zoom. No new matching Windows firewall prompt events were found, and the
test browser profiles were removed.

The Windows workspace suite passed 1,560 tests with 666 ignored, and all 172
UI test scripts passed. The final Windows build, warnings-denied Clippy and two
focused model-preference tests passed after a compile-time guard for non-Windows
builds. The Windows verification behavior stayed the same. The storage
regression verifies that a failed receipt write rolls back selection and that
a stale update cannot replace the current check.

This checkpoint qualifies Settings, including one pinned model at two context
sizes. The broader engine comparison and clean Windows installation remain
open. Zero applications were sent.

| Private receipt | SHA-256 |
| --- | --- |
| Windows build, Clippy and workspace tests | `74022755f42350136c99896f36159027c7e0b1b494804ae81c04fe2deb07b0c9` |
| Final Windows build, Clippy and focused tests | `dac55bd3c84ed00d9ba01b44e27929f10d11883527b34f6ad9dd7bc892e34040` |
| Owned native checks and restart | `c9fcf99f239dd73b8438b2b74fa479e29c23198ce0e2d74b19f457d9e121ab29` |
| Prior encrypted workspace | `a71eee48cfbf182b984878604f464044f53243853f92c21d79dc5985a385f2c1` |
| Settings actions and layout | `103355ca04491419168cdf08bb54a0ef242b1f01578378300ccbf0c35a7e2c04` |
| Primary status layout | `75f1fa29f5d32a79265d4335e160cf71bfcf058afb4253f0e835313298011941` |
