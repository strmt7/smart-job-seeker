# Native saved-history field advice

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Selected-entry, automatic-entry and form-wide history advice use the
configured llama.cpp profile. All three use the same background slot and
owned runtime. The model identifies the requested section, period and
component. The app resolves proposals against checked saved records and
binds them to the source, job, profile and inspected fields. The form-wide
path still requires its separate semantic answer check before proposing a
value.

The model task has a ten-minute execution budget. The form session stays
open for at least that interval. The form-wide planner keeps its existing
time and call budgets. Cancelling the task interrupts its native request and
retains only already checked
form-wide proposals. A cancelled single-entry result is withheld. Changing
the review session or its bound inputs invalidates the result. The slot
releases its inference lease after native cleanup and before publishing its
terminal state.

## Headless API qualification

The opt-in test served the normal history request handlers with the existing
[fictional repeated-section form](../../apps/web_app/tests/form-career-repeated.html)
in an AppContainer browser. The local model ran on `Vulkan0` through llama.cpp
`b12631` with Qwen 3.8 27B `UD-Q3_K_XL`, 65,536 tokens and `xhigh` effort.

| Case | Observed result |
| --- | --- |
| Selected record | Returned the exact saved employer, job title and year-month. All three source digests matched. One verified completion. |
| Automatic record | Chose the explicitly current checked employment entry over the prior record and unchecked entry. Returned the same three exact values and source digests. Two verified completions. |
| Whole form | Returned four correct suggestions spanning current employment, prior employment and education. All four passed the semantic check. The referee field remained for manual review. Two verified completions. |
| Sensitive field | The salary field was refused before a history task started. |
| Profile change | Cached suggestions became inaccessible after the checked history changed. Restoring the earlier profile did not restore the stale result. |
| Cancellation | A cancel request from the wrong session was refused. The owning session stopped the batch after its first model call started. There were zero verified completions, zero proposals, and three deferred fields. The runtime reported verified shutdown. |

The first run passed the selected and automatic cases, then stopped because the
batch fixture included salary. The second run checked that refusal separately
and exercised the eligible mixed batch and cancellation. The two runs used the
same production executable, model artifacts and HTML. The only source change
between them was in the opt-in test. The browser took no fill or submit actions.
This qualifies three modes on one fictional form. Held-out layouts and matched
Ollama comparisons remain open.

## Build and host observations

The Windows build and warnings-denied Clippy passed. The focused history and
advice checks passed 58 and four tests respectively. The workspace passed 1,541
tests with 663 ignored. The model and browser tests ran in the opt-in checks.
Build and final native receipts were bound to 762 source files.

The first run took 212.837 seconds and the batch repeat took 203.760 seconds.
Across 822 samples the minimum available host RAM was 15.33 GiB. Peak test Job
commit was 16.82 GiB. The closing audit found 32.89 GiB available and no matching
workers, scheduled tasks or startup entries. It found no resident shared
models, temporary model profiles, browser recovery receipts or new firewall
event 2099 records. The Windows service query was unavailable. Registry
inspection found no matches across 889 service image paths and 241 service DLL
paths, with four inaccessible keys.

| Artifact | SHA-256 |
| --- | --- |
| Windows development app | `1fb79dd40fb055de67cd04a92e178ee8a875fe7ad876ea5dad8dd733a9db4818` |
| Fictional form | `c080bb864d2206e183f812d72abc4258bdd41153bc458a495eb939884e1d7082` |
| First qualification executable | `75496ca8258794112720d6d46546cc037f51505ae690e71f2c33c7a4d2ae3e5f` |
| Batch qualification executable | `12dd0ef995df58a1386eaef8467011573c544e7af2296e112f0e02e5a0aff9d1` |
| First native log | `15c601a3fc7abe81a7a72ffb22e01a85791cfbe1df6fb39022c0eeb427efffa8` |
| Batch and cancellation log | `3c0c8543256a13acb71ddbab3cdf1062e1c34b48580f22e6aea6afe9ba0253bc` |
