# Native model settings cutover

24 November 2026 · Windows x64

Smart Jobseeker now exposes one model runtime in Settings and in the Windows
packager. The compiled app uses llama.cpp for model work. It no longer starts,
installs or queries the comparison service. Support for importing reviewed
GGUF files and reading legacy package inventories remains in place for existing
installations. The app reads existing choices using the same encrypted
workspace tables.
Historical comparison code is compiled only for development tests. The earlier
[runtime checkpoint](NATIVE_RUNTIME_CHECKPOINT_2026-11-24.md) records the scope
of the package installation and newer model workflow evidence.

## Compiled Settings qualification

`tools/qualify_model_preferences.py` opened a fresh encrypted workspace with
the packaged headless browser over a private pipe. It reused the reviewed Qwen
weights and vision projector from the native cache. The compiled Settings
screen offered Qwen download, verified local import, custom GGUF selection
and one model check. Four retired read routes returned the app's unknown
endpoint error. The status rendered at 1,360 and 320 pixels with no horizontal
overflow. The narrow view was also inspected from its capture.

The first controller attempt stopped before inference because Chromium's
command-line probe requires its automation flag. The corrected controller ran
the native Settings check with llama.cpp `b12631`, Vulkan, 65,536 effective
tokens and `xhigh` reasoning. Both the structured text and visual checks passed.
The runtime closed and the app exited with code zero. The workspace listener
closed. The supervised browser and app run took 126.425 seconds.

| Observed resource | Value |
| --- | ---: |
| Minimum sampled free host RAM | 8.89 GiB |
| Configured host RAM reserve | 6.00 GiB |
| Peak native Job commit | 16.51 GiB |
| Native Job commit limit | 20.00 GiB |
| Sampled dedicated runtime GPU memory | 6.00 GiB |
| Sampled shared runtime GPU memory | 8.04 GiB |

This run verifies startup, the Settings checks and shutdown under the observed
headroom. Assessing GPU residency and the complete workflow rate requires
additional evidence. The remaining product work includes the representative
fit, document and saved-form journeys and a fresh Windows install and upgrade.

Windows Clippy, 77 model-related Rust tests and all 170 UI suites passed.
The packager contract and eight runtime setup tests passed. The build used the
current development tree, which also contained the active preparation changes.

| Private artifact | SHA-256 |
| --- | --- |
| Compiled app | `ac5badc20c5d872e43290c8b7b08dfb5deacafc08f2771d806b6c738a4d7b3d6` |
| Native Settings result | `19c75560d25dd8638acc716c1e8ec7c2cb12d06947fcdad52a9a2289c39363d6` |
| Containment receipt | `527fe489a214f988c98cdb2d76c792f57b600ce15a2e3f3704d852ad7e45eb92` |
