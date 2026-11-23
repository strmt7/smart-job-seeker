# Native model process GPU memory

2026-11-23 · R01 and R11 · Windows x64 · Radeon RX 9070 XT

The explicit llama.cpp check and custom model qualification can collect one Windows GPU memory snapshot after successful text and vision checks. The app uses the existing WDDM provider and aggregates the two memory streams for the verified server PID across its adapters. It checks process ownership around the observation and discards stale frames. Missing counter streams remain unavailable. The sample becomes part of the saved check after verified cleanup.

Dedicated and shared GPU memory describe the model process at the sample time. Windows can attribute a shared allocation to more than one process. The peak Windows Job commit and the minimum sampled free host RAM remain separate measurements. [Microsoft GPU memory accounting](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/)

| Scope | Result |
| --- | --- |
| Windows app checks | 993 Rust tests passed and 438 were ignored. Clippy, formatting and the focused Settings JavaScript checks passed. |
| Driver counters | A headless D3D11 fixture created a 16 MiB buffer. The production sampler attributed 31,862,784 dedicated bytes and 19,628,032 shared bytes to the owned fixture process, including its graphics context. The fixture exited and its Windows Job closed. |
| Saved check | The app test reopened a workspace and verified the GPU sample in the most recent model check. Earlier checks without GPU readings still rendered. |
| Settings | Inspected the canonical debug app with a fictional memory report at widths of 320, 390 and 1,440 px and at 400% browser zoom. The check button and complete report were visible together when scrolled into view. The first zoom capture centered the button and left part of the report below the viewport. The final capture centered the report and verified both rectangles. |

The first documentation capture refused the unqualified CPython 3.15 interpreter. The retry used the existing qualified CPython environment and retained the successful native response alongside the refusal.

The closing host snapshot recorded 23.63 GiB of free RAM, zero matching processes, scheduled tasks and startup entries, and zero resident Ollama models. CIM service inventory was unavailable. A read-only registry check found zero matching service paths among readable entries and four inaccessible entries. The firewall log showed zero matching records after the preceding checkpoint.

The driver fixture establishes per-process collection on this host. The model check still needs a live 65,536-token run with the selected Qwen pair to measure its actual allocation. The paired workflow qualification and Ollama retirement gates remain open.

| Private receipt | SHA-256 |
| --- | --- |
| Source-bound application checks | `a65b0e63b3a455377bf58a334a9643977ef7bc4f067bffafe7f6d77d5971a201` |
| Owned process GPU observation | `4e9389d0e28c3b48f71262bcc328ac9b80c99f5cd4ef633457590bf3efb10aec` |
| Settings geometry and outcomes | `9a6ed92d1df2c61093b2615cf7ccfa5532e562393ffe853d4b691f8affe2f889` |
| 320 px capture | `9a97bd732f703c73740276da379464d9c0971f6a400d59e4e540fce84e429a2f` |
| 400% zoom capture | `a4a82aff6aed51534724b2ffc50adb261d505e7391fc5edec6d8b868bb4b8261` |
| Microsoft article capture | `680048f0801927ae80a70b898c18d1cef854fcbe3a04765322f7c8acdfff4ceb` |
| Closing host snapshot | `8abec8192e379bc947d57f546386070bd71542f3d9e31dab9826bbfa348713a0` |
