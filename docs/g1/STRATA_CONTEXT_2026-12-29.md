# Strata context and capacity checks, 29 December 2026

## Decision

Use a maximum of **262,144 tokens** for both saved registrations. Keep the
model files, precision, projectors, reasoning effort and native queue.
The maximum includes input and generation. A conversation that needs more
space must be shortened or split explicitly. The maximum alone does not
predict memory savings or task quality.

The checked PC had an RX 9070 XT, 16 GiB of VRAM and 68,305,387,520 bytes
of Windows-visible physical RAM. It ran Strata Desktop 0.2.45 with Control
and HIP engine builds 0.1.97. The minimum free physical RAM was set to 10%
of the measured total, rounded up. GPU shared memory, available physical
memory, commit headroom and the client process limit are separate measures.

## Persistence and ownership

The [portable settings record](STRATA_SAVED_PROFILES_2026-12-29.json)
contains the two verified registrations, measured defaults and component
digests. It omits host paths and ports. It is an audit record. Both
existing named profiles reference the Desktop model registrations.
The registration is local to the Windows account. The active service is
shared by clients of its registered loopback port. A different account or
installation has independent settings. Profile IDs were preserved to avoid
breaking clients that select by name. Older labels can still contain the
previous context size.

The original bytes were kept privately. The context change used the
installed Desktop configuration parser, argument reconciliation and atomic
writer. The first migration changed only the numeric context values. Later trials
used the same writer and the same two registrations. Verification used
`profile validate`, `profile show --effective`, the serving process command
line, loopback status and the native generation counters. No extra
launcher, model copy or parallel serving worker was installed.

### Smart Jobseeker profile

Muse Glimmer 1.5 30B uses `glimmer-gsq-rco-iq3_xxs`, HIP, `--ctx 262144`,
`--parallel 1`, Q8_0 KV, elastic allocation from 4,096, DFlash-2 Q4_K,
`--draft-k 15`, automatic prompt chunking and the CPU Q8_0 image projector.
The running engine reported a 512-token chunk, 4,096-position draft ring,
FP16 sliding window and a host selector. The saved sampler is temperature
1, top-p 0.95 and top-k 64 with xhigh reasoning. This matches the
[publisher's defaults](https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF).
The generic draft selector alone cannot show whether DFlash is in use.
The active drafter argument and positive proposed and accepted counts do.

### Independent Strata profile

The separately requested Qwen4 35B A3B Compact profile remains available
for other projects. This work used a standalone synthetic test client.
Smart Jobseeker neither selected Qwen nor sent it a job or candidate.
The registered `qwen4-35b-a3b-compact` profile uses HIP, `--max-context 262144`,
int8 KV, direct PLE reads, automatic expert placement, prefill 4,096,
2,048 MiB VRAM reserve and the native automatic prompt CPU share. Thinking
is on at xhigh. The live defaults reported temperature 1, top-p 0.95 and
top-k 20. Loop is off. MTP is on with an explicit width of four. The
[HIP policy](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/strata_control/qwen4_family.py#L3932-L3956)
had already resolved a saved two to four. The new value makes both agree.
The [elastic vision reader](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/serve/server.py#L6879-L6943)
uses the HIP executable on demand with its native CPU fallback and a
[2,048-token image budget](https://github.com/Niko1221/Strata/issues/9359).
That budget controls image resolution independently of context and VRAM.

Strata chose 65,536 resident positions with the remaining KV backed by
RAM. The engine reported that this superseded `--kv-grow`. Windows forced
adaptive expert allocation below the initial slot estimate. The log also
reported 317 MiB of shared GPU memory above engine-pinned memory on some
loads. Both are evidence against assuming that everything fits in VRAM.
The [conversation cache floor](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/serve/qwen4_kind.py#L1004-L1029)
was raised from the native 4,096 MiB default to the ceiling of the measured
Windows total divided by ten, expressed in MiB (6,515 here). Recompute it
after a hardware change. This native parameter applies to parked sessions.
It cannot enforce a system-wide limit on other processes.

### Shared lifecycle

The shared Muse controller stayed in place. The native restart used its
source migration plan with owner, instance, revision and source-digest
preconditions while idle. No second server was started. A trial of
initial lazy loading reported only 4,096 tokens and no vision before load
on this installation. The trial was reversed. The retained configuration
uses elastic allocation starting at 4,096 positions, Q8_0 KV, DFlash
Q4_K, CPU vision, xhigh effort and 900-second idle unloading.
The explicit drafter argument and positive proposed and accepted counts
confirmed actual speculation. After the native idle period the engine
process exited. The same controller and service still reported 262,144
tokens, vision support, 19 total requests and zero reservations.

The application checks the saved context before using the registered
model files, verifies live capacity, and checks the rendered token budget.
Stale capacities, ambiguous options and inconsistent responses are errors.
The installed client no longer builds a launch file or sends reasoning,
temperature, seed or output-limit fields. It compares live defaults and
native tokenization with the saved registration. See the [Control source
for shared settings](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/serve/server.py#L7643-L7680)
and the [native output window](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/serve/server.py#L8428-L8438).
The client can wake a sleeping model on the verified controller. It stops
if the controller is absent or the registration has changed.

## Cold and warm memory

For the **256K** launch on the shared Windows host, the operating system
reported 27,991,805,952 available physical bytes at 16:47:24 UTC before
activation. Samples from `GetPerformanceInfo` were 17,836,507,136 bytes at
16:47:52, 10,748,334,080 at 16:48:01 and 24,144,031,744 at 16:48:07.
The first observation used Windows `FreePhysicalMemory` in KiB. These
are sparse whole-host observations, not a simultaneous per-process
attribution or a guarantee about peaks between samples. Free RAM fell by
16.06 GiB across the sampled interval and recovered most of the drop.
The 10% physical reserve on this host was 6,830,538,752 bytes. System
commit headroom at the lowest sample was 56,668,246,016 bytes.

This is consistent with the distinction between loading weights and
growing context. The tagged [model loader](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/glimmer_model.hpp#L812-L823)
opens the target and drafter with [file mapping enabled by default](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/glimmer_gguf.hpp#L680-L685).
The [HIP allocation path](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/hip/glimmer_hip_engine.cu#L1838-L1855)
can map KV incrementally on supported devices. Reducing the maximum
context does not shrink the files loaded at startup. See
[Windows physical and commit counters](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-performance_information).

## Testing the saved settings

A local client submitted fictional tasks through each registered service
independently, without sending sampler, context or reasoning overrides.
The eight initial tasks included reference lookup, Greek, unit conversion,
missing evidence, structured data, code, instructions and an image. Each
ran in both orders. Eight further checks included Spanish, tables, visual
state, missing data and a proposed tool call. No tool was executed.
Two longer inputs, three new pages and 18 queue requests bring the total
to 47 requests, including repetitions. The extra Compact checks below
were used to choose its image resolution. These are configuration checks,
not estimates of success on unfamiliar employers or a ranking of models.

Prediction rates divide all generated tokens, including reasoning, by
summed engine prediction seconds. They exclude loading, image encoding,
prefill and waiting. Queue rows use six requests at each arrival count.
Mean batch time measures wall time until the last reply in a group.
At one, two and three arrivals the peak active/waiting counts were
1/0, 1/1 and 1/2 respectively. One model copy generated one answer
at a time. No client-side queue was added.

### Muse Glimmer on this host

| DFlash proposals | Correct | Prediction tokens/s |
| --- | ---: | ---: |
| 15, engine default | 16/16 | 57.57 |
| 7 | 16/16 | 50.37 |
| 8 | 16/16 | 51.81 |
| 4 | 16/16 | 38.15 |
| 15, saved explicitly | 16/16 | 49.09 |

The two width-15 runs varied substantially. Reducing the width did
not show a consistent advantage. The saved configuration returned
**47/47** expected responses with 12,791 generated tokens at **54.35
tokens/s**. Strata accepted 29.9% of 34,935 draft proposals. The longest
prompt in this group was 4,148 tokens. On a separate cold load the
available physical RAM samples fell from 34,971,222,016 to
17,298,055,168 bytes before recovering to 31,247,343,616.

| Arrivals | Correct | Prediction tokens/s | Mean batch seconds |
| ---: | ---: | ---: | ---: |
| 1 | 6/6 | 54.29 | 4.53 |
| 2 | 6/6 | 51.60 | 9.35 |
| 3 | 6/6 | 51.44 | 14.05 |

The HIP engine generated on the RX 9070 XT. Requesting GPU image
encoding still gave **0 of 353** operations on the GPU per fresh page,
across five images at automatic prompt chunk size and three at 256.
The Q8_0 projector ran on the CPU with AVX-512. The 1,120 × 1,376
pages took about 13 seconds each to encode. Reducing the chunk also
increased prefill time on both longer text inputs. Restored the tested
CPU projector and automatic chunk size. The [HIP implementation](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/hip/glimmer_hip_engine.cu#L1331-L1335)
supports a GPU request with [CPU fallback](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/glimmer_vision.cpp#L907-L935).
The counters show where the work ran. They do not isolate the cause.
A [report on an earlier Linux build](https://github.com/Niko1221/Strata/issues/10900#issuecomment-7956694298)
also describes fallback. The [window attention change](https://github.com/Niko1221/Strata/issues/11287)
in this release affects image processing independently of device choice.

### Compact on this host

The 34 repeated and queue requests with CPU vision returned 34/34 at
128.46, 112.22 and 114.59 prediction tokens/s with MTP widths four,
three and five respectively. A fixed core placement reached 131.52
at width four, but missed a later instruction with on-demand GPU
vision. Kept automatic placement. A resident GPU reader gave 100.84
on the same 34 checks. With the saved on-demand GPU reader, three
fresh pages together took 7.97 seconds against 31.25 with CPU vision.
A separate reader warm-up reported 2,025 image tokens and 1,014 MiB.
The engine log and running reader verified HIP use.

On ten 1,408 × 1,824 pages with progressively smaller print, the
1,024-token image budget missed the two smallest lines. The 2,048
setting returned 9/10 in an earlier run and **10/10** with the final
settings. Kept 2,048. The reduced VRAM reserve trial was stopped
before submitting any prompts because available RAM approached the
10% boundary. Kept the 2,048 MiB VRAM reserve. The memory floor for
parked sessions is independent of the image budget and VRAM reserve.

The saved configuration passed **58/58** checks, including a 23,582-token
lookup (10.44 seconds prefill), with 3,788 generated tokens at **127.51
tokens/s**. The first 47 checks alone measured 124.99 tokens/s.
Available physical RAM samples during the final load fell from
34,343,297,024 to 11,912,265,728 bytes and recovered to 34,776,104,960.

| Arrivals | Correct | Prediction tokens/s | Mean batch seconds |
| ---: | ---: | ---: | ---: |
| 1 | 6/6 | 111.11 | 0.72 |
| 2 | 6/6 | 115.58 | 1.36 |
| 3 | 6/6 | 106.73 | 2.44 |

Neither test filled a 262,144-token context. The saved maximum,
effective launch and native capacity were checked separately.
Neither result establishes GPU-only operation or a throughput guarantee.

## Workspace checks with the saved Muse settings

The compiled Windows client woke the unloaded model on the existing
controller. It identified the application reference and the city in an
image (2/2). The run took 60.51 seconds, including startup, file checks
and shutdown. It generated 482 tokens, including 451 reasoning tokens,
in 9.4468 prediction seconds. Prompt processing took 11.6089 seconds.

In [document preparation](../g6/DOCUMENT_PREPARATION_2026-12-29.md#shared-controller-and-native-sampling)
the compiled app reopened both drafts after a client disconnect.
Six calls produced 9,080 tokens, including 8,585 reasoning tokens, in
275.3636 prediction seconds (32.97 tokens/s). The two-document workflow
took 303.611 seconds. This is slower than the earlier client run below.
The sampler, token sequences and host activity differed. Neither result
isolates the effect of a single change. Per-process [Windows GPU counters](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/)
include shared allocations. They cannot establish the cause of the slowdown.

The shared service had one prior request. After the eight application
calls the service showed nine requests, 9,563 output tokens including
one prior token, zero pending reservations and the same listener.
Unloading just the verified test engine left the service ready at 256K.

## Earlier application results with the previous client

All inputs were fictional. The compiled text and image test identified
the requested reference and city. It generated 500 tokens, including 469
reasoning tokens, in 4.4414 seconds of prediction. Prompt processing took
13.4933 seconds. Total time was 28.43 seconds. This checks two individual
answers. Full forms need separate evidence.

The [document preparation test](../g6/DOCUMENT_PREPARATION_2026-12-29.md)
kept both drafts under the preferred job. Both remained available after
the initiating client disconnected and storage reopened. The mirror
received neither draft. Six calls produced 9,253 tokens in 116.8365
seconds of prediction (79.2 tokens/s). Wall time was 146.283 seconds.
The lowest observed free physical RAM during the document run was
20,362,240,000 bytes. An earlier 512K run had different generation lengths
and host load. These measurements do not establish a context-related
speedup, memory reduction or equivalence on long inputs.

## Earlier greedy client baseline

The text panel used five fictional decisions in forward and reverse order.
Each generation used the same target, drafter, greedy request and xhigh
effort. Each answer had to match the complete expected JSON object.
The cases covered a reference with distracting numbers, a Greek work
location, unknown permission to work, vacancy identity and conditional
fields. Prompt token digests were compared across repeats. Rates use
total generated tokens divided by total prediction seconds, including
reasoning. They exclude loading and prompt processing.

| Native setting | Exact answers | Tokens | Prediction seconds | Tokens/s | Request seconds |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original default | 9/10 | 7,594 | 93.312 | 81.38 | 99.31 |

The repeated reference answer failed exact comparison once. The initial
run retained answer digests only. Its failure cannot be attributed to a
specific field or formatting error. Even identical input tokens and greedy
settings did not guarantee repeatable results.

## References

[Strata Control](https://github.com/Niko1221/Strata/blob/main/docs/TERMINAL.md)
and the [management protocol](https://github.com/Niko1221/Strata/blob/main/docs/MANAGEMENT_PROTOCOL.md)
describe the named runtime. The [HIP draft width report](https://github.com/Niko1221/Strata/issues/11728)
used another build and GPU. The [drafter revision discussion](https://github.com/Niko1221/Strata/issues/11132)
does not establish performance on this installation. The verified revision
shipped with this build was retained. No model or drafter was requantized.

## Version-specific tuning review

- The [0.2.45 engine options](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/glimmer_engine.hpp#L67-L85)
  default to 15 proposals. Unlike [the older HIP report](https://github.com/Niko1221/Strata/issues/11728),
  the [0.1.97 HIP implementation](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/hip/glimmer_hip_engine.cu#L1176-L1178)
  accepts 4, 7, 8 and 15. Compare the effective launch and the results.
- The [Windows HIP planner](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/glimmer_planner.hpp#L547-L578)
  selects prompt chunk size using VRAM and caps automatic selection on
  RDNA4 at 1,024. The [HIP draft cache](https://github.com/Niko1221/Strata/blob/v0.2.45/engine/src/glimmer/hip/glimmer_hip_engine.cu#L1482-L1499)
  can use a different rollback allowance with explicit chunk sizes. Do
  not copy a large prefill setting from an unrelated model.
- The [model publisher's December 23 drafter revision](https://huggingface.co/ISTA-DASLab/Muse-Glimmer-1.5-30B-GSQ-RCO-GGUF)
  is different from the [bundled Control pin](https://github.com/Niko1221/Strata/blob/v0.2.45/terminal/strata_control/glimmer_family.py#L50).
  The [paired experiments](https://github.com/Niko1221/Strata/issues/11132#issuecomment-7988606302)
  reported differences in greedy outputs. No file was replaced.
- The [Windows RX 9070 XT prefill report](https://www.reddit.com/r/LocalLLM/comments/1yeydfd/for_people_who_using_strata_remember_to_tune_your/)
  used Qwen4 UD-Q4_K_XL on Strata 0.2.28. A [0.1.97 slowdown report](https://github.com/Niko1221/Strata/issues/12248#issuecomment-8193097680)
  on the same GPU also used that UD variant. Neither demonstrates a
  result for the registered Compact model.
