# Grounded DOCX edit and PDF export

21 November 2026 · [Template behavior](../TEMPLATE_TAILORING.md)

The fictional test uses a styled one-page CV and a saved vacancy with a
requirement late in its text. The app bound the exact requirement to the
original template passage using the full listing hash and a literal byte
range. Both drafting and wording refinement received that requirement after
the wider description was trimmed. The candidate's original template
supplied the evidence for the resulting claims.

The app verified the binding again when queuing the edit. Its actual
Office converter exported a PDF and its application record retained the
exact PDF hash, original template hash, full job posting and quoted
requirement. The original name and unfinished degree remained in the PDF.
An independent extraction checked the revised sentence. The rendered
page had zero clipped characters and zero overlapping text pairs. Qwen
then transcribed the name, heading and updated sentence directly from the
rendered page. All three matched independently expected values. The page
image was also inspected directly.

This evidence spans three runs. The original 32,768-token run produced the
retained plan before its host session stopped. The 65,536-token run verified
that plan and generated the rewrite and first PDF. Its visual test called
the shared-runtime entry point with the owned port, which correctly refused
the request before any vision generation. The final run verified both retained
artifacts against the current inputs, re-exported the PDF and used the
owned vision path. The re-export produced the same rendered image bytes.

The rewrite, style, factual cross-check and visual transcription used the
private Qwen 3.8 27B runner at 65,536 tokens and `xhigh`. The visual check
processed 1,193 input tokens and generated 175 tokens with separate thinking
and a natural stop. The final run confirmed runtime shutdown and cleared
its private model namespace. The broader corpus still needs cover letters,
scanned PDFs, multi-page layouts and multilingual material.

Private evidence is under `target/qwen-32k-pdf-handoff-78810e22/`.

| Retained artifact | SHA-256 |
| --- | --- |
| Native plan | `bf24486987432833c0f53bf6f6cf598139be8d16c43844972b487b56e3f26faf` |
| Native rewrite | `32039489ab91710476adb59d9cb008dda0a4d1382b0eaedb326d3569f8f704c8` |
| First 64K proof, visual binding failure | `b162840d59977b112beac2312047cf78360579335e876f20152f3d6591614d83` |
| Final source-bound result | `cc05ffa0ec38be7fea225705ea0549a499294f40af9ea2a87e3e00fad989e207` |
| Final PDF | `fb4463f87df946fc6ce47c45065895b8ef413d5482c14aba65b480e4d98d16ca` |
| Rendered page | `9a1c668bba00db3018187d27105c6c9b9d47367e04e38256932ba7a1a85a855c` |
| Native visual request and response | `ece5874836882d1611bc556a1615ef46de4f79005913b528f89efb2f8a623401` |
