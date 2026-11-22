# Native listing extraction and source verification

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The listing inspector handles complete `JobPosting` data without a model.
For missing or incomplete structured identity, it uses the saved llama.cpp
profile. Listing interpretation, vacancy and closure classification, role
review and employer auditing share an owned runtime with a bounded lifetime.
Exact-excerpt validation and the existing manual-review decisions still apply.
The old extraction fixtures are available for matched comparisons.

Before associating the result with a capture, the inspector verifies that
the captured page text contains the same bounded sample. It also checks
the selected section and the parsed structured posting again when those
sources affect the interpretation. A mismatch asks for a fresh inspection.
The saved provenance carries the sample digest, its bound and the verified
runtime receipt within the existing archive limits. This binds the observed
text used by the model to the capture. Hidden or omitted content can still
affect interpretation.

## Isolated qualification

The opt-in test ran the production inspection function in an AppContainer
browser with two existing fictional pages. The fixture supplied the browser
and local source files. Public navigation and DNS were outside this test.

| Source | Observed result |
| --- | --- |
| [Complete structured listing](../../apps/web_app/tests/structured-listing.html) | Parsed the title and employer and captured the page despite invalid model settings. The result had no inference receipt. |
| [Incomplete structured listing](../../apps/web_app/tests/partial-structured-listing.html) | Recovered `Research Engineer`, `Example Lab` and `Berlin` from page text. The separate employer check quoted the hiring sentence. It classified the page as a vacancy and preserved the description and `EX-123` from matching structured data. |
| Capture binding | The saved text matched its model-input digest, and the archive metadata carried the verified runtime receipt. A focused unit test refused changed or unavailable text and distinguished a complete sample from a truncated prefix. |

The fallback used the pinned Qwen 3.8 27B `UD-Q3_K_XL` weights on `Vulkan0`
through llama.cpp `b12631` with 65,536 context tokens and `xhigh` reasoning.
It recorded five verified completions and verified native teardown. The
browser activated zero links or controls. The test sent zero applications
or emails. This evidence covers one structured and one hybrid posting.
Held-out layouts, live publication changes and paired Ollama comparisons
remain open.

## Build and host observations

The Windows build and warnings-denied Clippy passed. The focused inspection
checks passed 56 tests with 29 ignored. The workspace passed 1,542 tests with
664 ignored. The opt-in native test passed separately. The final build and test
were bound to the same 763 source files.

The isolated run took 259.167 seconds. The minimum available host RAM across
512 samples was 15.46 GiB, and peak test Job commit was 16.91 GiB. The closing
audit found 33.22 GiB available. It found no matching workers, scheduled tasks
or startup entries, no resident shared models, no temporary native profiles
or browser recovery receipts, and no new firewall event 2099 records. The
Windows service query was unavailable. Registry inspection found no matches
across 889 service image paths and 241 service DLL paths, with four
inaccessible keys.

| Artifact | SHA-256 |
| --- | --- |
| Windows development app | `e88f6d421c9cde2ff2c4e0b4cffcbb04329a1bdd7745bbbe5a20dc6ccb40f5c3` |
| Qualification executable | `4959c17bebb1fc64e24d6e1dc46ac19ae434e52e4948a3bfe9b15bf4937ab83c` |
| Structured source HTML | `b96458a1900e851dd5ccdac25dc7ace9816dc8d914718644bc6630a4b3384d22` |
| Hybrid source HTML | `978c35e165b5cf0d2dc2722c2f41835a5094372f96eade9bed332e15db3fe735` |
| Native qualification log | `c01ae486e993ae18713d9565beb909a2df70c22d95c3999ddba0618b022e4a27` |
| Interpreted text sample | `3862249a487f0a0e8f73d040bfbf5354021df3412e6936d120040f24c780bd6c` |
| Hybrid listing capture | `d857054d9e0eececfc7ff4cf71ffce2dbb89c91af0ae785bfb006f4907e62a01` |
