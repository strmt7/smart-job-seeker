# Styled cover-letter edit and visual review

26 November 2026 · Windows x64 · [Runtime comparison](QWEN_DECODE_THROUGHPUT_2026-11-26.md)

The corrected fictional styled-DOCX journey passed through the compiled
document handlers and headless workspace at `4606c1eb`. It preserved the
template styling, exported a text-matching PDF, inspected its one rendered
page with the local model and rejected reuse of a stale edit after the
fictional candidate changed their instructions.

## Runtime and failure sequence

The run used the device-local Vulkan candidate and the same
`smart-jobseeker/qwen3.8:27b-ud-q3_k_xl` GGUF pair, 65,536-token context, Q8
cache and `xhigh` reasoning. llama.cpp `b12631` identified the
AMD Radeon RX 9070 XT as `Vulkan0`. Each of five producing stages reported
the same executable inventory, launch arguments, allocator environment,
weights and projector. All five reported verified native exit.

1. The first run ended before the browser opened. An 8,192-token
   content-review request returned unavailable at the ten-minute native
   ceiling, with zero verified completions. The controller ended after
   678.838 seconds, including preparation and build.
2. Production PDF review and the qualification content probe now use the
   document workflow deadline, with the same native token ceiling and
   cancellation before admission and during requests. The second run
   completed the content probe and passed the excerpt-binding checks,
   two rewrites, edit, export and local visual review.
3. The second run failed when its final diagnostic polled a plan whose
   ten-minute status record had expired. The compile-time route fixture
   returned the expected expiry error for that record. The revised harness
   requests reuse of the exact earlier nomination at the local suggestion endpoint
   after changing the profile, which tests use-time evidence validation
   directly. The focused Rust test passes on the same route without native
   generation.
4. The corrected full harness passed. Each producing stage verified native
   exit. All five stages identified `b12631` Vulkan on the RX 9070 XT with
   65,536 context tokens, Q8 cache and `xhigh` reasoning. Request budgets
   differ between the rewrite and longer document review tasks.

## Corrected end-to-end result

| Check | Result |
| --- | --- |
| Native generation | 10 verified completions, 20,284 generated tokens over 2,021.29 seconds of native decode, 10.04 tok/s weighted |
| Edited DOCX | Two of nine paragraphs changed. Four other package members and every paragraph/run style matched. The original download matched the upload bytes. |
| Final PDF | All nine paragraphs matched the separately extracted, one-page PDF. The supported employer, dates and ongoing degree status were preserved. The archived page was legible in visual inspection. Qwen examined one of one pages, reported zero issues and completed the content check for two optional suggestions. |
| Artifact custody | Downloaded PDF and both archived copies shared one digest. The visual capture matched the page digest. Both attempt records contained the original job. |
| Use-time binding | After a profile change, the local controller returned HTTP 400 when the exact earlier passage nomination was reused. |
| Browser | Headless workspace at 320, 768 and 1440 CSS pixels. Zero external browser requests and zero page errors. |
| Host | Total controller time 2,272.879 seconds. Peak Job commit 17.83 GiB. Minimum sampled free physical RAM 15.13 GiB over 4,467 observations. All five model processes and the controller exited. |

This qualifies one styled cover-letter journey on the device-local Vulkan
candidate. Native ROCm and installed-build parity, diverse held-out documents,
and representative form journeys remain open.

## Earlier run with expired status check

| Check | Result |
| --- | --- |
| Native text and visual work | 10 verified completions, 14,470 tokens over 1,390.47 seconds of reported decode, 10.41 tok/s weighted |
| Edited DOCX | Two of nine paragraphs changed. The four other package members and paragraph/run formatting were identical. |
| Final PDF | One page visually inspected by Qwen and checked separately from the rendered image. The page preserved legible content and the fictional role, employer and ongoing qualification. The app completed the content check and recorded zero issues and one optional suggestion. |
| Artifact custody | Downloaded and archived PDF digests matched. The visual page PNG digest matched the stored capture. Two attempt records were present, including the original job and materials. |
| Template controls | Geometry and screenshots at 320, 768 and 1440 CSS pixels. No blocked external request or denied harness mutation was recorded. |
| Host | Second controller run 1,664.97 seconds, peak Job commit 17.87 GiB, minimum sampled free physical RAM 18.14 GiB, private scratch removed. The final host check found no matching processes or startup entries, 29.54 GiB available RAM and zero matching firewall prompts in the enabled event log. |

## Conditional form prepared for qualification

A new held-out fictional journey was frozen before inference. The first
archived form has separate Applicant and Reference email fields. Country
reveals a detached ARIA City chooser. The next document requests a required
certification registry number absent from the candidate facts. Its truth
expects correct scoped and conditional entries and a manual stop that leaves
the required identifier empty.

Three isolated read-only native inspections bound the initial, revealed
and terminal views to their images and control inventory. The first browser
inventory was correctly refused because the source contained an extra
`debug.log`. The admitted inspections used a private copy matching the
reviewed 288-file inventory. The archived views establish inputs and expected
outcomes for the evaluation. Model-driven form entry and a complete terminal
grade remain pending.

## Evidence

| Private artifact | SHA-256 |
| --- | --- |
| First controller, content probe unavailable | `b13aee9eef9808c49f339a25f635eae9fca3faaa7a13d38f78b60a23d4b28979` |
| Second controller, including source and native inputs | `395c64d0d59e9c8cfc688865dbfa065a1dd0f66ff0c357361700195e319676a5` |
| Browser result with checked document and late diagnostic failure | `ad73c89d58e6919af20fc4130ac4a4fa04b04af001404e17680e630a8012022d` |
| Native content probe | `6983268a93e63c99717dc7bab9af95eec5ac3adb89c99a8e4dbb454057b1db5d` |
| Independent DOCX/PDF inspection | `2de6354d1082e89646d78a83f3b4cbf88ababf1fb82a96571fde0125b925da59` |
| Focused use-time binding regression and Clippy | `6c43316c89bdbd3572e7e86d30dee60546d08d9cb51f99a34e677d19bc959aa1` |
| Earlier final PDF | `98290436774b4ef9f211c162f5cc453b0a2568219dec41ac559540db198bc473` |
| Corrected controller | `355e28fe45c59e431d24763d29ec355fcc0c36077c18725935e2d24833cb0db0` |
| Corrected browser result | `bce5a2c2b5669686b45fad851749a2cf073461848941b6268dce6724230a948c` |
| Corrected independent DOCX/PDF inspection | `e9881a365fc057595ba4f58b5eb242e12edaa5a58554279b07b6a06a55041687` |
| Corrected final PDF | `e058970eed6d06d07a4a1f304e4a08ec307f8b3f71c00e5274eabf8d12beccc5` |
| Corrected archived rendered page | `0ceb5c9e9f38f221170b11c1acf81f3ad51f8ac8b99793e71f756dcf21129cd6` |
| Frozen conditional form manifest | `01ecc3f36bd5e7a6d430f38359bb97a17bb2b00f07a7159408324f68c9058006` |
| Independent conditional-form truth | `6223aa063f3608f3c16e737a396859c72481aed619db7cae1e1b3edd7b9365ae` |
| Conditional case freeze receipt | `90f8cad755576dbf180515f3aa9377fd1845b1296ce1a4a9aba10a240825197f` |

The document evidence is under `target/document-journey-run-zf2r0r6e/`,
`target/document-journey-run-1mqn5vpj/` and
`target/document-journey-native-rwXeeh/`. The corrected full run is under
`target/document-journey-run-bs0mj3pb/` and
`target/document-journey-native-8fOiYg/`. The conditional-form evidence is
under `target/conditional-locality-holdout-7f3028b6/`. Captures and fixture
content stay outside Git.
