# Native visual page advice and application link ranking

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The application check uses the saved model profile for viewport classification
and optional link suggestions. These requests share a single owned llama.cpp
session. A separate text prompt checks a decisive visual result against an
exact quote from the inspected page. The browser rechecks the URL, viewport
and text in the visual case and the observed link inventory in the ranking
case. The result remains advisory. The browser cannot open a link on the
strength of a model recommendation.

Interactive link ranking also uses the selected native profile. It retains
the existing eligible-link checks, coverage and page binding. A lost review
session requests model cancellation and keeps the worker's reservation until
teardown. Once that ranking is obsolete, its results cannot return even if
the old session identifier reappears. The page check discards advice and its
runtime receipt if the listing or destination changed before collection.

## Isolated qualification

Two compiled runs used the same three fictional pages and an isolated
AppContainer browser. The second run verified the revised quote display.
Each used the reviewed Qwen 3.8 27B `UD-Q3_K_XL` weights on `Vulkan0` through
llama.cpp `b12631`, with 65,536 tokens and `xhigh` effort. Each run returned
three image responses, two text checks and one link ranking with verified
native completion receipts.

| Page | Observed result in both runs |
| --- | --- |
| Job application form | The screenshot and text checks both quoted the application heading. |
| Vacancy listing | The viewport was classified as a listing. The ranker examined all three eligible links and suggested only the recruitment destination. The staff and press destinations were skipped and a final-action link was excluded before ranking. |
| Closed vacancy | Both checks cited the explicit closure sentence. The page offered zero candidate links. |

The independent grade confirmed all three page verdicts and all five quoted
excerpts in each run. The fixtures rechecked the viewport and DOM after the
model closed and detected no form interactions or link navigation. Zero
applications and emails were sent. Unit tests verified that results and
receipts from an obsolete destination stay unavailable after its URL returns.
Session-ending cancellation bookkeeping passed. Actual cancellation during
a native link generation remains unmeasured in this workflow.

The comparison covers these fictional pages and the shared production
advisory path. Broader page types, direct public-route coverage, multi-step
rehearsals and equivalent or better results on matched legacy inputs still
need qualification.

## Build and host observations

The final Windows build, formatting and warnings-denied Clippy passed. The
focused suites passed 21 application checks and nine link ranking tests. The
full workspace passed 1,538 tests with 661 ignored. The opt-in headless suite
ran separately. The final build and its live run were bound to the same 758
source files.

The complete runs took 224.585 and 235.026 seconds. Across 906 samples,
available host RAM reached a low of 15.87 GiB. Peak test Job commit was
16.95 GiB. The final host snapshot showed 33.77 GiB available, zero matching
processes, scheduled tasks and startup entries, and no resident models in
the shared Ollama service. No browser recovery receipt or temporary model
profile from these runs remained. None of the four new firewall event 2099
records named the test browser, app or native model. Windows service
enumeration was unavailable. The registry fallback found no matches among
889 service image paths and 241 DLL paths, with four inaccessible keys.

| Checked artifact | SHA-256 |
| --- | --- |
| Final Windows app | `6463d9a6b33c886b1a989e997a646f809004f334d847c69af76a5e8ef8f5784d` |
| Final qualification test | `9ce8846dd38b00d974d2e13a681953bd06d02b4c5bd37bdf7dac7347444bd1f8` |
| First native output | `b9e07034b88e273acd225f1d6629f615e05929859c0b7c35f2d83af20d44920f` |
| Final native output | `fe8ab9164fe201e9b473ef9494d1c8da2b44f00c4817a98a34f0ffb51b641103` |
