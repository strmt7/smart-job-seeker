# Token efficiency on CPU

1 December 2026. The CPU round removed exact repetition in model inputs and
made development context available in smaller reads.

| Input | Before → after bytes | Before → after bare text tokens | Retained evidence |
| --- | ---: | ---: | --- |
| Three fictional reviewed qualifications, including one exact copy | 176 → 112 | 34 → 22 | Both distinct qualifications reach the text model. All three claim records still participate in freshness checks. |
| Source search for retained listing contact evidence in `saved_listing_binding.rs` and `contact_advice.rs` | 475 → 153 | 136 → 56 | Both modes returned the same ranked locations and scores. Both wrote a full source-bound private receipt. |
| Default contributor guide, against `48e30241` | 27,317 → 12,558 | 5,724 → 2,588 | Common rules stay in the entry guide. Task-specific requirements and original references are reachable from it. |

The first row counts the compact JSON fact array from the inventory regression.
The second compares standard output from two searches of the same pinned scope,
index and query, with and without `--locations-only`. The third compares the
raw Markdown files at `48e30241` and `53f0e25a`. Counts use `tokenizers` 0.23.3 on CPU, with special tokens
disabled and the published Qwen3.8-27B `tokenizer.json` at SHA-256
`0997f410c57a1f4e53b09e4be8f4a172d90edd9564368fb0847030937229b9f3`.
These counts apply to the measured text fragments. Native chat rendering,
reasoning, visual tokens and latency require their own runtime measurements.
[Qwen tokenizer](https://huggingface.co/Qwen/Qwen3.8-27B/resolve/main/tokenizer.json) · [llama.cpp native tokenization and usage](https://github.com/ggml-org/llama.cpp/tree/master/tools/server)

## Automatic assessment admission on 2 December

Saved jobs with a failed search criterion stay available for manual
assessment. The automatic queue checks eligibility when it builds the batch
and again just before starting an assessment. A fictional response sequence
reduced four new starts to two. The discarded requests were for a known
mismatch and for a role whose criteria changed while the queue checked the
runtime. A matching role and a role with an unknown criterion still ran,
and the queue collected the earlier pending result. The manual selected
batch also exercised the known mismatch. These counts measure requests to
start work in the CPU fixture. Native token usage remains to be measured.

At 1,280 and 412 pixels, the compiled workspace read the saved search
criteria and started two fixture assessments automatically. The keyboard
action for selected jobs then started the excluded role on demand. The
fixture used recorded-in-process task responses and made zero model calls.

A separate warm-workspace CPU fixture returned current estimates for all
5,000 saved roles. The old queue inspected 12,502,500 job rows while checking
whether those already-current estimates could start fresh work. The queue now
skips the lookup when the estimate is current. Both versions made 250 summary
requests and started zero assessments. A paired reclassification fixture
still skipped the excluded role and collected the previously pending result.

Fit selects and accounts for distinct texts while retaining the number of
reviewed records. A repeat can free room for a different qualification, so the
total prompt can grow on a crowded profile. An earlier assessment or draft whose
projected inputs change is subject to the existing freshness check. Search
planning reports reviewed record coverage and the number of distinct texts sent
to the model. Each repeated text needs one entry within that input window.

Compare further changes on paired runs with the same GGUF bytes, context,
renderer, reasoning effort, source inputs and decoding settings. Use native
`usage.prompt_tokens` for complete requests, recording retries, resource use
and exact terminal outcomes. Verify that fit and writing retain supported
claims, search retains privacy and usable query coverage, and form and research
retain required observations and citations. Accept savings only after the
original held-out success and manual-stop requirements pass.
