# Native mapping after application navigation

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

Reviewed link navigation and rescanning use the same configured llama.cpp
mapping stage as initial form inspection. They apply the current field scope,
profile and reviewed lessons. The worker verifies the destination and control
inventory after mapping. The status route checks the page again before returning
suggestions. Earlier fields and attachments remain review evidence, and the
new inspection gets its own session and empty list of completed fields.

The browser is transferred through the same timed handoff as initial form
inspection. When the result expires or the app stops before collection, the
worker closes its browser. A failed handoff keeps its pending marker until the
workspace saves a manual-review flag. Verified model receipts are recorded with
current mapping evidence. The legacy adapter remains available to its test
fixtures for matched comparisons.

## Headless qualification

The opt-in test uses two fictional HTTPS documents in the offline replay
archive. It captures the first section with a known value, opens the second
document inside the AppContainer browser and calls the production rescan and
status handlers. The second section has separate applicant and referee email
fields with the same label. The profile supplies an applicant name and email.
The test expects a fresh inspection session, two scoped suggestions, four
blank browser values and the previous section's record.

The first archive was refused before inference because its no-Origin response
variant lacked the corresponding `Vary: Origin` header. The corrected replay
ran the native model and returned the expected two suggestions. The test then
stopped when it used the filled-field constraint validator to check an empty
required input. The final qualification uses the value snapshot for that check.

The final run used llama.cpp `b12631` on `Vulkan0` with Qwen 3.8 27B
`UD-Q3_K_XL`, 65,536 tokens and `xhigh` effort. It recorded one verified model
completion and verified runtime teardown. The production executable was
identical across the last two runs.

| Check | Observed result |
| --- | --- |
| New section | The app issued a new session and proposed only the applicant name and email. The referee email stayed in manual review, and the unsupported portfolio field received no suggestion. |
| Prior section | The earlier field, reviewed value and capture stayed available for review. The list of completed fields for the new session was empty. |
| Capture and browser state | All four fields in the new section were still blank. The attempt event carried the same inference receipt as the status response. |
| Abandoned result | A second rescan used a short test lease and the model-free fallback. The uncollected result expired, the worker confirmed browser closure, and the workspace replaced the pending marker with a durable review flag. |

The browser replayed two archived GET documents. It refused two unmatched
requests and served zero non-read responses. The test sent zero applications
or emails. This qualifies one two-page rescan and an expired handoff. Reviewed
link opening shares the mapper and delivery path. Its public navigation,
saved-form rehearsals and matched Ollama comparisons remain outside this run.

## Build and host observations

The Windows build and warnings-denied Clippy passed. The focused navigation
and initial inspection suites passed 15 and 21 tests. The workspace passed
1,542 tests with 665 ignored. The opt-in replay passed separately. The final
build and test were checked against the same 764 source files.

The final run took 78.735 seconds. Across 155 samples the minimum available RAM
was 15.09 GiB. Peak test Job commit was 16.78 GiB. The closing audit recorded
32.76 GiB available, no matching workers, tasks or startup entries, no resident
shared models, and no temporary model profiles or browser recovery receipts.
Six firewall event 2099 records appeared during the observation interval. None
matched the owned qualification processes. The Windows service query was
unavailable. Registry inspection found no matches across 889 service image
paths and 241 DLL paths, with four inaccessible keys.

| Artifact | SHA-256 |
| --- | --- |
| Windows development app | `0ed42d822e82fc859d8e4b4cf74867a24dd2de8e0a5606e523779f1a388ceb5e` |
| Final qualification executable | `a2b55564c3328512a668d21839d78f574fb6904178a3aacaa1930788882645b2` |
| Identity source | `e88d6a339a3dd3db334b2f5e75321222c91aaad8ed830c1770473eddae701fb1` |
| Contact source | `3378ca3e1df503d95c53567268a46013287eac8598c964b22923fd8d79c75c41` |
| Corrected replay manifest | `280e14eec69e2bb2a010dc8c4b850f9f7dfdb4a2043df89153f621f05fe89589` |
| Initial replay refusal | `4bc48fbe21ca1d05f45ba15f333a3550933439da2b1a59307d87de46274c537a` |
| Mapping and fixture assertion | `4a53e8a40e31ebd6ca60e26bf7351a11d84c3d8d2b7cd67bf7c4f4b2b1dcb840` |
| Final qualification log | `58052aec439707521e9556cad8287f881b82be6a87cbebc8793ca53a9e1c4772` |
