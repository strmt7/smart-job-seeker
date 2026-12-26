# Strata on Windows with a Radeon RX 9070 XT, 26 December 2026

## What is installed

The [Desktop 0.2.44 release](https://github.com/Niko1221/Strata/releases/tag/v0.2.44)
includes Control 0.1.96. Both installed model families use
[Windows HIP 0.1.94](https://github.com/Niko1221/Strata/releases/tag/v0.2.42).
Desktop reported two ready installations, zero missing components and zero
loaded instances after testing. The desktop process remained open.

* **Qwen4 35B A3B Unbound Compact** reuses the existing read-only weights
  and PLE. Control prepared its native pack, vision assets and
  [matching MTP sidecar](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata/tree/f8dbaf25e718a8d18cd386de8bc4e103eba79b3e).
  The saved settings use automatic drafting, Loop off, INT8 KV and
  2,048 MiB VRAM reserve. The planner selected MTP. The reserve influences
  placement and does not guarantee that much free GPU memory.
* **Muse Glimmer 1.5 30B** uses the
  [pinned GSQ-RCO-IQ3_XXS, Q4_K DFlash and Q8_0 projector](https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF/tree/50d3ef7c9a9df569ab7ada95cb9bd816bb9279e1).
  Control passes `--draft`, `--mmproj` and `--vision-mode cpu` with Q8_0 KV.
  The generic drafting and image summaries said off. The server advertised
  image support and answered all three image requests correctly.
* Both profiles use 65,536 tokens, CPU vision, one concurrent request and
  `xhigh`. Tests ran sequentially. No weights were requantized.

The [Desktop controller](https://github.com/Niko1221/Strata/blob/v0.2.44/app/host/server/native-control.mjs#L274)
tracks its own instances. Control reads the same installed profiles.
The benchmark started a private offline server from the installed bundle
and verified its process and loopback listener. Closing the owner pipe
ended each server. Desktop cannot show those runs as its active loads.

## Speed and correctness

The native quick speed tuner ran without saving presets. The five short
decode samples were 115.4, 121.2, 123.1, 123.6 and 123.5 tokens/s for Qwen,
and 66.8, 67.8, 67.6, 68.1 and 68.1 for Muse. Medians were **123.1** and
**67.8**. Both reported `default_confirmed`. These fixed-length samples
do not measure task completion or establish optimal settings.

The separate eight-request panel used two fictional reference extractions,
a location image, two views of one employment field, a Greek work location,
unknown work permission and an instruction embedded in an ad. A pass required
a normal stop, nonempty reasoning and exact equality with the expected JSON
object. The bundle lacked the optional Python `jsonschema` package. Requesting
a schema alone did not guarantee conformance. The independent comparison
checked every key and value. The earlier ambiguous permission question was
replaced before the comparison to distinguish missing evidence from denial.

| Requested configuration | Exact | Generated tokens | Decode tokens/s | Request seconds | Minimum free RAM MiB | Peak GPU MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Qwen without MTP sidecar | 7/8 | 664 | 53.98 | 26.05 | 10,178 | 15,554 |
| Qwen automatic MTP | 7/8 | 1,065 | 107.69 | 19.23 | 14,566 | 15,754 |
| Qwen Loop | 6/8 | 998 | 58.20 | 29.50 | 10,455 | 15,699 |
| Qwen MTP, parked cache off, 2,048 MiB reserve | 7/8 | 682 | 120.82 | 13.91 | 13,726 | 15,267 |
| Qwen MTP, parked cache off, original reserve | 7/8 | 648 | 100.38 | 15.75 | 13,750 | 15,070 |
| Qwen saved Auto, standard cache, 2,048 MiB reserve | 6/8 | 1,014 | 124.72 | 16.36 | 12,778 | 15,136 |
| Muse DFlash | 8/8 | 3,041 | 58.74 | 75.83 | 15,423 | 15,950 |
| Muse without explicit draft file | 7/8 | 3,619 | 56.77 | 80.70 | 17,673 | 15,973 |
| Muse DFlash, draft length 4 | 8/8 | 3,040 | 60.49 | 69.53 | 16,056 | 15,848 |

Decode rate divides generated tokens including reasoning by summed native
decode time. Request time excludes cold start and includes prompt processing.
Sampling used temperature zero and a 4,096-token output budget, with 3,072
available for reasoning. Memory samples every half second include the whole
host and adapter. Even runs without an explicit sidecar reported some draft
tokens, so the data cannot isolate all speculative decoding. Different
answer lengths and one pass per row preclude a precise speedup estimate.

## Decisions and limits

* Qwen consistently dropped a letter in the enlarged employer image while
  reading the other view correctly. Both Loop and the saved Auto profile
  turned unknown permission into a denial. The saved run confirmed MTP
  and `xhigh`. Its cold start took 29.05 seconds. The scorer failed and
  the server exited cleanly. An earlier attempt was refused before launch
  until the 22 GiB job budget and 8 GiB host reserve were available.
  [Loop displaces MTP on this path](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/strata_control/qwen4_family.py#L1354).
  Leave Loop off. No test establishes a causal link between cache settings
  and accuracy. Keep the saved profile out of unattended workflows.
* Muse with DFlash read both images correctly. Without the explicit draft
  file it also inferred a denial. The small speed difference for draft
  length four needs repeated measurements before changing the default.
  [Drafter discussion](https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF/discussions/6)
  and [Qwen MTP comparisons](https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/discussions/22)
  use different conditions. Neither provides an accuracy guarantee here.
* The [workspace worker](STRATA_WORKSPACE_2026-12-26.md) still speaks
  the older Lite pipe protocol. The installed main engine has different
  arguments, image handling and lifecycle. Reuse the installed Control
  profile through one session owner. Verify model identity, request
  accounting, cancellation, memory pressure, cleanup, exact visual readback
  and complete held-out journeys before retiring the old path. Never load a
  second model to silently retry a failed answer. Keep disagreements pending
  review. These measurements do not qualify automatic submission.
