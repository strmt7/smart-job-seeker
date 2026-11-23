# Paired scanned-template qualification

2026-11-23 · R01 and R06 · Windows/AMD host · French cover letter

## Fixed inputs and grading

Both engines received the same frozen candidate facts, listing, instructions and one-page image-only template. The template contained unrelated fictional career credentials. Independent expectations were frozen before either run and stayed outside the model input. PDFium confirmed the source had no text layer and checked final text separately from the application's parser. The workflow used the application handlers to draft, export, review the final PDF visually, reopen the saved review and inspect text extraction and reading order. The workflow used fictional records and loopback requests throughout. No application or email was sent.

The grader checked four OCR details, seven supported facts, excluded template claims, French opening and closing, and the candidate's sign-off. The final PDF had to match both text extractors, preserve the draft provenance, retain the exact rendered page and its hash, and complete a visual review bound to the current job and PDF. Deterministic geometry checks covered clipping and overlapping characters. The readability report covered local parsing. Employer-side ATS behavior remains unmeasured.

Input SHA-256 `3aa081e8c68c060f1d8ba7c6e656d927f988c979daebba449af848e415cb4113`. Independent truth SHA-256 `d80da56901ebdae51f0fdc933f0f79e4efbca7e471c59d9dd123fb84f305b554`. Shared test driver SHA-256 `1ec86c28b35a209904d3a046ded6de4bac2086e207298468c04f4a1938ca8277`.

## Listener reliability

The initial installed llama.cpp run from `eeab151d` failed while drafting after 332.355 s. Inference reported a Python worker timeout with unconfirmed child reap, and no draft was accepted. The app still exited gracefully, its Windows Job drained and its listener was released. The llama.cpp request guard had been starting a Python listener probe as often as once per second during generation.

The guard now reads the Windows TCP owner tables in-process. It requires the expected PID on literal IPv4 loopback and refuses competing listeners across IPv4 and IPv6. Stop verifies the native process exit and checks port release. The in-process API call uses a bounded, initialized buffer with bounded retries. The tests covered a real local listener, wrong PID, confirmed release, competing IPv6 records and invalid row state and length. [Windows owner-table API](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable) · [IPv6 owner-row layout](https://learn.microsoft.com/en-us/windows/win32/api/tcpmib/ns-tcpmib-mib_tcp6row_owner_pid)

Two legacy-harness launches exposed fixture setup defects before producing a draft. The harness now uses the validated task namespace and the private runtime's existing visual identity guard. The failed runs remain in the private evidence.

## Observed results

The patched app was installed into a separate folder with bundled llama.cpp `b12631` and Python. The comparison used the actual private Ollama `0.40.17` runtime and the same document handlers. Both used the selected Qwen 3.8 27B model at 65,536 effective context tokens and the `xhigh` reasoning setting. The native app verified five model completions during drafting and two during final PDF review through its Vulkan profile. The system-wide Ollama process remained idle.

| Check | llama.cpp | Ollama |
| --- | --- | --- |
| OCR details and supported facts | 4/4 and 7/7 | 4/4 and 7/7 |
| Excluded claims copied into output | 0 | 0 |
| French opening, closing and sign-off | Passed | Passed |
| Final PDF text and saved provenance | Passed | Passed |
| Reviewed pages, archived capture and current job binding | 1/1, verified | 1/1, verified |
| Clipping, overlaps and visual issues | 0, 0, 0 | 0, 0, 0 |
| Local readability extraction | 50 words | 40 words |
| Observed draft and visual review times | 284.087 s and 121.259 s | 428.661 s and 222.542 s |

Both rendered letters were legible on independent visual inspection. Both used a numeric year-month in the prose. Idiomatic date formatting and broader style fidelity remain open. Each native operation starts an owned runtime, while the test-only legacy fixture retained one runtime across operations. The observed times cover these workflows and do not rank engine throughput.

The native model Job recorded 17,953,509,376 bytes of peak commit during drafting. The lowest native sample across drafting and visual review was 15,636,443,136 bytes of free physical RAM, above the 6 GiB reserve. Outer Job peaks were 17,982,844,928 bytes for the native run and 14,471,913,472 bytes for the legacy run. These are Windows Job commit measurements, distinct from GPU allocation and model size. Both runtime trees stopped and released their listeners.

Canonical Windows debug build and workspace Clippy passed. The workspace suite passed 1,563 tests and reported 668 ignored. Closing observations found zero matching processes, scheduled tasks or startup entries and zero resident Ollama models. Free physical RAM was 32,597,434,368 bytes. Service enumeration through CIM was unavailable. The separate read-only registry pass found no matching service executable or DLL among accessible entries and four inaccessible entries. Four Windows firewall events since the baseline were attributed to existing blocklist updates, with zero events attributed to the qualification runtime. The snapshot covers teardown and does not establish long-running leak behavior.

## Evidence and remaining work

| Retained evidence | SHA-256 |
| --- | --- |
| Canonical build, lint and workspace receipt | `96ed0abbf8a7152446f5d83784dc24d2243fc6c11078cfdee9fa549f6b1ffb32` |
| Installed native test package | `da3dd9b471d363f2bb25151e6cf219d683134d724f74df0057232e3c398a57ee` |
| Initial native draft failure | `89f77abb0d05c2426637e8355ade7f8fd27d6d8df3a1125272561d78c4b6982c` |
| Patched native document outcome | `e96522d993a88294b55ce15ed9e8c552e9ae10d35aa04c89de61763d4699c46d` |
| Patched native controller and source binding | `ad2c20119e0923e5216644398110d16f0480d8c8f5c0dd7e10b28749108da784` |
| Legacy document outcome | `7e71d7bfde01ae361f9fd4cf4ff4d644abccfe83e3ff5c8acd073e08a44ce4af` |
| Legacy controller and source binding | `8ffe10d3c399c64d279732bc48ce8324e76abb86efc69b4d28776f79afadf6cb` |
| Quiescent host snapshot | `3c5fe4c58cad466e9d0741a147643c5bf182c6d50741fd72680071d843e80ff7` |

This establishes paired acceptance for one scanned-template draft-to-PDF workflow. Broader held-out coverage, direct PDF editing fidelity, long document review, saved form and email attachment handoff, and a clean Windows install remain open. Keep the legacy comparison code, assets and reusable workflows through those migration gates.
