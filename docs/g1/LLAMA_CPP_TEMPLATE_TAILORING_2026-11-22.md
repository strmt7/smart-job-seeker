# Native template tailoring and PDF transcription

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The standalone PDF transcription, template planner and passage rewrite
workers now use the selected llama.cpp model. The crop and scanned-template
drafting paths use the same strict transcription schema and page identity
checks. The app retains the PDF hash, page, region, image and uncertainty
in the standalone transcription result. Transcription is advisory and
does not create candidate facts.

The planner reserves framing and the admitted completion budget before
building passage batches. Its verified context comes from the owned model
endpoint. Exact job excerpts stay bound to the original posting and reviewed
replacement through the existing editor. Plan and rewrite results carry the
profile receipt after the runtime exits. The fixture provider remains
available for comparison.

## Native request deadline

The first template plan expired after 322.400 seconds end to end. The
completion itself reached the 300-second request deadline. It returned a
failure and released the runtime. The revised document profile reserves
8,192 completion tokens and 600 seconds for each native generation. The
template planner also checks its 15-minute workflow deadline during native
requests. The previous 4,096-token profile for fit and answer drafting
continues to use its 300-second request deadline. Profile receipts now record
both limits. The configured context is 65,536 tokens and the native renderer
selects its highest advertised setting, `xhigh`.

## Standalone scanned-page crop

The first compiled-app run transcribed the two lines of the bottom half of a
fictional image-only PDF in 79.684 seconds. Its cropped image and an
independent rendering of the whole source page confirmed the scope. The
transcription matched both lines exactly, excluded the top qualification
and did not report uncertainty. The bounds checks rejected an unavailable
region and a page number beyond the 50-page limit. Polling the completed
task again returned the same result. The stored input retained its exact
hash.

## Exact requirement context

The plan retried against the unchanged workspace and completed in 304.653
seconds. It considered all eight original passages in one batch and chose
the measurement-tools experience. The model returned a literal quote but
left out the preceding `Required` label. That result failed the frozen
requirement-coverage check.

The planner now extends a unique, verified quote to the surrounding source
sentence when the sentence fits the existing evidence bounds. The passage
writer applies the same check after verifying a retained plan against the
current listing, template and context. The excerpt remains an exact slice
of the listing. The digest covers the expanded text and the byte offset
identifies its actual position. Tests cover a preferred qualification with
a geographic qualifier, byte-offset validation after expansion, and the original
quote when the surrounding sentence exceeds the evidence budget.

## Grounded rewrite and export

The final rewrite run reopened the same workspace and reused the retained
plan from the preceding native run. It verified the plan against the saved
listing and restored the full requirement before generating the replacement.
Qwen produced a concise first-person description preserving the measurement
tools, Rust and operating guides. The factual check completed with zero
unsupported claims. The rewrite took 314.760 seconds. Export took 12.354
seconds and matched the DOCX text. Independent extraction confirmed that
exactly the chosen paragraph changed and the final PDF preserved all text.

The archive retained the exact PDF, original DOCX and job ad. The verified
requirement began at UTF-8 byte 3,171 of the complete listing representation.
The export refused a changed replacement and an unreviewed request. The
rewrite refused an altered quote offset. Changing the writing preferences
made both the retained plan binding and the saved suggestion stale. The
archived PDF preserved its content after that correction.

## DOCX formatting and direct PDF edits

The first export retained the original name, headings and employment line,
but lost the bold formatting on an unchanged phrase inside the edited
paragraph. The earlier Ollama comparison export had the same defect.
The editor now aligns exact words across the passage and updates each
affected Word run separately. This preserves matching internal text and
the existing style of the paragraphs and package parts around it.

A fresh workspace applied the same accepted wording as a reviewed edit.
This isolated the deterministic editor change from model generation.
Export took 19.464 seconds. Both original bold runs survived in the DOCX.
The targeted phrase also used a bold font in the final PDF. Independent
extraction found identical wording in both PDF exports. The original
document and every DOCX package part outside `word/document.xml` retained
their exact bytes.

The compiled editor also applied two changes directly to a one-page
editable PDF in 1.059 seconds. Independent extraction matched the full
expected line. Both test exports and their original job ad were present
in their respective records. The PDFs were legible in separate headless
renderings. The independent renderer emitted missing display-font notices
for `Symbol` and `ArialUnicode` across the two renders. Broader font and
layout coverage remains open.

## Build and host observations

The canonical Windows build, formatting, warnings-denied Clippy and all
1,538 workspace tests passed, with 659 ignored. Focused checks passed 2
transcription tests, 25 template tests and 14 editor tests on the applicable
builds. The final compiled build matches the styled edit and direct PDF
receipts. From the successful native rewrite build, the only compiled
source change is the deterministic DOCX editor and its regression test.

During model work, 66 samples each from workspace state, storage status
and application-record requests completed within 26 ms on the fictional
workspace. The lowest sampled available host RAM was 15.86 GiB. The
closing snapshot measured 33.91 GiB available and no matching processes,
startup entries or tasks. The Windows service query was unavailable.
The registry fallback found no matching service paths among 889 readable
image paths and 241 service DLL paths. Four keys were inaccessible.
Two new firewall event 2099 records appeared during the checkpoint. Neither
matched its runtimes. Every test Job drained and released its listener.
The borrowed Ollama service reported zero resident models at closing.

There are no retained native model profiles from this round. Automatic
approval review blocked deletion of 14 empty test scratch directories
under its policy. All application and email send counts were zero.

## Remaining qualification

These controlled runs establish crop accuracy, job-quote binding, factual
rewriting and preservation of formatting on the selected fixtures. The
short deadline and original quote failures remain part of the evidence.
Representative paired runs, varied document layouts, attachment binding in
saved rehearsals and the rest of the native runtime migration remain open.
[Ollama retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

## Evidence identifiers

Local receipts are under `target/native-template-03a104a8/`.

| Receipt | SHA-256 |
| --- | --- |
| `checked-styled/build-receipt.private.json` | `a49fd2f6617377bd864f523a18b788cc305db05c9d44a6288dfa7ca93c2b8cbb` |
| `live/result.private.json` | `a443e69bdb19f5dd462bc18f478d0c8dbf90575d67a3cd1ec712abbd3221d6e5` |
| `live/independent-crop-grade.private.json` | `54f2c31426a7d34782c7f698ebc2d666821baa2cf4f45879b16ac3557532aa58` |
| `live-resumed/result.private.json` | `1a398cfe1592a6f5e8e12b7f4e4c7eda5aa32a4938b4c4c263e9636848505b9c` |
| `live-qualified/result.private.json` | `e6bc16c41edbb3d8f757894cd8fcc74acde210f53457fea05976683a9f75115f` |
| `live-qualified/independent-export-grade.private.json` | `3800b5e49d7a8a93c0c8e9cec54aab0de9798e497d56f17cfa84db82a1a5286d` |
| `live-styled/result.private.json` | `e728fbc4389f645d901a83b2f5cfc4a1b0d6a53cc99acc4a9714c87414401853` |
| `live-styled/independent-style-grade.private.json` | `cde4f1e9fd09a20e09a2275ff663351e9a95d9e360b700815df591298d51d36c` |
| `closing-observations.private.json` | `60d4a4d71895ea275c82b31a1194840ec4beb14d6d936d66743aef13207ebcb1` |
| `source-binding.private.json` | `f8989621611f29a389fb358c3d8cfa15285ca2e0d0a89e4f76e6cbda8ae14e3d` |

The closing host snapshot is `target/native-template-03a104a8-final.private.json`
with SHA-256 `4929cdc64d6b53f7006aecce0b5d4181aa48b242ec915cfec7c695f15065d6d2`.
