# Qwen 65,536-token context

21 November 2026 · [Stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

Smart Jobseeker now requests 65,536 tokens for its private Qwen 3.8 27B
runner. The app configures Q8 key and value caches and enables flash attention
before starting that process. Its preload, text inference and visual review
use the same runner options and verify the effective native context. The
selected model, highest advertised reasoning effort and resource limits are
the same as before. [Prior 32K evidence](QWEN_32K_AND_FORM_SCHEMA_2026-11-20.md)

When starting a model through a separately running Ollama server, the app
requests 32,768 tokens because that server controls its cache independently.
It can use an eligible Qwen already loaded there at a larger context and
reports the resident size. It leaves the external runtime configuration
and already-running model in place.

## Native measurement

An isolated, source-bound snapshot of the locally installed Ollama 0.40.17
binary and its AMD libraries loaded 65,536 native cells with a 2,176 MiB Q8
KV cache. Both K and V reported `q8_0`, and native warmup reported flash
attention. The pinned model and projector were unchanged. This is the
observed allocation on the development Radeon RX 9070 XT host.

The mixed request processed 59,287 input tokens at `xhigh`. Qwen recovered
all three exact values spread through the fictional archive and read the
screenshot heading verbatim. It generated 247 tokens and stopped naturally
with separate thinking. This request took 248.889 seconds. A 66,621-token
request received HTTP 400 without truncation or context shifting. The runner
still reported the same digest and full context afterward.

Ollama reported 15,133,468,261 GPU bytes and 759,452,138 CPU bytes. The
run sampled at least 16,145,018,880 bytes (15.04 GiB) of available host RAM.
Peak private job commit was 13,713,354,752 bytes. The process tree and request
thread exited, the owned port closed and the shared inventory stayed empty.

Two earlier attempts remain part of the evidence. F16 at 65,536 failed during
native image warmup with a memory-buffer assertion. Its peak job counter
was 16,244,842,496 bytes, slightly above the configured 15 GiB limit. Sampled
available host RAM stayed above 11.5 GiB and the tree drained. The first Q8
attempt loaded the full context and began generation, then lost its connection as
the installed Ollama updated from 0.40.16 to 0.40.17. The replacement binary
digest, installed component timestamps and the disappearing shared listener
corroborate the update. The completed measurement uses a separate copy of
the same 0.40.17 installation. The test did not change the shared server.

The mixed probe covers one long-input retrieval and visual transcription
case. Comparative quality on complete forms and repeated startup under a
busy GPU remain open. The earlier 256K run completed a short request and
measured substantially more CPU offload. [256K assessment](QWEN_256K_CONTEXT_2026-11-17.md)

The compiled app independently loaded the 65,536-token Q8 runner for the
fictional DOCX exercise. Native text requests completed at `xhigh`. The same
configuration then independently transcribed all three expected values from
the rendered edited PDF page. [Grounded template and PDF proof](GROUNDED_TEMPLATE_PDF_2026-11-21.md)

The app also reached final review in a frozen embedded-form replay with all
five verified entries and the optional unknown left blank. The field and
review fixes, earlier stops and independent grade have their own evidence.
[Embedded replay](EMBEDDED_RESIDENCY_REVIEW_2026-11-20.md)

## Retained evidence

Private results are under `target/qwen-32k-pdf-handoff-78810e22/`.

| Run | Receipt SHA-256 |
| --- | --- |
| 64K F16 warmup failure | `23c916eb241a5b46401b6c092fbf0a4373b1a989f526f501c99e30baab76cf08` |
| First 64K Q8 run, interrupted | `a16022b62d680fb652579ab51d05577edba5dce9c9af957e814b9661cc0b471a` |
| Completed 64K Q8 run | `aee1bfdbcb3f539dcfbf661fa6fadf50c1c641e54334b19b02969fcf0293174f` |
| 0.40.17 runtime snapshot | `29fbc90ba9c432c1252be4749a622357b051fc8cf08dae3b785ddbcc239d66bd` |

The final Windows candidate passed 1,510 workspace tests with 648 opt-in
tests excluded. Warnings-denied Clippy, formatting and the debug app build
passed. The 180 web UI checks passed on the same web sources. The closing
audit and identity recheck found no owned workers or rehearsal containers,
with 34.42 GiB of host RAM available. The shared model inventory was empty.
Seventeen firewall records of type 2099 followed the baseline. None matched
the tested headless runtime or repository identifiers.
