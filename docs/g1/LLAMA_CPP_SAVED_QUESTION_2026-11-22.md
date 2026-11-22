# Saved-question drafting with the owned llama.cpp runtime

22 November 2026 · Radeon RX 9070 XT, 16 GiB VRAM

The saved-question, form-answer and email-draft endpoints now start the same owned native answer worker. It uses the reviewed Qwen3.8 27B model with the verified 65,536-token profile. The existing qualification selection, drafting, revision and factual-review passes run inside that session. A completed answer carries the engine, pinned build, weight and projector digests, effective context and highest rendered effort. The worker returns that result after confirming runtime exit. The archive retains it with the question and cited qualifications. [Answer worker](../../apps/web_app/src/answer_task.rs) · [Saved draft contract](../SAVED_QUESTION_DRAFTS.md) · [Runtime qualification](LLAMA_CPP_WINDOWS_SETUP_2026-11-22.md)

## Compiled Windows workflow

The headless installed-app fixture used the normal authenticated local endpoints, an isolated empty workspace, and two fictional saved controls. The question and qualification inputs were frozen before generation. Separate assertions checked the answer's content and citation, including that the app never treated a requirement mentioned only in the listing as a candidate qualification.

| Case | Outcome | Time from accepted task through terminal response |
| --- | --- | ---: |
| Supported experience question | One answer archived with the exact reviewed qualification. The answer described the stated work without adding unrelated experience or years. The model's evidence review completed. The receipt recorded native `xhigh` at 65,536 tokens. | 127.03 s |
| Unsupported experience question | The model abstained and the app requested manual review. The application record contained no draft for this question. | 55.24 s |

The preview performed no inference. A stale preview digest was refused before starting a native process. The app served a separate storage-status request while inference was active and rejected polling the task against a different saved control. A lost-response replay returned the same draft and file bytes. A later qualification change made the draft historical without changing its bytes or the source report. The archived record carried `filled:false` and `submitted:false`.

The two native processes had distinct verified creation identities and had exited by each terminal response. The app tree and loopback listener also drained on teardown. Minimum sampled free system RAM was 14.32 GiB and peak app Job commit was 16.64 GiB. The closing host snapshot reported 32.14 GiB available, zero resident models in the shared runtime and zero matching firewall events, startup entries, scheduled tasks or browser recovery receipts. The service query timed out. A registry fallback found zero matches in 889 readable service paths and 241 service DLLs, with four keys inaccessible.

The Windows app build and warnings-denied Clippy passed. Seven focused tests passed with one ignored. The workspace passed 1,534 tests with 659 ignored. The first qualification invocation stopped before starting the app because it looked for the verified build receipt in the wrong folder. The final run used the same compiled executable with its matching receipt. A code lookup initially hit the Windows character encoding on a Unicode arrow and succeeded after selecting UTF-8.

The live observations cover the saved-question endpoint with the reviewed default model. Form-answer and email-draft routing compiled through the same worker. Their native end-to-end cases, other model selections and matched comparisons against the legacy workflows remain open. No browser interaction or submission occurred during these runs. [Retirement gate](../architecture/IMPLEMENTATION_2026-11-21.md#ollama-retirement-gate)

| Evidence | SHA-256 |
| --- | --- |
| Source-bound Windows checks | `d19e7ccb6d9a76b2ab73d338f34dc975ef0563824d1accee5e62f1c841e7fd0a` |
| First invocation failure | `5e37d3ea32e4f391f944184d8720c41dfac2c43dff8a56d4c86e36272507686d` |
| Saved-question qualification | `6f2cded5338bad2233966023401078f95863902746616eb71cb277a6b891a87f` |
| Containment receipt | `e430f8a0f22a104d125499e2d85983bb371884913e2e2d37a31f5ee96605947e` |
| Saved answer | `0b56e9de3efc40cb35a648485389cd09ef2acf7b30431e262b17f9589b6134b5` |

Private receipts remain in ignored `target/llama-job-workflow-84415837/`.
