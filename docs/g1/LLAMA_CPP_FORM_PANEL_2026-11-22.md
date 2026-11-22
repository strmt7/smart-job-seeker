# Paired llama.cpp saved-form qualification

The qualification launcher can run the production saved-form renderer with
llama.cpp or the retained Ollama renderer on the same frozen inputs. The
independent grader verifies the admitted model identity, context and saved
screenshots. The panel also binds the llama.cpp projector and runtime profile.
Existing Ollama receipts still regrade with their original accounting.

## Outcomes

| Frozen case | Retained Ollama result | llama.cpp result |
| --- | --- | --- |
| CV and cover letter across separate pages | Final review verified both PDF hashes | Final review verified both PDF hashes |
| Held-out contact form with an unanswered field | Verified final review | Verified final review |
| Held-out form requiring an unsupported identifier | Verified manual stop | Verified manual stop |

The held-out panel scored both planned cases with identical counts for both
engines. It found one verified supported answer, two unsupported fields left
blank, zero critical entries and zero false-ready claims. The raw archived
browser reported no external delivery. The attachment case is a separate
development fixture and adds no held-out coverage.

The candidate used Qwen 3.8 27B via Vulkan at 65,536 context tokens and `xhigh`
reasoning across all three completed runs. The attachment case took 454.0
seconds, the held-out final review took 339.1 seconds and the held-out manual
stop took 46.4 seconds. Each elapsed time includes launch and cleanup. The
engines use different runtime, inference and memory settings across these
checkpoints. The durations describe the observed whole runs.

The first attachment attempt refused the historical browser bundle because it
contained an unlisted `debug.log`. The subsequent run used an independently
verified copy of the same 288 inventoried files. It reused the original
archive, fixture hash and browser inventory. The failed setup remains in the
record. The attachment and held-out receipts are under
`target/private-rehearsal-qualification-ya9mf54y/`,
`target/private-rehearsal-qualification-ovk1bscs/` and
`target/private-rehearsal-qualification-vlbug1p3/`. The failed setup is under
`target/private-rehearsal-qualification-odui55jg/`. The regraded historical
panel and the new panel are under `target/paired-rehearsal-75515bbf/`.

The model processes, listeners and attempt-local runtime folders were gone
after all four runs. Peak job commit was 17.20 GiB. The lowest sampled
available host RAM was 15.40 GiB. The closing audit observed 32.90 GiB free,
zero matching processes or startup registrations and no isolated-browser
recovery records. The service registry fallback found no matches in readable
entries and could not inspect four entries. Four Windows firewall records were
added during the observation period. None matched the test executables.

The Windows workspace suite passed 1,543 tests with 665 ignored. Clippy and
all 41 corpus-accounting tests passed.

## Remaining qualification

The paired repeated-history journey verified all four answers with both
runtimes. [Repeated-history evidence](LLAMA_CPP_REPEATED_HISTORY_2026-11-22.md)

Expand the panel with frozen embedded and clipped grouped controls, including
an expected manual stop where the visible caption cannot identify the field.
Verify clean Windows provisioning and migrated settings before retiring the
Ollama implementation. The current results cover these specific fictional
archives. Employer-side validation and broad workflow parity remain open.
