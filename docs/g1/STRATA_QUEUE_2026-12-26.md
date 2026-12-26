# Strata on Windows, 26 December 2026

## Scope and reproducibility

One RX 9070 XT, 16 GiB dedicated memory, 63.61 GiB visible physical RAM.
Strata Desktop 0.2.44, Control 0.1.96, Windows HIP 0.1.94. Later measurements
here supersede the default settings in the [earlier comparison](STRATA_INSTALLED_2026-12-26.md).
The 65,536-token profiles and previous failures remain historical evidence.

Both 524,288-token profiles used one generating task, two waiting places,
xhigh reasoning, CPU vision, and native idle unload after 900 seconds.
Qwen4 35B A3B Compact used MTP on, Loop off and INT8 KV. Muse Glimmer 1.5
30B GSQ-RCO-IQ3_XXS used DFlash Q4_K, Q8_0 KV, elastic allocation and an
initial 4,096 tokens. No additional quantization. The engine command,
image response and projector verified image support despite the generic
Desktop summary reporting Muse drafting off and vision unprepared.

[Strata admission](https://github.com/Niko1221/Strata/blob/v0.2.44/terminal/serve/server.py#L5817-L5846)
counts serving capacity plus waiting places. With `max_queue=2`, telemetry
reported one effective slot and an admission limit of three. Independent
HTTP clients started together against the named offline runtime. The
three short tasks extracted a reference, a build filename and a city
from fictional inputs with distractors. Each task ran twice per load
after one excluded warm-up. Requests used temperature zero, a JSON object,
xhigh reasoning and a 2,048-token output budget. Each model served all
waves from a single unchanged engine process. The owner and instance IDs
were checked before shutdown. The first server and engine exited before
the second model started.

## Results

| Model | Requests arriving together | Exact | Decode tokens/s | Mean seconds per reply | Mean seconds to finish group |
|---|---:|---:|---:|---:|---:|
| Qwen4 | 1 | 6/6 | 114.4 | 0.66 | 0.66 |
| Qwen4 | 2 | 6/6 | 119.3 | 1.13 | 1.53 |
| Qwen4 | 3 | 6/6 | 119.2 | 1.17 | 1.66 |
| Muse | 1 | 6/6 | 93.3 | 4.03 | 4.03 |
| Muse | 2 | 6/6 | 93.0 | 5.84 | 8.09 |
| Muse | 3 | 6/6 | 94.3 | 7.79 | 11.71 |

Decode speed divides all generated tokens, including reasoning, by summed
native prediction time. Wall times include queueing and prompt processing.
All 36 timed answers matched exactly. Reserved requests peaked at 1, 2
and 3 respectively. Generation was serial. Both servers reported zero
admission rejections and queue timeouts. No fourth request was submitted.
Both models also returned the exact location from the fictional PNG.
Samples during the timed waves reached 11,304 MiB available for Qwen
and 31,480 MiB for Muse. These are whole-host observations, excluding
cold load. Different background activity, cached prefixes and answer
lengths limit comparisons.

## Smart Jobseeker

The compiled Windows SQLCipher workspace verified the fictional reference
and image in a private Muse session and through a running shared profile.
The shared server survived the check. A repeat with less available memory
used a 16 GiB outer Job cap and passed with 21,041,295,360 bytes minimum free.
The physical reserve measured 6,830,538,752 bytes from 68,305,387,520
bytes total. Missing registration stopped the request before loading.
The backend search case passed with five unique phrases, no missing
required concepts, and no unsupported or private phrases detected.

The original fixed 8 GiB guard stopped an earlier run at 7.79 GiB free.
The new guard uses 10% of visible physical RAM. It stops owned work on
observed pressure. Standalone Strata clients need their own observations.
Strata has no verified global percentage enforcement across independent
programs. A named profile is required for shared access. The Desktop UI
tracks its own loads separately.

These are short tests. They do not measure accuracy at full context,
parallel decoding, performance on arbitrary applications or training.
Qwen on Windows HIP can reserve cache memory at load even for short input.
The idle reload trial used a shortened six-second interval. The saved
900-second value was verified by configuration readback. R02 remains
open for held-out journeys and cancellation.
