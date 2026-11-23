# Selecting a local GGUF model in Settings

23 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The app fingerprints the selected weights and vision projector and tests both
through its owned llama.cpp launcher. Activation requires the requested native
context, a schema-bound answer, a correct readback from a fictional form and
verified runtime shutdown. Collecting the result saves the selection for the
same settings revision in the encrypted workspace. Each workflow takes a
snapshot of the selection when it starts, and each native launch verifies the
files against the saved fingerprints.
[Settings instructions](../RUNTIME_SETUP.md#select-a-local-gguf-pair)

## Compiled Windows qualification

The app opened a copied encrypted workspace from the previous schema version.
It preserved the original saved Ollama model and storage path while migrating
the workspace. The native choice has its own sealed row and revision.

| Case | Observed outcome |
| --- | --- |
| File and request refusal | The endpoints required the workspace token. A mislabeled GGUF failed before starting the candidate server. |
| Cancellation | An unrelated task ID was refused. Stopping the observed, owned Gemma server completed in 0.257 seconds and preserved the settings revision. The storage control responded in 0.015 seconds while the native check was active. |
| Stale activation | A 32,768-token candidate reached the settings write after a newer revision selected reviewed Qwen. The older write was refused, and repeated result collection returned the same refusal. |
| Activation and restart | Gemma 4 12B QAT was saved at revision 2. After restart, both saved paths resolved to the expected files and both fingerprints matched. Active-model text and vision checks completed in 24.510 seconds at 65,536 tokens with thinking enabled. |
| Job fit | The normal job-fit task used the saved Gemma profile. All three expected criteria matched the frozen listing and qualification evidence. The unsupported licence remained unknown. The completed assessment retained the selected profile digest. |
| File change and default | A same-size change to the test projector was refused before server launch. Selecting reviewed Qwen restored the pinned default and passed the 65,536-token `xhigh` check in 44.543 seconds. The saved Ollama choice survived both changes. |

The first run saved the native selection and stopped at a harness comparison
of two spellings of its Windows path. The continuation used the same workspace
and checked file identity directly. Both stages' evidence is retained. The
test stages used fictional inputs and the isolated local workspace.

Across the resumed run, the lowest sampled free RAM was 15.02 GiB and peak app
Job commit was 16.45 GiB. Both app Jobs and listeners drained. The final host
snapshot recorded 33.17 GiB available, zero matching processes, startup entries,
scheduled tasks, resident Ollama models or new firewall prompt records. The
service query was unavailable. The registry check found zero matching paths in
889 readable service image paths and 241 service DLL paths, with four keys
inaccessible.

## Settings and regression checks

The Windows build, warnings-denied Clippy and workspace suite passed, with
1,550 Rust tests passed and 666 ignored. The installer and model worker passed
26 Python tests. The JavaScript suite passed 173 tests. The final presentation
adjustments rebuilt the Windows app and passed the three affected model UI
tests. The native qualification and final presentation builds differ in two
web scripts and the comparison-label test.

Contained Chrome 156.0.8078.80 exercised the actual form's invalid-file response
and reviewed-Qwen reset. The panel and actions fit widths of 320, 390, 768 and
1,440 px and browser zoom of 80%, 125%, 200% and 400%. The 390 px and 400%
screenshots confirmed readable labels and reachable controls.

Clean Windows provisioning and repeated paired workflows across the
representative and held-out corpus remain retirement gates. The setting
qualifies local model pairs for the requested profile. The job-fit observation
covers one frozen case. [Retirement gate](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Private evidence | SHA-256 |
| --- | --- |
| Windows build and workspace checks | `2d59347b9d6273f25851c5d1315f366fec3e39678cb83387b57581b5a00d8167` |
| Activation, stale result and cancellation | `e5e425d5146c9c575222d0005588683bdd5201dae81aa6d960108ca63ca8c509` |
| Same-workspace continuation | `109835b4925dff3d1a4984d008a1736789d27be7b7d9c4ccd8f1488c5ac480a3` |
| Selected-model job-fit response | `5c61d91e33fb4ae3f56eb7df699d1c7e13e9486388c7d7e07797930c3189e589` |
| Native continuation containment | `4075e21350a8c0c676b967b3ff5823b2dc70211f43732d41237981cfdb3891b1` |
| Final Settings build | `a79f41a0a5d9c15904b8ad020b26f48814574a9396a933d7e5d152091114608b` |
| Final Settings render and containment | `ea1673d42226392e0a7d1a395f61896f611da74e3096127f36e63677713709d3` |
| 390 px Settings capture | `7d9fea582e151bb0a67a4516eb183157f1eeb4933618f51a63325663f8f46a3c` |
| 400% browser zoom capture | `4118d490bcf5dba3f7c5ebd6df108528fc629cf613256ef91617e3cc2f638953` |
| Closing host snapshot | `fa14b09aa2405d07a8d0fa59a36dac8803ba57054710f3ea57e480b42fc7f490` |
| Firewall and service registry observations | `a7dc2ad8dd5eb8d00eaee12836feb8009e85a2a0f579110653a1f9267319ce9b` |

The receipts are in ignored `target/` under `native-selection-0441dd4e`.
