# Qwen 32,768-token context and form mapping

20 November 2026 · [Stable release plan](../STABLE_RELEASE_EXECUTION_PLAN_2026-11-20.md)

## Larger context with the current model

The managed Qwen 3.8 27B preset now requests 32,768 tokens. Its preload,
resident checks and owned text and vision requests use the same context.
A pre-existing model in a separately managed runtime keeps its existing
allocation. The app reports the effective context it observes. The visual
contract checks both the supported 16,384-token resident path and the new
owned path, which requires an exact match to its preload settings.

A separate owned Ollama 0.40.16 run measured 32,768 native context cells,
2,048 MiB of F16 KV cache and 14,848,245,102 bytes of reported GPU
allocation. Ollama reported zero CPU offload. The run processed a synthetic
archive and image together at `xhigh`. It returned all three exact values
spread through the archive and the exact image heading. The native request
used 29,074 input tokens and stopped naturally after 265 generated tokens
with separate thinking. The mixed request took 96.774 seconds.

An input rendered at 33,853 tokens returned HTTP 400 with a context error
in 0.043 seconds. The original model and 32,768-token residency remained
available. Both requests explicitly disabled truncation and shifting. The
run sampled at least 14,579,437,568 bytes of available host RAM and recorded
13,829,627,904 bytes of peak private job commit. The owned process signaled
exit, its listener closed, and the shared model inventory stayed empty.

This evidence covers a mixed long-input retrieval and transcription case.
Long-document editing, diverse form outcomes and busy-host reliability at
this context still need matched runs. The earlier 256k experiment reported
about 8.7 GiB of CPU allocation with Q8 and completed a short request.
[16k context integrity](CONTEXT_INTEGRITY_2026-11-20.md) · [256k experiment](QWEN_256K_CONTEXT_2026-11-17.md)

## Carry current controls into native inference

The guarded resident-model wrapper and the wrapper that adds reviewed
lessons previously lost the caller's per-form output schema. They now
forward it to the native adapter with identity and request guards. The
lesson wrapper uses the same bounded prompt logic for both generation
methods, and preserves the adapter's reasoning budget and advisory
generation. The application still validates that returned control IDs and
supported values belong to the current form.

The focused regression offers a fictional applicant-name field and a
referee-name field. It requires both IDs in the first schema, the exact
applicant ID in the deferred assessment and reconstruction schema, and no
candidate value in the model requests. The contact mapping may use the
saved value after validation. The referee question remains in review.

The compiled app ran the same two fields through its guarded mapping and
reviewed-lesson path on the owned Qwen runtime. Ollama received the exact
two-ID schema and the bounded lesson. It saw no saved applicant value.
At 32,768 tokens and `xhigh`, the model's first pass chose the correct
applicant key and identified the referee question for review. The runtime
used 780 prompt tokens and 273 generated tokens, with separate thinking
and a natural stop. The app recorded the expected saved value only for
the applicant. The owned runtime closed and its port had no listener.
The native receipt SHA-256 is
`9d93a4c07ec1c8f8f191e438e8390d331d8e43266af1dbef97a53f35ed9ccaa5`.

The template planner now also receives the complete stored ad. The
regression places a requirement in a part omitted by the fit-score sample
and checks that it reaches the planner verbatim. Passage rewriting,
final PDF fidelity and context coverage in later drafting stages retain
separate criteria.

## Embedded form baseline

Before the context change, the independent embedded-residency case
verified 3 of 5 supported answers and one archived document transition.
The inner 1,200-second rehearsal deadline interrupted the detail check for
the country selector. City and the terminal review remained unreached.
The unknown optional reference remained untouched. The evaluator reported
zero incorrect, unbound or unexpected entries and zero false-ready claims.
The native job reached 1,233.821 seconds including setup and teardown.
All 14 recorded image requests used `xhigh`.

This case remains unqualified. A matched retry must put the intended
deadline in the fixture's rehearsal configuration as well as giving the
controller time for startup and teardown. Keep the same frozen archive
and oracle. Compare the contexts at the same inner deadline to attribute
any difference to the context setting.

## Retained evidence

The private long-context report is under
`target/documents-and-forms-0688f17d/context-32768-f16/`, SHA-256
`c6d24fa776f7ee22b64b99438331db16822da86e8040d8027f6801fcaaffcf83`.
The embedded baseline is under `target/private-rehearsal-qualification-8drruat9/`,
report SHA-256 `5fd5fd2fae0e48df17388ad27980e4d77078d563c2ebb4fa0cfd164cbf78dc59`.
The final Windows workspace passed 1,508 tests with 646 opt-in tests
excluded. Warnings-denied Clippy, formatting and the debug app build passed.
The closing audit observed 34,230,829,056 bytes of available RAM and an
empty shared model list. Its single matching tool shell had exited by the
identity recheck. The audit found no matching startup records, services,
scheduled tasks or rehearsal containers. Four firewall records followed
the baseline, with zero rule edits of event type 2099.
The replay recorded zero external deliveries. No application, application
email or release was sent.
