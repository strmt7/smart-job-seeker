# Native document drafting and PDF review

22 November 2026 · Windows x64 · Radeon RX 9070 XT with 16 GiB VRAM

The CV and cover-letter draft worker uses the selected llama.cpp model for
evidence selection, drafting and review. A scanned template uses the same
session for page transcription. The existing template reader, reviewed-page
checks and factual provenance serve both the native worker and the retained
legacy qualification path. Each native draft carries the model and runtime
receipt through its saved draft and PDF export record.

Final PDF review sends each rendered page through the same owned session.
The record binds the page image and geometry observations to the exact PDF
bytes, job context and model configuration. A partial or failed review remains
available for manual follow-up. Stop reaches the native request guard during
inference. The current PDF raster operation or automatic dependency setup can
finish before the next stop check.

The document session uses 65,536 context tokens and allows up to 8,192
completion tokens per request, including reasoning. The separate profile
digest includes that completion limit. The measured configuration uses
Vulkan and the CPU vision projector.
[Draft worker](../../apps/web_app/src/draft_task.rs) · [PDF review](../../apps/web_app/src/document_visual.rs) · [Owned model runtime](../../apps/web_app/src/llama_cpp_runtime.rs)

```mermaid
flowchart LR
    T[Uploaded PDF or DOCX template] --> P[Template reader and optional page transcription]
    F[Reviewed facts and saved listing] --> D[Draft and evidence review]
    P --> D
    D --> E[Reviewed text and PDF export]
    E --> R[PDF raster and text geometry]
    R --> V[Page vision and content adjudication]
    V --> A[Saved PDF, page images and review]
    N[Owned llama.cpp session for each model task] --> D
    N --> P
    N --> V
```

## Qualification method

The headless compiled app used the managed Qwen3.8 27B pair, llama.cpp
`b12631` with `xhigh` reasoning and an explicit path to the private LibreOffice
26.8.2.2 converter. The controller created a separate workspace and used a
loopback allowlist limited to document and fictional fixture actions.
The test froze the template bytes, candidate facts and expected observations
before inference. A separate Poppler rendering established the visible
text in the scanned input and the overlap in the second page of the layout
diagnostic. The scanned fixture has no selectable text.

The first layout-diagnostic run recorded the first page image and observed an
active native generation. Its controller reached its 520-second deadline
before the two-page review returned and drained the owned app and model.
The archive retained the original PDF and the first PNG with matching hashes
and stayed in manual review. Subsequent controller deadlines account for a
layout completion and a possible content adjudication per page.

## CV from a scanned PDF

The native draft completed in 532.366 s and transcribed all six frozen
visible-text checks. The three drafted sections kept the reviewed employment
dates and described the degree as in progress. The generated text contained
zero template-only names, dates or qualifications from the checks.

PDF conversion and the app's text comparison completed in 19.615 s.
Independent extraction matched the complete drafted text after whitespace
normalization. The one-page Poppler rendering showed legible headings, bullets
and text with clear margins. The native page review completed in 198.792 s.
It recorded zero clipped characters, zero overlapping text pairs and no
model issues. The model offered optional advice about the blank area below
the content. The same-model content check retained it as uncertain advice.
The archived PDF and PNG hashes matched. The local ATS readability check
completed on the same PDF.

The first materials controller stopped during the cover-letter task when a
Windows Job membership snapshot failed its count assertion. A fresh compiled
app session reopened the same encrypted workspace after the previous Job
drained. The saved CV draft, exported PDF bytes and current visual review
were recovered without running the CV model again. The controller now
validates each listed process against its Job handle.

## Cover letter from a DOCX template

The native model drafted and saved two paragraphs from reviewed history.
The letter kept the employment dates and unfinished-degree wording. It
contained zero of the template-only names and claims covered by the
checks. Its closing and signature match the generated framing and the
candidate's supplied name.

An early assertion expected the document to end at the closing line and
rejected the valid signature after it. The corrected check requires the
closing and sourced signature in order. The next app session recovered the
same stored letter. PDF export took 19.154 s. App and independent text
checks matched the saved letter. The Poppler rendering showed a legible
single page with the signature intact.

Native page review took 254.145 s. The PDF geometry check found zero
clipped characters and zero overlapping pairs. The model recorded no
issues and offered optional advice, including naming the target role in
the letter. Both saved PDF hashes and their review image hashes were
verified. A later fictional profile correction made both drafts and their
visual reviews stale, and re-export from either old context was refused.
The existing archived PDF bytes preserved both original hashes.

## Stop and retained evidence

The Stop check waited for an owned native process and a saved page image,
then requested cancellation through the normal endpoint. It saved a
partial review in 2.543 s with the matching image and profile digests.
The model process, temporary profile and listener released before the
controller accepted the terminal result.

## Two-page layout check

A second run used the same overlap PDF with a candidate name matching the
fixture and a controller deadline that covers both native calls per page.
It completed both page reviews in 785.497 s. The geometry check found zero
overlapping character pairs on page 1 and 29 on page 2. The visual model
located the two overlapping lines under the experience heading on page 2
and flagged their legibility. It raised a separate content observation about
the sparse first page, which the semantic check kept unresolved. Page 2's
optional content adjudication was unavailable, so the observations remained
in the report. The independent grader verified the expected layout result
and the archived PDF and both PNG hashes.

## Build and regression checks

The canonical Windows build and warnings-denied Clippy passed. The focused
draft and visual suites passed 26 and 15 tests, respectively. The workspace
passed 1,535 tests with 659 ignored. All 180 web UI tests passed. The live runs
used the same compiled app. The later comparator-script change requires both
the closing and the sourced signature. The actual saved draft passed that
check, and removing the signature failed it.

## Host and delivery outcome

All five app Jobs drained, released their listeners and stopped their memory
samplers. The lowest sampled available host RAM was 14.36 GiB. Available RAM
was 36.78 GiB at the closing snapshot, with zero matching processes, startup
entries or scheduled tasks. The Windows service query was unavailable. The
read-only registry fallback found zero matching image or service DLL paths
among 889 and 241 readable paths, respectively, with four inaccessible keys.
Four new firewall event 2099 records followed the baseline. Zero matched the
app or its owned runtime. The borrowed Ollama service reported zero resident
models at closing.

Two stopped test profiles remain under the ignored evidence folder from the
interrupted runs. Automatic approval review blocked their deletion under its
policy. Fourteen empty GPU compiler scratch directories also remain within
the test folder. The completed Stop and overlap cases removed their native
profiles. The qualification sent zero applications or emails.

## Remaining qualification

The CV and cover-letter results cover two fictional inputs and individual
workflow stages across app restarts. Extend the same oracle to longer and
multilingual documents and an uninterrupted multi-document journey. Verify
standalone transcription, layout-preserving template edits and the use of
exported document hashes in form and email rehearsals. Compare the runtimes
on the same frozen inputs and retain failed as well as completed trials.
Measure whole-document content review separately from page layout. The
layout fixture exposed unresolved page-scope advice and long native review
times under the high-effort profile.
The Ollama implementation, comparator and model data remain available for
that work. [Runtime retirement criteria](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

## Evidence identifiers

The app executable SHA-256 is
`8ad9b7cdbb683db40c33375f939a7ac324cef6405a4c825fa294008e56daef74`.
The native document profile SHA-256 is
`3467ef2dfa2e3d6fd03541b7e66a4459a216e73623c9c267e40da6809edf64d2`.
The files below are in the ignored local folder
`target/native-documents-5248ef1f/`.

| Receipt | SHA-256 |
| --- | --- |
| `checked-final/build-receipt.private.json` | `5bf374185c8cf4a483b8d0aaf08840aa55e32cef46added7be5cc8cd4b38e7e0` |
| `ui-final.private.log` | `8cec934a07d19e113925f7f42a549054995e31f8a0989f56b0cba2e893cab933` |
| `signature-grader-source-binding.private.json` | `d94f1578a882e15d4c36ff93bed582e6f53a8b567fabd94f36c84edd184086c5` |
| `live-documents/interrupted-archive-grade.private.json` | `ef4b0b1b67b54da814172031016dd6415ff3e6c228b89a8952316bc694eff7df` |
| `live-materials/result.private.json` | `6f26fbd44932ca339f26d51aa0b89cbbf61576e4625c4ac2ee99b7fde42611a2` |
| `live-materials/cv-independent-text.private.json` | `0a8e7fcfcbf53f4fb377ecdcbe45899bb089fdcc41752d16a34ed2f2dd5b150d` |
| `live-cover-resumed/result.private.json` | `29a9711ca2937ea3ff8dc4c2db85154a6cdd5bfa1aa290a034ae93bdda66d82c` |
| `live-cover-final/result.private.json` | `63015d0c1d9500b7d4ff498b59482aca4cae5df20659bf4e52c337775971d8df` |
| `live-cover-final/cover_letter-independent-text.private.json` | `5dc1c311c6e76ddc0bed1fda5660a43ef1baba7f5f6cda220cfe729a4bf4322f` |
| `live-diagnostics/result.private.json` | `e07adc07b1193182a899d73677a4ef1bd14b25871a54d47c90b5088a71cbbe8c` |
| `live-diagnostics/overlap-independent-grade.private.json` | `bd7364d1807c65fa593db9798373a4de5e64fce692ad25ca174bb7609d47ae99` |
| `live-diagnostics-containment.private.json` | `4547b0380e012d93fb4cd2da1adc5af8a958d019321a068573e8f343a6cb8d1b` |
| `closing-observations.private.json` | `cc02fcc56b221a6b0d245c7c48ee3d018eac0519da9980db76868158324cc2a7` |

The closing host snapshot is `target/native-documents-5248ef1f-final.private.json`
with SHA-256 `b412e3da6db167861f27bddc43b96917aa3e1c387f041dc8626ca6012f1d8b14`.
