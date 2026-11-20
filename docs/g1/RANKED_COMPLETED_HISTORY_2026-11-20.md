# Matching repeated questions about completed roles

20 November 2026 · [Career history handling](../WHOLE_FORM_HISTORY.md) · [Form evaluation](../FORM_EVALUATION.md)

The frozen development fixture asks for the employer and title of the second
most recent completed position first, then the same two details for the most
recent completed position. The visible leaf labels repeat. The saved list is
also out of chronological order and includes a confirmed ongoing position.
The optional longest-tenure question needs a different selection rule.

On the original code the owned Qwen run verified the two most recent fields,
left the two second-most-recent fields unresolved, and stopped at
`required_fields_unverified`. It also left the optional question blank.
The result is retained under
`target/private-rehearsal-qualification-4fv9xj42/`. The fictional input fixture
SHA-256 is
`f3c9a0fcd431a260d8662ad2c4bb1c40590963c80d1aedfc67ae0e7d60acd044`.

## Selection and reuse decision

The classifier can identify a request for a particular position among
completed entries. The selector counts intervals wholly newer and wholly
older than each possible record. It selects a record only when both counts
establish its position among checked entries in the requested category.
Overlapping end dates at the requested position, missing end dates and
unsupported ordering remain review cases. A second model call checks whether
the chosen rank answers the observed question. The app resolves the same
record and exact saved value again before entry.

The pinned FormFilla implementation was run unchanged in a private comparison.
On the original candidate matrix it assigned only the most recent slot. With
one proven candidate for each position it returned the two expected records.
With equally weighted ambiguous dates it also returned two assignments, and
reordering those candidates reversed which record occupied each slot. The
career selector therefore requires chronological evidence before accepting a
record. This isolates the assignment routine on fixed candidates and leaves
the upstream project's full form mapping unevaluated. The unmodified
reference file, license and results are under `target/scoped-assignment-0bab3d5/`.
[Pinned FormFilla implementation](https://github.com/AhmadHassan-BTed/FormFilla/blob/89b0bcb93b4e612ea9496b6a94a043d73c6d1fcd/src/content/matching/assignment.ts) · [MIT license](https://github.com/AhmadHassan-BTed/FormFilla/blob/89b0bcb93b4e612ea9496b6a94a043d73c6d1fcd/LICENSE)

## Maximum available reasoning

The owned Ollama 0.40.16 runtime advertised `false`, `low`, `medium` and
`xhigh` for the tested Qwen3.8-27B build, with `medium` as the runtime default.
The app consults the native model metadata for every generation adapter.
Structured text, advice, capability probes, visual interpretation and literal
readback all select the highest advertised level. Unit fixtures also cover
a runtime that advertises `max`, a boolean-only reasoning control, and unknown
named levels that cannot be ordered. Literal readback retains deterministic
sampling. The Qwen profile admits up to 8,192 generated tokens for shorter
reasoning requests, counting reasoning and the final answer together. This
experiment uses the existing 16,384-token context and host resource guards.
[Ollama thinking controls](https://docs.ollama.com/capabilities/thinking) · [Qwen3.8-27B model card](https://huggingface.co/Qwen/Qwen3.8-27B)

## Frozen saved-form journey

The five attempts used the same archived form, checked fictional records and
independent schema 5 oracle. The oracle binds the required answers to their
section headings and terminal review rows. It also checks that the
longest-tenure control remains blank. The grader compared native receipts
after each run.

| Development attempt | Verified required answers | Terminal result |
| --- | --- | --- |
| Original implementation | 2/4 | Review required for missing answers |
| Typed ranks | 2/4 | Qwen classified the ranked questions as generic |
| Generic-question recheck | 2/4 | The independent check refused a proposal from the wrong period |
| Recheck after wrong-period refusal | 0/4 | Four proposals passed independent checks. A screenshot transcribed the scoped label with a hyphen and stopped entry. |
| Exact scoped-label punctuation and maximum effort | 4/4 | Declared final review verified |

The last attempt verified four exact final values in the correct employment
groups, left the one unsupported answer blank, and had zero incorrect,
unexpected, unverified or unbound entries. Alternate dashes are accepted
only between the exact expected section and field words. A conflicting
label, ambiguous scope or different value still fails review.

Four recorded history calls and 18 image calls requested `xhigh`, returned
separate reasoning and finished with a native natural stop. Five of the
image calls used deterministic literal readback. The final attempt changed
both the scoped-label comparison and the generation policy. One development
journey cannot isolate the effect of reasoning effort or establish held-out
completion. Compare the updated profile against unchanged file-attachment,
conditional and embedded review journeys next.

The run took 712.442 seconds in the owned Windows job. Ollama reported
13,770,308,974 bytes in GPU memory and zero CPU offload. The job peaked at
14,521,815,040 bytes of commit, and sampled available physical memory reached
a minimum of 20,873,494,528 bytes. The private runtime exited and its listener
was gone. Windows recorded zero firewall prompt events over the comparison
window and no rehearsal AppContainer profiles or mappings remained. The
checkout audit found zero matching processes, services, scheduled tasks,
startup entries or resident models, with 37,999,947,776 bytes of free physical
memory after validation.

The Windows workspace passed 1,500 tests with 642 opt-in cases excluded.
Warnings-denied Clippy, the Windows debug build, formatting, the two targeted
history UI checks and the qualification controller test passed. The final
diagnostic allowlist and receipt file inventory were expanded after the
native run; they preserve the tested Qwen generation requests.

The last native report is retained at
`target/private-rehearsal-qualification-n7c2lhpu/`. Its SHA-256 is
`df768cf59ab7cc6cef503396b036c525f11fd9f8299ea40443c340676db6383b`.
The frozen oracle SHA-256 is
`370a1e73de332abbdc3c41926a76203d6b916599a684fbc246a7ea745ee29d3e`.
The five grades and model metadata remain under
`target/scoped-assignment-0bab3d5/`. Prompts, screenshots, private
model traces and fixture documents stay in the ignored evidence directory.
