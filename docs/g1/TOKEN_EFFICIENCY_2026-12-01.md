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

## Repeated qualification claims in offline form review

At `afba2689`, the offline form planner offers each exact qualification
text once, in its first saved position. Before accepting a draft, it
resolves each cited text to every matching reviewed source record. The
independent question check receives the cited texts, source kinds, and
typed quantity proof when relevant. The accepted plan keeps each source
ID, digest and profile revision, which are checked again before entry.

The paired CPU fixture had 22 reviewed records and two distinct texts. It
returned fixed drafting and review responses for both builds. The candidate
resolved the supported answer to all 21 source IDs for the cited text.

| Measured fixture | Previous code | Candidate |
| --- | ---: | ---: |
| Requests for one reviewed answer | 9 | 5 |
| Total user prompt bytes for those requests | 12,285 | 5,716 |
| Independent question check prompt bytes | 4,785 | 1,346 |

The four-field candidate batch resolved every answer using 20 of the
available 24 calls. The fixture supplied recorded responses. Run the same
case with the pinned native model to measure rendered prompt tokens, retries
and correct final reviews. Record cold and warm runs independently.
[Offline qualification owner and fixture](../../apps/web_app/src/rehearsal_facts.rs) · [Native runtime counters](https://github.com/ggml-org/llama.cpp/tree/master/tools/server)

## Keeping unresolved evidence in advisory answer repair

4 December 2026. A wording pass can introduce a claim that the candidate's
facts fail to establish. The one permitted repair now receives the exact
unsupported and uncertain excerpts, their recorded reasons, the numeric
review flag, the original question and the selected facts. Earlier checks
have already accepted the other excerpts against those facts. The repaired
answer still undergoes the original citation validation and independent
evidence check before it can return to the user.

One matched fictional fixture contained six supported excerpts, one
unsupported claim and one uncertain claim. The previous app assembled a
10,693-byte repair and stopped at its 8,000-byte limit. The revised path
sent 5,550 bytes, retained both unresolved excerpts, and ran the final
independent check on the corrected answer. The reconstructed fixture text
measured 1,809 and 966 bare Qwen tokens with the tokenizer named above.
The recorded responses establish the admission and validation behavior.
Native rendered tokens, quality and latency need a paired model run on the
same long-answer case and a separate numeric-only rejection.
[Answer repair owner and regression](../../apps/web_app/src/answer_task.rs) · [Published tokenizer](https://huggingface.co/Qwen/Qwen3.8-27B/resolve/main/tokenizer.json)

## Checking which qualifications are already in the draft

4 December 2026 · `902ded0c`. The optional missing-detail review checks
the final draft locally for the full text of each supplied qualification.
It sends only the remaining qualifications and maps suggested excerpts
back to their original source positions. It removes suggestions whose
exact text is already in the draft and reports when the model used all
three suggestion slots. The text match distinguishes `Rust` from `Rustic`
and `C` from `C++`. When all supplied qualifications are present verbatim,
the app reports that scope without making an omission request. The
independent factual check still reviews the generated answer.

The paired recording sent two qualifications before the change and one
after. Two genuine suggestions retained source position 2, the already
visible excerpt was removed, and the review still reported that it had
reached the suggestion limit. For a second answer containing both full
facts, the change removed the omission call entirely.

| Reconstructed user prompt | Previous bytes / bare tokens | Revised bytes / bare tokens |
| --- | ---: | ---: |
| One of two full facts is present | 846 / 160 | 823 / 157 |
| Both full facts are present | 899 / 169 | 0 / 0 |

These are bare user-text counts with pinned Qwen tokenizer 0.23.3. Add a
paired native run with literal, paraphrased, repetitive and partially
covered long inputs to measure full rendered usage, missed relevant
details and false suggestions against independent labels. The recorded
fixture and compiled layout checks establish the local behavior only.
[Answer implementation](../../apps/web_app/src/answer_task.rs) · [Browser result check](../../apps/web_app/tests/answer-evidence-ui.test.js)
