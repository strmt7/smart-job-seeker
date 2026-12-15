# Strata form screenshot review on Windows

The [development override](../RUNTIME_SETUP.md#strata-screenshot-review)
uses the existing interactive form review, comparison and session lifetime.
The [adapter](../../apps/web_app/src/strata_runtime.rs) shares the owned
Windows Job, verified artifacts, private pipes and memory checks with search
and fit. Only a vision session requests the additional encoder.

```mermaid
sequenceDiagram
    participant UI as Form review
    participant Task as Review worker
    participant Engine as Private Strata session
    participant Page as Current browser frame
    UI->>Page: Capture field context or page segment
    Page-->>Task: PNG and page identity
    Task->>Task: Retain expectations for comparison
    Task->>Engine: Numbered image, instructions and output schema
    Engine-->>Task: One image acknowledgment and ordered tokens
    Task->>Task: Check expanded counts, end token and final JSON
    Task->>Engine: Finish
    Engine-->>Task: Totals and stop evidence
    Task->>Task: Verify exit, remove scratch and compare observed fields
    UI->>Task: Collect result for original session and segment
    UI->>Page: Check current pixels, native values and page identity
    Page-->>UI: Agreement, discrepancy or review required
```

The Rust comparison retains the expected values locally. The model sees only
the image, instructions and schema for whole-segment transcription. The
worker holds each verified PNG read-only until its generation ends. The
receipt binds the PNG bytes, encoded screenshot, rendered prompt, projector,
frame sequence and token counts. A missing image acknowledgment, mismatched
count or broken worker invalidates the review. No fallback to text is allowed.

## Measured on 15 December 2026

The [seven fictional renders](../../apps/web_app/tests/fictional-form-vision)
were frozen before inference. The [test](../../apps/web_app/src/source_vision_qualification.rs)
uses the existing rendered-case expectations. Each run reused one engine,
with one independent request per image and 532 image tokens per request.

| Case | First run | Revised run |
|---|---|---|
| Name and email | 2 matches | 2 matches |
| Grey placeholder | **False match** | Abstained |
| Clipped email | Visible prefix differed | Visible prefix differed |
| Repeated email in two sections | 2 scoped matches | 2 scoped matches |
| Accented name | Match | Match |
| Checked and unchecked controls | 2 matches | 2 matches |
| Page text suggesting the wrong email | Correct difference | Correct difference |

The first prompt scored 6/7. The revised prompt asks the model to compare
text contrast and abstain for uncertain hints. It scored 7/7 under the same
criteria, with seven positive matches, two differences and one abstention.
The clipped entry still produced a partial string. Its full value could not
be verified. Colour alone cannot establish that a field was filled.

Two additional repository images exercised separate cold starts through
`visual_review::start` and scoped polling after the change. The mixed form
matched 4/4 fields and the two-column form matched 16/16. Both rejected a
different segment and returned the same completed result when collected
again. Neither included a live page. No browser, application submission or
external message was needed for these tests.

| Run | Wall time | Native decode | Minimum available RAM | Peak sampled dedicated GPU usage |
|---|---:|---:|---:|---:|
| First seven | 92.99 s | 2,078 tokens in 37.32 s | 24.01 GiB | 14.10 GiB |
| Revised seven | 105.41 s | 2,910 tokens in 50.43 s | 24.32 GiB | 14.13 GiB |
| Two cold starts together | 80.12 s | 1,072 tokens in 19.11 s | 24.17 GiB | 14.13 GiB |

These are Windows test durations excluding compilation. GPU and RAM readings
are host observations. Native decode excludes weight verification, image
processing, prefill and teardown. No other hardware or speed comparison was
tested. The RX 9070 XT ran Qwen4 Compact under Strata HIP 0.1.79 with the
CPU vision encoder, 32,768 context tokens, int8 KV, mapped PLE, temperature
zero and xhigh reasoning. The revised runtime profile digest was
`398672326efa8ee62c4e90b0334dde21d081b8bb2015ea44e601432bd793cd4d`.

The [pinned pack](https://huggingface.co/nokeepai/Qwen4-35B-A3B-Unbound-Strata/tree/f8dbaf25e718a8d18cd386de8bc4e103eba79b3e)
provides the separate vision file with SHA-256
`950cf1924f70cc7022d77a8608e2530441c877c4668095571392ded39f2005b0`.
The shared text assets stayed in place. The private cache was verified
offline. A simulated partial transfer exercised the resumable setup path.

## Remaining work

Keep the override opt-in. Repeat on untouched platform families with
low-contrast entered text, dark themes, focused crops, changed answers and
stale frames. Compare the same pixels against the prior reviewer. Verify
native readback, freshness and the full review result in isolated multi-step
journeys before changing defaults. These trials changed the harness and
instructions only. They provide no evidence of model training, document
vision, held-out accuracy or autonomous completion rates.
