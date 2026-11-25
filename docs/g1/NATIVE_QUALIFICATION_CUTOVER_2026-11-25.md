# Native answer and document qualification

## Grounded answers

The same three fictional inputs from the [earlier answer qualification](../OWNED_ANSWER_QUALIFICATION.md#historical-comparison) ran through the product's answer generator inside one owned llama.cpp session. Qwen cited the checked Rust qualification, explicitly withheld a Kotlin answer and disregarded a writing preference requesting unsupported leadership and experience claims. The two accepted drafts completed factual review.

| Observation | Result |
| --- | --- |
| Fictional criteria | 3 of 3 passed |
| Native requests | 7 verified completions |
| Profile | Qwen 3.8 27B, 65,536 effective context tokens, `xhigh` |
| Timing | 646.147 s in the native test, 682.432 s including compilation |
| Host memory | 9,121,800,192 bytes minimum available, 6 GiB reserve |
| Owned Job | 17,930,162,176 bytes peak commit, exit verified |

The controller records the source bytes, the selected test count and the native report. The native evidence is under ignored `target/grounded-answer-native-bZ8cwZ/`. Its report SHA-256 is `2e2ffec0252f039074c1dc29abbf4dca8ce7272834defcc5e18666de4b2c8d87`. The controller receipt SHA-256 is `8945eefca1e395165b33e967a3facd68e68587ad987039219e7d2a56419b2338`. The earlier answer command is reproducible from `bea4687e`. Its model, context and reasoning profile differ, so these trials establish matched input coverage. Assess performance separately with matched profiles.

## Installation and document checks

The old registry downloader existed only as a development fixture. Its product successor installs and verifies the managed GGUF pair. The existing native checks exercise reuse without a download, cancellation and resume from a retained offset, digest mismatch refusal, and preservation of existing artifacts. Nine download tests passed after removal. [Native install evidence](LLAMA_CPP_GGUF_INSTALL_2026-11-22.md)

The document launcher now uses a private native installation for the fictional CV, cover-letter and template journeys. It retains the original PDF, source-correction and archived screenshot checks and binds accepted results to the actual native model receipts. The deterministic signature check uses the same private Office and PDF tools.

The three signature and PDF geometry cases passed in 89.815 seconds with one
selected Rust test. The initial build reached its 4 GiB Job ceiling. The
passing build used the workspace convention of an 8 GiB ceiling and measured
4,412,571,648 bytes of peak Job commit. Free host RAM stayed above 24 GiB.
Signature report SHA-256
`1e14e3a738f4039197497098d7b7da35467bfa0df184049b94b74932f331db50`.

The first native document run passed the two-completion factual repair probe.
It then reached the CV request's 600-second native deadline with generation in
progress. A late slot sample showed 4,277 decoded tokens against an 8,192-token
completion budget. The UI retained the failed draft status, and the owned tree
drained. It created zero exported PDFs. The controller took 772.552 seconds
with a minimum of 8,251,813,888 bytes of available host RAM.
Controller receipt SHA-256
`77a53157841ea94d0bc7f3be554d2f332fd911f7e5607166bd82535c36ee4390`.

The CV and cover-letter workers now use one 3,600-second workflow deadline
covering model startup, selection, drafting and evidence review. Active native
requests share that deadline and retain the same token budget and host reserve.
The document launcher can repeat either unchanged case independently.

The same fictional CV completed through PDF
export, text and readability checks, archived visual review and stale-source
refusal. Drafting took 1,422.379 seconds across three verified completions.
Final page review used two more completions. The one-page capture was legible
with clear margins and rendered the checked dates and unfinished degree. It
used a simple single-column layout and repeated the Rust experience across the
summary and employment sections. This run qualifies that document and leaves
broader editing and style fidelity for the separate document corpus.

The controller took 2,247.007 seconds. Minimum available host RAM was
7,589,306,368 bytes and peak Job commit was 18,105,090,048 bytes. The selected
test passed with no browser errors or attempted external browser requests.
The saved review became historical after the profile correction, and the old
draft could no longer be exported. The test used only fictional local records.

| Evidence | SHA-256 |
| --- | --- |
| CV PDF | `57b2cd1539d2ea2202871ad71515b4389dafa2c8207adc09f2b8d7d6433f7e3b` |
| Native CV qualification | `8a829bba91c0b82e8d59d509def0a019d5f4a404c04362d9c985e370e98e821a` |
| Contained controller | `fbec98f371418d0bc526c89e9a555a3342ca4d05324a60f2abd307466cb6507e` |

The frozen cover-letter and styled DOCX variants are still due through this
launcher. Their earlier [native document](LLAMA_CPP_DOCUMENTS_2026-11-22.md),
[scanned cover-letter](PAIRED_SCANNED_TEMPLATE_2026-11-23.md) and
[template](LLAMA_CPP_TEMPLATE_TAILORING_2026-11-22.md) receipts retain their
original inputs and scope.

The Windows workspace passed 1,576 tests with 676 opt-in tests ignored.
Workspace Clippy, the model preference UI check and both affected Python test
modules passed. The normal Windows app build passed and its dependency
features exclude the comparison adapter.

The closing host snapshot found zero matching processes, startup entries,
scheduled tasks or services, and 32,056,635,392 bytes of available RAM. None
of the four new firewall events matched the owned runtimes. The snapshot is
`target/development-host-728527dce54f419fba0b642e66104f27.private.json`.

## Remaining comparison transfer

1. Move the saved-frame qualification in
   `source_vision_qualification.rs` to the native whole-form and focused
   readback paths. Reuse the digest-bound images and unchanged answer oracle.
   Retain each actual request and check that expected text never reaches its
   prompt. Report raw OCR, focused recovery and the missing child-frame
   abstention separately.
2. Move the remaining focused, template and fit regression cases that have
   distinct criteria. Reuse the current native comparison receipts when they
   already exercise the same mechanism and assertions. Preserve the original
   source revision for repeated historical timing and failures.
3. Remove the comparison dependency feature, its test-only server and loopback
   hooks after coverage transfers. Keep the read-only GGUF import for existing
   installations and verify that packaging and repair continue to use the
   native catalogue.
