# Paired 64K job-fit assessment

2026-11-24 · R01 and R08 · Windows x64 · Radeon RX 9070 XT

The assessment on `ac7ea624` used the frozen fictional district-heating role,
candidate facts and independent rubric from the earlier paired work. The two
conditions used the same app source and completed sequentially through the
production scoring and save handlers. The evaluator checked four criterion
judgments, their source and evidence, and the final score and range. Both
conditions used an effective context of 65,536 tokens and `xhigh` effort.
[Frozen case and grading details](PAIRED_JOB_FIT_SCORING_2026-11-23.md)

| Runtime | Correct criteria | Saved score and range | Assessment time | Request outcome |
| --- | ---: | --- | ---: | --- |
| Owned llama.cpp `b12631`, Vulkan | 3/4 | 50%, 30–70% | 1,723.296 s | 7 verified completions and 1 deadline |
| Owned Ollama `0.40.18` | 4/4 | 55%, 40–70% | 1,772.213 s | 8 returned calls |

The first native grouped check returned. The second crossed the 600-second
request deadline and returned no graded evidence. The app kept its preferred
reconciliation criterion unknown and saved the other three judgments. The
comparison returned evidence for the linked action and matched all four
expected judgments. A previous native replay matched the independent rubric
with the same inputs. This pair establishes a repeatable workload and an
observed failure mode. Broader migration acceptance remains open.
[Earlier complete native replay](FIT_ASSESSMENT_PROGRESS_2026-11-23.md)

The native session started with 31.58 GiB of free host RAM and sampled a
minimum of 9.82 GiB, above its 6 GiB reserve. Its model Job peaked at 16.67 GiB
of commit. The comparison started with 31.61 GiB free and used the existing
8 GiB admission floor. The app, owned models and their workers closed and
released their listeners. The closing audit recorded 32.67 GiB free and zero
matching processes, services, startup entries, scheduled tasks and resident
comparison models. Six new firewall event 2099 records had no match to the
test executables or paths. The registry check had four inaccessible entries.

## Request deadline change

The seven completed native calls returned about 6.5–6.8 completion tokens per
second when measured from request start. The 600-second clock could expire
before the admitted 8,192 tokens were available at that rate. The fit runtime
now allows 1,440 seconds per request, enough for the token budget at six
tokens per second plus roughly 75 seconds for prompt handling. Context,
reasoning, token and host memory checks still apply. Other extended inference
workflows keep their existing deadlines.

## Full native repeat with the revised deadline

The optimized app ran from a fresh private program directory assembled with
the verified Python and llama.cpp runtime files from the full bundle. The
source comparison identified three changed files, covering the native fit
runtime selection and its qualification harness. The earlier Ollama result
remains the reference for the unaffected comparison path. The input,
independent rubric and 2,400-second observation allowance were the same.

The native repeat saved and reopened **55% with a 40–70% range** in 1,958.788
seconds. All four independently graded judgments matched. Both grouped checks
completed with no repairs or downgrades. All eight verified native completions
observed reasoning and ended with a normal stop. The first call took 951.224
seconds and returned 6,286 completion tokens. The two grouped checks took
242.039 and 307.295 seconds. The native receipt verified 65,536 effective
context tokens, `xhigh` effort, 8,192 admitted completion tokens and the
1,440-second request deadline.

The replay started with 32.65 GiB of free host RAM and sampled a minimum of
7.91 GiB. The process Job drained and the loopback listener closed. The final
audit recorded 30.40 GiB free, zero matching processes, services, startup
entries and scheduled tasks, zero resident comparison models and zero
rehearsal profiles. Two new firewall event 2099 records had no executable or
path match. The registry check had four inaccessible entries.

The workspace passed 1,578 tests with 677 ignored. Formatting, warnings-denied
Clippy and the optimized Windows build passed. The repeat qualifies one
frozen job-fit case. The five-case panel, repeated inputs and broader matched
document and form workflows still need evidence.

| Private baseline evidence | SHA-256 |
| --- | --- |
| Common input and independent truth | `14120e3dee0455e5ba7a0547ced9ee363eaf90e992cff6102482088975eda441` · `5da226758d56f2514846f86c032186fe4b7c1953eb4a552390985245f1598f6f` |
| Matched grade and call trace summary | `a6d6387f07fe311d13efa567a068cc3b52af4c825d92c8b0f2a99b0afb1d637e` |
| Native source controller and independent grade | `905e226dea6cc5e16c654bf0659bb7aeb77188ae430da8e65c4984bea482e9ce` · `536311e60bd1c2e590c0a23290737ebf361835a7b539c76c52c8a524c41afe9a` |
| Comparison source controller and independent grade | `6ab22acd6eeb38dbaf79876fd92018fea9b4e1aa2f383529e5957bd87265f22f` · `77c498e7fcbe208f07a3b61adb40a5f5248b539ba271a7534aa05dbc8fe6d1ba` |
| Comparison runtime and teardown | `36ee2ccf89458e7b2f134c3675c66f6870347ba347ff2a8edbe8ea927c641e84` |
| Closing host and firewall observations | `b52524de00fed1819e8eaadac66f890f5404fffa738becb0e3b6fe85bd049c7c` · `9b08067e2a03c3120a9a78bb619a38613effcd1a4e8c3f16c86584bbf415da50` |

| Private repeat evidence | SHA-256 |
| --- | --- |
| Source-bound tests, lint and build | `6a4129d34a4ce3c5067d20f26584a9edb95f37765f91b7ae7a4fc56e48e5d15e` |
| Replay controller and independent grade | `df1966ce544e6a9fc27b59582c7d1af3dfc1139e7d6ed67cc23b6085d1bb4796` · `b85f4ad3d26a3a2ee90ecb61e4cd1d0659f505cd8653e94d0418987867859612` |
| All eight native call records | `3e8519c9e9eb1615aa39b0d923cd8827036fbbeb5d8ad80f1148b3cbb700a2d4` |
| Closing host and firewall observations | `0e743a5fffb4d4114b3b076389d5915791498133c1b1a41bb586391200863240` · `e86fbc48c7c58e1fd9eb939307d89a5826af63fd39c4e38b479d3a110333a34c` |
