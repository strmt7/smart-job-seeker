# Paired job-fit scoring qualification

2026-11-23 · R01 and R08 · Windows x64 · Local inference

## Case and independent grading

The frozen fictional district-heating role specifies a minimum experience duration, two valid report languages, a current driving licence and a preferred reconciliation skill. The candidate has less experience than the minimum, has written reports in one accepted language, provides only unrelated driving-course evidence and describes the reconciliation work using different words. A separate unrelated fact tests whether the worker selects evidence on meaning. No employer, form or application endpoint was contacted.

The evaluator expects the duration conflict, supported language alternative, unknown licence and supported preferred skill. It checks the quoted requirement and actual candidate evidence independently of the score. Three required items at weight 3 and one preferred item at weight 1 yield supported, unknown and contradicted weights of 4, 3 and 3. The current deterministic rubric then gives 55% with a 40–70% range. One valid and five invalid outcome controls verified that the evaluator refuses absent or duplicate criteria, a wrong numeric score, an asserted unknown licence and the wrong supporting fact. The eligibility requirements stay visible in the rubric.

This method uses job-related competencies linked to specific work and freezes the expected judgments separately from the test input. These practices inform the assessment procedure. No claim is made about employer hiring outcomes from one fictional comparison. [OPM job analysis](https://www.opm.gov/policy-data-oversight/assessment-and-selection/job-analysis/) · [NIST TREC evaluation collections](https://trec.nist.gov/howto.html)

Input SHA-256 `14120e3dee0455e5ba7a0547ced9ee363eaf90e992cff6102482088975eda441`. Independent truth SHA-256 `5da226758d56f2514846f86c032186fe4b7c1953eb4a552390985245f1598f6f`.

## Native completion handling

The first installed native run stopped after 144.8 s in the assessment phase with `token/VRAM budget exceeded`. It saved no score. The first run used the standard allowance of 4,096 completion tokens. The generic message combined length stops and resource-budget errors. The retained baseline did not expose the raw stop reason. The app and process tree closed and released the listener.

Job fit now uses the existing extended native allowance of 8,192 completion tokens and a 600-second request timeout. Context remains 65,536 tokens, with the same `xhigh` reasoning and 6 GiB RAM reserve. A verified native `length` stop is treated as incomplete structured output and enters the existing bounded repair path. The truncated reply cannot supply a grade. Resource or invalid token-accounting failures remain separate. Native and comparison workers run the production scoring and save/read handlers in isolated workspaces.

## What the paired assessment revealed

The two engines completed and saved an assessment under the same scoring code after the native budget change. Both kept the licence unknown and linked the correct French-language candidate fact. Both left the reconciliation requirement unknown after an independent check. Both displayed the language alternative without its report-writing scope. The validation rule also discarded the shorter experience total because the candidate had stated a positive number instead of using explicit negation.

| Run | Time | Score and range | Criteria | Independent verdict |
| --- | ---: | --- | ---: | --- |
| llama.cpp with standard completion allowance | 144.8 s | No saved assessment | 0 | Runtime budget error |
| llama.cpp with extended completion allowance | 320.314 s | 65%, 30–100% | 4 | Failed the frozen rubric |
| Private Ollama before scoring corrections | 1,193.914 s | 78%, 56–100% | 6 | Failed the frozen rubric |

Ollama's audit added the experience scope and report-writing task again as separate criteria. This changed the denominator and inflated the headline percentage. The correction keeps an explicit minimum attached to the experience it measures and keeps applicable language and other qualifiers attached to the required work. The audit receives the same instruction when deciding whether an item is missing. The arithmetic remains the existing `criteria-v2` rubric.

A complete declared experience total can now proceed to independent contradiction review when it falls below a unique minimum in the same scope. An isolated project duration, an unrelated skill or a lower bound still cannot prove a shortfall. The verified original listing must confirm the scope and the independent model must agree. The work also repairs the distinction between a bullet marker and a duration range when rejecting ill-supported positive claims. The assessment input revision changed so stored results using the old judgment rules become stale and retain their prior review evidence.

## Installed retest

The corrected llama.cpp build saved and reopened a four-criterion assessment in 341.285 s. It confirmed the experience shortfall, preserved the full report-writing and language requirement, and kept the licence unknown. The requirement audit completed without adding a criterion. The result displayed a possible conflict. Three of four criterion checks passed. The independent review still left the preferred reconciliation evidence unknown, yielding 50% and a 30–70% range against the expected 55% and 40–70%. The complete frozen case remains unqualified.

The installed runtime verified six native completions on Vulkan with llama.cpp `b12631`, 65,536 context tokens, `xhigh` reasoning and the 8,192-token completion allowance. Its 302 RAM samples recorded at least 14,192,996,352 bytes free, above the 6 GiB reserve. The outer Job peaked at 17,915,461,632 bytes of commit. The controller observed process-tree exit and listener release. The paired Ollama session also verified its native PID exit, port release and namespace removal. Its effective context was 65,536 tokens and its reported reasoning setting was `xhigh`.

The canonical Windows build and workspace Clippy passed. The workspace passed 1,564 tests with 669 ignored. Closing checks found no matching processes, scheduled tasks, startup entries, temporary profiles or resident Ollama models. Free physical RAM was 32,365,424,640 bytes. CIM service inventory was unavailable. The registry pass found zero matching service paths and four inaccessible entries. All six new firewall records were unrelated blocklist updates. No applications or emails were sent.

The first documentation capture refused the default interpreter. The Python 3.13 retry captured both preparatory sources successfully. The source receipts and all model outcomes remain under ignored `target/paired-fit-15054526/`.

| Retained evidence | SHA-256 |
| --- | --- |
| Shared application test driver | `f481d1ee0c7e5fa7eaa253b1d8d971bb590cd20d28f39a651ff921b090160053` |
| Native budget failure | `a65a19550ed9da0a3c6cc7a711360dc0977621522430d50cf50beab39d9524d0` |
| Native result before scoring corrections | `10abc411045f1c211509fa5b4ac198f90ffb7c1fb62ed97730a1019296149eff` |
| Ollama result before scoring corrections | `1a176831ec8721c331d4a2183458799b448705e295c482ac692fc2118dd1784a` |
| Ollama source and lifecycle receipt | `346702828441b5b66c40b44d5f7da48df8bb181ea76201d186e56ccc4d476cd7` |
| Corrected native result | `7dc4df5c0a544db70b221fc36f076289abfb386408d45f78bc58248ec79daa1d` |
| Corrected native controller and source binding | `3b0e1445f5d55a6c717be32358283e6e0e7600af4cd868306e678ee455798e65` |
| Corrected source build, lint and tests | `19ebe67e2eb2d4b553123b4bdf5d8e8942b5b51fdeaa86d43e2003afb68c7361` |
| Corrected private install package | `35728eca76a931f1d417d7099ab03c9f63894434bf1b684740adcc613a572067` |
| Closing host snapshot | `89d2e6f0bc1400272fb66dd66d743cd30e3efd09c5bba720398c46e2c6ffcb12` |

The retest qualifies the scoped experience shortfall and criterion grouping on this case. It leaves semantic paraphrase review, repeatability across a frozen panel, and a matched Ollama run on the corrected scorer open. Ollama mechanisms and assets remain through those gates.
