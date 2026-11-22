# Paired repeated-employment rehearsal

The llama.cpp candidate ran the same fictional archive, checked candidate
snapshot and independent schema 6 oracle as the successful retained Ollama
run. The case spans a first employment form, a list of roles, a second
employment form and a read-only final review. Both role forms ask for an
employer and a job title. The grader verifies each answer in its own role.

| Observation | Ollama baseline | llama.cpp candidate |
| --- | ---: | ---: |
| Paired cases scored | 1 | 1 |
| Answers verified in the correct roles | 4 of 4 | 4 of 4 |
| Verified final review | 1 of 1 | 1 of 1 |
| Critical entries or false-ready results | 0 | 0 |
| Elapsed time including launch and cleanup | 1,525.756 s | 1,199.223 s |

The candidate ran on `ccf67c0a` with the pinned Qwen 3.8 27B GGUF and vision
projector. The Vulkan runtime verified 65,536 context tokens, `xhigh` reasoning
and 29 native completions. The AppContainer replay recorded zero external
delivery. The process, listener and model scratch were gone afterward. Peak
job commit was 17.02 GiB, and the minimum sampled available host RAM was
15.03 GiB. Separate Windows GPU counter queries timed out.

Both runs used the same declared 2,400-second rehearsal allowance. These
elapsed times describe the paired whole runs. The builds, runtime settings
and host conditions still differ. Earlier short-deadline and role-selection
failures remain in the baseline evidence. This is an already examined
fixture. It adds paired coverage for separate role pages without extending
the unseen-layout sample. [Earlier repeated-role evidence](REPEATED_ITEM_PAGES_2026-11-20.md)

The llama.cpp receipt is under `target/private-rehearsal-qualification-18d44rwv/`.
Its result SHA-256 is `c4812ab457321c794a879f08811f2096d21548a824eeef4645cce062ba7f8492`.
The retained Ollama run and the two separate regrades remain available under
`target/private-rehearsal-qualification-gfpbioyp/` and
`target/repeated-native-ccf67c0a/`. The next paired cases cover embedded and
clipped groups, including a manual stop when the visible caption leaves the
field ambiguous.
