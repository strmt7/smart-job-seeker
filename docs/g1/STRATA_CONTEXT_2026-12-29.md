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

Both existing named profiles reference the Desktop model registrations.
The registration is local to the Windows account. The active service is
shared by clients of its registered loopback port. A different account or
installation has independent settings. Profile IDs were preserved to avoid
breaking clients that select by name. Older labels can still contain the
previous context size.

The original bytes were kept privately. The context change used the
installed Desktop configuration parser, argument reconciliation and atomic
writer. The only changes in each registered argument list and its saved
snapshot were the numeric context values. The effective plans passed
`profile validate` and `profile show --effective` in Strata Control.

| Model | Saved setting | Verification |
| --- | --- | --- |
| Muse Glimmer 1.5 30B | `--ctx 262144` | Live capacity 262,144, vision available, effective one slot and two waiting places |
| Qwen4 35B A3B Compact | `--max-context 262144` | Saved and effective launch plan checked offline. No Qwen generation for this project |

The effective Qwen plan retained direct PLE reads, an automatic expert
cache, growing int8 KV, vision and MTP. The saved depth is two. On the
installed HIP build, Strata resolved it to four in the effective engine
arguments. This matches the [Qwen4 launch logic](https://github.com/Niko1221/Strata/blob/main/terminal/strata_control/qwen4_family.py).
The [RX 9070 XT memory report](https://github.com/Niko1221/Strata/issues/9702)
concerns a different host configuration. It supplies no local throughput
result. No Qwen speed or runtime quality claim follows from a launch plan.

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
The private runner still builds a restricted argument list from verified
assets. It does not import arbitrary commands from the registration.

## Workload evidence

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

## Native drafting comparison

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
